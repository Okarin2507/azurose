#Requires -Version 5.1
<#
.SYNOPSIS
    Sample a Windows process once per second (Private Bytes, Working Set, CPU %,
    threads) and measure startup (cold start -> first_frame or Win32 window).

.DESCRIPTION
    Windows counterpart of tools/perf/linux-measure.sh for Phase 8 (WP8.6) and
    docs/FLUTTER_MIGRATION_PLAN.md section 7.2 / Appendix D.

    Metrics sampled at 1 Hz for the target PID alone (children are not summed; a
    one-time warning is printed if child processes exist, e.g. WebView2):
      - Private Bytes (kB) from Process.PrivateMemorySize64
      - Working Set (kB)   from Process.WorkingSet64
      - CPU % of one core  from deltas of Process.TotalProcessorTime over wall time
                           (100 % = one saturated logical core; first sample is 0.00
                           and excluded from median/p95)
      - Thread count       from Process.Threads.Count

    Startup measurement (-Command mode):
      - App-log mode (default): sets AZUROSE_PERF_LOG to <Out>.first-frame.log
        unless already set in the environment, records launch UTC timestamp in ns,
        and waits up to -StartupTimeout seconds for a new `first_frame <epoch_ns>`
        line written by app/lib/core/util/perf_log.dart.
      - Window fallback (-WaitFirstWindow, used when AZUROSE_PERF_LOG is unset):
        polls MainWindowHandle != 0 every 50 ms up to -StartupTimeout seconds.
        An explicit AZUROSE_PERF_LOG takes precedence over -WaitFirstWindow.

    Safety:
      - In -Command mode, AZUROSE_APPDIR MUST be set to a scratch directory and
        must not resolve to (or contain / lie inside) %APPDATA%\Azurose or
        %USERPROFILE%\.azurose.
      - App stdout/stderr are redirected to <Out>.app.log and <Out>.app.err.log.
      - The launched process is closed cleanly (CloseMainWindow, 5 s wait, then
        Kill) when sampling finishes, unless -KeepRunning is given.

.EXAMPLE
    $env:AZUROSE_APPDIR = "$env:TEMP\azurose-perf-scratch"
    pwsh -File tools\perf\windows-measure.ps1 `
        -Command app\build\windows\x64\runner\Release\azurose.exe `
        -Label win-idle -Duration 60 `
        -Out idle.csv -Summary idle.summary

.EXAMPLE
    pwsh -File tools\perf\windows-measure.ps1 `
        -ProcessId 12345 -Label win-playing -Duration 60 -Out playing.csv
