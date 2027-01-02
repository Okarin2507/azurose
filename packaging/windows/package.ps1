#Requires -Version 5.1
<#
.SYNOPSIS
    Packages a built Azurose Windows x64 Flutter release bundle into:
      - dist\windows\azurose-<version>-windows-x64.zip        (portable archive)
      - dist\windows\azurose-<version>-windows-x64-setup.exe  (unsigned Inno Setup installer)
      - dist\windows\SHA256SUMS.txt

.DESCRIPTION
    Stages the release directory, copies app-local Visual C++ Runtime DLLs (D-34),
    verifies the full bundle layout (including V-09 libmpv-2.dll + license notices),
    builds the portable ZIP and Inno Setup installer, and emits SHA-256 checksums.
#>
[CmdletBinding()]
param(
    [string]$BundleDir = "",
    [string]$DistDir = "",
    [string]$Version = "",
    [switch]$SkipInstaller
)

$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $true

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
if (-not $BundleDir) {
    $BundleDir = Join-Path $RepoRoot "app\build\windows\x64\runner\Release"
}
if (-not $DistDir) {
    $DistDir = Join-Path $RepoRoot "dist\windows"
}

function Read-WorkspaceVersion {
    param([string]$CargoTomlPath)
    $inWorkspacePkg = $false
    foreach ($line in Get-Content -LiteralPath $CargoTomlPath -Encoding UTF8) {
        $trimmed = ($line -replace '\s+#.*$', '').Trim()
        if ($trimmed -match '^\[(.+)\]$') {
            $inWorkspacePkg = ($Matches[1].Trim() -eq 'workspace.package')
            continue
        }
        if ($inWorkspacePkg -and $trimmed -match '^version\s*=\s*["'']([^"'']+)["'']$') {
            return $Matches[1]
        }
    }
    throw "Could not read [workspace.package] version from $CargoTomlPath"
}

function Parse-SafeVersion {
    param([string]$Text)
    if ($Text -match '(\d+\.\d+(?:\.\d+){0,2})') {
        try {
            return [version]$Matches[1]
        } catch {
            return [version]"0.0"
        }
    }
    return [version]"0.0"
}

function Select-LatestCrtDir {
    param([string]$SearchRoot)
    if (-not $SearchRoot -or -not (Test-Path -LiteralPath $SearchRoot)) {
        return $null
    }
    $candidates = Get-ChildItem -LiteralPath $SearchRoot -Directory -Recurse -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match '\\x64\\Microsoft\.VC14\d+\.CRT$' }
    if (-not $candidates) {
        return $null
    }
    $best = $candidates |
        Sort-Object `
            @{ Expression = { Parse-SafeVersion -Text $_.FullName }; Descending = $true }, `
            @{ Expression = { $_.Name }; Descending = $true } |
        Select-Object -First 1
    if ($best) { return $best.FullName }
    return $null
}

function Find-VcRedistCrtDir {
    # 1. Explicit environment variable (set inside Visual Studio Developer PowerShell).
    if ($env:VCToolsRedistDir) {
        $found = Select-LatestCrtDir -SearchRoot $env:VCToolsRedistDir
        if ($found) { return $found }
    }

    # 2. Discover Visual Studio via vswhere.exe (standard on Windows dev machines & GitHub runners).
    if (${env:ProgramFiles(x86)}) {
        $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
        if (Test-Path -LiteralPath $vswhere) {
            $prevNativePref = $PSNativeCommandUseErrorActionPreference
            try {
                $PSNativeCommandUseErrorActionPreference = $false
                $vsPath = ((& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath) | Select-Object -First 1)
                if ($LASTEXITCODE -eq 0 -and $vsPath) {
                    $redistRoot = Join-Path $vsPath.Trim() "VC\Redist\MSVC"
                    $found = Select-LatestCrtDir -SearchRoot $redistRoot
                    if ($found) { return $found }
                }
            } catch {
                # Fall through to Step 3 standard directory scan.
            } finally {
                $PSNativeCommandUseErrorActionPreference = $prevNativePref
            }
        }
    }

    # 3. Fallback scan of standard Visual Studio 2019/2022/2026 (major v18) installation roots.
    $programRoots = @($env:ProgramFiles, ${env:ProgramFiles(x86)}) | Where-Object { $_ }
    foreach ($root in $programRoots) {
        foreach ($release in @("18", "2026", "2022", "2019")) {
            foreach ($edition in @("Enterprise", "Professional", "Community", "BuildTools")) {
                $redistRoot = Join-Path $root "Microsoft Visual Studio\$release\$edition\VC\Redist\MSVC"
                $found = Select-LatestCrtDir -SearchRoot $redistRoot
                if ($found) { return $found }
            }
        }
    }

    throw "Could not locate x64 Microsoft.VC14*.CRT redistributable directory. Install VS C++ Redistributable/Build Tools."
}

