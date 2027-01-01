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
    foreach ($line in Get-Content -Path $CargoTomlPath -Encoding UTF8) {
        $trimmed = $line.Trim()
        if ($trimmed -match '^\[(.+)\]$') {
            $inWorkspacePkg = ($Matches[1] -eq 'workspace.package')
            continue
        }
        if ($inWorkspacePkg -and $trimmed -match '^version\s*=\s*"([^"]+)"') {
            return $Matches[1]
        }
    }
    throw "Could not read [workspace.package] version from $CargoTomlPath"
}

function Find-VcRedistCrtDir {
    # 1. Explicit environment variable (set inside Visual Studio Developer PowerShell).
    if ($env:VCToolsRedistDir -and (Test-Path $env:VCToolsRedistDir)) {
        $candidate = Get-ChildItem -Path $env:VCToolsRedistDir -Directory -Recurse -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\Microsoft\.VC14\d\.CRT$' } |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if ($candidate) { return $candidate.FullName }
    }

    # 2. Discover Visual Studio via vswhere.exe (standard on Windows dev machines & GitHub runners).
    $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path $vswhere) {
        $vsPath = ((& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath) | Select-Object -First 1)
        if ($vsPath) {
            $vsPath = $vsPath.Trim()
            $redistRoot = Join-Path $vsPath "VC\Redist\MSVC"
            if (Test-Path $redistRoot) {
                $candidate = Get-ChildItem -Path $redistRoot -Directory -ErrorAction SilentlyContinue |
                    Where-Object { $_.Name -match '^\d+\.\d+' } |
                    Sort-Object { [version]($_.Name -replace '[^0-9.].*$', '') } -Descending |
                    ForEach-Object {
                        Get-ChildItem -Path (Join-Path $_.FullName "x64") -Directory -Filter "Microsoft.VC14*.CRT" -ErrorAction SilentlyContinue
                    } |
                    Select-Object -First 1
                if ($candidate) { return $candidate.FullName }
            }
        }
    }

    # 3. Fallback scan of standard VS 2022/2026 installation roots.
    foreach ($year in @("2026", "2022", "2019")) {
        foreach ($edition in @("Enterprise", "Professional", "Community", "BuildTools")) {
            $redistRoot = Join-Path $env:ProgramFiles "Microsoft Visual Studio\$year\$edition\VC\Redist\MSVC"
            if (-not (Test-Path $redistRoot)) { continue }
            $candidate = Get-ChildItem -Path $redistRoot -Directory -Recurse -Filter "Microsoft.VC14*.CRT" -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -match '\\x64\\Microsoft\.VC14\d\.CRT$' } |
                Sort-Object FullName -Descending |
                Select-Object -First 1
            if ($candidate) { return $candidate.FullName }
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
            if (Test-Path $p) { return $p }
        }
    }
    throw "Inno Setup compiler (ISCC.exe) not found. Install Inno Setup 6 or pass -SkipInstaller."
}

if (-not $Version) {
    $Version = Read-WorkspaceVersion -CargoTomlPath (Join-Path $RepoRoot "Cargo.toml")
}
if ($Version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+([-.][0-9A-Za-z.]+)?$') {
    throw "Invalid version string: $Version"
}
if (-not (Test-Path $BundleDir)) {
    throw "Windows release bundle directory not found: $BundleDir"
}

$BundleDir = (Resolve-Path $BundleDir).Path
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
$DistDir = (Resolve-Path $DistDir).Path

$StageRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("azurose-win-stage-" + [guid]::NewGuid().ToString("N"))
$PortableFolderName = "azurose-$Version-windows-x64"
$StageAppDir = Join-Path $StageRoot $PortableFolderName

