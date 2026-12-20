//! Helpers that work outside REAPER, so they stay available when REAPER's Lua main thread is
//! stuck: window inspection and closing (Windows), and closing REAPER's blocking windows.

use anyhow::{anyhow, Result};
use serde_json::Value;
#[cfg(windows)]
use {anyhow::Context, std::process::Command};

#[cfg(windows)]
fn powershell(script: &str) -> Result<Value> {
    powershell_with_env(script, &[])
}

#[cfg(windows)]
fn powershell_with_env(script: &str, env: &[(&str, &str)]) -> Result<Value> {
    let output = Command::new("powershell.exe")
        .envs(env.iter().copied())
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script,
        ])
        .output()
        .context("failed to start PowerShell")?;
    if !output.status.success() {
        return Err(anyhow!(
            "PowerShell failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    serde_json::from_slice(&output.stdout).context("PowerShell returned invalid JSON")
}

/// The first owned modal dialog (class `#32770`) in the output of `inspect_reaper_windows`, of the
/// process `pid` only when given: `{title, text, buttons, process_id}`, or null when there is none.
pub(crate) fn first_dialog(inspection: &Value, pid: Option<u32>) -> Value {
    for process in inspection["processes"].as_array().into_iter().flatten() {
        if pid.is_some_and(|pid| process["pid"] != pid) {
            continue;
        }
        for window in process["windows"].as_array().into_iter().flatten() {
            if window["owned"] != true || window["class"] != "#32770" {
                continue;
            }
            let texts = |class: &str| -> Vec<String> {
                window["static_children"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|child| child["class"] == class)
                    .filter_map(|child| child["text"].as_str())
                    .map(|text| text.replace('&', ""))
                    .collect()
            };
            return serde_json::json!({
                "title": window["title"],
                "text": texts("Static").join("\n"),
                "buttons": texts("Button"),
                "process_id": process["pid"],
            });
        }
    }
    Value::Null
}

/// Looks for a modal REAPER dialog; never presses a button. "unknown" where windows cannot be
/// inspected (not Windows) or the inspection failed.
pub fn find_modal_dialog(pid: Option<u32>) -> Value {
    match inspect_reaper_windows() {
        Ok(inspection) => first_dialog(&inspection, pid),
        Err(_) => Value::String("unknown".into()),
    }
}

/// Enumerate REAPER's visible windows without asking the Lua bridge to run.
#[cfg(windows)]
pub fn inspect_reaper_windows() -> Result<Value> {
    const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class ReaperWindowProbe {
  public delegate bool EnumWindowsProc(IntPtr hwnd, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc cb, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr hwnd, EnumWindowsProc cb, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr hwnd, uint cmd);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int max);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr hwnd, StringBuilder text, int max);
  [DllImport("user32.dll", SetLastError=true)] public static extern IntPtr SendMessageTimeout(IntPtr hwnd, uint msg, IntPtr wParam, IntPtr lParam, uint flags, uint timeout, out IntPtr result);
  public static string Text(IntPtr hwnd) { var b = new StringBuilder(2048); GetWindowText(hwnd,b,b.Capacity); return b.ToString(); }
  public static string Class(IntPtr hwnd) { var b = new StringBuilder(256); GetClassName(hwnd,b,b.Capacity); return b.ToString(); }
  public static bool Responds(IntPtr hwnd) { IntPtr result; return SendMessageTimeout(hwnd,0,IntPtr.Zero,IntPtr.Zero,2,500,out result) != IntPtr.Zero; }
}
'@
$procs = @(Get-Process -Name reaper -ErrorAction SilentlyContinue | ForEach-Object {
  $p = $_
  $windows = [System.Collections.Generic.List[object]]::new()
  $enumTop = [ReaperWindowProbe+EnumWindowsProc]{ param($h,$l)
    [uint32]$windowProcessId = 0; [void][ReaperWindowProbe]::GetWindowThreadProcessId($h,[ref]$windowProcessId)
    if ($windowProcessId -eq [uint32]$p.Id -and [ReaperWindowProbe]::IsWindowVisible($h)) {
      $owner = [ReaperWindowProbe]::GetWindow($h,4)
      $children = [System.Collections.Generic.List[object]]::new()
      if ($owner -ne [IntPtr]::Zero) {
        $enumChild = [ReaperWindowProbe+EnumWindowsProc]{ param($ch,$cl)
          $class = [ReaperWindowProbe]::Class($ch)
          if ($class -eq 'Static' -or $class -eq 'Button') { $txt = [ReaperWindowProbe]::Text($ch); if ($txt) { $children.Add([pscustomobject]@{class=$class;text=$txt}) } }
          return $true
        }
        [void][ReaperWindowProbe]::EnumChildWindows($h,$enumChild,[IntPtr]::Zero)
      }
      $windows.Add([pscustomobject]@{handle=('0x{0:X}' -f $h.ToInt64());title=[ReaperWindowProbe]::Text($h);class=[ReaperWindowProbe]::Class($h);owned=($owner -ne [IntPtr]::Zero);responding=[ReaperWindowProbe]::Responds($h);static_children=@($children.ToArray())})
    }
    return $true
  }
  [void][ReaperWindowProbe]::EnumWindows($enumTop,[IntPtr]::Zero)
  $exe = $null; try { $exe = $p.MainModule.FileName } catch {}
  $priority = $null; try { $priority = $p.PriorityClass.ToString() } catch {}
  $mainResponding = $null; try { $mainResponding = [ReaperWindowProbe]::Responds($p.MainWindowHandle) } catch {}
  [pscustomobject]@{pid=$p.Id;executable=$exe;priority_class=$priority;main_window_title=$p.MainWindowTitle;responding=$mainResponding;windows=@($windows.ToArray())}
})
ConvertTo-Json -InputObject ([pscustomobject]@{processes=$procs}) -Depth 8 -Compress
"#;
    powershell(SCRIPT)
}

