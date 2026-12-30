"""End-to-end scenario on a realistic multitrack project, built through the MCP tools the way an
agent would build it, then mixed, rendered, exported and reopened.

Usage: python3 -I project_scenario.py <reaper-mcp-rs binary> <IPC directory> <work directory>

Expects REAPER with the bridge running. Works in a new project tab and closes it at the end.
Audio comes from make_audio.py (8 bars at 120 BPM: Intro, Verse, Chorus).
"""
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from mcp_client import call, check, finish, ok, start, tracks as all_tracks, item_list  # noqa: E402

server, ipc, work = sys.argv[1:4]
audio = os.path.join(work, "audio")
subprocess.run([sys.executable, "-I", os.path.join(HERE, "make_audio.py"), audio], check=True)
start(server, ipc)

# The project: index, name, folder depth, source file, FX, pan, color.
TRACKS = [
    ("MIX BUS", 1, None, ["ReaComp", "ReaLimit"], 0, "#606060"),
    ("DRUMS", 1, None, ["ReaComp"], 0, "#c0392b"),
    ("Kick", 0, "Kick.wav", ["ReaEQ"], 0, "#c0392b"),
    ("Snare", 0, "Snare.wav", ["ReaComp"], 0, "#c0392b"),
    ("Hats", 0, "Hats.wav", [], 0.3, "#c0392b"),
    ("Overheads", -1, "Overheads.wav", ["ReaEQ"], 0, "#c0392b"),
    ("BASS", 1, None, [], 0, "#2980b9"),
    ("Bass DI", -1, "Bass DI.wav", ["ReaComp", "ReaEQ"], 0, "#2980b9"),
    ("GUITARS", 1, None, [], 0, "#27ae60"),
    ("Gtr L", 0, "Gtr L.wav", ["ReaEQ"], -0.7, "#27ae60"),
    ("Gtr R", -1, "Gtr R.wav", ["ReaEQ"], 0.7, "#27ae60"),
    ("VOCALS", 1, None, [], 0, "#8e44ad"),
    ("Lead Vox", -1, "Lead Vox.wav", ["ReaComp", "ReaEQ"], 0, "#8e44ad"),
    ("Keys", -1, None, ["ReaSynth"], 0, "#f39c12"),
    ("RETURNS", 1, None, [], 0, "#7f8c8d"),
    ("Reverb", 0, None, ["ReaVerbate"], 0, "#7f8c8d"),
    ("Delay", -1, None, ["ReaDelay"], 0, "#7f8c8d"),
]
INDEX = {name: i for i, (name, *_rest) in enumerate(TRACKS)}

# Build ---------------------------------------------------------------------------------------
tab = ok("new_project_tab") or {}
ok("set_tempo_map", {"markers": [{"quarter_notes": 0, "bpm": 120, "numerator": 4, "denominator": 4}]})
for name, depth, source, fx, pan, color in TRACKS:
    index = INDEX[name]
    ok("create_track", {"name": name})
    ok("set_track", {"track": index, "pan": pan, "color": color})
    if source:
        ok("insert_media", {"track": index, "path": os.path.join(audio, source), "position": 0})
    for plugin in fx:
        ok("add_fx", {"track": index, "name": plugin})
for name, depth, *_rest in TRACKS:
    if depth:
        ok("set_track_folder_depth", {"index": INDEX[name], "depth": depth})
# Keys: a ReaSynth part in the chorus.
ok("create_midi_item", {"track": INDEX["Keys"], "start_seconds": 8, "end_seconds": 16})
ok("add_midi_notes", {"track": INDEX["Keys"], "item": 0, "notes": [
    {"start_seconds": 8 + bar * 2, "end_seconds": 9.9 + bar * 2, "pitch": pitch, "velocity": 70}
    for bar, chord in enumerate([(57, 60, 64), (53, 57, 60), (48, 52, 55), (55, 59, 62)]) for pitch in chord]})
