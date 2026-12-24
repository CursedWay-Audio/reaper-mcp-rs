"""End-to-end scenario for the paged lists (#237): 500 tracks in a folder structure and the
parameters of a stock plugin, read page by page from a real REAPER.

Usage: python3 -I paging_scenario.py <reaper-mcp-rs binary> <IPC directory> <work directory>

Expects REAPER with the bridge running. Works in a new project tab and closes it at the end.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import check, finish, ok, rpc, start, tracks  # noqa: E402

CLIENT_LIMIT = 50_000

server, ipc, work = sys.argv[1:4]
start(server, ipc)


def size(name, args=None):
    reply = rpc("tools/call", {"name": name, "arguments": args or {}})
    return len(reply["result"]["content"][0]["text"])


ok("new_project_tab")
tab = next(p["index"] for p in ok("list_projects") if p.get("active"))
ok("batch", {"calls": [{"tool": "create_track", "args": {"name": f"Generated track {i:03}"}} for i in range(500)]})
ok("set_track_folder_depth", {"index": 0, "depth": 1})
ok("set_track_folder_depth", {"index": 3, "depth": -1})

first = ok("list_tracks") or {}
check("the default page of tracks fits a client", size("list_tracks") < CLIENT_LIMIT, size("list_tracks"))
check("the first page says where to continue",
      first.get("track_count") == 500 and first.get("returned") == first.get("next_offset"), first.get("returned"))
check("reading page by page returns every track once", [t["index"] for t in tracks()] == list(range(500)))
inside = ok("list_tracks", {"folder": 0}) or {}
check("folder keeps the tracks inside it", [t["index"] for t in inside.get("tracks", [])] == [1, 2, 3], inside)
named = ok("list_tracks", {"name": "TRACK 49", "compact": True}) or {}
check("name and compact", named.get("returned") == 10 and named.get("columns", [])[:2] == ["index", "name"]
      and named.get("tracks", [[0, ""]])[0][:2] == [490, "Generated track 490"], json.dumps(named)[:300])

ok("add_fx", {"track": 0, "name": "ReaEQ"})
FX = {"track": 0, "fx": 0}
everything = ok("list_fx_params", FX) or {}
count = everything.get("param_count", 0)
check("list_fx_params returns every parameter of a small plugin",
      count > 4 and everything.get("returned") == count and "next_offset" not in everything, count)
paged, offset = [], 0
while offset is not None:
    page = ok("list_fx_params", {**FX, "limit": 4, "offset": offset}) or {}
    paged += page.get("params", [])
    offset = page.get("next_offset")
check("parameters read page by page", [p["index"] for p in paged] == list(range(count)), len(paged))
gain = ok("list_fx_params", {**FX, "name": "global gain", "compact": True}) or {}
check("name filter and compact parameters",
      gain.get("returned") == 1 and gain.get("params", [[0, ""]])[0][1] == "Global Gain", gain)

# A tab with unsaved changes cannot be closed.
ok("save_project", {"path": os.path.join(work, "paging.rpp"), "switch": True})
ok("switch_project", {"index": 0})
ok("close_project_tab", {"index": tab})
finish()
