"""End-to-end check that a render does not write the project file (#235): a project with a media
file next to it is rendered with every render tool and the .rpp is compared byte for byte.

Usage: python3 -I render_save_scenario.py <reaper-mcp-rs binary> <IPC directory> <work directory>

Works in a new project tab and closes it at the end.
"""
import math
import os
import struct
import sys
import wave

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from mcp_client import check, finish, ok, start  # noqa: E402


def read(path):
    with open(path, "rb") as f:
        return f.read()


def media_lines(path):
    return [line.strip() for line in read(path).decode("utf-8", "replace").splitlines()
            if line.strip().startswith("FILE ")]


if __name__ == "__main__":
    server, ipc, work = sys.argv[1:4]
    project_dir = os.path.join(work, "NoSave")
    renders = os.path.join(work, "no-save-renders")
    os.makedirs(os.path.join(project_dir, "Media"), exist_ok=True)
    os.makedirs(renders, exist_ok=True)
    clip = os.path.join(project_dir, "Media", "tone.wav")
    with wave.open(clip, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(48000)
        w.writeframes(b"".join(struct.pack("<h", int(8000 * math.sin(i / 20))) for i in range(48000)))
    rpp = os.path.join(project_dir, "NoSave.rpp")

    start(server, ipc)
    ok("new_project_tab")
    ok("save_project", {"path": rpp})
    ok("open_project", {"path": rpp, "discard_unsaved": True})
    ok("create_track", {"name": "Tone"})
    ok("insert_media", {"track": 0, "path": clip, "position": 0})
    ok("add_markers", {"markers": [{"name": "all", "position_seconds": 0, "end_seconds": 1}]})
    ok("save_project")
    # Open it again: a render of a project that is clean is what used to save it.
    ok("open_project", {"path": rpp, "discard_unsaved": True})
    saved = read(rpp)
    relative = media_lines(rpp)
    check("the saved project refers to its media by a relative path",
          relative and all(not os.path.isabs(line.split('"')[1]) for line in relative), relative)

    renderers = [
        ("render_project", {"directory": renders, "name": "mix"}),
        ("render_stems", {"directory": renders, "tracks": [0]}),
        ("render_regions", {"directory": renders}),
        ("render_variants", {"directory": renders, "tracks": [0], "variants": [{"name": "full"}], "fresh": False}),
    ]
    for tool, args in renderers:
        stamp = os.stat(rpp).st_mtime_ns
        result = ok(tool, args) or {}
        print("INFO", tool, "rewrote:", os.stat(rpp).st_mtime_ns != stamp, "dirty:",
              result.get("project_dirty_before"), result.get("project_dirty_after"))
        check(f"{tool} leaves the project file byte-identical", read(rpp) == saved, media_lines(rpp))
        if "project_dirty_after" in result:
            info = ok("get_project_info") or {}
            check(f"{tool} reports the tab's dirty state", result["project_dirty_after"] == info.get("dirty"),
                  (result["project_dirty_after"], info.get("dirty")))

    ok("render_project", {"directory": renders, "name": "mix", "save_after": True})
    check("save_after writes the project", read(rpp) != saved)
    check("and keeps the media path relative", media_lines(rpp) == relative, media_lines(rpp))
    check("after save_after the tab is clean", not (ok("get_project_info") or {}).get("dirty"))

    # A project set to add rendered files to itself: the render changes it, and the change stays
    # in the tab, unsaved.
    text = saved.replace(b"RENDER_ADDTOPROJ 0", b"RENDER_ADDTOPROJ 1")
    check("the project can be set to add rendered files", text != saved)
    for tool, args in renderers[:2]:
        with open(rpp, "wb") as f:
            f.write(text)
        ok("open_project", {"path": rpp, "discard_unsaved": True})
        result = ok(tool, args) or {}
        check(f"{tool} of a project the render changes leaves the file byte-identical", read(rpp) == text,
              media_lines(rpp))
        dirty = (ok("get_project_info") or {}).get("dirty")
        check(f"{tool} says that the tab is changed", result.get("project_dirty_after") is True and dirty,
              (result.get("project_dirty_after"), dirty))

    projects = ok("list_projects") or {}
    tabs = projects.get("projects", projects) if isinstance(projects, dict) else projects
    tab = next((p.get("index") for p in tabs if (p.get("path") or "").endswith("NoSave.rpp")), None)
    if tab is not None:
        ok("open_project", {"path": rpp, "discard_unsaved": True})
        ok("switch_project", {"index": 0})
        ok("close_project_tab", {"index": tab})
    finish()