# Sends to the returns, and some mixing.
for source, destination, level in [("Snare", "Reverb", -12), ("Lead Vox", "Reverb", -8), ("Lead Vox", "Delay", -14),
                                   ("Gtr L", "Reverb", -18), ("Gtr R", "Reverb", -18)]:
    ok("create_send", {"source": INDEX[source], "destination": INDEX[destination], "volume_db": level})
ok("set_track", {"track": INDEX["Reverb"], "volume_db": -6})
shown = ok("set_track", {"track": INDEX["Reverb"], "height": 90, "show_in_mixer": False}) or {}
check("track height and mixer visibility are set", shown.get("height") == 90 and shown.get("show_in_mixer") is False, shown)
ok("set_track", {"track": INDEX["Reverb"], "height": 0, "show_in_mixer": True})

# The master has visibility of its own. REAPER's toggle actions for it tell what really happened.
def master_shown():
    track = ok("describe_track", {"track": -1}) or {}
    actions = [(ok("get_action_state", {"command_id": action}) or {}).get("state") == "on"
               for action in (40075, 41209)]  # View: master track visible; Mixer: master track visible
    return [track.get("show_in_tcp"), track.get("show_in_mixer")], actions


before = master_shown()[1]
for field, value, expected in [("show_in_tcp", True, [True, before[1]]), ("show_in_mixer", False, [True, False]),
                               ("show_in_tcp", False, [False, False]), ("show_in_mixer", True, [False, True])]:
    ok("set_track", {"track": -1, field: value})
    read, actual = master_shown()
    check(f"master {field}={value} is applied and read back", read == expected and actual == expected, (read, actual))
ok("set_track", {"track": -1, "show_in_tcp": before[0], "show_in_mixer": before[1]})
ok("set_fx_param", {"track": INDEX["Lead Vox"], "fx": 0, "param": 0, "display_value": -18})
ok("set_fx_param", {"track": INDEX["MIX BUS"], "fx": 1, "param": 0, "display_value": -1})
ok("add_markers", {"markers": [
    {"name": "Intro", "position_seconds": 0, "end_seconds": 4, "color": "#3498db"},
    {"name": "Verse", "position_seconds": 4, "end_seconds": 8, "color": "#2ecc71"},
    {"name": "Chorus", "position_seconds": 8, "end_seconds": 16, "color": "#e74c3c"}]})
project_dir = os.path.join(work, "Realistic")
os.makedirs(project_dir, exist_ok=True)
rpp = os.path.join(project_dir, "Realistic.rpp")
ok("save_project", {"path": rpp})
# Open the saved file, so the project has a path (needed by the fresh renders).
ok("open_project", {"path": rpp, "discard_unsaved": True})

# Structure -----------------------------------------------------------------------------------
info = ok("get_project_info") or {}
check("17 tracks, about 16 s long", info.get("track_count") == 17 and abs(info.get("length_seconds", 0) - 16) < 0.1,
      info)
snapshot = ok("project_snapshot") or {}
tracks = snapshot.get("tracks", [])
# project_snapshot calls the parent folder `parent` (describe_track says parent_index).
parents = {t.get("name"): t.get("parent") for t in tracks}
check("folders: Kick in DRUMS, DRUMS in MIX BUS, Reverb in RETURNS",
      parents.get("Kick") == INDEX["DRUMS"] and parents.get("DRUMS") == INDEX["MIX BUS"]
      and parents.get("Reverb") == INDEX["RETURNS"] and parents.get("RETURNS") is None, parents)
# The saved file read without REAPER (#161) agrees with the live snapshot on names, folders and FX.
from_file = ok("read_project_file", {"path": rpp}) or {}
file_tracks = from_file.get("tracks", [])
check("read_project_file: same track names and parents as project_snapshot",
      [(t.get("name"), t.get("parent")) for t in file_tracks]
      == [(t.get("name"), t.get("parent")) for t in tracks], file_tracks)
check("read_project_file: same FX names and enabled state per track",
      [[(f.get("name"), f.get("enabled")) for f in t.get("fx", [])] for t in file_tracks]
      == [[(f.get("name"), f.get("enabled")) for f in t.get("fx", [])] for t in tracks],
      [t.get("fx") for t in file_tracks])
