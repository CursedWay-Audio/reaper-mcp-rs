"""End-to-end scenario on a real multitrack: builds a project from a folder of WAV stems through the
MCP tools, the way an agent would, then checks it like project_scenario.py does (structure,
normalization, stems, mix loudness, save and reopen).

Usage: python3 -I stems_scenario.py <reaper-mcp-rs binary> <IPC directory> <work directory> <stems folder>

The stems folder is searched recursively for .wav files. Nothing from it is copied or stored: the
project points at the files in place. The tracks are grouped into folders by file name (kick, snare,
oh ... -> DRUMS; bass; gtr, guitar; keys, piano, synth; vox, vocal, bv; anything else -> OTHER).
Works in a new project tab and closes it at the end. Free multitracks: the Cambridge Music
Technology library (https://www.cambridge-mt.com/ms/mtk/), which has to be downloaded by hand.
"""
import os
import re
import sys
import wave

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from mcp_client import check, finish, ok, start  # noqa: E402

# Folder name -> words that put a stem in it: a name part equal to the word, or (for words of four
# letters or more) starting with it. The first group that matches wins, so "Gtr_Lead" is a guitar
# and "Vox_Lead" a vocal.
GROUPS = [
    ("DRUMS", ["kick", "kik", "bd", "snare", "sn", "hat", "hats", "hh", "tom", "toms", "oh", "ovh", "overhead",
               "room", "drum", "cymbal", "ride", "crash", "perc", "shaker"]),
    ("BASS", ["bass", "bs", "sub"]),
    ("GUITARS", ["gtr", "gtrs", "guitar", "git", "gt"]),
    ("KEYS", ["keys", "keyboard", "piano", "pno", "organ", "synth", "pad", "rhodes", "wurli"]),
    ("VOCALS", ["vox", "vocal", "voc", "vx", "bv", "bgv", "lead", "choir", "harmony", "backing"]),
]
LEFT, RIGHT = {"l", "left"}, {"r", "right"}


def words(name):
    """Lower-case parts of a file name: 'Kick_In' and 'KickIn 2' both give a part starting with 'kick'."""
    spaced = re.sub(r"([a-z])([A-Z])", r"\1 \2", os.path.splitext(name)[0])
    return [w for w in re.split(r"[^a-z0-9]+", spaced.lower()) if w]


def group_of(name):
    parts = [part.rstrip("0123456789") for part in words(name)]  # Tom1 is a tom
    for group, names in GROUPS:
        if any(part == word or (len(word) > 3 and part.startswith(word)) for part in parts for word in names):
            return group
    return "OTHER"


def pan_of(name):
    parts = set(words(name))
    return -0.7 if parts & LEFT else 0.7 if parts & RIGHT else 0.0


def seconds_of(path):
    """Length of a PCM WAV from its header, or None (float files are measured by analyze_audio)."""
    try:
        with wave.open(path) as w:
            return w.getnframes() / w.getframerate()
    except (wave.Error, EOFError):
        return None


# Self-check of the name rules, so a changed table cannot silently move stems.
for _name, _group in [("Kick_In.wav", "DRUMS"), ("01 OH L.wav", "DRUMS"), ("KickIn.wav", "DRUMS"),
                      ("Bass_DI.wav", "BASS"), ("Gtr_Lead.wav", "GUITARS"), ("Vox_Lead.wav", "VOCALS"),
                      ("Piano_R.wav", "KEYS"), ("Click.wav", "OTHER"), ("Tom1.wav", "DRUMS"),
                      ("Snap.wav", "OTHER"), ("Tomorrow.wav", "OTHER")]:
    assert group_of(_name) == _group, (_name, group_of(_name))
assert pan_of("Gtr_L.wav") < 0 < pan_of("OH_R.wav") and pan_of("Gtr_Lead.wav") == 0

