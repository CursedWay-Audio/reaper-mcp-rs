"""End-to-end scenario for the call log and its window (#167).

Usage: python3 -I call_log_scenario.py <reaper-mcp-rs binary> <IPC directory> [screenshot.png]

The log and the pause switch run everywhere. The window is driven with xdotool, so that part runs on
Linux (with DISPLAY set to REAPER's) only; the screenshot needs ImageMagick's `import`.
"""
import os
import shutil
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import Client, check, finish  # noqa: E402

server, ipc = sys.argv[1:3]
screenshot = sys.argv[3] if len(sys.argv) > 3 else None
log_path = os.path.join(ipc, "calls.log")
paused_path = os.path.join(ipc, "paused")
TITLE = "reaper-mcp call log"
SECRET = "call-log-secret-value"


def entries():
    time.sleep(0.3)  # the bridge logs after it has answered
    with open(log_path, encoding="utf-8") as f:
        return [line.rstrip("\n").split("\t") for line in f]


def wait_for(condition, seconds=10):
    for _ in range(seconds * 10):
        if condition():
            return True
        time.sleep(0.1)
    return False


client = Client(server, ipc)
client.ok("set_project_notes", {"notes": SECRET})
client.ok("list_tracks")
client.call("delete_track", {"track": 4242})
last = entries()[-3:]
check("log: command and status of the last calls",
      [(e[3], e[1]) for e in last] == [("set_project_notes", "ok"), ("list_tracks", "ok"), ("delete_track", "error")], last)
with open(log_path, encoding="utf-8") as f:
    check("log: no argument text", SECRET not in f.read())
client.ok("set_project_notes", {"notes": ""})


def check_paused(label):
    tracks = len(client.tracks())
    done, error = client.call("create_track", {"name": "while paused"})
    check(f"{label}: a change is refused", not done and "paused" in str(error), error)
    check(f"{label}: reading still works, nothing changed", len(client.tracks()) == tracks)
    check(f"{label}: the refusal is logged", ["refused", "create_track"] in [[e[1], e[3]] for e in entries()[-3:]])


open(paused_path, "w").close()
check_paused("pause file")
os.remove(paused_path)


def xdotool(*args):
    try:
        return subprocess.run(["xdotool", *args], capture_output=True, text=True, check=False,
                              timeout=10).stdout.split()
    except subprocess.TimeoutExpired:  # `--sync` waits forever for a window that never takes focus
        check(f"xdotool {' '.join(args)} returns within 10 s", False)
        return []


def windows():
    return xdotool("search", "--name", f"^{TITLE}$")


if sys.platform.startswith("linux") and shutil.which("xdotool"):
    found = client.ok("search_actions", {"query": "reaper_mcp_log_window"}) or {}
    actions = found.get("actions", []) if isinstance(found, dict) else found
    check("window: the bridge registered it as an action", len(actions) == 1, found)
    command = actions[0].get("command_id") if actions else None
    client.ok("run_action", {"command_id": command})
    check("window: it opens", wait_for(windows), windows())
    client.ok("run_action", {"command_id": command})
    time.sleep(1)
    check("window: running it again leaves one window and asks nothing",
          len(windows()) == 1 and not xdotool("search", "--name", "ReaScript task control"), windows())
    window = windows()[0]
    xdotool("windowraise", window)

    # The button, clicked the way a user would.
    xdotool("mousemove", "--window", window, "60", "20")
    time.sleep(0.3)
    xdotool("mousedown", "1")
    time.sleep(0.3)
    xdotool("mouseup", "1")
    check("window: the button pauses", wait_for(lambda: os.path.exists(paused_path)))
    check_paused("window pause")
    if screenshot and shutil.which("import"):
        time.sleep(1)
        subprocess.run(["import", "-window", window, screenshot], check=False)
        check("window: screenshot taken", os.path.exists(screenshot))
    xdotool("mousedown", "1")
    time.sleep(0.3)
    xdotool("mouseup", "1")
    check("window: the button resumes", wait_for(lambda: not os.path.exists(paused_path)))
    client.ok("create_track", {"name": "after resume"})
    client.ok("delete_track", {"track": len(client.tracks()) - 1})
    # Real input to the focused window: `key --window` sends a synthetic event, after which REAPER's
    # next dialog can close by itself (#231), and the dialogs scenario runs later in this REAPER.
    xdotool("windowfocus", "--sync", window)
    xdotool("key", "Escape")
    check("window: Esc closes it", wait_for(lambda: not windows()), windows())

finish()
