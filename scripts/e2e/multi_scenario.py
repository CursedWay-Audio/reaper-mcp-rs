"""End-to-end scenario for several REAPER instances and several MCP clients (#51).

Usage: python3 -I multi_scenario.py <reaper-mcp-rs binary> <IPC directory A> <IPC directory B>

Expects two REAPER instances (the second started with -newinst), each with the bridge on its own IPC
directory. Checks that each server reaches only its own REAPER, and that two server processes can
work on one REAPER at the same time.
"""
import os
import sys
import threading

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
second.close()
b.close()
a.close()
finish()