/// Posts WM_CLOSE to visible, owned REAPER dialogs (#32770) whose title starts with
/// `REAPER_MCP_TITLE_PREFIX`, or equals one of the `|`-separated `REAPER_MCP_TITLES`.
/// The result records posted messages, not closure.
#[cfg(windows)]
const CLOSE_DIALOGS_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class ReaperFxWindowCloser {
  public delegate bool EnumWindowsProc(IntPtr hwnd, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc cb, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr hwnd, uint cmd);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int max);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr hwnd, StringBuilder text, int max);
  [DllImport("user32.dll", SetLastError=true)] public static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr wParam, IntPtr lParam);
  public static string Text(IntPtr hwnd) { var b = new StringBuilder(2048); GetWindowText(hwnd,b,b.Capacity); return b.ToString(); }
  public static string Class(IntPtr hwnd) { var b = new StringBuilder(256); GetClassName(hwnd,b,b.Capacity); return b.ToString(); }
}
'@
$prefix = $env:REAPER_MCP_TITLE_PREFIX
$exact = @(($env:REAPER_MCP_TITLES -split '\|') | Where-Object { $_ -ne '' })
$posted = [System.Collections.Generic.List[object]]::new()
$reaperProcesses = @(Get-Process -Name reaper -ErrorAction SilentlyContinue)
if ($env:REAPER_MCP_PID) { $reaperProcesses = @($reaperProcesses | Where-Object { $_.Id -eq [int]$env:REAPER_MCP_PID }) }
foreach ($process in $reaperProcesses) {
  $processId = [uint32]$process.Id
  $callback = [ReaperFxWindowCloser+EnumWindowsProc]{ param($hwnd,$unused)
    [uint32]$windowProcessId = 0; [void][ReaperFxWindowCloser]::GetWindowThreadProcessId($hwnd,[ref]$windowProcessId)
    $class = [ReaperFxWindowCloser]::Class($hwnd)
    $title = [ReaperFxWindowCloser]::Text($hwnd)
    $owner = [ReaperFxWindowCloser]::GetWindow($hwnd,4)
    if ([ReaperFxWindowCloser]::IsWindowVisible($hwnd) -and $windowProcessId -eq $processId -and $owner -ne [IntPtr]::Zero -and $class -eq '#32770' -and (($exact.Count -gt 0 -and $exact -contains $title) -or ($exact.Count -eq 0 -and $title.StartsWith($prefix,[StringComparison]::Ordinal)))) {
      $ok = [ReaperFxWindowCloser]::PostMessage($hwnd,0x0010,[IntPtr]::Zero,[IntPtr]::Zero)
      $posted.Add([pscustomobject]@{handle=('0x{0:X}' -f $hwnd.ToInt64());pid=$processId;title=$title;post_succeeded=$ok})
    }
    return $true
  }
  [void][ReaperFxWindowCloser]::EnumWindows($callback,[IntPtr]::Zero)
}
ConvertTo-Json -InputObject ([pscustomobject]@{target_title_prefix=$prefix;target_window_class='#32770';post_message='WM_CLOSE';posted_count=$posted.Count;posted_windows=@($posted.ToArray());closed_verified=$false}) -Depth 5 -Compress
"#;

