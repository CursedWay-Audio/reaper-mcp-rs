"""End-to-end check of render formats (#243): FLAC and MP3 rendered twice under one name give one
file and no false warning; MP3 bit rate, mono and tail reach REAPER.

Usage: python3 -I render_format_scenario.py <reaper-mcp-rs binary> <IPC directory> <work directory>

Works in a new project tab and closes it at the end.
"""
import math
import os
import re
import struct
import sys
import wave

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import check, finish, ok, start  # noqa: E402

# MPEG-1 layer III bit rates by header index.
MP3_KBPS = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320]


def mp3_kbps(path):
    """Bit rate of the first frame, past an ID3 tag when there is one."""
    with open(path, "rb") as f:
        data = f.read(65536)
    at = 0
    if data[:3] == b"ID3":
        at = 10 + sum((byte & 0x7F) << shift for byte, shift in zip(data[6:10], (21, 14, 7, 0)))
    while at + 3 < len(data) and not (data[at] == 0xFF and data[at + 1] & 0xE0 == 0xE0):
        at += 1
    return MP3_KBPS[data[at + 2] >> 4] if at + 3 < len(data) else None


def magic(path):
    with open(path, "rb") as f:
        return f.read(4)


if __name__ == "__main__":
    server, ipc, work = sys.argv[1:4]
    renders = os.path.join(work, "format-renders")
    os.makedirs(renders, exist_ok=True)
    clip = os.path.join(work, "format-tone.wav")
    with wave.open(clip, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(48000)
        w.writeframes(b"".join(struct.pack("<h", int(8000 * math.sin(i / 20))) for i in range(48000)))
    rpp = os.path.join(work, "Formats.rpp")

    start(server, ipc)
    ok("new_project_tab")
    ok("save_project", {"path": rpp})
    ok("open_project", {"path": rpp, "discard_unsaved": True})
    ok("create_track", {"name": "Tone"})
    ok("insert_media", {"track": 0, "path": clip, "position": 0})
    ok("add_markers", {"markers": [{"name": "all", "position_seconds": 0, "end_seconds": 1}]})
    before = ok("get_render_settings")

    for tool, args, stem in [
        ("render_project", {"name": "mix"}, "mix"),
        ("render_stems", {"tracks": [0]}, "Tone"),
        ("render_regions", {}, "all"),
    ]:
        for extension, head in [("flac", b"fLaC"), ("mp3", None)]:
            call = dict(args, directory=renders, format=extension)
            ok(tool, call)
            result = ok(tool, call) or {}
            path = os.path.join(renders, f"{stem}.{extension}")
            names = [f.get("path", "").replace("\\", "/") for f in result.get("files", [])]
            check(f"{tool} {extension}: lists the file under its real name",
                  names == [path.replace("\\", "/")], names)
            check(f"{tool} {extension}: no warnings", not result.get("warnings"), result.get("warnings"))
            written = sorted(n for n in os.listdir(renders) if n.startswith(stem) and n.endswith(extension))
            check(f"{tool} {extension}: one file after two renders", written == [f"{stem}.{extension}"], written)
            if head and os.path.exists(path):
                check(f"{tool} {extension}: it is FLAC", magic(path) == head, magic(path))

    ok("render_project", {"directory": renders, "name": "high", "format": "mp3", "bitrate_kbps": 320})
    high = os.path.join(renders, "high.mp3")
    rate = mp3_kbps(high) if os.path.exists(high) else None
    check("bitrate_kbps sets the MP3 bit rate", rate == 320, rate)

    result = ok("render_stems", {"directory": renders, "tracks": [0], "pattern": "$track-$year",
                                 "format": "pcm16", "mono": True, "tail_seconds": 1.5,
                                 "start_seconds": 0, "end_seconds": 1}) or {}
    files = result.get("files", [])
    check("a pattern with a date wildcard lists its file", len(files) == 1 and not result.get("warnings"), result)
    if files and os.path.exists(files[0]["path"]):
        with wave.open(files[0]["path"]) as w:
            channels, seconds = w.getnchannels(), w.getnframes() / w.getframerate()
        check("mono renders one channel", channels == 1, channels)
        check("tail_seconds lengthens the file", abs(seconds - 2.5) < 0.05, seconds)
    after = ok("get_render_settings")
    check("the render settings are put back", after == before, (before, after))

    # A 48 kHz project with a saved render rate of 44100 Hz (#274).
    ok("set_project_sample_rate", {"sample_rate": 48000})
    ok("save_project")
    with open(rpp, encoding="utf-8", errors="surrogateescape") as f:
        text = f.read()
    text, changed = re.subn(r"(?m)^(\s*RENDER_FMT \S+ \S+) \S+", r"\1 44100", text)
    check("the project file has a render rate to change", changed == 1, changed)
    with open(rpp, "w", encoding="utf-8", errors="surrogateescape") as f:
        f.write(text)
    ok("open_project", {"path": rpp, "discard_unsaved": True})
    saved = ok("get_render_settings") or {}
    check("the saved render rate is 44100 Hz", saved.get("sample_rate") == 44100, saved)
    for tool, args, stem in [
        ("render_project", {"name": "rate"}, "rate"),
        ("render_stems", {"tracks": [0], "pattern": "rate-$track"}, "rate-Tone"),
        ("render_regions", {"pattern": "rate-$region"}, "rate-all"),
    ]:
        for asked, written in [(None, 44100), (48000, 48000)]:
            call = dict(args, directory=renders, format="pcm24")
            if asked:
                call["sample_rate"] = asked
            result = ok(tool, call) or {}
            path = os.path.join(renders, f"{stem}.wav")
            with wave.open(path) as w:
                actual = w.getframerate()
            warnings = [w for w in result.get("warnings", []) if "Hz" in w]
            check(f"{tool} sample_rate {asked}: the file is {written} Hz", actual == written, actual)
            check(f"{tool} sample_rate {asked}: the result states it", result.get("sample_rate") == written, result)
            check(f"{tool} sample_rate {asked}: warns only when not asked",
                  len(warnings) == (0 if asked else 1), result.get("warnings"))
    after = ok("get_render_settings")
    check("the saved render settings are unchanged after renders with a rate", after == saved, (saved, after))
    stems = ok("check_stems", {"stems": [os.path.join(renders, "rate-Tone.wav")],
                               "sample_rate": 44100, "bit_depth": 16}) or {}
    check("check_stems reports REAPER files unlike the expected rate and depth",
          [p.get("kind") for p in stems.get("problems", [])] == ["sample_rate", "bit_depth"], stems)

    # The rate of a project that never set one: REAPER picks it and writes it into the settings.
    ok("new_project_tab")
    fresh = os.path.join(work, "Unset.rpp")
    ok("save_project", {"path": fresh})
    ok("create_track", {"name": "Unset"})
    ok("insert_media", {"track": 0, "path": clip, "position": 0})
    untouched = ok("get_render_settings")
    result = ok("render_stems", {"directory": renders, "tracks": [0], "format": "pcm24"}) or {}
    with wave.open(os.path.join(renders, "Unset.wav")) as w:
        actual = w.getframerate()
    check("a new project: the result states the rate of the file", result.get("sample_rate") == actual, (actual, result))
    after = ok("get_render_settings")
    check("a new project: no render rate is left behind", after == untouched, (untouched, after))
    listed = ok("list_projects") or {}
    listed = listed.get("projects", listed) if isinstance(listed, dict) else listed
    spare = next((p.get("index") for p in listed if (p.get("path") or "").endswith("Unset.rpp")), None)
    if spare is not None:
        ok("open_project", {"path": fresh, "discard_unsaved": True})
        ok("switch_project", {"index": 0})
        ok("close_project_tab", {"index": spare})
        projects = ok("list_projects") or {}
        tabs = projects.get("projects", projects) if isinstance(projects, dict) else projects
        formats = next((p.get("index") for p in tabs if (p.get("path") or "").endswith("Formats.rpp")), None)
        if formats is not None:
            ok("switch_project", {"index": formats})

    projects = ok("list_projects") or {}
    tabs = projects.get("projects", projects) if isinstance(projects, dict) else projects
    tab = next((p.get("index") for p in tabs if (p.get("path") or "").endswith("Formats.rpp")), None)
    if tab is not None:
        ok("open_project", {"path": rpp, "discard_unsaved": True})
        ok("switch_project", {"index": 0})
        ok("close_project_tab", {"index": tab})
    finish()