check("read_project_file: same send destinations per track",
      [sorted(x.get("to") for x in t.get("sends", [])) for t in file_tracks]
      == [sorted(x.get("to") for x in t.get("sends", [])) for t in tracks],
      [t.get("sends") for t in file_tracks])
listing = (ok("read_project_file", {"path": rpp, "media": True}) or {}).get("media") or {}
media_files = listing.get("files", [])
wanted = sorted(source for _, _, source, *_ in TRACKS if source)
check("read_project_file media: the files the items use, once each, all present",
      sorted({os.path.basename(f.get("path", "")) for f in media_files}) == sorted(set(wanted))
      and listing.get("totals", {}).get("missing") == 0 and all(f.get("exists") is True for f in media_files)
      and sum(f.get("items", 0) for f in media_files) == len(wanted), (listing, wanted))
meter = info.get("time_signature") or {}
check("read_project_file: tempo, meter, sample rate and length as get_project_info",
      abs((from_file.get("tempo_bpm") or 0) - (info.get("tempo_bpm") or 0)) < 0.01
      and from_file.get("time_signature") == [meter.get("numerator"), meter.get("denominator")]
      and from_file.get("sample_rate") == info.get("sample_rate")
      and abs((from_file.get("length_seconds") or 0) - (info.get("length_seconds") or 0)) < 0.1,
      {k: from_file.get(k) for k in ("tempo_bpm", "time_signature", "sample_rate", "length_seconds")})
vox = ok("describe_track", {"track": INDEX["Lead Vox"]}) or {}
destinations = sorted(s.get("other_name") for s in vox.get("sends", []))
check("Lead Vox sends to Reverb and Delay", destinations == ["Delay", "Reverb"], vox.get("sends"))
check("Lead Vox chain is ReaComp then ReaEQ", [f.get("name", "").split(": ")[-1] for f in vox.get("fx_chain", [])]
      == ["ReaComp (Cockos)", "ReaEQ (Cockos)"], vox.get("fx_chain"))
reverb = ok("describe_track", {"track": INDEX["Reverb"]}) or {}
check("Reverb receives four sends", len(reverb.get("receives", [])) == 4, reverb.get("receives"))
plugins = ok("list_plugins") or {}
comp = next((p for p in plugins.get("plugins", []) if "ReaComp" in p.get("name", "")), {})
# ReaSynth ships with every REAPER; the Linux build does not list ReaSynDr as installed.
installed = ok("list_plugins", {"scope": "installed", "filter": "reasynth", "kind": "instrument"}) or {}
check("installed list contains the ReaSynth instrument",
      installed.get("count", 0) >= 1 and all(p.get("instrument") for p in installed.get("plugins", [])), installed)
check("five ReaComp instances", comp.get("instances") == 5 or comp.get("count") == 5, comp)

# Editing -------------------------------------------------------------------------------------
moves = ok("move_items", {"tracks": [INDEX["DRUMS"]], "with_children": True, "value": 1, "dry_run": True}) or {}
check("moving DRUMS with children would move its four items", len(moves.get("moves", moves.get("items", []))) == 4,
      moves)
norm = ok("normalize_items", {"tracks": [INDEX["Kick"], INDEX["Snare"]], "target_db": -6, "dry_run": True}) or {}
check("normalizing kick and snare would touch two items", len(norm.get("items", [])) == 2, norm)
ok("normalize_items", {"tracks": [INDEX["Kick"]], "target_db": -3})
kick = (item_list({"track": INDEX["Kick"]}) or [{}])[0]
check("kick item gain changed by normalization", abs(kick.get("volume_db", 0)) > 0.1, kick)
batch = ok("batch", {"calls": [{"tool": "set_track", "args": {"track": INDEX["Hats"], "volume_db": -4}},
                              {"tool": "set_track", "args": {"track": INDEX["Keys"], "volume_db": -10}}]}) or {}
