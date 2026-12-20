"""End-to-end scenario for several REAPER instances and several MCP clients (#51).

Usage: python3 -I multi_scenario.py <reaper-mcp-rs binary> <IPC directory A> <IPC directory B>

Expects two REAPER instances (the second started with -newinst), each with the bridge on its own IPC
directory. Checks that each server reaches only its own REAPER, and that two server processes can
work on one REAPER at the same time.
"""
import os
import shutil
import sys
import tempfile
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import Client, check, finish  # noqa: E402

server, ipc_a, ipc_b = sys.argv[1:4]
a, b = Client(server, ipc_a), Client(server, ipc_b)

# Two instances, two IPC directories: each server sees only its own REAPER.
check("server A reaches the bridge on A", (a.ok("health") or {}).get("ipc_directory") == ipc_a)
check("server B reaches the bridge on B", (b.ok("health") or {}).get("ipc_directory") == ipc_b)
a.ok("new_project_tab")
b.ok("new_project_tab")
a.ok("create_track", {"name": "only in A"})
b.ok("create_track", {"name": "only in B"})
names_a = [t.get("name") for t in a.ok("list_tracks") or []]
names_b = [t.get("name") for t in b.ok("list_tracks") or []]
check("A has only its own track", names_a == ["only in A"], names_a)
check("B has only its own track", names_b == ["only in B"], names_b)

# Two server processes on one REAPER at the same time: every request gets its own answer.
second = Client(server, ipc_a, quiet=True)
errors = []


def create(client, label):
    for i in range(10):
        success, value = client.call("create_track", {"name": f"{label} {i}"})
        if not success or value.get("name") != f"{label} {i}":
            errors.append(f"{label} {i}: {value}")


workers = [threading.Thread(target=create, args=(a, "first")), threading.Thread(target=create, args=(second, "second"))]
for worker in workers:
    worker.start()
for worker in workers:
    worker.join()
check("two clients at once: every request got its own answer", not errors, errors[:3])
names_a = [t.get("name") for t in a.ok("list_tracks") or []]
check("both clients' tracks are in A", len(names_a) == 21 and {f"second {i}" for i in range(10)} <= set(names_a),
      len(names_a))
check("B was not touched", [t.get("name") for t in b.ok("list_tracks") or []] == ["only in B"])

# close_reaper_fx_windows closes a dialog only in the REAPER behind its own IPC directory (#148):
# with a window open in A, server B posts nothing, and server A closes it.
if sys.platform == "win32":
    folder = tempfile.mkdtemp(prefix="reaper-mcp-e2e-")
    notes = os.path.join(folder, "shows-notes.rpp")
    with open(notes, "w", encoding="utf-8", newline="\n") as f:
        f.write('<REAPER_PROJECT 0.1 "7.0/win64" 1700000000\n  <NOTES 1 2\n    |shown\n  >\n  TEMPO 120 4 4\n>\n')
    opened = {}
    opener = threading.Thread(target=lambda: opened.update(r=a.call("open_project", {"path": notes, "discard_unsaved": True})),
                              daemon=True)
    opener.start()
    shown = False
    for _ in range(30):  # the window is up once a dialog is listed
        time.sleep(1)
        shown = "Project Settings" in str(second.call("inspect_reaper_windows")[1])
        if shown:
            break
    check("REAPER A shows its Project Settings window", shown)
    posted_b = (b.ok("close_reaper_fx_windows", {"title_prefix": "Project Settings"}) or {}).get("posted_count")
    check("server B posts WM_CLOSE to nothing: the window belongs to REAPER A", posted_b == 0, posted_b)
    check("the window in A is still open", "Project Settings" in str(second.call("inspect_reaper_windows")[1]))
    posted_a = (second.ok("close_reaper_fx_windows", {"title_prefix": "Project Settings"}) or {}).get("posted_count")
    check("server A closes it", posted_a == 1, posted_a)
    opener.join()
    check("the open in A finished after its window was closed", (opened.get("r") or [False])[0], opened.get("r"))
    shutil.rmtree(folder, ignore_errors=True)

second.close()
b.close()
a.close()
finish()