if __name__ == "__main__":
    server, ipc, work, stems_dir = sys.argv[1:5]
    files = sorted(os.path.join(root, f) for root, _, names in os.walk(stems_dir) for f in names
                   if f.lower().endswith(".wav"))
    if not files:
        sys.exit(f"no .wav files under {stems_dir}")
    stems = {}  # group -> [(track name, path)], in file order
    for path in files:
        stems.setdefault(group_of(os.path.basename(path)), []).append(
            (os.path.splitext(os.path.basename(path))[0], path))
    order = [g for g, _ in GROUPS + [("OTHER", [])] if g in stems]
    print(f"{len(files)} stems: " + ", ".join(f"{g} {len(stems[g])}" for g in order))
    start(server, ipc)

    # Build -----------------------------------------------------------------------------------
    ok("new_project_tab")
    tracks = []  # (name, path or None for a folder, group)
    for group in order:
        tracks.append((group, None, group))
        tracks.extend((name, path, group) for name, path in stems[group])
    folder_of = {group: i for i, (_, path, group) in enumerate(tracks) if not path}
    track_of = {path: i for i, (_, path, _) in enumerate(tracks) if path}
    for i, (name, path, group) in enumerate(tracks):
        ok("create_track", {"name": name})
        if path:
            ok("insert_media", {"track": i, "path": path, "position": 0})
            ok("add_fx", {"track": i, "name": "ReaEQ"})
            if pan_of(os.path.basename(path)):
                ok("set_track", {"track": i, "pan": pan_of(os.path.basename(path))})
        else:
            ok("add_fx", {"track": i, "name": "ReaComp"})
    for i, (name, path, group) in enumerate(tracks):
        last = i + 1 == len(tracks) or tracks[i + 1][1] is None
        depth = 1 if path is None else -1 if last else 0
        if depth:
            ok("set_track_folder_depth", {"index": i, "depth": depth})
    project_dir = os.path.join(work, "Stems")
    os.makedirs(project_dir, exist_ok=True)
    rpp = os.path.join(project_dir, "Stems.rpp")
    ok("save_project", {"path": rpp})
    # Open the saved file, so the project has a path (needed by the fresh renders).
    ok("open_project", {"path": rpp, "discard_unsaved": True})

    # Structure -------------------------------------------------------------------------------
    info = ok("get_project_info") or {}
    lengths = {path: seconds_of(path) for path in files}
    analyses = {}
    for path in files:
        analyses[path] = ok("analyze_audio", {"path": path}) or {}
        if lengths[path] is None:
            lengths[path] = analyses[path].get("seconds") or 0
    longest = max(lengths.values())
    check(f"{len(tracks)} tracks: {len(files)} stems in {len(order)} folders", info.get("track_count") == len(tracks), info)
    check("the project is as long as the longest stem", abs(info.get("length_seconds", 0) - longest) < 0.5,
          (info.get("length_seconds"), longest))
    snapshot = ok("project_snapshot") or {}
    parents = [t.get("parent") for t in snapshot.get("tracks", [])]
    wrong = [name for i, (name, path, group) in enumerate(tracks)
             if len(parents) != len(tracks) or parents[i] != (folder_of[group] if path else None)]
    check("every stem is inside the folder of its group", not wrong, wrong or parents)
    for path, i in track_of.items():
        listed = ok("list_items", {"track": i}) or []
        item = listed[0] if listed else {}
        check(f"{os.path.basename(path)}: one item at 0 s as long as the file",
              len(listed) == 1 and abs(item.get("position", -1)) < 0.01
              and abs(item.get("length", -1) - lengths[path]) < 0.1, listed)

    # Editing ---------------------------------------------------------------------------------
    live = [p for p in files if (analyses[p].get("peak_dbfs") or -150) > -60]
    would = ok("normalize_items", {"tracks": list(track_of.values()), "target_db": -6, "dry_run": True}) or {}
    # A silent stem (an unused click, say) may be skipped, a loud one never.
    check("normalizing would touch every stem that is not silent", len(live) <= len(would.get("items", [])) <= len(files),
          (len(live), would))
    check("at least one stem is not silent", bool(live), "all stems are silent")
    if live:
        loudest = max(live, key=lambda p: analyses[p]["peak_dbfs"])
        track = track_of[loudest]
        ok("normalize_items", {"tracks": [track], "target_db": -3})
        gain = (ok("list_items", {"track": track}) or [{}])[0].get("volume_db", 0)
        # Peak normalization to -3 dBFS: the gain is -3 minus the file's peak.
        check(f"{os.path.basename(loudest)}: normalization set the gain to -3 dBFS minus the peak",
              abs(gain - (-3 - analyses[loudest]["peak_dbfs"])) < 0.5, (gain, analyses[loudest]["peak_dbfs"]))

    # Rendering and analysis ------------------------------------------------------------------
    renders = os.path.join(work, "renders")
    os.makedirs(renders, exist_ok=True)
    mix = ok("render_project", {"directory": renders, "name": "mix", "format": "float32"}) or {}
    check("mix rendered", not mix.get("warnings"), mix.get("warnings"))
    mix_path = os.path.join(renders, "mix.wav")
    analysis = (ok("analyze_audio", {"path": mix_path}) if os.path.exists(mix_path) else {}) or {}
    check("the mix is not silent", (analysis.get("peak_dbfs") or -150) > -60, analysis.get("peak_dbfs"))
    check("mix loudness is between -60 and 0 LUFS", -60 < (analysis.get("integrated_lufs") or -99) < 0,
          analysis.get("integrated_lufs"))
    check("the mix lasts as long as the longest stem", abs((analysis.get("seconds") or 0) - longest) < 1.0,
          (analysis.get("seconds"), longest))
    group_tracks = [folder_of[g] for g in order]
    rendered = ok("render_stems", {"directory": renders, "tracks": group_tracks, "format": "float32"}) or {}
    check(f"{len(order)} group stems written", len(rendered.get("files", [])) == len(order)
          and not rendered.get("warnings"), rendered)
    for group in order:
        path = os.path.join(renders, group + ".wav")
        stem = ok("analyze_audio", {"path": path}) if os.path.exists(path) else {}
        silent_inputs = all((analyses[p].get("peak_dbfs") or -150) <= -60 for _, p in stems[group])
        check(f"{group} stem is not silent", silent_inputs or (stem or {}).get("peak_dbfs", -150) > -60,
              (stem or {}).get("peak_dbfs"))

    # Round trip ------------------------------------------------------------------------------
    before = ok("project_snapshot") or {}
    ok("save_project")
    ok("open_project", {"path": rpp, "discard_unsaved": True})
    after = ok("project_snapshot") or {}
    check("the reopened project matches the saved one", before.get("tracks") == after.get("tracks"),
          [t.get("name") for t in after.get("tracks", [])])
    for path, i in track_of.items():
        takes = ok("list_takes", {"track": i, "item": 0}) or []
        sources = [os.path.normcase(os.path.normpath(t.get("source") or t.get("file") or "")) for t in takes]
        check(f"{os.path.basename(path)}: the reopened item plays the stem file",
              sources == [os.path.normcase(os.path.normpath(path))], takes)

    projects = ok("list_projects") or {}
    tabs = projects.get("projects", projects) if isinstance(projects, dict) else projects
    tab = next((p.get("index") for p in tabs if (p.get("path") or "").endswith("Stems.rpp")), None)
    check("the project tab is listed", tab is not None, tabs)
    if tab is not None:
        ok("switch_project", {"index": 0})
        ok("close_project_tab", {"index": tab})
    finish()