check("batch ran two calls", len(batch.get("results", [])) == 2, batch)

# Rendering and analysis ----------------------------------------------------------------------
renders = os.path.join(work, "renders")
os.makedirs(renders, exist_ok=True)
mix = ok("render_project", {"directory": renders, "name": "mix", "format": "float32"}) or {}
check("mix rendered", not mix.get("warnings"), mix.get("warnings"))
analysis = ok("analyze_audio", {"path": os.path.join(renders, "mix.wav")}) or {}
check("mix loudness between -30 and -6 LUFS", -30 < (analysis.get("integrated_lufs") or -99) < -6, analysis.get(
    "integrated_lufs"))
check("mix has real stereo width", (analysis.get("side_to_mid_db") or -99) > -40, analysis.get("side_to_mid_db"))
compare = ok("compare_audio", {"a": os.path.join(audio, "reference.wav"), "b": os.path.join(renders, "mix.wav")}) or {}
check("mix compared with the reference", isinstance(compare.get("loudness_difference_lu"), (int, float)), compare)

stems = ok("render_stems", {"directory": renders, "tracks": [INDEX[n] for n in ("DRUMS", "BASS", "GUITARS", "VOCALS")],
                            "format": "float32"}) or {}
check("four group stems written", len(stems.get("files", [])) == 4 and not stems.get("warnings"), stems)
for name in ("DRUMS", "BASS", "GUITARS", "VOCALS"):
    path = os.path.join(renders, name + ".wav")
    stem = ok("analyze_audio", {"path": path}) if os.path.exists(path) else {}
    check(f"{name} stem is not silent", (stem or {}).get("peak_dbfs", -150) > -40, (stem or {}).get("peak_dbfs"))

# The group stems as a delivery (#242): formats line up; the returns and the MIX BUS processing are
# not in them, so they do not add up to the mix.
groups = [os.path.join(renders, n + ".wav") for n in ("DRUMS", "BASS", "GUITARS", "VOCALS")]
delivery = ok("check_stems", {"stems": groups, "mix": os.path.join(renders, "mix.wav"), "clip_db": 24}) or {}
check("check_stems: REAPER's group stems differ from the mix and from nothing else",
      [p.get("kind") for p in delivery.get("problems", [])] == ["mix_differs"], delivery)
same = ok("check_stems", {"stems": [os.path.join(renders, "mix.wav")], "mix": os.path.join(renders, "mix.wav"),
                          "clip_db": 24}) or {}
check("check_stems: a REAPER render adds up to itself", same.get("ok") is True, same)

variants = ok("render_variants", {"directory": renders, "tracks": [INDEX["MIX BUS"]], "format": "float32",
                                  "variants": [{"name": "full"}, {"name": "novox", "mute": ["Lead Vox"]}]}) or {}
full, novox = os.path.join(renders, "MIX BUS-full.wav"), os.path.join(renders, "MIX BUS-novox.wav")
check("two variants written", os.path.exists(full) and os.path.exists(novox), variants)
if os.path.exists(full) and os.path.exists(novox):
    diff = ok("compare_audio", {"a": full, "b": novox}) or {}
    check("muting the vocal makes the mix quieter", (diff.get("loudness_difference_lu") or 0) < -0.1,
          diff.get("loudness_difference_lu"))
lead = (ok("get_track", {"track": INDEX["Lead Vox"]}) or {})
check("variants restored the vocal's mute", lead.get("mute") is False, lead.get("mute"))

sections = ok("render_regions", {"directory": renders, "format": "float32"}) or {}
check("three section files", sorted(os.path.basename(f["path"]) for f in sections.get("files", []))
      == ["Chorus.wav", "Intro.wav", "Verse.wav"], sections)
levels = {}
for name in ("Intro", "Chorus"):
    path = os.path.join(renders, name + ".wav")
    levels[name] = ((ok("analyze_audio", {"path": path}) if os.path.exists(path) else {}) or {}).get("integrated_lufs")