/// The REAPER process `close_reaper_fx_windows` may touch: the one the heartbeat names. Without it
/// (no heartbeat, or an older bridge) nothing is closed, so a dialog of another REAPER is never hit.
pub(crate) fn close_target(pid: Option<u32>) -> Result<u32> {
    pid.ok_or_else(|| {
        anyhow!(
            "the heartbeat names no REAPER process, so no window is closed: reload the bridge \
             (restart_bridge) or close the dialog by hand"
        )
    })
}

/// Post WM_CLOSE only to owned dialogs of the REAPER process `pid` whose title starts exactly
/// with `title_prefix`. The result records posted messages, not closure.
#[cfg(windows)]
pub fn close_reaper_fx_windows(title_prefix: &str, pid: u32) -> Result<Value> {
    if title_prefix.trim().is_empty() {
        return Err(anyhow!("title_prefix must not be empty"));
    }
    powershell_with_env(
        CLOSE_DIALOGS_SCRIPT,
        &[
            ("REAPER_MCP_TITLE_PREFIX", title_prefix),
            ("REAPER_MCP_TITLES", ""),
            ("REAPER_MCP_PID", &pid.to_string()),
        ],
    )
}

#[cfg(not(windows))]
pub fn inspect_reaper_windows() -> Result<Value> {
    Err(anyhow!(
        "REAPER window inspection is available only on Windows"
    ))
}

#[cfg(not(windows))]
pub fn close_reaper_fx_windows(_title_prefix: &str, _pid: u32) -> Result<Value> {
    Err(anyhow!(
        "REAPER window control is available only on Windows"
    ))
}

/// Loads the bridge into the REAPER behind this client's IPC directory, or starts REAPER when it is
/// not running. Never closes or kills a process.
///
/// The target is the REAPER process the heartbeat names. The bridge also reports the command id of
/// its own script; posting it to that process's main window runs the script there and nowhere else
/// (REAPER hands a command line to whichever instance it picks, so that is not used while two
/// REAPERs run). A heartbeat without them (an older bridge) is trusted only when exactly one REAPER
/// runs. When the process is gone, or none is running, REAPER is started from
/// `REAPER_MCP_REAPER_EXE` (with `-cfgfile` of the known resource directory, so it cannot take over a
/// session); without the variable the call fails and says so. It then waits for the heartbeat.
pub fn restart_bridge(bridge: &crate::bridge::BridgeClient) -> Result<Value> {
    let instance = bridge.reaper_instance();
    let generation = || std::fs::read_to_string(bridge.dir().join("generation")).ok();
    let before = generation();
    let mut result = launch_bridge(&instance)?;
    // A live bridge keeps a fresh heartbeat until it is replaced: wait for a new generation too.
    let connected = wait_for_heartbeat(bridge, std::time::Duration::from_secs(60), || {
        generation() != before
    });
    if let Some(object) = result.as_object_mut() {
        object.insert("verified_recovery".into(), Value::Bool(connected));
        object.insert("connected".into(), Value::Bool(connected));
    }
    Ok(result)
}

