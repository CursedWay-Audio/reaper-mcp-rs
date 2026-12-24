"""End-to-end scenario on real REAPER projects: the old sample projects Cockos publishes at
https://www.cockos.com/reaper/samples.php (recorded audio, made with REAPER 0.x to 2.x).

Usage: python3 -I samples_scenario.py <reaper-mcp-rs binary> <IPC directory> <work directory> <cache directory>

Downloads the projects into the cache directory on first use; they are copyrighted by their authors,
so they are never stored in this repository. Each project is opened, read with every read-only tool,
checked against what its .rpp file says, rendered and analysed. Only the downloaded .zip stays in the
cache: the project is unpacked into the work directory for every run, because REAPER saves a project
after a render (the tab is made clean again) and a saved copy no longer has the old tokens that make
REAPER show its "Project Load Warning" (#148).
"""
import os
import re
import shutil
import sys
import urllib.request
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import call, check, finish, ok, start  # noqa: E402

SAMPLES = ["JF-sample_project", "JF-Project5", "MalcolmJacobson-4x4", "BradSucks-lookandfeel",
           "JoshTeitelbaum_JF-Right_Here", "prutypils", "Fluffy_GroovySample", "78fun"]
URL = "https://www.cockos.com/reaper/samples/{}.zip"
# Projects that make REAPER open a blocking window on load (#37).
BLOCKING = {"JF-Project5": "Project Load Warning", "prutypils": "Project Settings"}

server, ipc, work, cache = sys.argv[1:5]


def fetch(name):
    """The first .rpp of a sample project: a fresh unpacked copy in the work directory (the .zip is
    downloaded into the cache if needed)."""
    folder = os.path.join(work, "x", name)
    shutil.rmtree(folder, ignore_errors=True)
    os.makedirs(cache, exist_ok=True)
    archive = os.path.join(cache, name + ".zip")
    if not os.path.exists(archive):
        urllib.request.urlretrieve(URL.format(name), archive)
    with zipfile.ZipFile(archive) as z:
        z.extractall(folder)
    projects = sorted(os.path.join(root, f) for root, _, files in os.walk(folder) for f in files
                      if f.lower().endswith(".rpp"))
    return projects[0]


def expected(rpp):
    """Track and item counts as the .rpp file states them."""
    text = open(rpp, encoding="latin-1").read()
    return len(re.findall(r"^\s*<TRACK\b", text, re.M)), len(re.findall(r"^\s*<ITEM\b", text, re.M))


start(server, ipc)
for name in SAMPLES:
    print(f"-- {name}")
    rpp = fetch(name)
    track_count, item_count = expected(rpp)
    opened = ok("open_project", {"path": rpp, "discard_unsaved": True})
    if not opened:
        continue
    # With REAPER_MCP_CLOSE_DIALOGS on, the server closed the window these projects open on load.
    if name in BLOCKING:
        check(f"{name}: the server closed REAPER's {BLOCKING[name]} window",
              BLOCKING[name] in opened.get("closed_dialogs", []), opened.get("closed_dialogs"))
    notes = ok("get_project_notes") or {}
    check(f"{name}: show_on_load matches the file", notes.get("show_on_load") is (name == "prutypils"), notes)
    info = ok("get_project_info") or {}
    check(f"{name}: {track_count} tracks as in the file", info.get("track_count") == track_count, info.get("track_count"))
    snapshot = ok("project_snapshot", {"limit": 10000}) or {}
    check(f"{name}: snapshot lists every track", len(snapshot.get("tracks", [])) == track_count,
          len(snapshot.get("tracks", [])))
    items, errors = 0, []
    for index in range(info.get("track_count") or 0):
        for tool in ("describe_track", "list_fx", "list_sends", "list_track_envelopes", "list_hardware_outputs"):
            success, value = call(tool, {"track": index})
            if not success:
                errors.append(f"{tool} {index}: {value}")
        success, listed = call("list_items", {"track": index, "limit": 10000})
        if success:
            items += listed["returned"]
            for item in range(listed["returned"]):
                taken, value = call("list_takes", {"track": index, "item": item})
                if not taken:
                    errors.append(f"list_takes {index}/{item}: {value}")
        else:
            errors.append(f"list_items {index}: {listed}")
    check(f"{name}: read tools work on every track", not errors, errors[:3])
    check(f"{name}: {item_count} items as in the file", items == item_count, items)
    for tool in ("list_markers", "get_tempo_map", "get_grid", "list_plugins", "get_region_render_matrix",
                 "get_transport", "list_fx_tree"):
        args = {"track": 0} if tool == "list_fx_tree" and track_count else {}
        if tool != "list_fx_tree" or track_count:
            ok(tool, args)
    out = os.path.join(work, name)
    os.makedirs(out, exist_ok=True)
    render = ok("render_project", {"directory": out, "name": "mix", "format": "float32"}) or {}
    check(f"{name}: mix rendered", not render.get("warnings"), render.get("warnings"))
    mix = os.path.join(out, "mix.wav")
    analysis = (ok("analyze_audio", {"path": mix}) if os.path.exists(mix) else {}) or {}
    check(f"{name}: the mix is not silent", (analysis.get("peak_dbfs") or -150) > -40, analysis.get("peak_dbfs"))
    # A project with a play rate other than 1 renders length / play_rate seconds.
    expected_seconds = (info.get("length_seconds") or -1) / (info.get("play_rate") or 1)
    check(f"{name}: the mix lasts as long as the project at its play rate",
          abs((analysis.get("seconds") or 0) - expected_seconds) < 1.0, (analysis.get("seconds"), expected_seconds))
finish()