check("the chorus is louder than the intro", (levels.get("Chorus") or -99) > (levels.get("Intro") or 0) + 2, levels)

# Templates and FX chains ---------------------------------------------------------------------
templates = os.path.join(work, "templates")
exported = ok("export_mix_template", {"directory": templates}) or {}
written = sorted(os.listdir(templates)) if os.path.isdir(templates) else []
# Files are named <project>-<group>.RTrackTemplate; a master chain is only written when the master has FX.
groups = {name.split("-", 1)[-1].rsplit(".", 1)[0] for name in written if name.endswith(".RTrackTemplate")}
check("a mix template for every group", {"drums", "bass", "guitars", "vocals", "mix-bus", "returns"} <= groups, written)
vocals_template = next((os.path.join(templates, n) for n in written if n.endswith("-vocals.RTrackTemplate")), "")
ok("create_track", {"name": "Vox Double"})
double = len(TRACKS)
ok("apply_track_fx_template", {"template_path": vocals_template,
                               "source_track": "Lead Vox", "target_track": double})
fx = [f.get("name") for f in ok("list_fx", {"track": double}) or []]
check("the template gave Vox Double the Lead Vox chain", len(fx) == 2 and "ReaComp" in (fx[0] or ""), fx)
chain = os.path.join(templates, "bass.RfxChain")
ok("export_fx_chain", {"track": INDEX["Bass DI"], "path": chain})
ok("create_track", {"name": "Bass Amp"})
ok("import_fx_chain", {"track": double + 1, "path": chain})
fx = [f.get("name") for f in ok("list_fx", {"track": double + 1}) or []]
check("the FX chain file recreated the bass chain", len(fx) == 2, fx)

# Notes and ExtState: what an agent leaves for the next session --------------------------------
NOTES = "Mix v3\nvocal too loud in the chorus"
ok("set_project_notes", {"notes": NOTES, "title": "Realistic", "author": "reaper-mcp-rs e2e"})
ok("set_ext_state", {"section": "reaper-mcp-e2e", "key": "todo", "value": "fix the snare"})
ok("set_ext_state", {"section": "reaper-mcp-e2e", "key": "mix", "value": "v3"})
ok("set_ext_state", {"section": "reaper-mcp-e2e", "key": "gone", "value": "x"})
ok("delete_ext_state", {"section": "reaper-mcp-e2e", "key": "gone"})
ok("set_ext_state", {"scope": "global", "section": "reaper-mcp-e2e", "key": "last", "value": rpp})
check("global ExtState reads back", (ok("get_ext_state", {"scope": "global", "section": "reaper-mcp-e2e",
                                                          "key": "last"}) or {}).get("value") == rpp)
ok("delete_ext_state", {"scope": "global", "section": "reaper-mcp-e2e", "key": "last"})
check("global ExtState deleted", (ok("get_ext_state", {"scope": "global", "section": "reaper-mcp-e2e",
                                                       "key": "last"}) or {}).get("value") is None)

# Mixer snapshots: save, change, diff, restore ------------------------------------------------
ok("save_mixer_snapshot", {"name": "e2e-a"})
ok("save_mixer_snapshot", {"name": "e2e-b"})
check("list_mixer_snapshots is sorted", (ok("list_mixer_snapshots") or {}).get("snapshots", [])[:2]
      == ["E2E-A", "E2E-B"])
ok("set_track", {"track": 0, "volume_db": -9.0, "pan": 0.5, "mute": True})
diff = ok("diff_mixer_snapshots", {"a": "e2e-a"}) or {}
check("diff_mixer_snapshots lists the fader, pan and mute change",
      {c.get("field") for c in diff.get("changes", [])} >= {"volume_db", "pan", "mute"}, diff)
restored = ok("restore_mixer_snapshot", {"name": "e2e-a"}) or {}
check("restore_mixer_snapshot restores every track", not restored.get("missing_tracks"), restored)
back = ok("get_track", {"track": 0}) or {}
check("the fader, pan and mute came back", abs(back.get("volume_db", 99) - (diff["changes"][0]["from"])) < 0.01
      and back.get("pan") == 0 and back.get("mute") is False, back)
