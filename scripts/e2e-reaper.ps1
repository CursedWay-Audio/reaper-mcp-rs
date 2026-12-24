# Runs reaper-mcp-rs against a real REAPER on Windows. Builds the server, installs the bridge from
# this checkout into a portable REAPER, starts REAPER, runs the scenarios in scripts\e2e over MCP and
# closes REAPER again. The Windows counterpart of scripts/e2e-reaper.sh.
#
#   scripts\e2e-reaper.ps1 [-Samples] [-Stems <folder of WAV stems>] [-KeepWork] -ReaperDir <REAPER directory>
#
# -Samples also runs the old sample projects Cockos publishes (downloaded once into
# %LOCALAPPDATA%\reaper-mcp-e2e\samples, or REAPER_MCP_E2E_SAMPLES when set; they are not part of this repository).
#
# -Stems builds a project from a multitrack (a folder of WAV stems, searched recursively) with
# scripts\e2e\stems_scenario.py and checks it; the files are used in place, nothing is copied.
#
# The directory is the one with reaper.exe and a reaper.ini (a portable install), so the run leaves
# %APPDATA%\REAPER alone (only the optional restart_bridge step uses the bridge installed there). Use a copy kept for testing: the bridge is installed into it and starts
# with it. Evaluation mode is enough. Needs cargo and Python 3 (`python`, `python3` or `py -3`).
param(
    [Parameter(Mandatory)][string]$ReaperDir,
    [switch]$Samples,
    [string]$Stems,
    [switch]$KeepWork,
    [int]$StartTimeoutSeconds = 120
)
$ErrorActionPreference = 'Stop'
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$ReaperDir = (Resolve-Path -LiteralPath $ReaperDir).Path
if ($Stems) { $Stems = (Resolve-Path -LiteralPath $Stems).Path }
$reaperExe = Join-Path $ReaperDir 'reaper.exe'
if (-not (Test-Path -LiteralPath $reaperExe)) { throw "no reaper.exe in $ReaperDir" }
if (-not (Test-Path -LiteralPath (Join-Path $ReaperDir 'reaper.ini'))) {
    throw "$ReaperDir has no reaper.ini; create an empty one to make it a portable install"
}

# `python` on Windows may be the Microsoft Store stub, so ask the interpreter for its version.
$python = $null
foreach ($candidate in @(@('python'), @('python3'), @('py', '-3'))) {
    if (-not (Get-Command $candidate[0] -ErrorAction SilentlyContinue)) { continue }
    $prefix = @($candidate | Select-Object -Skip 1)
    $version = & $candidate[0] @prefix -c 'import sys; print(sys.version_info[0])' 2>$null
    if ($version -eq '3') { $python = $candidate; break }
}
if (-not $python) { throw 'Python 3 was not found (tried python, python3, py -3)' }
function Invoke-Python {
    $prefix = @($python | Select-Object -Skip 1)
    & $python[0] @prefix -I @args | Out-Host
    return $LASTEXITCODE
}

# A fresh portable install opens first-run dialogs (audio device, new version, About). This answers
# the visible dialogs of one REAPER process with their "No" button, or WM_CLOSE when they have none.
# The plug-in scan window is left alone: closing it aborts the scan.
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class E2eWin {
    delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, EnumProc p, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    public static List<string> CloseDialogs(uint pid) {
        var closed = new List<string>();
        EnumWindows((h, l) => {
            uint owner; GetWindowThreadProcessId(h, out owner);
            if (owner != pid || !IsWindowVisible(h)) return true;
            var cls = new StringBuilder(64); GetClassName(h, cls, 64);
            if (cls.ToString() != "#32770") return true;
            var title = new StringBuilder(256); GetWindowText(h, title, 256);
            if (title.ToString().StartsWith("Scanning")) return true;
            closed.Add(title.ToString());
            IntPtr no = IntPtr.Zero;
            EnumChildWindows(h, (c, l2) => {
                var text = new StringBuilder(32); GetWindowText(c, text, 32);
                if (text.ToString().Replace("&", "") == "No") no = c;
                return true;
            }, IntPtr.Zero);
            if (no != IntPtr.Zero) PostMessage(no, 0xF5, IntPtr.Zero, IntPtr.Zero);
            else PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero);
            return true;
        }, IntPtr.Zero);
        return closed;
    }
}
'@

# Runs a scenario that may start a REAPER of its own, answering that REAPER's first-run dialogs while
# the scenario waits for it.
function Invoke-PythonWatching {
    $prefix = @($python | Select-Object -Skip 1)
    $arguments = (@($prefix) + @('-I') + $args | ForEach-Object { '"' + $_ + '"' }) -join ' '
    $scenario = Start-Process -FilePath $python[0] -ArgumentList $arguments -NoNewWindow -PassThru
    # Reading the handle keeps the exit code: without it ExitCode can read as empty after the process ends.
    $null = $scenario.Handle
    while (-not $scenario.HasExited) {
        foreach ($p in Get-Process -Name reaper -ErrorAction SilentlyContinue) {
            $path = $null; try { $path = $p.MainModule.FileName } catch {}
            if ($path -eq $reaperExe) { $null = [E2eWin]::CloseDialogs([uint32]$p.Id) }
        }
        Start-Sleep -Seconds 1
    }
    # Without WaitForExit the exit code of a process started with -PassThru can read as empty.
    $scenario.WaitForExit()
    return $scenario.ExitCode
}