function Find-Iscc {
    $cmd = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    foreach ($base in @(${env:ProgramFiles(x86)}, $env:ProgramFiles, $env:LOCALAPPDATA)) {
        if (-not $base) { continue }
        foreach ($sub in @("Inno Setup 6\ISCC.exe", "Programs\Inno Setup 6\ISCC.exe")) {
            $p = Join-Path $base $sub
            if (Test-Path -LiteralPath $p) { return $p }
        }
    }
    throw "Inno Setup compiler (ISCC.exe) not found. Install Inno Setup 6.3+ or pass -SkipInstaller."
}

function Format-IsccDirArg {
    param([string]$PathValue)
    # Trim trailing backslashes so Windows CRT argv quoting never treats `\"` as an escaped quote
    # (for drive roots like `D:\`, convert the trailing slash to `/` which Inno Setup accepts).
    if ($PathValue -match '^[A-Za-z]:\\$') {
        return $PathValue.Substring(0, 2) + "/"
    }
    return $PathValue.TrimEnd('\')
}

if (-not $Version) {
    $Version = Read-WorkspaceVersion -CargoTomlPath (Join-Path $RepoRoot "Cargo.toml")
}
if ($Version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+([-.][0-9A-Za-z.]+)?$') {
    throw "Invalid version string: $Version"
}
if (-not (Test-Path -LiteralPath $BundleDir)) {
    throw "Windows release bundle directory not found: $BundleDir"
}

$BundleDir = (Resolve-Path -LiteralPath $BundleDir).Path
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
$DistDir = (Resolve-Path -LiteralPath $DistDir).Path

$StageRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("azurose-win-stage-" + [guid]::NewGuid().ToString("N"))
$PortableFolderName = "azurose-$Version-windows-x64"
$StageAppDir = Join-Path $StageRoot $PortableFolderName

try {
    New-Item -ItemType Directory -Force -Path $StageAppDir | Out-Null
    Get-ChildItem -LiteralPath $BundleDir -Force |
        Where-Object { $_.PSIsContainer -or $_.Extension -notin @(".pdb", ".lib", ".exp", ".ilk") } |
        ForEach-Object {
            Copy-Item -LiteralPath $_.FullName -Destination $StageAppDir -Recurse -Force
        }

    # Bundle app-local Visual C++ Runtime DLLs (D-34) so Azurose launches on clean Windows installs
    # without requiring a separate VC++ Redistributable installation.
    $crtDir = Find-VcRedistCrtDir
    Write-Host "Bundling app-local VC++ runtime DLLs from: $crtDir"
    $requiredVcDlls = @("vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll")
    $optionalVcDlls = @("msvcp140_1.dll", "msvcp140_2.dll", "concrt140.dll")
    foreach ($dll in $requiredVcDlls) {
        $src = Join-Path $crtDir $dll
        if (-not (Test-Path -LiteralPath $src)) {
            throw "Required VC++ runtime DLL missing in ${crtDir}: $dll"
        }
        Copy-Item -LiteralPath $src -Destination (Join-Path $StageAppDir $dll) -Force
    }
    foreach ($dll in $optionalVcDlls) {
        $src = Join-Path $crtDir $dll
        if (Test-Path -LiteralPath $src) {
            Copy-Item -LiteralPath $src -Destination (Join-Path $StageAppDir $dll) -Force
        }
    }

    # Ensure license notices are always present and up to date in the staged bundle (V-09).
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot "LICENSES.txt") -Destination (Join-Path $StageAppDir "LICENSES.txt") -Force
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot "LICENSE-GPL-3.0.txt") -Destination (Join-Path $StageAppDir "LICENSE-GPL-3.0.txt") -Force
    Copy-Item -LiteralPath (Join-Path $RepoRoot "LICENSE") -Destination (Join-Path $StageAppDir "LICENSE-EUPL-1.2.txt") -Force

    # Verify complete staged layout before archiving.
    $requiredFiles = @(
        "azurose.exe",
        "azurose_bridge.dll",
        "flutter_windows.dll",
        "libmpv-2.dll",
        "vcruntime140.dll",
        "vcruntime140_1.dll",
        "msvcp140.dll",
        "LICENSES.txt",
        "LICENSE-GPL-3.0.txt",
        "LICENSE-EUPL-1.2.txt",
        "data\icudtl.dat",
        "data\app.so",
        "data\flutter_assets"
    )
    foreach ($rel in $requiredFiles) {
        $full = Join-Path $StageAppDir $rel
        if (-not (Test-Path -LiteralPath $full)) {
            throw "Missing required staged Windows bundle entry: $rel"
        }
    }

    # 1. Portable ZIP (`azurose-<version>-windows-x64.zip`).
    $zipName = "azurose-$Version-windows-x64.zip"
    $zipPath = Join-Path $DistDir $zipName
    if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
    Write-Host "Creating portable ZIP: $zipPath"
    $sevenZip = Get-Command "7z" -ErrorAction SilentlyContinue
    if ($sevenZip) {
        Push-Location -LiteralPath $StageRoot
        try {
            & $sevenZip.Source a -tzip -mx=9 $zipPath $PortableFolderName | Out-Null
            if ($LASTEXITCODE -ne 0) {
                throw "7z failed with exit code $LASTEXITCODE while creating $zipPath"
            }
        } finally {
            Pop-Location
        }
    } else {
        Compress-Archive -LiteralPath $StageAppDir -DestinationPath $zipPath -CompressionLevel Optimal
    }

    $outputs = @($zipPath)

    # 2. Unsigned Inno Setup installer (`azurose-<version>-windows-x64-setup.exe`).
    if (-not $SkipInstaller) {
        $iscc = Find-Iscc
        $issPath = Join-Path $PSScriptRoot "azurose.iss"
        $setupName = "azurose-$Version-windows-x64-setup.exe"
        $setupPath = Join-Path $DistDir $setupName
        if (Test-Path -LiteralPath $setupPath) { Remove-Item -LiteralPath $setupPath -Force }
        Write-Host "Compiling Inno Setup installer via: $iscc"
        $isccSourceDir = Format-IsccDirArg -PathValue $StageAppDir
        $isccOutputDir = Format-IsccDirArg -PathValue $DistDir
        & $iscc "/DMyAppVersion=$Version" "/DMySourceDir=$isccSourceDir" "/DMyOutputDir=$isccOutputDir" $issPath
        if ($LASTEXITCODE -ne 0) {
            throw "ISCC.exe failed with exit code $LASTEXITCODE"
        }
        if (-not (Test-Path -LiteralPath $setupPath)) {
            throw "Inno Setup finished without producing expected installer: $setupPath"
        }
        $outputs += $setupPath
    }

    # 3. Emit SHA256SUMS.txt (GNU sha256sum format: `<hex>  <filename>`, LF, UTF-8 without BOM).
    $checksumLines = foreach ($file in $outputs) {
        $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $(Split-Path -Leaf $file)"
    }
    $sumsPath = Join-Path $DistDir "SHA256SUMS.txt"
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($sumsPath, (($checksumLines -join "`n") + "`n"), $utf8NoBom)

    Write-Host ""
    Write-Host "Windows packaging complete ($DistDir):"
    Get-ChildItem -LiteralPath $DistDir | Format-Table Name, Length
    Write-Host "SHA256SUMS.txt:"
    Get-Content -LiteralPath $sumsPath
} finally {
    if (Test-Path -LiteralPath $StageRoot) {
        Remove-Item -LiteralPath $StageRoot -Recurse -Force
    }
}
