"""End-to-end scenario: drives reaper-mcp-rs over stdio MCP against a running REAPER.

Usage: python3 -I scenario.py <reaper-mcp-rs binary> <IPC directory> <work directory>

Expects REAPER with the bridge running and an empty project (started with -new). Prints one
line per check and exits non-zero when one fails. Uses only REAPER's bundled plugins.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mcp_client import call, check, finish, ok, start  # noqa: E402

server, ipc, work = sys.argv[1:4]
tools = start(server, ipc)
check("tools are listed", len(tools) > 70, f"{len(tools)} tools")

health = ok("health") or {}
check("bridge is connected", health.get("connected") is True, health)

# Tracks.
ok("create_track", {"name": "Synth"})
ok("create_track", {"name": "Bass"})
track = ok("set_track", {"track": 1, "volume_db": -6, "pan": -0.25}) or {}
check("fader is -6 dB", abs(track.get("volume_db", 0) + 6) < 0.01, track.get("volume_db"))
names = [t["name"] for t in ok("list_tracks") or []]
check("tracks are Synth, Bass", names == ["Synth", "Bass"], names)

# Track color and recording (#18).
track = ok("set_track", {"track": 0, "color": "#ff8800", "record_arm": True, "monitor": "tape",
                         "record_mode": "midi_overdub",
                         "record_input": {"kind": "midi", "device": "all", "channel": 1}}) or {}
check("color reads back", track.get("color") == "#ff8800", track.get("color"))
check("armed with tape monitoring", track.get("record_arm") is True and track.get("monitor") == "tape", track)
check("MIDI input all devices channel 1", track.get("record_input") == {"kind": "midi", "device": "all", "channel": 1},
      track.get("record_input"))
check("record mode midi_overdub", track.get("record_mode") == "midi_overdub", track.get("record_mode"))
track = ok("set_track", {"track": 0, "color": "none", "record_arm": False,
                         "record_input": {"kind": "audio", "channel": 1, "channels": "stereo"}}) or {}
check("color removed", track.get("color") is None, track.get("color"))
check("stereo audio input 1/2", track.get("record_input") == {"kind": "audio", "channel": 1, "channels": "stereo"},
      track.get("record_input"))
inputs = ok("list_inputs") or {}
check("inputs are listed", isinstance(inputs.get("audio"), list) and isinstance(inputs.get("midi"), list), inputs)

# FX and parameters by displayed value.
ok("add_fx", {"track": 0, "name": "ReaSynth"})
ok("add_fx", {"track": 0, "name": "ReaEQ"})
gain = ok("set_fx_param", {"track": 0, "fx": 1, "param": "Gain-Low Shelf", "display_value": -6}) or {}
check("ReaEQ gain shows -6.0", gain.get("formatted") == "-6.0", gain.get("formatted"))
freq = ok("set_fx_param", {"track": 0, "fx": 1, "param": "freq-low", "display_value": 250}) or {}
check("ReaEQ frequency shows 250.0", freq.get("formatted") == "250.0", freq.get("formatted"))

# Markers, MIDI, automation, musical time.
ok("add_markers", {"markers": [
    {"name": "Intro", "position_seconds": 0},
    {"name": "Hook", "position_seconds": 2, "end_seconds": 4, "color": "#ff8800"},
]})
markers = ok("list_markers") or []
check("two markers, one region", len(markers) == 2 and any(m.get("is_region") for m in markers), markers)
# Marker navigation and action discovery (#57).
went = ok("go_to_marker", {"name": "Hook", "is_region": True}) or {}
check("go_to_marker moved the edit cursor to the Hook region", abs(went.get("cursor_seconds", -1) - 2) < 1e-6, went)
at = ok("get_markers_at", {"seconds": 3}) or {}
check("at 3 s the last marker is Intro, inside the Hook region",
      (at.get("last_marker") or {}).get("name") == "Intro" and (at.get("region") or {}).get("name") == "Hook", at)
check("at the edit cursor (2 s) the region is Hook", ((ok("get_markers_at") or {}).get("region") or {}).get("name")
      == "Hook")
ok("set_edit_cursor", {"seconds": 0})
found = (ok("search_actions", {"query": "toggle metronome"}) or {}).get("actions", [])
metronome = next((a for a in found if a.get("command_id") == 40364), {})
check("search_actions finds the metronome toggle with its state", metronome.get("state") in ("on", "off"), found[:3])
start_state = metronome.get("state")
flipped = ok("set_action_state", {"command_id": 40364, "on": start_state != "on"}) or {}
check("set_action_state switched the metronome", flipped.get("changed") is True
      and flipped.get("state") == ("off" if start_state == "on" else "on"), flipped)
again = ok("set_action_state", {"command_id": 40364, "on": start_state != "on"}) or {}
check("asking for the same state again does not run the action", again.get("changed") is False, again)
ok("set_action_state", {"command_id": 40364, "on": start_state == "on"})
check("get_action_state reads the restored state",
      (ok("get_action_state", {"command_id": 40364}) or {}).get("state") == start_state)
plain = call("set_action_state", {"command_id": 40001, "on": True})
check("an action without an on/off state is refused", plain[0] is False and "no on/off state" in str(plain[1]), plain)
ok("create_midi_item", {"track": 0, "start_seconds": 0, "end_seconds": 4})
ok("add_midi_notes", {"track": 0, "item": 0, "notes": [
    {"start_seconds": i * 0.5, "end_seconds": i * 0.5 + 0.4, "pitch": 48 + (i % 4) * 4, "velocity": 100}
    for i in range(8)
]})
notes = ok("list_midi_notes", {"track": 0, "item": 0}) or {}
check("eight notes", len(notes.get("notes", [])) == 8, len(notes.get("notes", [])))
ok("create_midi_item", {"track": 0, "start_seconds": 8, "end_seconds": 10})
pattern = ok("drum_pattern", {"track": 0, "item": 1, "start_seconds": 8,
                              "tempo_bpm": 120, "step_beats": 0.5,
                              "note_length_beats": 0.25, "rows": [
                                  {"pitch": 36, "grid": "x--x"},
                                  {"pitch": 42, "grid": "-x-x"}]}) or {}
pattern_notes = (ok("list_midi_notes", {"track": 0, "item": 1}) or {}).get("notes", [])
check("drum_pattern adds four grid hits with explicit pitches",
      pattern.get("added") == 4 and [n.get("pitch") for n in pattern_notes] == [36, 42, 36, 42],
      pattern_notes)
ok("create_midi_item", {"track": 0, "start_seconds": 12, "end_seconds": 14})
ok("drum_pattern", {"track": 0, "item": 2, "start_seconds": 12, "tempo_bpm": 120,
                    "step_beats": 0.5, "note_length_beats": 0.25, "swing": 75,
                    "rows": [{"pitch": 42, "grid": "xx"}]})
swung = (ok("list_midi_notes", {"track": 0, "item": 2}) or {}).get("notes", [])
check("drum_pattern swing delays the off-beat hit to 75% of the pair",
      len(swung) == 2 and abs(swung[1].get("start_seconds", 0) - 12.375) < 0.01, swung)
ok("create_midi_item", {"track": 0, "start_seconds": 16, "end_seconds": 18})
ok("drum_pattern", {"track": 0, "item": 3, "start_seconds": 16, "tempo_bpm": 120,
                    "step_beats": 0.5, "note_length_beats": 0.25, "groove": "shuffle",
                    "rows": [{"pitch": 42, "grid": "xxxx"}]})
shuffle = (ok("list_midi_notes", {"track": 0, "item": 3}) or {}).get("notes", [])
check("drum_pattern shuffle places off-beats at 66.7% of the pair",
      len(shuffle) == 4
      and abs(shuffle[1].get("start_seconds", 0) - 16.3335) < 0.01
      and abs(shuffle[3].get("start_seconds", 0) - 16.8335) < 0.01, shuffle)
# MIDI editing (#20).
done = ok("edit_midi", {"track": 0, "item": 0, "operation": "legato"}) or {}
legato = (ok("list_midi_notes", {"track": 0, "item": 0}) or {}).get("notes", [])
check("edit_midi legato extends seven notes to the next onset",
      done.get("edited") == 7 and len(legato) == 8
      and abs(legato[0].get("end_seconds", 0) - 0.5) < 1e-6
      and abs(legato[-1].get("end_seconds", 0) - 3.9) < 1e-6, done)
ok("set_midi_notes", {"track": 0, "item": 0, "notes": [{"index": 0, "velocity": 127}]})
first = ((ok("list_midi_notes", {"track": 0, "item": 0}) or {}).get("notes") or [{}])[0]
check("note velocity changed", first.get("velocity") == 127, first)
scaled = ok("edit_midi", {"track": 0, "item": 0, "operation": "scale_velocity", "percent": 50}) or {}
vel = [n.get("velocity") for n in (ok("list_midi_notes", {"track": 0, "item": 0}) or {}).get("notes", [])]
check("edit_midi scale_velocity halves velocities", scaled.get("edited") == 8 and vel[0] == 64 and vel[1] == 50, vel)
ramped = ok("edit_midi", {"track": 0, "item": 0, "operation": "ramp_velocity",
                          "from_velocity": 20, "to_velocity": 100}) or {}
vel = [n.get("velocity") for n in (ok("list_midi_notes", {"track": 0, "item": 0}) or {}).get("notes", [])]
check("edit_midi ramp_velocity runs from first to last onset", vel[0] == 20 and vel[-1] == 100 and vel == sorted(vel), vel)
ok("create_midi_item", {"track": 0, "start_seconds": 40, "end_seconds": 44})
last = len(ok("list_items", {"track": 0}) or []) - 1
ok("add_midi_notes", {"track": 0, "item": last, "notes": [
    {"start_seconds": 40, "end_seconds": 42, "pitch": 48}, {"start_seconds": 41, "end_seconds": 43, "pitch": 48}]})
trimmed = ok("edit_midi", {"track": 0, "item": last, "operation": "remove_overlaps"}) or {}
over = (ok("list_midi_notes", {"track": 0, "item": last}) or {}).get("notes", [])
check("edit_midi remove_overlaps ends the first note at the next same-pitch onset",
      trimmed.get("edited") == 1 and len(over) == 2 and abs(over[0].get("end_seconds", 0) - 41) < 1e-6, over)
ok("add_midi_events", {"track": 0, "item": 0, "events": [
    {"kind": "cc", "time_seconds": 0, "controller": 1, "value": 100, "shape": "linear"},
    {"kind": "pitch_bend", "time_seconds": 1, "value": 4096},
    {"kind": "program", "time_seconds": 0, "program": 5},
    {"kind": "lyric", "time_seconds": 0.5, "text": "la"},
    {"kind": "sysex", "time_seconds": 0, "data": "7E 7F 09 01"}]})
events = (ok("list_midi_events", {"track": 0, "item": 0}) or {}).get("events", [])
by_kind = {e.get("kind"): e for e in events}
check("CC with linear shape", by_kind.get("cc", {}).get("shape") == "linear" and by_kind["cc"].get("value") == 100,
      by_kind.get("cc"))
check("pitch bend 4096", by_kind.get("pitch_bend", {}).get("value") == 4096, by_kind.get("pitch_bend"))
check("program 5", by_kind.get("program", {}).get("program") == 5, by_kind.get("program"))
check("lyric la", by_kind.get("lyric", {}).get("text") == "la", by_kind.get("lyric"))
check("sysex bytes", by_kind.get("sysex", {}).get("data") == "7E 7F 09 01", by_kind.get("sysex"))
ok("add_midi_notes", {"track": 0, "item": 0, "notes": [{"start_seconds": 0.3, "end_seconds": 0.45, "pitch": 90}]})
ok("quantize_midi", {"track": 0, "item": 0, "grid": "1/8", "pitch": 90})
late = [n for n in (ok("list_midi_notes", {"track": 0, "item": 0, "pitch": 90}) or {}).get("notes", [])]
check("quantized to 0.25 s", bool(late) and abs(late[0]["start_seconds"] - 0.25) < 1e-6, late)
deleted = ok("delete_midi_notes", {"track": 0, "item": 0, "pitch": 90}) or {}
check("extra note deleted", deleted.get("deleted") == 1 and deleted.get("note_count") == 8, deleted)
deleted = ok("delete_midi_events", {"track": 0, "item": 0, "all": True}) or {}
check("all events deleted", deleted.get("deleted") == 5, deleted)
# Transpose all notes, then snap an added chromatic note to C major.
done = ok("transpose_midi", {"track": 0, "item": 0, "semitones": 2}) or {}
transposed = (ok("list_midi_notes", {"track": 0, "item": 0}) or {}).get("notes", [])
check("transpose_midi shifts eight notes", done.get("transposed") == 8 and transposed[0].get("pitch") == 50, done)
ok("transpose_midi", {"track": 0, "item": 0, "semitones": -2})
tab = "e|-----5b7-|\nB|---------|\nG|---------|\nD|---------|\nA|---------|\nE|-0-------|"
imported = ok("import_tab", {"track": 0, "text": tab, "bpm": 120, "start_seconds": 40}) or {}
check("import_tab writes the tab's notes", imported.get("notes") == 2, imported)
tab_at = {"track": 0, "item": imported.get("item", 0)}
tab_notes = str(ok("list_midi_notes", tab_at))
tab_events = str(ok("list_midi_events", tab_at))
check("import_tab keeps string and fret as text and writes the bend",
      "s6 f0" in tab_events and "s1 f5" in tab_events and "pitch_bend" in tab_events
      and "40" in tab_notes and "69" in tab_notes, (tab_notes, tab_events))
chords = call("chord_progression", {"track": 0, "chords": ["C", "Hm7"], "bpm": 120})
check("chord_progression rejects a bad chord", chords[0] is False and "Hm7" in str(chords[1]), chords)
chords = ok("chord_progression", {"track": 0, "chords": ["C", "Am7", "F/C"], "bpm": 120, "start_seconds": 20}) or {}
check("chord_progression writes eleven notes", chords.get("notes") == 11, chords)
chord_notes = (ok("list_midi_notes", {"track": 0, "item": chords.get("item", 1)}) or {}).get("notes", [])
check("chord_progression notes are in the new item", len(chord_notes) == 11, len(chord_notes))
ok("add_midi_notes", {"track": 0, "item": 0, "notes": [{"start_seconds": 3.8, "end_seconds": 4, "pitch": 61}]})
done = ok("snap_midi_to_scale", {"track": 0, "item": 0, "root": 0, "scale": "major"}) or {}
snapped = (ok("list_midi_notes", {"track": 0, "item": 0, "pitch": 60}) or {}).get("notes", [])
check("snap_midi_to_scale puts C-sharp on lower C", done.get("snapped") == 9 and bool(snapped), done)
ok("delete_midi_notes", {"track": 0, "item": 0, "pitch": 60, "start_seconds": 3.8})
# Humanize (#56): within the ranges, the same seed gives the same notes, and undo restores them.
straight = (ok("list_midi_notes", {"track": 0, "item": 0}) or {}).get("notes", [])
HUMANIZE = {"track": 0, "item": 0, "timing_ms": 15, "length_percent": 10, "velocity": 12, "seed": 5}
done = ok("humanize_midi", HUMANIZE) or {}
loose = (ok("list_midi_notes", {"track": 0, "item": 0}) or {}).get("notes", [])
check("humanize_midi changed eight notes with seed 5", done.get("humanized") == 8 and done.get("seed") == 5, done)
pairs = list(zip(sorted(straight, key=lambda n: n["pitch"] * 100 + n["start_seconds"]),
                 sorted(loose, key=lambda n: n["pitch"] * 100 + n["start_seconds"])))
check("starts moved by at most 15 ms and velocities by at most 12, some of them",
      len(pairs) == 8 and all(abs(b["start_seconds"] - a["start_seconds"]) <= 0.0155
                              and abs(b["velocity"] - a["velocity"]) <= 12 for a, b in pairs)
      and any(abs(b["start_seconds"] - a["start_seconds"]) > 0.001 for a, b in pairs), pairs)
ok("undo")
check("undo restored the straight notes",
      (ok("list_midi_notes", {"track": 0, "item": 0}) or {}).get("notes", []) == straight)
ok("humanize_midi", HUMANIZE)
check("the same seed humanized the notes the same way",
      (ok("list_midi_notes", {"track": 0, "item": 0}) or {}).get("notes", []) == loose)
ok("undo")

ok("set_envelope_points", {"track": 1, "envelope": "Volume", "points": [
    {"time": 0, "value_db": -12}, {"time": 4, "value_db": 0},
]})
ok("move_items", {"tracks": [0], "value": 0.5, "unit": "bar"})
items = ok("list_items", {"track": 0}) or []
check("item moved to bar 1 beat 3", bool(items) and items[0].get("position_bbt") == "1.3.00", items[:1])
ok("move_items", {"tracks": [0], "value": -0.5, "unit": "bar"})
ok("project_snapshot")

# Render and analyse.
render = ok("render_project", {"directory": work, "name": "e2e-mix", "format": "float32"}) or {}
check("render wrote the file", not render.get("warnings"), render.get("warnings"))
mix = os.path.join(work, "e2e-mix.wav")
analysis = ok("analyze_audio", {"path": mix}) if os.path.exists(mix) else None
if analysis:
    check("the render is not silent", analysis["peak_dbfs"] > -40, analysis["peak_dbfs"])

# Items: split, fades, rate and pitch, takes, stretch and take markers (#17), on the rendered file.
if os.path.exists(mix):
    ok("insert_media", {"track": 1, "path": mix, "position": 0})
    split = ok("split_items", {"tracks": [1], "seconds": 1.0}) or {}
    check("split cut one item", split.get("split") == 1, split)
    items = ok("list_items", {"track": 1}) or []
    check("two items after the split", len(items) == 2 and abs(items[1]["position"] - 1.0) < 1e-6, items)
    check("the right part plays on in the source", abs((items[1].get("start_offset") or 0) - 1.0) < 1e-6, items[1:])
    item = ok("set_item", {"track": 1, "item": 0, "fade_in": 0.1, "fade_out": 0.2, "fade_in_shape": "fast_start",
                           "play_rate": 1.5, "preserve_pitch": True, "pitch": 2}) or {}
    check("fades read back", abs(item.get("fade_in", 0) - 0.1) < 1e-6 and abs(item.get("fade_out", 0) - 0.2) < 1e-6, item)
    check("fade shape reads back", item.get("fade_in_shape") == "fast_start", item.get("fade_in_shape"))
    check("rate and pitch read back", item.get("play_rate") == 1.5 and item.get("pitch") == 2
          and item.get("preserve_pitch") is True, item)
    takes = ok("add_take", {"track": 1, "item": 1, "path": mix}) or []
    check("second take added, first stays active", len(takes) == 2 and takes[0].get("active") is True, takes)
    takes = ok("set_active_take", {"track": 1, "item": 1, "take": 1}) or []
    check("second take is active", len(takes) == 2 and takes[1].get("active") is True, takes)
    stretch = ok("set_stretch_markers", {"track": 1, "item": 1, "markers": [
        {"position": 0.0}, {"position": 0.5, "source_position": 0.6}, {"position": 1.0}]}) or []
    check("three stretch markers", len(stretch) == 3, stretch)
    check("stretch markers read back", ok("list_stretch_markers", {"track": 1, "item": 1}) == stretch)
    marks = ok("set_take_markers", {"track": 1, "item": 1, "markers": [
        {"source_position": 0.25, "name": "Hit", "color": "#00ff00"}]}) or []
    check("take marker named Hit", len(marks) == 1 and marks[0].get("name") == "Hit", marks)
    check("take markers read back", ok("list_take_markers", {"track": 1, "item": 1}) == marks)

# Take envelopes, automation items, deleting an envelope (#21).
if os.path.exists(mix):
    result = ok("set_take_envelope_points", {"track": 1, "item": 0, "envelope": "Volume", "points": [
        {"time": 0, "value_db": -12}, {"time": 0.5, "value_db": 0}]}) or {}
    check("take volume envelope has 2 points", result.get("points") == 2, result)
    ok("set_take_envelope_points", {"track": 1, "item": 0, "envelope": "Pitch", "points": [{"time": 0.2, "value": 3}]})
    names = [e.get("name") for e in ok("list_take_envelopes", {"track": 1, "item": 0}) or []]
    check("take envelopes Volume and Pitch", "Volume" in names and "Pitch" in names, names)
autos = ok("insert_automation_item", {"track": 1, "envelope": "Volume", "position": 1, "length": 1}) or []
check("one automation item", len(autos) == 1 and abs(autos[0].get("position", 0) - 1) < 1e-6, autos)
pool = autos[0].get("pool_id") if autos else None
autos = ok("insert_automation_item", {"track": 1, "envelope": "Volume", "position": 3, "length": 1,
                                      "pool_id": pool}) or []
check("second instance of the same pool", len(autos) == 2 and autos[1].get("pool_id") == pool, autos)
autos = ok("set_automation_item", {"track": 1, "envelope": "Volume", "index": 0, "loop": True, "length": 1.5}) or []
check("automation item looped and longer", bool(autos) and autos[0].get("loop") is True
      and abs(autos[0].get("length", 0) - 1.5) < 1e-6, autos)
autos = ok("delete_automation_item", {"track": 1, "envelope": "Volume", "index": 0}) or []
check("one automation item left at 3 s", len(autos) == 1 and abs(autos[0].get("position", 0) - 3) < 1e-6, autos)
check("automation items read back", ok("list_automation_items", {"track": 1, "envelope": "Volume"}) == autos)
ok("delete_envelope", {"track": 1, "envelope": "Volume"})
names = [e.get("name") for e in (ok("list_track_envelopes", {"track": 1}) or {}).get("envelopes", [])]
check("track volume envelope deleted", "Volume" not in names, names)

# Automation mode, groups and selection (#22).
track = ok("set_track", {"track": 1, "automation_mode": "latch"}) or {}
check("track automation mode latch", track.get("automation_mode") == "latch", track.get("automation_mode"))
ok("set_track", {"track": 1, "automation_mode": "trim_read"})
result = ok("set_global_automation_override", {"mode": "bypass"}) or {}
check("global override bypass", result.get("global_automation_override") == "bypass", result)
ok("set_global_automation_override", {"mode": "none"})
ok("set_track_group", {"track": 0, "group": 3, "params": ["volume", "mute"], "role": "lead"})
groups = (ok("set_track_group", {"track": 1, "group": 3, "params": ["volume", "mute"], "role": "follow"}) or {})
check("track 2 follows group 3 volume and mute", groups.get("groups") == [{"group": 3, "lead": [], "follow": ["mute", "volume"]}],
      groups)
lead = ok("get_track_groups", {"track": 0}) or {}
check("track 1 leads group 3", lead.get("groups") == [{"group": 3, "lead": ["mute", "volume"], "follow": []}], lead)
ok("select_tracks", {"tracks": [0, 1]})
selection = ok("select_items", {"items": [{"track": 0, "item": 0}]}) or {}
check("tracks 0, 1 and one item selected", selection.get("tracks") == [0, 1]
      and selection.get("items") == [{"track": 0, "item": 0}], selection)
ok("select_tracks", {"tracks": []})
ok("select_items", {"items": []})

# Hardware outputs (#23).
output = ok("create_hardware_output", {"track": 0, "output_channel": 1, "volume_db": -6}) or {}
check("hardware output on channel 1 at -6 dB", output.get("output_channel") == 1
      and abs(output.get("volume_db", 0) + 6) < 0.01, output)
output = ok("set_hardware_output", {"track": 0, "index": 0, "mono": True, "mode": 1}) or {}
check("hardware output mono, pre-FX", output.get("mono") is True and output.get("mode") == 1, output)
sends = (ok("list_sends", {"track": 0}) or {}).get("sends", [])
check("hardware output is not a send", sends == [], sends)
check("outputs are listed", isinstance(ok("list_outputs"), list))
check("hardware output removed", ok("remove_hardware_output", {"track": 0, "index": 0}) == [])

# FX containers, modulation and links (#25), on the Bass track.
ok("add_fx", {"track": 1, "name": "ReaComp"})
ok("add_fx", {"track": 1, "name": "ReaEQ"})
container = ok("create_fx_container", {"track": 1, "name": "Parallel"}) or {}
check("container created", container.get("is_container") is True, container)
ok("move_fx_to_container", {"track": 1, "fx": 0, "container": container.get("address", 2)})
tree = ok("move_fx_to_container", {"track": 1, "fx": 0, "container": 1, "position": 0}) or {}
top = tree.get("fx", [])
children = top[0].get("children", []) if top else []
check("container holds ReaEQ then ReaComp", len(top) == 1 and [c.get("name", "").split(":")[-1].strip()
      for c in children] == ["ReaEQ (Cockos)", "ReaComp (Cockos)"], tree)
if len(children) == 2:
    eq, comp = children[0]["address"], children[1]["address"]
    gain = ok("set_fx_param", {"track": 1, "fx": eq, "param": "Gain-Low Shelf", "display_value": -6}) or {}
    check("parameter inside the container set by display value", gain.get("formatted") == "-6.0", gain)
    mod = ok("set_param_modulation", {"track": 1, "fx": comp, "param": 0, "baseline": 0.3,
                                      "lfo": {"active": True, "shape": "triangle", "speed": 2, "strength": 0.4}}) or {}
    check("LFO on the compressor threshold", mod.get("active") is True and mod.get("lfo", {}).get("shape") == "triangle"
          and abs(mod.get("lfo", {}).get("speed", 0) - 2) < 1e-6, mod)
    link = ok("set_param_link", {"track": 1, "fx": eq, "param": "Gain-Low Shelf", "source_fx": comp,
                                 "source_param": 0, "scale": -1}) or {}
    check("EQ gain linked to the compressor", link.get("link", {}).get("active") is True
          and link.get("link", {}).get("source_param") == 0, link)

# Nested containers (#55): Inner inside Parallel, ReaComp moved into it, used there and moved out.
def short(node):
    return node.get("name", "").split(":")[-1].strip()


inner = ok("create_fx_container", {"track": 1, "name": "Inner", "container": 0}) or {}
check("a container created inside Parallel", inner.get("is_container") is True and short(inner) == "Inner", inner)
parallel = ((ok("list_fx_tree", {"track": 1}) or {}).get("fx") or [{}])[0]
level = parallel.get("children", [])
check("Parallel holds ReaEQ, ReaComp and Inner", [short(c) for c in level] == ["ReaEQ (Cockos)", "ReaComp (Cockos)",
                                                                                "Inner"], parallel)
if len(level) == 3:
    tree = ok("move_fx_to_container", {"track": 1, "fx": level[1]["address"], "container": level[2]["address"]}) or {}
    level = ((tree.get("fx") or [{}])[0]).get("children", [])
    deep = level[1].get("children", []) if len(level) == 2 else []
    check("ReaComp moved two levels down, into Inner", [short(c) for c in level] == ["ReaEQ (Cockos)", "Inner"]
          and [short(c) for c in deep] == ["ReaComp (Cockos)"], tree)
    if deep:
        threshold = ok("set_fx_param", {"track": 1, "fx": deep[0]["address"], "param": "Threshold",
                                        "display_value": -20}) or {}
        check("a parameter two levels down set by display value", "-20" in str(threshold.get("formatted")), threshold)
        tree = ok("move_fx_out_of_container", {"track": 1, "fx": deep[0]["address"], "position": 0}) or {}
        top = tree.get("fx", [])
        check("ReaComp moved out to the top of the chain", [short(c) for c in top] == ["ReaComp (Cockos)", "Parallel"]
              and [short(c) for c in top[1].get("children", [])] == ["ReaEQ (Cockos)", "Inner"]
              and top[1]["children"][1].get("children") == [], tree)

# Transport, cursor, ranges and undo (#16).
state = ok("get_transport") or {}
check("transport is stopped", state.get("state") == "stopped", state.get("state"))
meters = ok("get_track_meters", {"tracks": [-1]}) or {}
check("meters say they are idle when stopped", meters.get("playing") is False and "note" in meters, meters)
ok("transport", {"action": "play"})
meters = ok("get_track_meters", {"tracks": [-1], "reset_hold": True}) or {}
master = (meters.get("tracks") or [{}])[0]
check("meters read the master while playing", meters.get("playing") is True and master.get("track") == -1
      and isinstance(master.get("peak_db"), (int, float)) and isinstance(master.get("hold_db"), (int, float)), meters)
ok("transport", {"action": "stop"})
state = ok("set_edit_cursor", {"bar": 2, "beat": 3}) or {}
check("edit cursor at bar 2 beat 3", state.get("edit_cursor_bbt") == "2.3.00", state.get("edit_cursor_bbt"))
state = ok("set_time_selection", {"loop": True, "start_bar": 1, "end_bar": 3}) or {}
loop = state.get("loop") or {}
check("loop is bars 1 to 3", loop.get("start_bbt") == "1.1.00" and loop.get("end_bbt") == "3.1.00", loop)
state = ok("set_time_selection", {"clear": True}) or {}
check("time selection cleared", state.get("time_selection") is None, state)
state = ok("transport", {"repeat": True}) or {}
check("repeat is on", state.get("repeat") is True, state.get("repeat"))
ok("rename_track", {"index": 1, "name": "Renamed"})
undone = ok("undo") or {}
check("undo names the step", undone.get("undone") == ["MCP: rename track"], undone)
names = [t["name"] for t in ok("list_tracks") or []]
check("undo restored the track name", names[1:2] == ["Bass"], names)
ok("redo")
names = [t["name"] for t in ok("list_tracks") or []]
check("redo applied it again", names[1:2] == ["Renamed"], names)
ok("undo")

# Single markers and time signature changes (#19).
markers = ok("list_markers") or []
hook = next((m for m in markers if m.get("name") == "Hook"), {})
intro = next((m for m in markers if m.get("name") == "Intro"), {})
markers = ok("set_marker", {"number": hook.get("number"), "is_region": True, "name": "Chorus",
                            "end_seconds": 6, "color": "#0000ff"}) or []
chorus = next((m for m in markers if m.get("name") == "Chorus"), {})
check("region renamed and extended", chorus.get("is_region") is True and chorus.get("region_end") == 6, chorus)
markers = ok("delete_marker", {"number": intro.get("number"), "is_region": False}) or []
check("Intro deleted, Chorus kept", [m.get("name") for m in markers] == ["Chorus"], markers)
ok("set_tempo_map", {"markers": [{"quarter_notes": 0, "bpm": 120, "numerator": 4, "denominator": 4},
                                 {"quarter_notes": 16, "bpm": 90, "numerator": 6, "denominator": 8}]})
tempo = (ok("get_tempo_map") or {}).get("markers", [])
check("tempo map has the 6/8 change at bar 5", len(tempo) == 2 and tempo[1].get("numerator") == 6
      and tempo[1].get("denominator") == 8 and tempo[1].get("time_bbt") == "5.1.00", tempo)
grid = ok("get_grid", {"bar": 6}) or {}
check("bar 6 is in 6/8 at 90 BPM", grid.get("time_signature") == {"numerator": 6, "denominator": 8}
      and abs(grid.get("tempo_bpm", 0) - 90) < 1e-6, grid)
ok("set_tempo_map", {"markers": [{"quarter_notes": 0, "bpm": 120, "numerator": 4, "denominator": 4}]})

# Region render matrix and rendering by regions (#24).
ok("add_markers", {"markers": [{"name": "Outro", "position_seconds": 6, "end_seconds": 8}]})
regions = (ok("get_region_render_matrix") or {}).get("regions", [])
chorus_number = next((r["number"] for r in regions if r.get("name") == "Chorus"), None)
matrix = ok("set_region_render_matrix", {"region": chorus_number, "tracks": [0, -1]}) or {}
row = next((r for r in matrix.get("regions", []) if r.get("number") == chorus_number), {})
check("Chorus renders Synth and the master", [t.get("track") for t in row.get("tracks", [])] == [-1, 0]
      or [t.get("track") for t in row.get("tracks", [])] == [0, -1], row)
regions_dir = os.path.join(work, "regions")
os.makedirs(regions_dir, exist_ok=True)
result = ok("render_regions", {"directory": regions_dir, "format": "float32"}) or {}
names = sorted(os.path.basename(f["path"]) for f in result.get("files", []))
check("one file per region", names == ["Chorus.wav", "Outro.wav"], result)
# Nothing plays in the Outro region (6-8 s), and render safety (#122) says so.
silent = result.get("warnings") or []
check("only the empty Outro region is reported silent", len(silent) == 1 and "Outro" in silent[0]
      and "silent" in silent[0], silent)
result = ok("render_regions", {"directory": regions_dir, "use_matrix": True}) or {}
check("matrix render wrote its files", bool(result.get("files")) and not result.get("warnings"), result)
check("old region files replaced, not numbered", not os.path.exists(os.path.join(regions_dir, "Chorus-001.wav")),
      sorted(os.listdir(regions_dir)))

# Saving a copy and errors.
copy = os.path.join(work, "e2e-copy.rpp")
saved = ok("save_project", {"path": copy}) or {}
check("save_project reports the copy", saved.get("path") == copy and os.path.exists(copy), saved)
# Save as: the saved file becomes the open project and a plain save writes to it.
as_path = os.path.join(work, "e2e-save-as.rpp")
switched = ok("save_project", {"path": as_path, "switch": True}) or {}
check("save as switches the open project", os.path.normcase(switched.get("project_path", "")) == os.path.normcase(as_path), switched)
again = ok("save_project") or {}
check("a plain save after save as writes the new file", os.path.normcase(again.get("path", "")) == os.path.normcase(as_path), again)
success, message = call("rename_track", {"index": 9, "name": "x"})
check("bad index fails with a clean message",
      not success and message.endswith("failed: track index is out of range"), message)

# Drum map discovery (#162): ReaSynDr names its four drums (the note map of REAPER's own instrument;
# a track state chunk cannot seed names: REAPER drops a MIDINOTENAMES block from it).
ok("create_track", {"name": "Drum Map"})
drums = 2
ok("add_fx", {"track": drums, "name": "ReaSynDr"})
drum_map = ok("discover_drum_map", {"track": drums}) or {}
named = [(n.get("pitch"), n.get("name"), n.get("channel")) for n in drum_map.get("notes", [])]
check("discover_drum_map reads the names ReaSynDr exposes for all channels",
      drum_map.get("count") == len(named) > 0
      and named[:4] == [(0, "Kick", -1), (1, "Snare", -1), (2, "Blip", -1), (3, "Tick", -1)], drum_map)

# A new envelope leaves the fader and pan alone (#236).
count = len(ok("list_tracks") or [])
ok("create_track", {"name": "Fader"})
ok("set_track", {"track": count, "volume_db": -7, "pan": 0.3})
for name, point in (("Volume", {"time": 0, "value_db": -3}), ("Pan", {"time": 0, "value": -0.5})):
    result = ok("set_envelope_points", {"track": count, "envelope": name, "points": [point]}) or {}
    check(f"{name}: the result says the fader stayed at -7 dB",
          abs((result.get("fader_db_before") or 0) + 7) < 0.01 and abs((result.get("fader_db_after") or 0) + 7) < 0.01, result)
    track = (ok("list_tracks") or [])[count]
    check(f"{name} envelope created: the fader is still -7 dB", abs(track.get("volume_db", 0) + 7) < 0.01, track.get("volume_db"))
    check(f"{name} envelope created: the pan is still 0.3", abs(track.get("pan", 0) - 0.3) < 0.001, track.get("pan"))
# Undoing the call that created an envelope takes the envelope away and leaves the fader.
ok("delete_envelope", {"track": count, "envelope": "Volume"})
ok("set_envelope_points", {"track": count, "envelope": "Volume", "points": [{"time": 0, "value_db": -3}]})
ok("undo")
names = [e.get("name") for e in (ok("list_track_envelopes", {"track": count}) or {}).get("envelopes", [])]
track = (ok("list_tracks") or [])[count]
check("one undo removes the new envelope and keeps the fader",
      "Volume" not in names and abs(track.get("volume_db", 0) + 7) < 0.01, (names, track.get("volume_db")))
ok("delete_track", {"track": count})

# Points read and written back leave the envelope the same (#239).
count = len(ok("list_tracks") or [])
ok("create_track", {"name": "Points"})
ok("insert_media", {"track": count, "path": mix, "position": 0})


def same(a, b):
    """Equal point lists, allowing for float noise in the dB conversion."""
    return len(a) == len(b) and all(
        p.keys() == q.keys() and all(abs(p[k] - q[k]) < 1e-6 for k in p) for p, q in zip(a, b))


for label, target in (("volume", {"track": count, "envelope": "Volume"}),
                      ("pan", {"track": count, "envelope": "Pan"}),
                      ("take volume", {"track": count, "item": 0, "envelope": "Volume"})):
    key = "value" if label == "pan" else "value_db"
    low = -0.5 if label == "pan" else -12
    high = 0.5 if label == "pan" else -1.5
    ok("set_envelope_points", {**target, "points": [
        {"time": 0, key: low}, {"time": 0.5, key: high, "shape": 5, "tension": -0.6},
        {"time": 1, key: low, "shape": 1}, {"time": 1, key: high, "shape": 2}, {"time": 2, key: low}]})
    before = ok("get_envelope_points", target) or {}
    points = before.get("points", [])
    check(f"{label}: five points are read with shape and tension",
          len(points) == 5 and points[1].get("shape") == 5 and abs(points[1].get("tension", 0) + 0.6) < 1e-6
          and abs(points[1].get(key, 0) - high) < 1e-6, before)
    ok("set_envelope_points", before)
    after = ok("get_envelope_points", target) or {}
    check(f"{label}: writing the result back changes nothing", same(points, after.get("points", [])), (before, after))
    page = ok("get_envelope_points", {**target, "limit": 2, "offset": 1}) or {}
    ok("set_envelope_points", page)
    after = ok("get_envelope_points", target) or {}
    check(f"{label}: writing a page back changes nothing", same(points, after.get("points", [])), (page, after))
    part = ok("get_envelope_points", {**target, "start": 0.5, "end": 1}) or {}
    check(f"{label}: a time range includes both ends", part.get("total") == 3, part)
    ok("set_envelope_points", {**target, "start": 0.5, "end": 1, "points": [{"time": 0.75, key: high}]})
    after = ok("get_envelope_points", target) or {}
    check(f"{label}: replacing a range keeps the rest",
          [p.get("time") for p in after.get("points", [])] == [0, 0.75, 2], after)
# Times are sent with 14 digits; writing a page or a range back must not duplicate its first point.
target = {"track": count, "envelope": "Pan"}
ok("set_envelope_points", {**target, "points": [{"time": n * 15 / 174, "value": 0.5} for n in (0, 2, 4, 7, 9, 11)]})  # REAPER keeps a point at 0
ok("set_envelope_points", ok("get_envelope_points", {**target, "limit": 2, "offset": 2}) or {})
times = [p.get("time") for p in (ok("get_envelope_points", target) or {}).get("points", [])]
check("writing a later page with long times back duplicates nothing", len(times) == 6, times)
part = ok("get_envelope_points", {**target, "start": times[1] if len(times) > 1 else 0}) or {}
ok("set_envelope_points", part)
after = (ok("get_envelope_points", target) or {}).get("points", [])
check("a range that starts at a long time as read replaces its first point", part.get("total") == 5 and len(after) == 6,
      (part, after))
ok("delete_track", {"track": count})

finish()