try {
    New-Item -ItemType Directory -Force -Path $StageAppDir | Out-Null
    Copy-Item -Path (Join-Path $BundleDir "*") -Destination $StageAppDir -Recurse -Force

    # Bundle app-local Visual C++ Runtime DLLs (D-34) so Azurose launches on clean Windows installs
    # without requiring a separate VC++ Redistributable installation.
    $crtDir = Find-VcRedistCrtDir
    Write-Host "Bundling app-local VC++ runtime DLLs from: $crtDir"
    $requiredVcDlls = @("vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll")
    $optionalVcDlls = @("msvcp140_1.dll", "msvcp140_2.dll", "concrt140.dll")
    foreach ($dll in $requiredVcDlls) {
        $src = Join-Path $crtDir $dll
        if (-not (Test-Path $src)) {
            throw "Required VC++ runtime DLL missing in ${crtDir}: $dll"
        }
        Copy-Item -Force $src (Join-Path $StageAppDir $dll)
    }
    foreach ($dll in $optionalVcDlls) {
        $src = Join-Path $crtDir $dll
        if (Test-Path $src) {
            Copy-Item -Force $src (Join-Path $StageAppDir $dll)
        }
    }

    # Ensure license notices are always present and up to date in the staged bundle (V-09).
    Copy-Item -Force (Join-Path $PSScriptRoot "LICENSES.txt") (Join-Path $StageAppDir "LICENSES.txt")
    Copy-Item -Force (Join-Path $PSScriptRoot "LICENSE-GPL-3.0.txt") (Join-Path $StageAppDir "LICENSE-GPL-3.0.txt")
    Copy-Item -Force (Join-Path $RepoRoot "LICENSE") (Join-Path $StageAppDir "LICENSE-EUPL-1.2.txt")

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
        if (-not (Test-Path $full)) {
            throw "Missing required staged Windows bundle entry: $rel"
        }
    }

    # 1. Portable ZIP (`azurose-<version>-windows-x64.zip`).
    $zipName = "azurose-$Version-windows-x64.zip"
    $zipPath = Join-Path $DistDir $zipName
    if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
    Write-Host "Creating portable ZIP: $zipPath"
    $sevenZip = Get-Command "7z" -ErrorAction SilentlyContinue
    if ($sevenZip) {
        Push-Location $StageRoot
        try {
            & $sevenZip.Source a -tzip -mx=9 $zipPath $PortableFolderName | Out-Null
        } finally {
            Pop-Location
        }
    } else {
        Compress-Archive -Path $StageAppDir -DestinationPath $zipPath -CompressionLevel Optimal
    }

    $outputs = @($zipPath)

    # 2. Unsigned Inno Setup installer (`azurose-<version>-windows-x64-setup.exe`).
    if (-not $SkipInstaller) {
        $iscc = Find-Iscc
        $issPath = Join-Path $PSScriptRoot "azurose.iss"
        $setupName = "azurose-$Version-windows-x64-setup.exe"
        $setupPath = Join-Path $DistDir $setupName
        if (Test-Path $setupPath) { Remove-Item -Force $setupPath }
        Write-Host "Compiling Inno Setup installer via: $iscc"
        & $iscc "/DMyAppVersion=$Version" "/DMySourceDir=$StageAppDir" "/DMyOutputDir=$DistDir" $issPath
        if (-not (Test-Path $setupPath)) {
            throw "Inno Setup finished without producing expected installer: $setupPath"
        }
        $outputs += $setupPath
    }

    # 3. Emit SHA256SUMS.txt (GNU sha256sum format: `<hex>  <filename>`).
    $checksumLines = foreach ($file in $outputs) {
        $hash = (Get-FileHash -Path $file -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $(Split-Path -Leaf $file)"
    }
    $sumsPath = Join-Path $DistDir "SHA256SUMS.txt"
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($sumsPath, (($checksumLines -join "`n") + "`n"), $utf8NoBom)

    Write-Host ""
    Write-Host "Windows packaging complete ($DistDir):"
    Get-ChildItem -Path $DistDir | Format-Table Name, Length
    Write-Host "SHA256SUMS.txt:"
    Get-Content $sumsPath
} finally {
    if (Test-Path $StageRoot) {
        Remove-Item -Recurse -Force $StageRoot
    }
}
