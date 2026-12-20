"""End-to-end scenario for restart_bridge on Windows (#87, #88).

Usage: python -I restart_scenario.py <server> <IPC directory> <other IPC directory> <phase> <args...>

  running <REAPER pid> <other REAPER pid>
      Two REAPER processes run from different reaper.exe copies, each with the bridge on its own IPC
      directory. health names the process behind each directory; restart_bridge reloads the bridge
      of the first one only (its generation changes, the other one's does not).
  closed <reaper.exe> <file for the started pid>
      The REAPER behind the first directory is closed. Without REAPER_MCP_REAPER_EXE restart_bridge
      refuses; with it, it starts REAPER and waits for the heartbeat.
"""
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import Client, check, finish  # noqa: E402

server, ipc, other_ipc, phase = sys.argv[1:5]


def generation(directory):
    with open(os.path.join(directory, "generation"), encoding="utf-8") as f:
        return f.read()


if phase == "running":
    pid, other_pid = int(sys.argv[5]), int(sys.argv[6])
    ours, other = Client(server, ipc), Client(server, other_ipc)
    health, other_health = ours.ok("health") or {}, other.ok("health") or {}
    check("health names the REAPER behind this directory", health.get("reaper_pid") == pid, health)
    check("health names the resource path", bool(health.get("resource_path")), health)
    check("the other directory names the other REAPER", other_health.get("reaper_pid") == other_pid, other_health)
    before, other_before = generation(ipc), generation(other_ipc)
    restarted = ours.ok("restart_bridge") or {}
    check("restart_bridge targeted that process", restarted.get("existing_reaper_pid") == pid, restarted)
    check("restart_bridge did not start REAPER", restarted.get("started_reaper") is False, restarted)
    check("restart_bridge ran the bridge action in that REAPER", restarted.get("method") == "action", restarted)
    check("the bridge is connected after restart_bridge", restarted.get("connected") is True, restarted)
    time.sleep(2)
    check("the bridge of that REAPER was replaced", generation(ipc) != before)
    check("the other REAPER's bridge was left alone", generation(other_ipc) == other_before)
    check("the other REAPER still answers", (other.ok("health") or {}).get("connected") is True)
elif phase == "closed":
    reaper_exe, started_pid_file = sys.argv[5:7]
    os.environ.pop("REAPER_MCP_REAPER_EXE", None)
    ours = Client(server, ipc)
    for _ in range(15):  # the last heartbeat is still fresh for a few seconds
        if (ours.ok("health") or {}).get("connected") is False:
            break
        time.sleep(1)
    check("the REAPER behind the directory is closed", (ours.ok("health") or {}).get("connected") is False)
    refused, message = ours.call("restart_bridge")
    check("restart_bridge asks for REAPER_MCP_REAPER_EXE", not refused and "REAPER_MCP_REAPER_EXE" in message, message)
    ours.close()
    os.environ["REAPER_MCP_REAPER_EXE"] = reaper_exe
    ours = Client(server, ipc)
    started = ours.ok("restart_bridge") or {}
    check("restart_bridge started REAPER", started.get("started_reaper") is True, started)
    check("health reports connected", (ours.ok("health") or {}).get("connected") is True)
    with open(started_pid_file, "w", encoding="ascii") as f:
        f.write(str(started.get("helper_pid", "")))
finish()
