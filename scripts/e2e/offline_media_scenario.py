"""End-to-end check that offline media comes back online before a render or an analysis (#238):
the media is set offline and each call gets sound without another one.

Usage: python3 -I offline_media_scenario.py <reaper-mcp-rs binary> <IPC directory> <work directory>

Works in a new project tab and closes it at the end.
"""
import math
import os
import struct
import sys
import wave

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import check, finish, ok, start  # noqa: E402

if __name__ == "__main__":
    server, ipc, work = sys.argv[1:4]
    renders = os.path.join(work, "offline-renders")
    os.makedirs(renders, exist_ok=True)
    clip = os.path.join(work, "offline-tone.wav")
    with wave.open(clip, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(48000)
        w.writeframes(b"".join(struct.pack("<h", int(8000 * math.sin(i / 20))) for i in range(48000)))
    rpp = os.path.join(work, "Offline.rpp")

    start(server, ipc)
    ok("new_project_tab")
    ok("save_project", {"path": rpp})
    ok("open_project", {"path": rpp, "discard_unsaved": True})
    ok("create_track", {"name": "Tone"})
    ok("insert_media", {"track": 0, "path": clip, "position": 0})
    ok("add_markers", {"markers": [{"name": "all", "position_seconds": 0, "end_seconds": 1}]})

    def take_offline():
        result = ok("set_media_offline", {"offline": True}) or {}
        check("set_media_offline without a path takes all media offline", result.get("items") == 1, result)

    def heard(label, path):
        analysis = (ok("analyze_audio", {"path": path}) if os.path.exists(path) else {}) or {}
        check(f"{label} has sound", (analysis.get("peak_dbfs") or -150) > -40, analysis.get("peak_dbfs"))

    for tool, args, output in [
        ("render_project", {"directory": renders, "name": "mix", "refuse_offline": True}, "mix.wav"),
        ("render_stems", {"directory": renders, "tracks": [0], "refuse_offline": True}, "Tone.wav"),
        ("render_regions", {"directory": renders}, "all.wav"),
    ]:
        take_offline()
        result = ok(tool, args) or {}
        check(f"{tool} lists the file it brought online", result.get("brought_online") == [clip],
              (result.get("brought_online"), result.get("warnings")))
        heard(tool, os.path.join(renders, output))

    for tool, args in [("analyze_item", {"track": 0, "item": 0}), ("analyze_track", {"track": 0})]:
        take_offline()
        result = ok(tool, args) or {}
        check(f"{tool} lists the file it brought online", result.get("brought_online") == [clip], result.get("brought_online"))
        check(f"{tool} hears it", (result.get("peak_dbfs") or -150) > -40, result.get("peak_dbfs"))

    projects = ok("list_projects") or {}
    tabs = projects.get("projects", projects) if isinstance(projects, dict) else projects
    tab = next((p.get("index") for p in tabs if (p.get("path") or "").endswith("Offline.rpp")), None)
    if tab is not None:
        ok("open_project", {"path": rpp, "discard_unsaved": True})
        ok("switch_project", {"index": 0})
        ok("close_project_tab", {"index": tab})
    finish()
