"""End-to-end scenario for projects that open a blocking window on load (#37, #54), without the
Cockos downloads: it writes two small .rpp files itself.

Usage: python3 -I dialogs_scenario.py <reaper-mcp-rs binary> <IPC directory> <work directory>

- `shows-notes.rpp` has "show notes on project load" set, so REAPER opens "Project Settings".
- `unknown-token.rpp` has a token this REAPER does not know, so REAPER opens "Project Load Warning".
Each is opened once with REAPER_MCP_CLOSE_DIALOGS=1 (the window must be closed by the server and
reported in `closed_dialogs`) and once without it (the command must time out with the hint about the
flag, with the window still open). Without the flag the project is opened through `batch` with
`timeout_seconds` (REAPER_MCP_E2E_DIALOG_TIMEOUT, default 20): `open_project` alone waits five
minutes, and a run that looked stuck was cut off and taken for a hang (#255). Also checks `show_on_load` and that notes keep `\\n` line ends
and non-ASCII text through a reopen.
"""
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import Client, check, finish  # noqa: E402

server, ipc, work = sys.argv[1:4]
folder = os.path.join(work, "dialogs üé")
os.makedirs(folder, exist_ok=True)

NOTES = "first line\nsecond line üé\nthird"
HEADER = '<REAPER_PROJECT 0.1 "7.0/win64" 1700000000\n'


def write(name, body):
    path = os.path.join(folder, name)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(HEADER + body + ">\n")
    return path


notes_block = "  <NOTES 1 2\n" + "".join(f"    |{line}\n" for line in NOTES.split("\n")) + "  >\n"
shows_notes = write("shows-notes.rpp", notes_block + "  TEMPO 120 4 4\n")
unknown = write("unknown-token.rpp", "  RPR_FUTURE_TOKEN 1 2 3\n  <RPR_FUTURE_BLOCK\n  >\n  TEMPO 120 4 4\n")
quiet = write("plain.rpp", "  TEMPO 120 4 4\n")

ON_WINDOWS = sys.platform == "win32"
DIALOG_TIMEOUT = int(os.environ.get("REAPER_MCP_E2E_DIALOG_TIMEOUT", "20"))


def xdotool(*args):
    """Runs xdotool on the display REAPER runs on (the Linux stand-in for the Windows-only tools)."""
    try:
        return subprocess.run(["xdotool", *args], capture_output=True, text=True, check=False,
                              timeout=10).stdout.split()
    except subprocess.TimeoutExpired:  # `--sync` waits forever for a window that never takes focus
        check(f"xdotool {' '.join(args)} returns within 10 s", False)
        return []


def window_open(client, title):
    """Whether a window with exactly this title is open."""
    if ON_WINDOWS:
        return title in str(client.ok("inspect_reaper_windows") or {})
    return bool(xdotool("search", "--name", f"^{title}$"))


def close_window(client, title):
    """Closes the window the way a user would: WM_CLOSE on Windows, the default button on Linux."""
    if ON_WINDOWS:
        closed = client.ok("close_reaper_fx_windows", {"title_prefix": title}) or {}
        return closed.get("posted_count", 0) >= 1
    windows = xdotool("search", "--name", f"^{title}$")
    for window in windows:
        # Real input (XTEST) to the focused window. `key --window` sends a synthetic event, after
        # which REAPER's next dialog closes by itself and open_project returns at once (#231).
        xdotool("windowfocus", "--sync", window)
        xdotool("key", "Return")
    return bool(windows)


CASES = [("shows-notes", shows_notes, "Project Settings"), ("unknown-token", unknown, "Project Load Warning")]

# With the flag: the server closes the window.
os.environ["REAPER_MCP_CLOSE_DIALOGS"] = "1"
with_flag = Client(server, ipc)
check("health: connected", (with_flag.ok("health") or {}).get("connected") is True)
for name, path, title in CASES:
    print(f"-- {name} with REAPER_MCP_CLOSE_DIALOGS=1")
    opened = with_flag.ok("open_project", {"path": path, "discard_unsaved": True})
    check(f"{name}: the server closed REAPER's {title} window", title in (opened or {}).get("closed_dialogs", []),
          (opened or {}).get("closed_dialogs"))
    for _ in range(10):  # the window may take a moment to go after the click
        if not window_open(with_flag, title):
            break
        time.sleep(0.5)
    check(f"{name}: no {title} window is left", not window_open(with_flag, title))
    notes = with_flag.ok("get_project_notes") or {}
    check(f"{name}: show_on_load is {name == 'shows-notes'}", notes.get("show_on_load") is (name == "shows-notes"), notes)
    if name == "shows-notes":
        check("notes read back with \\n line ends and non-ASCII text", notes.get("notes") == NOTES, notes.get("notes"))
opened = with_flag.ok("open_project", {"path": quiet, "discard_unsaved": True})
check("a plain project closes no window", not (opened or {}).get("closed_dialogs"), opened)
notes = with_flag.ok("get_project_notes") or {}
check("a plain project does not show its notes on load", notes.get("show_on_load") is False, notes)

# Without the flag: the command times out with a hint, and the window stays until closed by hand.
os.environ.pop("REAPER_MCP_CLOSE_DIALOGS")
without = Client(server, ipc)
for name, path, title in CASES:
    print(f"-- {name} without the flag")
    success, text = without.call("batch", {
        "calls": [{"tool": "open_project", "args": {"path": path, "discard_unsaved": True}}],
        "timeout_seconds": DIALOG_TIMEOUT,
    })
    check(f"{name}: open_project times out and names REAPER_MCP_CLOSE_DIALOGS=1",
          not success and "REAPER_MCP_CLOSE_DIALOGS=1" in text, str(text)[:200])
    check(f"{name}: the {title} window is still open", window_open(without, title))
    # Close it the way a user would so the bridge answers again.
    check(f"{name}: the window was closed", close_window(without, title))
    for _ in range(20):  # polled with call(), so it adds no check per round
        if (without.call("health")[1] or {}).get("connected") is True:
            break
        time.sleep(1)
    check(f"{name}: the bridge answers again", (without.ok("health") or {}).get("connected") is True)
with_flag.ok("open_project", {"path": quiet, "discard_unsaved": True})
with_flag.close()
without.close()
finish()