/// Polls until the bridge was replaced (`replaced`) and reports connected.
fn wait_for_heartbeat(
    bridge: &crate::bridge::BridgeClient,
    limit: std::time::Duration,
    replaced: impl Fn() -> bool,
) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed() < limit {
        if replaced() && bridge.health()["connected"] == true {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    false
}

#[cfg(windows)]
fn launch_bridge(instance: &crate::bridge::Instance) -> Result<Value> {
    const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$wanted = $env:REAPER_MCP_PID
$action = $env:REAPER_MCP_ACTION
$resource = $env:REAPER_MCP_RESOURCE
$all = @(Get-Process -Name reaper -ErrorAction SilentlyContinue)
if ($wanted) { $proc = $all | Where-Object { $_.Id -eq [int]$wanted } | Select-Object -First 1 }
elseif ($all.Count -eq 1) { $proc = $all[0] }
elseif ($all.Count -gt 1) { throw 'Several REAPER processes run and the heartbeat does not say which one serves this IPC directory (an older bridge): none was touched. Reload the bridge by hand in the right one.' }
if ($proc -and $wanted -and $action) {
  Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Text;
using System.Runtime.InteropServices;
public static class ReaperMainWindow {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static bool Run(uint pid, int command) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      uint owner; GetWindowThreadProcessId(h, out owner);
      var cls = new StringBuilder(64); GetClassName(h, cls, 64);
      if (owner == pid && cls.ToString() == "REAPERwnd") { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found != IntPtr.Zero && PostMessage(found, 0x111, (IntPtr)command, IntPtr.Zero);
  }
}
'@
  if (-not [ReaperMainWindow]::Run([uint32]$proc.Id, [int]$action)) { throw "REAPER (pid $($proc.Id)) has no main window to post the bridge action to." }
  ConvertTo-Json -InputObject ([pscustomobject]@{launch_requested=$true;started_reaper=$false;method='action';existing_reaper_pid=$proc.Id;action=[int]$action}) -Compress
  return
}
if ($proc) { $exe = $proc.MainModule.FileName } else { $exe = $env:REAPER_MCP_REAPER_EXE }
if (-not $proc) {
  if (-not $exe) { throw 'REAPER is not running; set REAPER_MCP_REAPER_EXE to the path of reaper.exe so it can be started.' }
  if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "REAPER_MCP_REAPER_EXE does not exist: $exe" }
  if ($all.Count -gt 0 -and -not $resource) { throw 'The REAPER behind this IPC directory is gone and its resource path is unknown; other REAPER processes are running, so none is started.' }
}
if (-not $resource) { $resource = Join-Path $env:APPDATA 'REAPER' }
$root = Join-Path $resource 'Scripts\reaper-mcp'
$loader = Join-Path $root 'reaper_mcp_bridge.lua'
if (-not (Test-Path -LiteralPath $loader -PathType Leaf)) { throw "Installed bridge loader not found: $loader" }
$wrapper = Join-Path $root 'reaper_mcp_codex_startup.lua'
$expected = "local path = reaper.GetResourcePath() .. '/Scripts/reaper-mcp/reaper_mcp_bridge.lua'`nlocal ok, err = pcall(dofile, path)`nif not ok then reaper.ShowConsoleMsg('MCP bridge load failed: ' .. tostring(err) .. '\n') end`n"
if (Test-Path -LiteralPath $wrapper -PathType Leaf) {
  if ([IO.File]::ReadAllText($wrapper) -ne $expected) { throw "Refusing to overwrite unexpected wrapper: $wrapper" }
} else {
  [IO.File]::WriteAllText($wrapper,$expected,[Text.UTF8Encoding]::new($false))
}
# Here at most one REAPER runs (or none), so the command line cannot reach the wrong one.
if ($proc -and $all.Count -gt 1) { throw 'No bridge action is known for this REAPER and other REAPER processes run: a command line could reach the wrong one, so none was touched. Reload the bridge by hand.' }
if ($proc) { $arguments = @('-nonewinst', ('"' + $wrapper + '"')); $style = 'Hidden' }
else {
  $arguments = @('-nosplash')
  if ($all.Count -gt 0 -or $env:REAPER_MCP_RESOURCE) { $arguments += @('-newinst', '-cfgfile', ('"' + (Join-Path $resource 'reaper.ini') + '"')) }
  $arguments += ('"' + $wrapper + '"')
  $style = 'Normal'
}
$child = Start-Process -FilePath $exe -ArgumentList $arguments -WindowStyle $style -PassThru
ConvertTo-Json -InputObject ([pscustomobject]@{launch_requested=$true;started_reaper=(-not $proc);method='command line';existing_reaper_pid=$(if ($proc) { $proc.Id } else { $null });executable=$exe;loader=$loader;wrapper=$wrapper;helper_pid=$child.Id}) -Compress
"#;
    let text = |value: Option<String>| value.unwrap_or_default();
    powershell_with_env(
        SCRIPT,
        &[
            (
                "REAPER_MCP_PID",
                &text(instance.pid.map(|pid| pid.to_string())),
            ),
            (
                "REAPER_MCP_ACTION",
                &text(instance.restart_action.map(|id| id.to_string())),
            ),
            (
                "REAPER_MCP_RESOURCE",
                instance.resource.as_deref().unwrap_or(""),
            ),
        ],
    )
}

#[cfg(not(windows))]
fn launch_bridge(_instance: &crate::bridge::Instance) -> Result<Value> {
    Err(anyhow!(
        "Launching the REAPER bridge is available only on Windows"
    ))
}

/// Modal windows REAPER opens while loading a project, which block it until someone clicks:
/// unknown project tokens, and a project that shows its notes on load.
#[cfg(any(windows, target_os = "linux"))]
pub const BLOCKING_DIALOGS: [&str; 2] = ["Project Load Warning", "Project Settings"];