check("nothing differs after the restore", (ok("diff_mixer_snapshots", {"a": "e2e-a"}) or {}).get("changes") == [])
# Routing and FX parameters come back too.
ok("create_track", {"name": "SnapDest"})
dest = len(all_tracks()) - 1
ok("create_track", {"name": "SnapSource"})
source = dest + 1
ok("add_fx", {"track": source, "name": "ReaComp"})
ok("set_fx_param", {"track": source, "fx": 0, "param": "Threshold", "display_value": -18})
ok("create_send", {"source": source, "destination": dest, "volume_db": -6})
ok("save_mixer_snapshot", {"name": "e2e-r"})
ok("set_fx_param", {"track": source, "fx": 0, "param": "Threshold", "display_value": -3})
ok("remove_send", {"source": source, "send_index": 0})
ok("set_track", {"track": source, "master_send": False})
fields = {c.get("field") for c in (ok("diff_mixer_snapshots", {"a": "e2e-r"}) or {}).get("changes", [])}
check("diff_mixer_snapshots lists the send, main send and parameter change",
      fields >= {"send:SnapDest", "main_send", "fx_param:VST: ReaComp (Cockos):Threshold"}, fields)
restored = ok("restore_mixer_snapshot", {"name": "e2e-r"}) or {}
sends = (ok("list_sends", {"track": source}) or {}).get("sends", [])
check("restore_mixer_snapshot brings back the send and the FX parameter",
      len(sends) == 1 and abs(sends[0].get("volume_db", 0) + 6) < 0.01
      and not (ok("diff_mixer_snapshots", {"a": "e2e-r"}) or {}).get("changes"), (restored, sends))
ok("delete_mixer_snapshot", {"name": "e2e-r"})
ok("delete_track", {"track": source})
ok("delete_track", {"track": dest})
deleted = ok("delete_mixer_snapshot", {"name": "e2e-a"}) or {}
check("delete_mixer_snapshot removes the snapshot", deleted.get("name") == "e2e-a"
      and "E2E-A" not in (ok("list_mixer_snapshots") or {}).get("snapshots", []), deleted)
ok("delete_mixer_snapshot", {"name": "e2e-b"})

# Round trip ----------------------------------------------------------------------------------
before = ok("project_snapshot") or {}
ok("save_project")
ok("open_project", {"path": rpp, "discard_unsaved": True})
after = ok("project_snapshot") or {}
check("the reopened project matches the saved one", before.get("tracks") == after.get("tracks"),
      [t.get("name") for t in after.get("tracks", [])])
notes = ok("get_project_notes") or {}
check("notes, title and author were saved with the project", notes.get("notes") == NOTES
      and notes.get("title") == "Realistic" and notes.get("author") == "reaper-mcp-rs e2e", notes)
check("the saved project does not show its notes on load", notes.get("show_on_load") is False, notes)
state = ok("get_ext_state", {"section": "reaper-mcp-e2e"}) or {}
check("project ExtState was saved with the project (keys in upper case), without the deleted key",
      state.get("values") == {"TODO": "fix the snare", "MIX": "v3"}, state)
todo = ok("get_ext_state", {"section": "reaper-mcp-e2e", "key": "todo"}) or {}
check("one project ExtState key reads back", todo.get("value") == "fix the snare", todo)

projects = ok("list_projects") or {}
tabs = projects.get("projects", projects) if isinstance(projects, dict) else projects
index = next((p.get("index") for p in tabs if (p.get("path") or "").endswith("Realistic.rpp")), None)
check("the project tab is listed", index is not None, tabs)
if index is not None:
    ok("expect_project", {"project": "Realistic"})
    ok("switch_project", {"index": 0})
    done, error = call("set_project_notes", {"notes": "stray"})
    check("a change in another project is refused", not done and "expected project" in str(error), error)
    ok("expect_project")
    ok("close_project_tab", {"index": index})
finish()