function Wait-Bridge([string]$ipc, [System.Diagnostics.Process]$process) {
    $deadline = (Get-Date).AddSeconds($StartTimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        foreach ($title in [E2eWin]::CloseDialogs([uint32]$process.Id)) { Write-Host "closed first-run dialog '$title'" }
        if (Test-Path -LiteralPath (Join-Path $ipc 'heartbeat')) { return $true }
        Start-Sleep -Seconds 1
    }
    return $false
}

# Without -newinst a running REAPER takes over the command line (a new tab in someone's session),
# so both instances are started with it.
# -cfgfile pins the resource directory to the portable one: with an installer-made copy REAPER
# otherwise falls back to %APPDATA%\REAPER and loads whatever bridge is installed there.
function Get-ReaperArguments { return @('-newinst', '-nosplash', '-new', '-cfgfile', ('"' + (Join-Path $ReaperDir 'reaper.ini') + '"')) }

# Asks the REAPER this script started to close, answering its "Save changes?" prompt with "No".
# It is never killed: a REAPER that stays open is reported.
function Stop-Reaper([System.Diagnostics.Process]$process) {
    if (-not $process -or $process.HasExited) { return }
    $null = $process.CloseMainWindow()
    for ($i = 0; $i -lt 15 -and -not $process.HasExited; $i++) {
        Start-Sleep -Seconds 1
        $null = [E2eWin]::CloseDialogs([uint32]$process.Id)
    }
    if (-not $process.HasExited) { Write-Host "REAPER (pid $($process.Id)) is still open; close it by hand." }
}

cargo build --release --quiet --manifest-path (Join-Path $repoRoot 'Cargo.toml')
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
& (Join-Path $repoRoot 'scripts\install-bridge.ps1') -ResourceDir $ReaperDir -Startup | Out-Null