/// Closes REAPER's blocking windows (OK on the load warning, Cancel on project settings) and returns
/// the titles it closed. Used when `REAPER_MCP_CLOSE_DIALOGS` is on.
#[cfg(windows)]
pub fn close_blocking_dialogs(pid: Option<u32>) -> Vec<String> {
    let titles = BLOCKING_DIALOGS.join("|");
    let pid = pid.map(|pid| pid.to_string()).unwrap_or_default();
    let Ok(result) = powershell_with_env(
        CLOSE_DIALOGS_SCRIPT,
        &[
            ("REAPER_MCP_TITLE_PREFIX", ""),
            ("REAPER_MCP_TITLES", &titles),
            ("REAPER_MCP_PID", &pid),
        ],
    ) else {
        return Vec::new();
    };
    result["posted_windows"]
        .as_array()
        .map(|windows| {
            windows
                .iter()
                .filter(|w| w["post_succeeded"] == true)
                .filter_map(|w| w["title"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// On Linux (X11) the windows are clicked with xdotool, when it is installed: there is no
/// window message that answers these dialogs. The button positions are measured from the window's
/// bottom right corner, as REAPER lays them out.
#[cfg(target_os = "linux")]
pub fn close_blocking_dialogs(_pid: Option<u32>) -> Vec<String> {
    use std::process::Command;
    let xdotool = |args: &[&str]| {
        Command::new("xdotool")
            .args(args)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let mut closed = Vec::new();
    for title in BLOCKING_DIALOGS {
        // OK on the load warning, Cancel on project settings, from the bottom right corner.
        let (from_right, from_bottom) = if title == "Project Load Warning" {
            (52, 23)
        } else {
            (292, 20)
        };
        let pattern = format!("^{title}$");
        let Some(windows) = xdotool(&["search", "--name", &pattern]) else {
            continue;
        };
        for window in windows.split_whitespace() {
            let Some(geometry) = xdotool(&["getwindowgeometry", "--shell", window]) else {
                continue;
            };
            let value = |key: &str| {
                geometry
                    .lines()
                    .find_map(|line| line.strip_prefix(key))
                    .and_then(|v| v.trim().parse::<i64>().ok())
            };
            let (Some(width), Some(height)) = (value("WIDTH="), value("HEIGHT=")) else {
                continue;
            };
            let (x, y) = (
                (width - from_right).to_string(),
                (height - from_bottom).to_string(),
            );
            if xdotool(&["mousemove", "--window", window, &x, &y, "click", "1"]).is_some() {
                closed.push(title.to_string());
            }
        }
    }
    closed
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn close_blocking_dialogs(_pid: Option<u32>) -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{close_target, first_dialog};

    #[test]
    fn close_target_is_the_heartbeat_pid_and_refuses_without_one() {
        assert_eq!(close_target(Some(7)).unwrap(), 7);
        let error = close_target(None).unwrap_err().to_string();
        assert!(error.contains("names no REAPER process"), "{error}");
    }

    #[test]
    fn first_dialog_reports_the_owned_modal_window_with_its_text_and_buttons() {
        let inspection = json!({"processes": [{"pid": 42, "windows": [
            {"title": "REAPER v7", "class": "REAPERwnd", "owned": false, "static_children": []},
            {"title": "REAPER", "class": "#32770", "owned": true, "static_children": [
                {"class": "Static", "text": "File already exists. Overwrite?"},
                {"class": "Button", "text": "&Yes"}, {"class": "Button", "text": "&No"}]}]}]});
        let dialog = first_dialog(&inspection, None);
        assert_eq!(dialog["title"], "REAPER");
        assert_eq!(dialog["text"], "File already exists. Overwrite?");
        assert_eq!(dialog["buttons"], json!(["Yes", "No"]));
        assert_eq!(dialog["process_id"], 42);
    }

    #[test]
    fn first_dialog_looks_only_at_the_given_process() {
        let dialog = |pid: u32| json!({"pid": pid, "windows": [{"title": "REAPER", "class": "#32770", "owned": true, "static_children": []}]});
        let inspection = json!({"processes": [dialog(1), dialog(2)]});
        assert_eq!(first_dialog(&inspection, None)["process_id"], 1);
        assert_eq!(first_dialog(&inspection, Some(2))["process_id"], 2);
        assert!(first_dialog(&inspection, Some(3)).is_null());
    }

    #[test]
    fn first_dialog_is_null_without_an_owned_dialog() {
        let inspection = json!({"processes": [{"pid": 1, "windows": [
            {"title": "REAPER", "class": "REAPERwnd", "owned": false, "static_children": []}]}]});
        assert!(first_dialog(&inspection, None).is_null());
        assert!(first_dialog(&json!({"processes": []}), None).is_null());
    }
}