#>
[CmdletBinding()]
param(
    [Alias('Pid')]
    [int]$ProcessId = 0,

    [string]$Command = '',

    [string[]]$Arguments = @(),

    [string]$Label = 'sample',

    [int]$Duration = 60,

    [string]$Out = '',

    [string]$Summary = '',

    [switch]$KeepRunning,

    [switch]$WaitFirstWindow,

    [int]$StartupTimeout = 30
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$Prog = Split-Path -Leaf $MyInvocation.MyCommand.Path
$Invariant = [System.Globalization.CultureInfo]::InvariantCulture
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$UnixEpochTicks = (New-Object System.DateTime(1970, 1, 1, 0, 0, 0, [System.DateTimeKind]::Utc)).Ticks

function Fail-Usage {
    param([string]$Message)
    [Console]::Error.WriteLine("${Prog}: error: ${Message}")
    exit 2
}

function Write-Warn {
    param([string]$Message)
    [Console]::Error.WriteLine("${Prog}: warning: ${Message}")
}

function Write-Info {
    param([string]$Message)
    [Console]::Error.WriteLine("${Prog}: ${Message}")
}

function Get-UtcEpochNs {
    return ([System.DateTime]::UtcNow.Ticks - $UnixEpochTicks) * 100L
}

function Strip-WindowsVerbatimPrefix {
    param([string]$PathValue)
    if ($PathValue.StartsWith('\\?\UNC\', [System.StringComparison]::OrdinalIgnoreCase)) {
        return '\\' + $PathValue.Substring(8)
    }
    if ($PathValue.StartsWith('\\?\', [System.StringComparison]::Ordinal)) {
        return $PathValue.Substring(4)
    }
    return $PathValue
}

function Normalize-WindowsPath {
    param([string]$PathValue)
    $trimmed = Strip-WindowsVerbatimPrefix ($PathValue.Trim())
    if ([string]::IsNullOrEmpty($trimmed)) {
        return ''
    }
    $cwd = $ExecutionContext.SessionState.Path.CurrentFileSystemLocation.ProviderPath
    if ($trimmed.StartsWith('\\') -or ($trimmed -match '^[A-Za-z]:[\\/]')) {
        # Already a UNC path or fully qualified drive path (e.g. C:\foo).
    } elseif ($trimmed.StartsWith('\') -or $trimmed.StartsWith('/')) {
        # Root-relative path (\foo): anchor to the drive/root of PowerShell's cwd.
        $cwdRoot = [System.IO.Path]::GetPathRoot($cwd)
        $trimmed = Join-Path $cwdRoot $trimmed.TrimStart('\', '/')
    } elseif ($trimmed -match '^([A-Za-z]):(.*)$') {
        # Drive-relative path (C:foo): anchor to PowerShell's cwd if on the same drive.
        $drivePrefix = "$($Matches[1]):\"
        if ($cwd.StartsWith($drivePrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
            $trimmed = Join-Path $cwd $Matches[2]
        }
    } else {
        $trimmed = Join-Path $cwd $trimmed
    }
    $full = Strip-WindowsVerbatimPrefix ([System.IO.Path]::GetFullPath($trimmed))
    $root = [System.IO.Path]::GetPathRoot($full)
    if ($full.Length -gt $root.Length) {
        $full = $full.TrimEnd('\', '/')
    }
    return $full
}

function Test-PathsOverlap {
    param(
        [string]$PathA,
        [string]$PathB
    )
    if ([string]::IsNullOrEmpty($PathA) -or [string]::IsNullOrEmpty($PathB)) {
        return $false
    }
    $a = Normalize-WindowsPath $PathA
    $b = Normalize-WindowsPath $PathB
    if ([string]::Equals($a, $b, [System.StringComparison]::OrdinalIgnoreCase)) {
        return $true
    }
    $aSep = if ($a.EndsWith('\')) { $a } else { "$a\" }
    $bSep = if ($b.EndsWith('\')) { $b } else { "$b\" }
    return $a.StartsWith($bSep, [System.StringComparison]::OrdinalIgnoreCase) -or
           $b.StartsWith($aSep, [System.StringComparison]::OrdinalIgnoreCase)
}

function Format-Win32Arg {
    param([string]$Arg)
    if ($null -eq $Arg -or $Arg.Length -eq 0) {
        return '""'
    }
    if ($Arg -notmatch '[\s"]') {
        return $Arg
    }
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append('"')
    $backslashes = 0
    for ($i = 0; $i -lt $Arg.Length; $i++) {
        $ch = $Arg[$i]
        if ($ch -eq '\') {
            $backslashes++
        } elseif ($ch -eq '"') {
            if ($backslashes -gt 0) {
                [void]$sb.Append('\', $backslashes * 2)
                $backslashes = 0
            }
            [void]$sb.Append('\"')
        } else {
            if ($backslashes -gt 0) {
                [void]$sb.Append('\', $backslashes)
                $backslashes = 0
            }
            [void]$sb.Append($ch)
        }
    }
    if ($backslashes -gt 0) {
        [void]$sb.Append('\', $backslashes * 2)
    }
    [void]$sb.Append('"')
    return $sb.ToString()
}

function Get-Percentile {
    param(
        [double[]]$Values,
        [int]$Percentile
    )
    if ($null -eq $Values -or $Values.Length -eq 0) {
        return 0.0
    }
    $sorted = [double[]]::new($Values.Length)
    [Array]::Copy($Values, $sorted, $Values.Length)
    [Array]::Sort($sorted)
    $n = $sorted.Length
    if ($Percentile -eq 50) {
        if (($n % 2) -eq 1) {
            return $sorted[[int](($n - 1) / 2)]
        }
        $hi = [int]($n / 2)
        return ($sorted[$hi - 1] + $sorted[$hi]) / 2.0
    }
    # Same ceil formula as tools/perf/linux-measure.sh: int((N * pct + 99) / 100)
    $idx = [int][Math]::Floor(($n * $Percentile + 99) / 100.0)
    if ($idx -lt 1) { $idx = 1 }
    if ($idx -gt $n) { $idx = $n }
    return $sorted[$idx - 1]
}

function Read-PerfLogFromOffset {
    param(
        [string]$Path,
        [ref]$Offset
    )
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $null
    }
    $fs = $null
    $reader = $null
    try {
        $fs = New-Object System.IO.FileStream(
            $Path,
            [System.IO.FileMode]::Open,
            [System.IO.FileAccess]::Read,
            ([System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete)
        )
        if ($fs.Length -lt $Offset.Value) {
            $Offset.Value = 0L
        }
        if ($fs.Length -le $Offset.Value) {
            return $null
        }
        [void]$fs.Seek($Offset.Value, [System.IO.SeekOrigin]::Begin)
        $reader = New-Object System.IO.StreamReader($fs, [System.Text.Encoding]::UTF8, $true, 4096, $true)
        while (-not $reader.EndOfStream) {
            $line = $reader.ReadLine()
            if ($null -ne $line -and $line -match '^\s*first_frame\s+(\d+)\s*$') {
                return [long]$Matches[1]
            }
        }
        return $null
    } catch {
        return $null
    } finally {
        if ($null -ne $reader) {
            $reader.Dispose()
        }
        if ($null -ne $fs) {
            $fs.Dispose()
        }
    }
}

function Get-ChildProcessIds {
    param([int]$ParentPid)
    try {
        $children = @(Get-CimInstance -ClassName Win32_Process -Filter "ParentProcessId = $ParentPid" -ErrorAction Stop)
        return @($children | ForEach-Object { [int]$_.ProcessId })
    } catch {
        return @()
    }
}

function Stop-LaunchedProcess {
    param(
        [System.Diagnostics.Process]$Proc
    )
    if ($null -eq $Proc) {
        return 'exited'
    }
    try {
        $Proc.Refresh()
        if ($Proc.HasExited) {
            Write-Info "launched process $($Proc.Id) had already exited"
            return 'exited'
        }
    } catch {
        return 'exited'
    }

    $sentClose = $false
    try {
        if ($Proc.MainWindowHandle -ne [IntPtr]::Zero) {
            Write-Info "terminating launched process $($Proc.Id) (CloseMainWindow, up to 5 s, then Kill)"
            $sentClose = [bool]$Proc.CloseMainWindow()
        }
    } catch {
        # Best effort before fallback to Kill.
    }

    if ($sentClose) {
        try {
            if ($Proc.WaitForExit(5000)) {
                Write-Info "terminated launched process $($Proc.Id)"
                return 'terminated'
            }
        } catch {
            return 'exited'
        }
    }

    try {
        $Proc.Refresh()
        if (-not $Proc.HasExited) {
            if ($sentClose) {
                Write-Info "launched process $($Proc.Id) did not exit within 5 s; killing process"
            } else {
                Write-Info "killing launched process $($Proc.Id) (no Win32 main window)"
            }
            $Proc.Kill()
            [void]$Proc.WaitForExit(2000)
        }
        $Proc.Refresh()
        if ($Proc.HasExited) {
            Write-Info "terminated launched process $($Proc.Id)"
            return 'terminated'
        }
        Write-Warn "launched process $($Proc.Id) is still running after Kill; stop it with: Stop-Process -Id $($Proc.Id) -Force"
        return 'kill-failed'
    } catch {
        return 'exited'
    }
}

# --- Argument validation ---
$hasPid = $ProcessId -ne 0
$hasCmd = -not [string]::IsNullOrWhiteSpace($Command)

if ($hasPid -and $hasCmd) {
    Fail-Usage 'use only one of -ProcessId and -Command'
}
if (-not $hasPid -and -not $hasCmd) {
    Fail-Usage 'either -ProcessId <pid> or -Command <exe> is required'
}
if ($hasPid -and $ProcessId -lt 1) {
    Fail-Usage "-ProcessId must be a positive integer, got: $ProcessId"
}
if ($Duration -lt 1) {
    Fail-Usage "-Duration must be a positive integer number of seconds, got: $Duration"
}
if ($StartupTimeout -lt 1) {
    Fail-Usage "-StartupTimeout must be a positive integer number of seconds, got: $StartupTimeout"
}
if ($hasPid -and $KeepRunning) {
    Write-Warn '-KeepRunning ignored in -ProcessId mode (nothing was launched by this script)'
    $KeepRunning = $false
}
if ($hasPid -and $WaitFirstWindow) {
    Fail-Usage '-WaitFirstWindow only works with -Command (there is no exec timestamp in -ProcessId mode)'
}

# --- Safety guard for -Command mode (never touch real user data) ---
$resolvedCommand = ''
if ($hasCmd) {
    $appDir = $env:AZUROSE_APPDIR
    if ([string]::IsNullOrWhiteSpace($appDir)) {
        Fail-Usage 'refusing to launch without AZUROSE_APPDIR: set a scratch directory first, e.g. $env:AZUROSE_APPDIR = "$env:TEMP\azurose-perf-scratch"'
    }
    $protectedDirs = New-Object System.Collections.Generic.List[string]
    if (-not [string]::IsNullOrWhiteSpace($env:APPDATA)) {
        $protectedDirs.Add((Join-Path $env:APPDATA 'Azurose'))
    }
    if (-not [string]::IsNullOrWhiteSpace($env:USERPROFILE)) {
        $protectedDirs.Add((Join-Path $env:USERPROFILE '.azurose'))
    }
    foreach ($protected in $protectedDirs) {
        if (Test-PathsOverlap -PathA $appDir -PathB $protected) {
            Fail-Usage "AZUROSE_APPDIR ($appDir) overlaps real user data directory ($protected); choose a scratch directory instead"
        }
    }

    if (Test-Path -LiteralPath $Command -PathType Leaf) {
        $resolvedCommand = Normalize-WindowsPath $Command
    } else {
        $cmdInfo = Get-Command -Name $Command -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($null -eq $cmdInfo -or [string]::IsNullOrWhiteSpace($cmdInfo.Source)) {
            Fail-Usage "command not found: $Command"
        }
        $resolvedCommand = $cmdInfo.Source
    }
}

# Validate -ProcessId is alive before creating any output files.
$initialTargetProc = $null
if ($hasPid) {
    try {
        $initialTargetProc = Get-Process -Id $ProcessId -ErrorAction Stop
        $initialTargetProc.Refresh()
        if ($initialTargetProc.HasExited) {
            Fail-Usage "process $ProcessId has already exited"
        }
    } catch {
        Fail-Usage "process $ProcessId is not running"
    }
}

# --- Output paths ---
if ([string]::IsNullOrWhiteSpace($Out)) {
    $safeLabel = [System.Text.RegularExpressions.Regex]::Replace($Label, '[^A-Za-z0-9._-]', '_')
    $stamp = (Get-Date).ToString('yyyyMMdd-HHmmss', $Invariant)
    $Out = Join-Path $ExecutionContext.SessionState.Path.CurrentFileSystemLocation.ProviderPath "windows-measure-${safeLabel}-${PID}-${stamp}.csv"
} else {
    $Out = Normalize-WindowsPath $Out
}
$outParent = Split-Path -Parent $Out
if (-not [string]::IsNullOrEmpty($outParent) -and -not (Test-Path -LiteralPath $outParent)) {
    New-Item -ItemType Directory -Force -Path $outParent | Out-Null
}
try {
    [System.IO.File]::WriteAllText($Out, "t_s,private_kb,working_set_kb,cpu_pct,threads`n", $Utf8NoBom)
} catch {
    Fail-Usage "cannot write CSV file: $Out ($($_.Exception.Message))"
}

if (-not [string]::IsNullOrWhiteSpace($Summary)) {
    $Summary = Normalize-WindowsPath $Summary
    $summaryParent = Split-Path -Parent $Summary
    if (-not [string]::IsNullOrEmpty($summaryParent) -and -not (Test-Path -LiteralPath $summaryParent)) {
        New-Item -ItemType Directory -Force -Path $summaryParent | Out-Null
    }
    try {
        [System.IO.File]::WriteAllText($Summary, '', $Utf8NoBom)
    } catch {
        Fail-Usage "cannot write summary file: $Summary ($($_.Exception.Message))"
    }
}

$appOutLog = ''
$appErrLog = ''
$origPerfLog = $env:AZUROSE_PERF_LOG
$perfLogFile = $origPerfLog
$restorePerfLogEnv = $false

if ($hasCmd) {
    $appOutLog = "${Out}.app.log"
    $appErrLog = "${Out}.app.err.log"
    if (-not [string]::IsNullOrWhiteSpace($perfLogFile) -and $WaitFirstWindow) {
        Write-Info 'AZUROSE_PERF_LOG is set; it takes precedence over -WaitFirstWindow'
    } elseif ([string]::IsNullOrWhiteSpace($perfLogFile) -and -not $WaitFirstWindow) {
        $perfLogFile = "${Out}.first-frame.log"
        $env:AZUROSE_PERF_LOG = $perfLogFile
        $restorePerfLogEnv = $true
    }
} elseif (-not [string]::IsNullOrWhiteSpace($perfLogFile)) {
    Write-Warn 'AZUROSE_PERF_LOG is set but -ProcessId mode has no exec timestamp; cold start not measured'
}

$launchedProc = $null
$targetProc = $null
$launchedOutcome = ''
$samplingCompletedNormally = $false
$startKind = if ($hasCmd) { 'warm start (Windows caches not dropped)' } else { 'n/a (-ProcessId mode)' }
$coldStartMs = $null
$coldStartSource = ''
$incomplete = $false

$privateList = New-Object System.Collections.Generic.List[double]
$workingSetList = New-Object System.Collections.Generic.List[double]
$cpuList = New-Object System.Collections.Generic.List[double]
$threadsMax = 0
$samples = 0
$comm = '?'
$targetPid = $ProcessId

try {
    $execEpochNs = 0L
    $perfLogOffset = 0L
    $launchSw = $null

    if ($hasCmd) {
        if (-not [string]::IsNullOrWhiteSpace($perfLogFile) -and (Test-Path -LiteralPath $perfLogFile -PathType Leaf)) {
            $perfLogOffset = (Get-Item -LiteralPath $perfLogFile).Length
        }
        $startParams = @{
            FilePath               = $resolvedCommand
            PassThru               = $true
            RedirectStandardOutput = $appOutLog
            RedirectStandardError  = $appErrLog
        }
        if ($null -ne $Arguments -and $Arguments.Length -gt 0) {
            $argLine = ($Arguments | ForEach-Object { Format-Win32Arg $_ }) -join ' '
            $startParams['ArgumentList'] = $argLine
        }

        $execEpochNs = Get-UtcEpochNs
        $launchSw = [System.Diagnostics.Stopwatch]::StartNew()
        $launchedProc = Start-Process @startParams
        $targetProc = $launchedProc
        $targetPid = $launchedProc.Id
        Write-Info "launched pid ${targetPid}: $resolvedCommand"
        Write-Info "app stdout -> $appOutLog (stderr -> $appErrLog)"
    } else {
        $targetProc = $initialTargetProc
        $targetPid = $targetProc.Id
    }

    try {
        $targetProc.Refresh()
        if ($targetProc.HasExited) {
            Fail-Usage "process $targetPid exited immediately"
        }
        $comm = $targetProc.ProcessName
    } catch {
        Fail-Usage "process $targetPid is not accessible: $($_.Exception.Message)"
    }

    # --- Startup / cold-start wait (-Command mode) ---
    if ($hasCmd -and -not [string]::IsNullOrWhiteSpace($perfLogFile)) {
        Write-Info "waiting up to $StartupTimeout s for first_frame in $perfLogFile"
        $deadline = [System.Diagnostics.Stopwatch]::StartNew()
        $firstFrameNs = $null
        while ($deadline.Elapsed.TotalSeconds -lt $StartupTimeout) {
            $found = Read-PerfLogFromOffset -Path $perfLogFile -Offset ([ref]$perfLogOffset)
            if ($null -ne $found) {
                $firstFrameNs = $found
                break
            }
            $targetProc.Refresh()
            if ($targetProc.HasExited) {
                Write-Warn 'process exited before a first_frame line appeared'
                break
            }
            Start-Sleep -Milliseconds 100
        }
        if ($null -ne $firstFrameNs) {
            if ($firstFrameNs -ge $execEpochNs) {
                $coldStartMs = [long][Math]::Floor(($firstFrameNs - $execEpochNs) / 1000000.0)
                $coldStartSource = 'app-log'
                Write-Info "cold start (exec -> first_frame): $coldStartMs ms"
            } else {
                Write-Warn "first_frame timestamp $firstFrameNs is before exec timestamp $execEpochNs; ignoring it"
            }
        } else {
            Write-Warn "no new 'first_frame <epoch_ns>' line in $perfLogFile within $StartupTimeout s; cold start not measured"
        }
    } elseif ($hasCmd -and $WaitFirstWindow) {
        Write-Info "waiting up to $StartupTimeout s for main Win32 window"
        $deadline = [System.Diagnostics.Stopwatch]::StartNew()
        $windowSeen = $false
        while ($deadline.Elapsed.TotalSeconds -lt $StartupTimeout) {
            $targetProc.Refresh()
            if ($targetProc.MainWindowHandle -ne [IntPtr]::Zero) {
                $windowSeen = $true
                break
            }
            if ($targetProc.HasExited) {
                Write-Warn 'process exited before a main window appeared'
                break
            }
            Start-Sleep -Milliseconds 50
        }
        if ($windowSeen) {
            $coldStartMs = $launchSw.ElapsedMilliseconds
            $coldStartSource = 'win32-window'
            Write-Info "startup (exec -> Win32 window): $coldStartMs ms"
        } else {
            Write-Warn "no Win32 main window appeared within $StartupTimeout s; startup not measured"
        }
    }

    # --- 1 Hz sampling loop ---
    $sampleSw = [System.Diagnostics.Stopwatch]::StartNew()
    $prevWallMs = 0.0
    $prevCpuMs = $null
    $warnedChildren = $false

    Write-Info "sampling pid $targetPid ($comm) for $Duration s, 1 sample/s -> $Out"

    while ($true) {
        $elapsedMs = $sampleSw.Elapsed.TotalMilliseconds
        if (($elapsedMs -ge ($Duration * 1000.0)) -and ($samples -gt 0)) {
            break
        }

        try {
            $targetProc.Refresh()
            if ($targetProc.HasExited) {
                Write-Warn ("process $targetPid exited after {0:F0} ms; stopping sampling" -f $elapsedMs)
                $incomplete = $true
                break
            }
            $privateKb = [long][Math]::Round($targetProc.PrivateMemorySize64 / 1024.0)
            $workingSetKb = [long][Math]::Round($targetProc.WorkingSet64 / 1024.0)
            $cpuTotalMs = $targetProc.TotalProcessorTime.TotalMilliseconds
            $threads = $targetProc.Threads.Count
        } catch {
            Write-Warn "process $targetPid became unavailable after $([long]$elapsedMs) ms; stopping sampling"
            $incomplete = $true
            break
        }

        $nowWallMs = $sampleSw.Elapsed.TotalMilliseconds
        $cpuPct = 0.0
        if ($null -ne $prevCpuMs) {
            $wallDeltaMs = $nowWallMs - $prevWallMs
            $cpuDeltaMs = $cpuTotalMs - $prevCpuMs
            if ($wallDeltaMs -gt 0.0 -and $cpuDeltaMs -ge 0.0) {
                $cpuPct = ($cpuDeltaMs / $wallDeltaMs) * 100.0
            }
            $cpuList.Add($cpuPct)
        }
        $prevWallMs = $nowWallMs
        $prevCpuMs = $cpuTotalMs

        $privateList.Add([double]$privateKb)
        $workingSetList.Add([double]$workingSetKb)
        if ($threads -gt $threadsMax) {
            $threadsMax = $threads
        }

        $tStr = ($elapsedMs / 1000.0).ToString('F3', $Invariant)
        $cpuStr = $cpuPct.ToString('F2', $Invariant)
        $row = "${tStr},${privateKb},${workingSetKb},${cpuStr},${threads}`n"
        [System.IO.File]::AppendAllText($Out, $row, $Utf8NoBom)

        $samples++

        # Check for child processes once early and once near completion (avoids CIM overhead every second).
        if (-not $warnedChildren -and ($samples -eq 1 -or $samples -eq $Duration)) {
            $kids = @(Get-ChildProcessIds -ParentPid $targetPid)
            if ($kids.Length -gt 0) {
                $warnedChildren = $true
                Write-Warn "pid $targetPid has child process(es): $($kids -join ' '); figures above are for pid $targetPid alone (children are not summed)"
            }
        }

        # Sleep remaining time up to the next 1 s boundary without overshooting $Duration.
        $nextTargetMs = [Math]::Min([double]($samples * 1000), [double]($Duration * 1000))
        $sleepMs = [int][Math]::Ceiling($nextTargetMs - $sampleSw.Elapsed.TotalMilliseconds)
        if ($sleepMs -gt 0) {
            Start-Sleep -Milliseconds $sleepMs
        }
    }

    $samplingCompletedNormally = $true
} finally {
    if ($restorePerfLogEnv) {
        if ($null -eq $origPerfLog) {
            Remove-Item Env:AZUROSE_PERF_LOG -ErrorAction SilentlyContinue
        } else {
            $env:AZUROSE_PERF_LOG = $origPerfLog
        }
    }

    if ($null -ne $launchedProc) {
        if ($samplingCompletedNormally -and $KeepRunning) {
            try {
                $launchedProc.Refresh()
                $launchedOutcome = if ($launchedProc.HasExited) { 'exited' } else { 'left-running' }
            } catch {
                $launchedOutcome = 'exited'
            }
        } else {
            $launchedOutcome = Stop-LaunchedProcess -Proc $launchedProc
        }
    }
}

if ($samples -eq 0) {
    Fail-Usage "no samples collected from pid $targetPid"
}

$privateMedKb = Get-Percentile -Values $privateList.ToArray() -Percentile 50
$workingSetMedKb = Get-Percentile -Values $workingSetList.ToArray() -Percentile 50
$cpuMedPct = Get-Percentile -Values $cpuList.ToArray() -Percentile 50
$cpuP95Pct = Get-Percentile -Values $cpuList.ToArray() -Percentile 95

$privateMedStr = ([Math]::Round($privateMedKb)).ToString('F0', $Invariant)
$workingSetMedStr = ([Math]::Round($workingSetMedKb)).ToString('F0', $Invariant)
$privateMedMbStr = ($privateMedKb / 1024.0).ToString('F2', $Invariant)
$workingSetMedMbStr = ($workingSetMedKb / 1024.0).ToString('F2', $Invariant)
$cpuMedStr = $cpuMedPct.ToString('F2', $Invariant)
$cpuP95Str = $cpuP95Pct.ToString('F2', $Invariant)

Write-Output ''
Write-Output "== $Prog summary =="
Write-Output "Label: $Label"
Write-Output "Pid: $targetPid ($comm)"
Write-Output "Start kind: $startKind"
if ($null -ne $coldStartMs) {
    if ($coldStartSource -eq 'win32-window') {
        Write-Output "Startup (exec -> Win32 window): $coldStartMs ms"
    } else {
        Write-Output "Cold start (exec -> first_frame): $coldStartMs ms"
    }
}
Write-Output "Samples: $samples (1 s interval, $Duration s requested)"
Write-Output "Private Bytes median: $privateMedMbStr MB ($privateMedStr kB)"
Write-Output "Working Set median: $workingSetMedMbStr MB ($workingSetMedStr kB)"
Write-Output "CPU (% of one core): median $cpuMedStr %, p95 $cpuP95Str %"
Write-Output "Threads: max $threadsMax"
Write-Output "CSV: $Out"

if (-not [string]::IsNullOrWhiteSpace($Summary)) {
    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("label=$Label")
    $lines.Add("pid=$targetPid")
    $lines.Add("comm=$comm")
    $lines.Add("start_kind=$startKind")
    $lines.Add("duration_s=$Duration")
    $lines.Add("samples=$samples")
    $lines.Add("private_median_kb=$privateMedStr")
    $lines.Add("working_set_median_kb=$workingSetMedStr")
    $lines.Add("cpu_median_pct=$cpuMedStr")
    $lines.Add("cpu_p95_pct=$cpuP95Str")
    $lines.Add("threads_max=$threadsMax")
    if ($null -ne $coldStartMs) {
        $lines.Add("cold_start_ms=$coldStartMs")
        $lines.Add("cold_start_source=$coldStartSource")
    }
    $summaryContent = ($lines -join "`n") + "`n"
    [System.IO.File]::WriteAllText($Summary, $summaryContent, $Utf8NoBom)
    Write-Output "Summary file: $Summary"
}

if ($hasCmd) {
    switch ($launchedOutcome) {
        'terminated' {
            Write-Output "Note: launched process $targetPid terminated at end of sampling (CloseMainWindow, then Kill after 5 s). App logs: $appOutLog, $appErrLog"
        }
        'kill-failed' {
            Write-Output "Note: launched process $targetPid could not be terminated; stop it with: Stop-Process -Id $targetPid -Force. App logs: $appOutLog, $appErrLog"
        }
        'left-running' {
            Write-Output "Note: launched process $targetPid left running (-KeepRunning); stop it with: Stop-Process -Id $targetPid. App logs: $appOutLog, $appErrLog"
        }
        'exited' {
            Write-Output "Note: launched process $targetPid has exited. App logs: $appOutLog, $appErrLog"
        }
    }
}

if ($incomplete) {
    exit 1
}
exit 0