$work = Join-Path ([IO.Path]::GetTempPath()) ('reaper-mcp-e2e ' + [char]0x00FC + [char]0x00E9 + ' ' + [guid]::NewGuid().ToString('N').Substring(0, 8))
$ipc = Join-Path $work 'ipc'
$ipcB = Join-Path $work 'ipc-b'
New-Item -ItemType Directory -Force -Path $ipc, $ipcB, (Join-Path $work 'out'), (Join-Path $work 'project'), (Join-Path $work 'tools'), (Join-Path $work 'samples'), (Join-Path $work 'stems') | Out-Null
$server = Join-Path $repoRoot 'target\release\reaper-mcp-rs.exe'
$scenarios = Join-Path $repoRoot 'scripts\e2e'
$status = 0
$reaper = $null
$second = $null
try {
    $env:REAPER_MCP_DIR = $ipc
    $reaper = Start-Process -FilePath $reaperExe -WorkingDirectory $ReaperDir -PassThru -ArgumentList (Get-ReaperArguments)
    if (-not (Wait-Bridge $ipc $reaper)) { throw 'the bridge did not start in REAPER' }

    Write-Host '== basic scenario'
    if ((Invoke-Python (Join-Path $scenarios 'scenario.py') $server $ipc (Join-Path $work 'out')) -ne 0) { $status = 1 }
    Write-Host '== realistic project scenario'
    if ((Invoke-Python (Join-Path $scenarios 'project_scenario.py') $server $ipc (Join-Path $work 'project')) -ne 0) { $status = 1 }
    if ($Stems) {
        Write-Host '== project built from stems'
        if ((Invoke-Python (Join-Path $scenarios 'stems_scenario.py') $server $ipc (Join-Path $work 'stems') $Stems) -ne 0) { $status = 1 }
    }
    Write-Host '== renders do not save the project scenario'
    if ((Invoke-Python (Join-Path $scenarios 'render_save_scenario.py') $server $ipc (Join-Path $work 'no-save')) -ne 0) { $status = 1 }
    Write-Host '== remaining tools scenario'
    if ((Invoke-Python (Join-Path $scenarios 'tools_scenario.py') $server $ipc (Join-Path $work 'tools')) -ne 0) { $status = 1 }

    Write-Host '== paged lists scenario'
    New-Item -ItemType Directory -Force -Path (Join-Path $work 'paging') | Out-Null
    if ((Invoke-Python (Join-Path $scenarios 'paging_scenario.py') $server $ipc (Join-Path $work 'paging')) -ne 0) { $status = 1 }

    Write-Host '== projects that open a blocking window'
    if ((Invoke-Python (Join-Path $scenarios 'dialogs_scenario.py') $server $ipc (Join-Path $work 'tools')) -ne 0) { $status = 1 }

    Write-Host '== render formats scenario'
    if ((Invoke-Python (Join-Path $scenarios 'render_format_scenario.py') $server $ipc (Join-Path $work 'tools')) -ne 0) { $status = 1 }
    Write-Host '== offline media scenario'
    if ((Invoke-Python (Join-Path $scenarios 'offline_media_scenario.py') $server $ipc (Join-Path $work 'tools')) -ne 0) { $status = 1 }
    Write-Host '== offline FX and input FX scenario'
    if ((Invoke-Python (Join-Path $scenarios 'fx_chain_scenario.py') $server $ipc (Join-Path $work 'tools')) -ne 0) { $status = 1 }
    Write-Host '== call log scenario'
    if ((Invoke-Python (Join-Path $scenarios 'call_log_scenario.py') $server $ipc) -ne 0) { $status = 1 }
    Write-Host '== several instances and clients scenario'
    $env:REAPER_MCP_DIR = $ipcB
    $second = Start-Process -FilePath $reaperExe -WorkingDirectory $ReaperDir -PassThru -ArgumentList (Get-ReaperArguments)
    $env:REAPER_MCP_DIR = $ipc
    if (Wait-Bridge $ipcB $second) {
        if ((Invoke-Python (Join-Path $scenarios 'multi_scenario.py') $server $ipc $ipcB) -ne 0) { $status = 1 }
    }
    else { Write-Host 'FAIL the second REAPER instance did not start its bridge'; $status = 1 }
    Stop-Reaper $second
    $second = $null

    if ($Samples) {
        Write-Host '== Cockos sample projects'
        $cache = if ($env:REAPER_MCP_E2E_SAMPLES) { $env:REAPER_MCP_E2E_SAMPLES } else { Join-Path $env:LOCALAPPDATA 'reaper-mcp-e2e\samples' }
        $env:REAPER_MCP_CLOSE_DIALOGS = '1'
        try {
            if ((Invoke-Python (Join-Path $scenarios 'samples_scenario.py') $server $ipc (Join-Path $work 'samples') $cache) -ne 0) { $status = 1 }
        }
        finally { Remove-Item Env:\REAPER_MCP_CLOSE_DIALOGS -ErrorAction SilentlyContinue }
    }

    Write-Host '== restart_bridge: two REAPERs, then none'
    # The second REAPER runs from a copy of the executable with its own resource directory.
    $other = Join-Path $work 'reaper-other'
    New-Item -ItemType Directory -Force -Path $other | Out-Null
    Copy-Item -LiteralPath $reaperExe -Destination (Join-Path $other 'reaper.exe')
    New-Item -ItemType File -Force -Path (Join-Path $other 'reaper.ini') | Out-Null
    & (Join-Path $repoRoot 'scripts\install-bridge.ps1') -ResourceDir $other -Startup | Out-Null
    $ipcR = Join-Path $work 'ipc-r'
    New-Item -ItemType Directory -Force -Path $ipcR | Out-Null
    $env:REAPER_MCP_DIR = $ipcR
    $second = Start-Process -FilePath (Join-Path $other 'reaper.exe') -WorkingDirectory $other -PassThru -ArgumentList @('-newinst', '-nosplash', '-new', '-cfgfile', ('"' + (Join-Path $other 'reaper.ini') + '"'))
    $env:REAPER_MCP_DIR = $ipc
    if (Wait-Bridge $ipcR $second) {
        if ((Invoke-Python (Join-Path $scenarios 'restart_scenario.py') $server $ipc $ipcR running $reaper.Id $second.Id) -ne 0) { $status = 1 }
    }
    else { Write-Host 'FAIL the other REAPER did not start its bridge'; $status = 1 }
    Stop-Reaper $second
    $second = $null
    Stop-Reaper $reaper
    $reaper = $null
    $startedFile = Join-Path $work 'started.pid'
    if ((Invoke-PythonWatching (Join-Path $scenarios 'restart_scenario.py') $server $ipc $ipcR closed $reaperExe $startedFile) -ne 0) { $status = 1 }
    # The REAPER the tool started is not a child of this script: find it by its pid.
    if (Test-Path -LiteralPath $startedFile) {
        $startedPid = (Get-Content -LiteralPath $startedFile -Raw).Trim()
        if ($startedPid) { $reaper = Get-Process -Id ([int]$startedPid) -ErrorAction SilentlyContinue }
    }
}
catch { Write-Host "FAIL $($_.Exception.Message)"; $status = 1 }
finally {
    Remove-Item Env:\REAPER_MCP_DIR -ErrorAction SilentlyContinue
    Remove-Item Env:\REAPER_MCP_CLOSE_DIALOGS -ErrorAction SilentlyContinue
    Stop-Reaper $second
    Stop-Reaper $reaper
    if ($KeepWork) { Write-Host "Work directory kept: $work" } else { Remove-Item -Recurse -Force -LiteralPath $work -ErrorAction SilentlyContinue }
}
exit $status
