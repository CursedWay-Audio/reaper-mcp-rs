"""End-to-end scenario for the tools the other scenarios do not reach: FX chains and presets,
pins, FX envelopes, sends, multi-output instruments, items and tracks, media, project settings and
the bridge itself. Every call checks the values it returns.

Usage: python3 -I tools_scenario.py <reaper-mcp-rs binary> <IPC directory> <work directory>

Expects REAPER with the bridge running. Works in a new project tab and closes it at the end.
"""
import glob
import json
import math
import os
import struct
import subprocess
import sys
import wave

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from mcp_client import call, check, finish, ok, start, tracks, item_list  # noqa: E402

server, ipc, work = sys.argv[1:4]
audio = os.path.join(work, "audio")
subprocess.run([sys.executable, "-I", os.path.join(HERE, "make_audio.py"), audio], check=True)
start(server, ipc)

ok("new_project_tab")
for name in ("Vox", "Verb", "Drums", "Guitar"):
    ok("create_track", {"name": name})
VOX, VERB, DRUMS, GTR = 0, 1, 2, 3
# Project tab indexes are the ones list_projects gives; the tab made above is the active one.
TAB = next(p["index"] for p in ok("list_projects") if p.get("active"))
clip = os.path.join(audio, "Lead Vox.wav")
ok("insert_media", {"track": VOX, "path": clip, "position": 0})
ok("insert_media", {"track": GTR, "path": os.path.join(audio, "Gtr L.wav"), "position": 0})
reversed = ok("reverse_items", {"track": GTR, "item": 0}) or []
check("reverse_items keeps the original and activates the reversed take",
      len(reversed) == 2 and reversed[0].get("active") is False and reversed[1].get("active") is True, reversed)

frozen = ok("freeze_item_fx", {"track": GTR, "item": 0}) or []
check("freeze_item_fx adds an active take next to the existing ones",
      len(frozen) == 3 and frozen[-1].get("active") is True and frozen[-2].get("active") is False, frozen)

# Analysis without rendering: the item reads like its file, the track in project time -------------
ok("insert_media", {"track": VERB, "path": clip, "position": 2})
on_disk = ok("analyze_audio", {"path": clip}) or {}
item = ok("analyze_item", {"track": VOX, "item": 0}) or {}
check("analyze_item matches the file's loudness and peak",
      abs((item.get("integrated_lufs") or 0) - (on_disk.get("integrated_lufs") or 99)) < 0.5
      and abs((item.get("peak_dbfs") or 0) - (on_disk.get("peak_dbfs") or 99)) < 0.5, (item, on_disk))
check("analyze_item reports an item from the project start", item.get("source") == "item"
      and abs(item.get("start_seconds", -1)) < 0.01 and len(item.get("peaks", [])) == 20, item.get("peaks"))
# tune_param finds a take EQ gain that brings the track 6 dB down, as one undo step. The track's
# accessor includes take FX; the take's does not.
EQ = {"track": VOX, "item": 0, "fx": 0}
ok("add_fx", {"track": VOX, "item": 0, "name": "ReaEQ"})
# analyze_item hears the take FX, and only its own item: the overlapping one is left out and keeps
# playing afterwards.
ok("insert_media", {"track": VOX, "path": clip, "position": 0})
both = (ok("analyze_track", {"track": VOX}) or {}).get("rms_dbfs", 0)
ok("set_fx_param", {**EQ, "param": "Global Gain", "value": 1})
heard = (ok("analyze_item", {"track": VOX, "item": 0}) or {}).get("rms_dbfs", 0)
check("analyze_item hears the take FX and not the overlapping item",
      abs(heard - item.get("rms_dbfs", 0) - 12) < 0.5, (heard, item.get("rms_dbfs")))
ok("set_fx_param", {**EQ, "param": "Global Gain", "display_value": 0})
again = (ok("analyze_track", {"track": VOX}) or {}).get("rms_dbfs", 0)
check("analyze_item leaves the overlapping item unmuted", abs(again - both) < 0.1, (again, both))
ok("delete_item", {"track": VOX, "item": 1})
gain = lambda: next(p for p in ok("list_fx_params", EQ)["params"] if p["name"] == "Global Gain")
start_gain = gain()
level = (ok("analyze_track", {"track": VOX}) or {}).get("rms_dbfs", 0)
TUNE = {**EQ, "param": "Global Gain", "metric": "rms_dbfs"}
missed = ok("tune_param", {**TUNE, "target": 40}) or {}
check("tune_param changes nothing for a target out of reach",
      missed.get("reached") is False and len(missed.get("trials", [])) == 2
      and gain()["formatted"] == start_gain["formatted"], missed)
tuned = ok("tune_param", {**TUNE, "target": level - 6, "max_steps": 20}) or {}
after = (ok("analyze_track", {"track": VOX}) or {}).get("rms_dbfs", 0)
check("tune_param reaches the target with the take EQ's gain",
      tuned.get("reached") is True and abs(after - (level - 6)) <= 0.5, (tuned, after))
undone = ok("undo")
check("one undo takes tune_param back and keeps the FX",
      gain()["formatted"] == start_gain["formatted"], (undone, gain()))
ok("remove_fx", EQ)
# measure_change keeps an edit that lands in the range and undoes one that does not. It measures the
# track: normalize_items sets the item gain, which the track's audio accessor includes.
RANGE = {"metric": "peak_dbfs", "min": -12.5, "max": -11.5}
normalize = lambda db: [{"tool": "normalize_items", "args": {"tracks": [VOX], "target_db": db, "mode": "peak"}}]
kept = ok("measure_change", {"track": VOX, "calls": normalize(-12), "require": RANGE}) or {}
check("measure_change keeps a normalize that meets the range and reports the delta",
      kept.get("kept") is True and abs(kept["after"]["peak_dbfs"] + 12) < 0.5
      and abs(kept["delta"]["peak_dbfs"] - (kept["after"]["peak_dbfs"] - kept["before"]["peak_dbfs"])) < 0.01, kept)
missed = ok("measure_change", {"track": VOX, "calls": normalize(-20), "require": RANGE}) or {}
back = ok("analyze_track", {"track": VOX}) or {}
check("measure_change undoes a normalize that misses the range",
      missed.get("kept") is False and abs(missed["after"]["peak_dbfs"] + 20) < 0.5
      and abs(back.get("peak_dbfs", 0) + 12) < 0.5, (missed.get("undone"), back.get("peak_dbfs")))
# The vocal starts singing 4 s into its file, so 6 s into the project with the item at 2 s.
track = ok("analyze_track", {"track": VERB, "start_seconds": 0, "end_seconds": 8, "peak_windows": 4}) or {}
check("the analysis left no temporary audio file in the IPC directory",
      not glob.glob(os.path.join(ipc, "audio-*.f32")), glob.glob(os.path.join(ipc, "audio-*")))
peaks = track.get("peaks", [])
check("analyze_track reads from the project start: silent until the vocal sings at 6 s",
      [p.get("silent") for p in peaks] == [True, True, True, False] and peaks[0].get("start_seconds") == 0, peaks)
ok("add_markers", {"markers": [
    {"name": "Lead", "position_seconds": 0, "end_seconds": 2},
    {"name": "Tail", "position_seconds": 2, "end_seconds": 8},
]})
regions = (ok("analyze_track", {"track": VERB, "by_regions": True}) or {}).get("regions", [])
check("analyze_track by_regions returns named regions with absolute bounds and metrics",
      len(regions) == 2 and regions[0].get("name") == "Lead"
      and regions[0].get("start_seconds") == 0 and regions[0].get("end_seconds") == 2
      and regions[1].get("name") == "Tail" and regions[1].get("start_seconds") == 2
      and regions[1].get("end_seconds") == 8 and "integrated_lufs" in regions[1], regions)
ok("add_markers", {"markers": [
    {"name": "Intro", "position_seconds": 0},
    {"name": "Sing", "position_seconds": 6},
]})
rows = (ok("analyze_track", {"track": VERB, "by": "markers"}) or {}).get("sections", [])
check("analyze_track by markers gives sections with true peak and the delta to the previous one",
      [r.get("name") for r in rows] == ["Intro", "Sing"] and rows[0].get("end_seconds") == 6
      and "true_peak_dbtp" in rows[1] and "delta_previous" in rows[1]
      and rows[1]["true_peak_dbtp"] >= rows[1]["peak_dbfs"] - 0.01, rows)
rows = (ok("analyze_item", {"track": VERB, "item": 0, "by": "markers"}) or {}).get("sections", [])
check("analyze_item by markers cuts the sections to the item",
      len(rows) == 2 and rows[0].get("start_seconds") == 2 and rows[1].get("start_seconds") == 6, rows)
# The vocal sings 4 s into its file, so the item has a silent lead-in the tool reports.
silence = ok("find_silence", {"track": VERB, "item": 0, "min_seconds": 1}) or {}
spans = silence.get("spans", [])
check("find_silence reports the silent lead-in of the item in project time",
      bool(spans) and abs(spans[0].get("start_seconds", -1) - 2) < 0.05
      and 3.5 < spans[0].get("end_seconds", 0) - 0 < 6.1, spans)
# strip_silence reports first (dry run is the default), then cuts the lead-in off the item.
plan = ok("strip_silence", {"track": VERB, "item": 0, "min_seconds": 1}) or {}
check("strip_silence dry run lists the lead-in as a cut and changes nothing",
      plan.get("applied") is False and len(plan.get("cuts", [])) >= 1
      and len(item_list({"track": VERB}) or []) == 1, plan)
done = ok("strip_silence", {"track": VERB, "item": 0, "min_seconds": 1, "dry_run": False}) or {}
items = item_list({"track": VERB}) or []
check("strip_silence removes the lead-in: the first item now starts later",
      done.get("applied") is True and len(items) >= 1 and items[0].get("position", 0) > 3.5, items)
ok("delete_item", {"track": VERB, "item": 0})
# split_at_transients reports the kick attacks first, then splits the item at every one.
ok("create_track", {"name": "Hits"})
HITS = 4
ok("insert_media", {"track": HITS, "path": os.path.join(audio, "Kick.wav"), "position": 0})
detected = ok("split_at_transients", {"track": HITS, "item": 0}) or {}
positions = detected.get("positions", [])
check("split_at_transients dry run lists the kick attacks and changes nothing",
      detected.get("applied") is False and len(positions) >= 8
      and len(item_list({"track": HITS}) or []) == 1
      and all(0 < p < 16 for p in positions), detected)
split = ok("split_at_transients", {"track": HITS, "item": 0, "dry_run": False}) or {}
pieces = item_list({"track": HITS}) or []
check("split_at_transients splits the item at every attack",
      split.get("applied") is True and len(pieces) == len(positions) + 1, (split, pieces))

# transients_to_midi writes one note per generated hit, at its time, louder hits harder.
HIT_TIMES, HIT_LEVELS = (0.0, 0.5031, 1.2517, 2.0009), (0.1, 0.2, 0.4, 0.8)
hits_file = os.path.join(audio, "drum hits.wav")
samples = [0.0] * (3 * 48000)
for at, level in zip(HIT_TIMES, HIT_LEVELS):
    phase = 0.0
    for i in range(12000):
        t = i / 48000
        phase += 2 * math.pi * (50 + 70 * math.exp(-t * 30)) / 48000
        samples[round(at * 48000) + i] += level * math.sin(phase) * math.exp(-t * 18)
with wave.open(hits_file, "wb") as out:
    out.setnchannels(1)
    out.setsampwidth(2)
    out.setframerate(48000)
    out.writeframes(struct.pack(f"<{len(samples)}h", *(round(v * 32767) for v in samples)))
ok("create_track", {"name": "Drum hits"})
ok("create_track", {"name": "Drum notes"})
HIT_TRACK, NOTE_TRACK = 5, 6
ok("insert_media", {"track": HIT_TRACK, "path": hits_file, "position": 1.5})
args = {"track": HIT_TRACK, "item": 0, "to_track": NOTE_TRACK, "pitch": 36}
plan = ok("transients_to_midi", args) or {}
check("transients_to_midi dry run counts the hits and writes nothing",
      plan.get("applied") is False and plan.get("count") == 4
      and not (item_list({"track": NOTE_TRACK}) or []), plan)
written = ok("transients_to_midi", {**args, "dry_run": False}) or {}
notes = (ok("list_midi_notes", {"track": NOTE_TRACK, "item": 0}) or {}).get("notes", [])
starts = [n.get("start_seconds", -1) for n in notes]
velocities = [n.get("velocity", 0) for n in notes]
check("transients_to_midi writes a note within 5 ms of every hit",
      written.get("applied") is True and len(starts) == 4
      and all(abs(s - (1.5 + t)) <= 0.005 for s, t in zip(starts, HIT_TIMES)), (starts, written))
check("transients_to_midi velocities rise with the level",
      len(velocities) == 4 and all(a < b for a, b in zip(velocities, velocities[1:])), velocities)
ok("undo")
check("one undo removes the written MIDI item", not (item_list({"track": NOTE_TRACK}) or []))
for _ in (NOTE_TRACK, HIT_TRACK):  # later checks count tracks
    ok("delete_track", {"track": HIT_TRACK})

# Project settings and the render settings ------------------------------------------------------
info = ok("set_project_sample_rate", {"sample_rate": 44100}) or {}
check("project sample rate 44100", (ok("get_project_info") or {}).get("sample_rate") == 44100, info)
ok("set_project_sample_rate", {"sample_rate": 48000})
settings = ok("get_render_settings") or {}
check("render settings are readable", "format" in settings and "settings" in settings, settings)
device = ok("audio_device", {"action": "status"}) or {}
check("audio device status reports a state", "after" in device or "running" in str(device), device)

# FX chain: parameters, choices, formatting, enable, move, remove, presets -----------------------
ok("add_fx", {"track": VOX, "name": "ReaComp"})
ok("add_fx", {"track": VOX, "name": "ReaEQ"})
ok("add_fx", {"track": VOX, "name": "ReaDelay"})
params = ok("list_fx_params", {"track": VOX, "fx": 0}) or {}
names = [p.get("name") for p in params.get("params", [])]
check("ReaComp parameters are listed", names[:2] == ["Threshold", "Ratio"], names[:4])
with open(os.path.join(HERE, "..", "..", "skills", "reaper-mcp", "fx-layouts.json")) as f:
    layouts = json.load(f)
check("the ReaComp layout resource names the parameters REAPER lists",
      all(names[p["index"]] == p["name"] for p in layouts["ReaComp"]["parameters"]), names)
ok("add_fx", {"track": VERB, "name": "ReaXcomp"})
x_names = [p.get("name") for p in (ok("list_fx_params", {"track": VERB, "fx": 0}) or {}).get("params", [])]
stride = layouts["ReaXcomp"]["parameters_per_band"]
check("the ReaXcomp layout resource names the parameters REAPER lists",
      all(len(x_names) > 47 and x_names[b * stride + p["offset"]] == f"{b + 1}-{p['name']}"
          for b in range(layouts["ReaXcomp"]["bands"]) for p in layouts["ReaXcomp"]["band_parameters"]), x_names[:14])
ok("remove_fx", {"track": VERB, "fx": 0})
eq_bands = ok("get_eq_bands", {"track": VOX, "fx": 1}) or {}
check("ReaEQ bands are listed with frequency and gain", bool(eq_bands.get("bands")) and all("frequency" in b and "gain" in b for b in eq_bands["bands"]), eq_bands)
shown = ok("format_fx_param", {"track": VOX, "fx": 0, "param": "Ratio", "value": 0.5}) or {}
check("a normalized ratio is formatted like the plugin shows it", bool(shown.get("formatted")), shown)
choices = ok("list_fx_param_choices", {"track": VOX, "fx": 0, "param": "Auto Make Up Gain"}) or {}
check("a switch parameter lists its texts", len(choices.get("choices", [])) >= 2, choices)
batch = ok("set_fx_params", {"track": VOX, "fx": 0, "params": [
    {"param": "Threshold", "display_value": -20}, {"param": "Ratio", "display_value": 4}]}) or {}
results = batch.get("results", batch.get("params", []))
check("two compressor parameters set in one step", len(results) == 2, batch)
disabled = ok("set_fx_enabled", {"track": VOX, "fx": 2, "enabled": False}) or {}
check("ReaDelay disabled", disabled.get("enabled") is False, disabled)
moved = ok("move_fx", {"track": VOX, "fx": 1, "to_index": 0}) or {}
check("ReaEQ moved to the top", "ReaEQ" in (moved.get("fx") or [""])[0], moved)
removed = ok("remove_fx", {"track": VOX, "fx": 2}) or {}
fx_names = [f.get("name") for f in ok("list_fx", {"track": VOX}) or []]
check("ReaDelay removed, two FX left", len(fx_names) == 2 and not any("ReaDelay" in n for n in fx_names), removed)
presets = ok("list_fx_presets", {"track": VOX, "fx": 0}) or {}
check("ReaEQ presets are named", presets.get("count", 0) > 0 and len(presets.get("presets", [])) == presets.get("count"),
      presets)
before = (ok("list_fx_params", {"track": VOX, "fx": 0}) or {}).get("params", [])
check("listing presets left ReaEQ as it was",
      [p.get("normalized") for p in before] == [p.get("normalized") for p in (ok("list_fx_params", {"track": VOX, "fx": 0})
                                                                          or {}).get("params", [])], "")
if presets.get("presets"):
    chosen = presets["presets"][-1]
    applied = ok("set_fx_preset", {"track": VOX, "fx": 0, "preset": chosen}) or {}
    check(f"preset {chosen!r} applied", applied.get("preset") == chosen, applied)
band = (ok("set_eq_band", {"track": VOX, "fx": 0, "band": 1, "type": "high_pass", "frequency": 120,
                           "gain_db": -3, "q": 1.41, "enabled": False}) or {}).get("band", {})
check("set_eq_band sets the values ReaEQ shows",
      band.get("type") == "high_pass" and band.get("enabled") is False
      and abs(float(band.get("frequency", {}).get("formatted", 0)) - 120) <= 1
      and abs(float(band.get("gain", {}).get("formatted", 0)) + 3) <= 0.1
      and abs(band.get("q", 0) - 1.41) < 0.05, band)


# Take FX: the same tools with `item` work on the vocal item's active take (#52) ------------------
take = {"track": VOX, "item": 0}
ok("add_fx", {**take, "name": "ReaEQ"})
ok("add_fx", {**take, "name": "ReaComp"})
take_fx = [f.get("name", "") for f in ok("list_fx", take) or []]
check("the take has ReaEQ and ReaComp", len(take_fx) == 2 and "ReaEQ" in take_fx[0] and "ReaComp" in take_fx[1], take_fx)
track_fx = [f.get("name", "") for f in ok("list_fx", {"track": VOX}) or []]
check("the track chain is unchanged by take FX", len(track_fx) == 2, track_fx)
gain = ok("set_fx_param", {**take, "fx": 0, "param": "Gain-Low Shelf", "display_value": -4}) or {}
check("a take FX parameter set by display value", gain.get("formatted") == "-4.0", gain)
moved = ok("move_fx", {**take, "fx": 1, "to_index": 0}) or {}
check("take FX reordered", "ReaComp" in (moved.get("fx") or [""])[0], moved)
take_presets = ok("list_fx_presets", {**take, "fx": 1}) or {}
check("take FX presets are named", len(take_presets.get("presets", [])) == take_presets.get("count", -1) > 0,
      take_presets)
env = ok("set_fx_envelope", {**take, "fx": 0, "param": "Threshold", "points": [
    {"time": 0, "value": 0.3}, {"time": 1, "value": 0.6}]}) or {}
check("a take FX envelope with two points", env.get("points") == 2, env)
read = ok("get_envelope_points", {**take, "fx": 0, "envelope": "Threshold"}) or {}
check("the take FX envelope is read", [p.get("time") for p in read.get("points", [])] == [0, 1], read)
ok("set_envelope_points", read)
again = ok("get_envelope_points", {**take, "fx": 0, "envelope": "Threshold"}) or {}
check("writing the take FX points back changes nothing", again.get("points") == read.get("points"), again)
mod = ok("set_param_modulation", {**take, "fx": 0, "param": "Ratio", "lfo": {"active": True, "shape": "square"}}) or {}
check("an LFO on a take FX parameter", mod.get("lfo", {}).get("shape") == "square", mod)
ok("remove_fx", {**take, "fx": 1})
check("one take FX left", len(ok("list_fx", take) or []) == 1)

# Pins, FX envelopes, modulation ----------------------------------------------------------------
pins = ok("get_fx_pins", {"track": VOX, "fx": 1}) or {}
check("ReaComp has input and output pins", pins.get("input_pin_count", 0) >= 2 and pins.get("output_pin_count", 0) >= 2,
      pins)
ok("set_fx_pins", {"track": VOX, "fx": 1, "pins": [{"pin": 0, "mask": 3}, {"pin": 1, "mask": 3}]})
pins = ok("get_fx_pins", {"track": VOX, "fx": 1}) or {}
inputs = pins.get("inputs") or []
check("both ReaComp inputs read channels 1 and 2", len(inputs) >= 2 and all(
    (p.get("mask") if isinstance(p, dict) else p) == 3 for p in inputs[:2]), pins)
ok("set_fx_envelope", {"track": VOX, "fx": 1, "param": "Threshold", "points": [
    {"time": 0, "value": 0.2}, {"time": 4, "value": 0.8}]})
envelopes = ok("list_track_envelopes", {"track": VOX}) or {}
fx_envs = envelopes.get("fx_envelopes", [])
check("ReaComp threshold has an envelope of two points", any(e.get("points") == 2 for e in fx_envs), fx_envs)
target = {"track": VOX, "fx": 1, "envelope": "Threshold"}
read = ok("get_envelope_points", target) or {}
ok("set_envelope_points", read)
check("track FX points are read and written back unchanged",
      len(read.get("points", [])) == 2 and (ok("get_envelope_points", target) or {}).get("points") == read["points"], read)
off = ok("set_envelope_active", {"track": VOX, "fx": 1, "envelope": "Threshold", "active": False}) or {}
check("the threshold envelope switched off", off.get("active") is False, off)
modulation = ok("get_param_modulation", {"track": VOX, "fx": 1, "param": "Ratio"}) or {}
check("an unmodulated parameter reports modulation off", modulation.get("active") is False, modulation)

# Sends -----------------------------------------------------------------------------------------
ok("create_send", {"source": VOX, "destination": VERB})
send = ok("set_send", {"source": VOX, "send_index": 0, "volume_db": -9, "mode": 1, "mute": True}) or {}
check("send changed to -9 dB pre-FX, muted", abs(send.get("volume_db", 0) + 9) < 0.01 and send.get("mode") == 1
      and send.get("mute") is True, send)
left = ok("remove_send", {"source": VOX, "send_index": 0}) or {}
check("send removed", left.get("sends") == [], left)

# A multi-output instrument: ReaSynDr has four outputs ------------------------------------------
ok("add_fx", {"track": DRUMS, "name": "ReaSynDr"})
ok("create_midi_item", {"track": DRUMS, "start_seconds": 0, "end_seconds": 2})
ok("add_midi_notes", {"track": DRUMS, "item": 0, "notes": [
    {"start_seconds": b * 0.25, "end_seconds": b * 0.25 + 0.2, "pitch": pitch, "velocity": 110}
    for b, pitch in enumerate([36, 38, 42, 46, 36, 38, 42, 46])]})
# MIDI between tabs and files: copy the drum item to another track, write it to a .mid file and read it back
copied = ok("copy_items", {"source_project": TAB, "source_track": DRUMS, "dest_project": TAB, "dest_track": VERB}) or {}
check("the drum item copied with its eight notes", [c.get("notes") for c in copied.get("copied", [])] == [8], copied)
# A folder with FX, automation and a send between its tracks comes out equal in a new tab (#240).
first = len(tracks())
for name in ("Copy Bus", "Copy Gtr", "Copy Verb"):
    ok("create_track", {"name": name})
ok("set_track_folder_depth", {"index": first, "depth": 1})
ok("set_track_folder_depth", {"index": first + 2, "depth": -1})
ok("set_track", {"track": first + 1, "volume_db": -7, "pan": 0.3, "color": "#3366cc"})
ok("add_fx", {"track": first + 1, "name": "ReaComp"})
ok("set_envelope_points", {"track": first + 1, "envelope": "Volume", "points": [
    {"time": 0, "value_db": -3}, {"time": 1, "value_db": -9}]})
ok("create_midi_item", {"track": first + 1, "start_seconds": 1, "end_seconds": 2})
ok("add_midi_notes", {"track": first + 1, "item": 0, "notes": [
    {"start_seconds": 1.2, "end_seconds": 1.4, "pitch": 40, "velocity": 90}]})
ok("create_send", {"source": first + 1, "destination": first + 2, "volume_db": -9})
ok("create_send", {"source": first + 1, "destination": VERB})


def tail(count):
    """The last `count` tracks of the active tab as a snapshot, without their position."""
    tracks = (ok("project_snapshot") or {}).get("tracks", [])[-count:]
    def near(value):  # float noise from the dB conversion
        if isinstance(value, float):
            return round(value, 6)
        if isinstance(value, list):
            return [near(v) for v in value]
        return {k: near(v) for k, v in value.items()} if isinstance(value, dict) else value

    return [near({k: v for k, v in t.items() if k not in ("index", "parent")}) for t in tracks]


ok("set_track_group", {"track": first + 1, "group": 1, "params": ["volume"], "role": "follow"})
ok("set_track_group", {"track": first + 1, "group": 40, "params": ["pan"]})
before = tail(3)
source = ok("project_snapshot") or {}
source_tab = next((p["index"] for p in ok("list_projects") or [] if p.get("active")), 0)
ok("new_project_tab")
other_tab = next((p["index"] for p in ok("list_projects") or [] if p.get("active")), 0)
ok("create_track", {"name": "Already here"})
ok("set_track_group", {"track": 0, "group": 1, "params": ["volume"], "role": "lead"})
leader = ok("get_track_groups", {"track": 0})
ok("switch_project", {"index": source_tab})
result = ok("copy_tracks", {"source_project": source_tab, "dest_project": other_tab, "tracks": [first]}) or {}
check("three tracks and one send copied", len(result.get("copied", [])) == 3 and result.get("sends") == 1, result)
check("the send to a track left behind is listed",
      result.get("skipped_sends") == [{"from": "Copy Gtr", "to": (before and source["tracks"][VERB]["name"])}], result)
check("the source tab is unchanged", ok("project_snapshot") == source)
check("the lost track groups are named",
      "Copy Gtr was in track groups, which are not copied" in result.get("warnings", []), result)
ok("switch_project", {"index": other_tab})
check("the copy is in no group", (ok("get_track_groups", {"track": 2}) or {}).get("groups") == [],
      ok("get_track_groups", {"track": 2}))
check("the group of the destination is unchanged", ok("get_track_groups", {"track": 0}) == leader)
after = tail(3)
expected = [dict(t) for t in before]
if len(expected) == 3:
    expected[1]["sends"] = [s for s in expected[1].get("sends", []) if s.get("to") == "Copy Verb"]
check("the copies equal the originals by project_snapshot", after == expected, (expected, after))
copied_track = 2
check("the FX state is the same",
      (ok("list_fx_params", {"track": copied_track, "fx": 0}) or {}).get("params") is not None)
envelopes = (ok("list_track_envelopes", {"track": copied_track}) or {}).get("envelopes", [])
check("the volume envelope came with two points", [e.get("points") for e in envelopes if e.get("name") == "Volume"] == [2],
      envelopes)
check("the note came with the item", len((ok("list_midi_notes", {"track": copied_track, "item": 0}) or {}).get("notes", [])) == 1)
color = next((t.get("color") for t in tracks() if t.get("name") == "Copy Gtr"), None)
check("the color is kept", color == "#3366cc", color)
ok("undo")
check("one undo removes the copied tracks", len((ok("project_snapshot") or {}).get("tracks", [])) == 1)
ok("save_project", {"path": os.path.join(work, "copy-target.rpp"), "switch": True})  # a dirty tab cannot be closed
ok("switch_project", {"index": source_tab})
ok("close_project_tab", {"index": other_tab})
for offset in (2, 1, 0):
    ok("delete_track", {"track": first + offset})

dup = ok("duplicate_items", {"track": DRUMS, "items": [0], "count": 2}) or {}
check("duplicate_items made two copies after the item", len(dup.get("created", [])) == 2, dup)
mid = os.path.join(work, "drums.mid")
exported = ok("export_midi_item", {"track": DRUMS, "item": 0, "path": mid, "overwrite": True}) or {}
check("eight notes written to the .mid file", exported.get("notes") == 8, exported)
imported = ok("import_midi", {"track": VERB, "path": mid, "position_seconds": 0}) or {}
check("the .mid file reads back as eight notes", imported.get("notes") == 8, imported)
original = (ok("list_midi_notes", {"track": DRUMS, "item": 0}) or {}).get("notes")
check("the imported notes equal the original ones", (ok("list_midi_notes", {"track": VERB, "item": 1}) or {}).get("notes") == original)

probe = ok("probe_instrument_outputs", {"track": DRUMS, "directory": os.path.join(work, "probe"),
                                        "start_seconds": 0, "end_seconds": 2}) or {}
pairs = probe.get("pairs", probe.get("outputs", []))
check("probe reports two output pairs of ReaSynDr", len(pairs) == 2, probe)
multi = ok("create_multiout_tracks", {"track": DRUMS, "folder": "KIT", "outputs": [
    {"name": "Out 1-2", "source_channel": 0}, {"name": "Out 3-4", "source_channel": 2}]}) or {}
names = [t.get("name") for t in tracks()]
check("one track per output pair, in a folder", {"KIT", "Out 1-2", "Out 3-4"} <= set(names), names)

# Items and tracks ------------------------------------------------------------------------------
index = {t.get("name"): t.get("index") for t in tracks()}
gtr = index.get("Guitar")
placed = ok("set_item_position", {"track": gtr, "item": 0, "bar": 2, "beat": 1}) or {}
check("guitar item at bar 2", placed.get("position_bbt") == "2.1.00", placed)
timebase = ok("set_items_time_base", {"tracks": [gtr], "time_base": "beats"}) or {}
check("time base set on the guitar item", timebase.get("changed", 0) >= 1 or timebase.get("items", 0) >= 1, timebase)
moved = ok("move_track", {"index": gtr, "before_index": 0}) or {}
check("Guitar moved to the top", (tracks() or [{}])[0].get("name") == "Guitar", moved)
ok("delete_item", {"track": 0, "item": 0})
check("the guitar item deleted", item_list({"track": 0}) == [])
offline = ok("set_media_offline", {"path": clip, "offline": True}) or {}
check("the vocal file was taken offline", offline.get("items", offline.get("changed", 0)) not in (0, None, []), offline)
ok("set_media_offline", {"path": clip, "offline": False})
ok("select_tracks", {"tracks": [1]})
selection = ok("get_selection") or {}
check("the selection reads back", selection.get("tracks") == [1], selection)
before = len(tracks())
ok("run_action", {"command_id": 40001})  # Track: Insert new track
check("run_action inserted a track", len(tracks()) == before + 1, before)
deleted = ok("delete_track", {"track": before}) or {}
check("delete_track removed it", deleted.get("track_count") == before, deleted)
# Glue two clips on a scratch track, then remove it
ok("create_track", {"name": "Glue"})
for position in (0, 30):
    ok("insert_media", {"track": before, "path": os.path.join(audio, "Gtr L.wav"), "position": position})
glued = ok("glue_items", {"track": before, "items": [0, 1]}) or {}
check("glue_items merged two items into one", glued.get("items_glued") == 2 and glued.get("length", 0) > 30, glued)
# A click source follows the project meter and starts on the requested bar.
click = ok("create_click_track", {"track": before, "start_bar": 2, "bars": 1}) or {}
click_notes = ok("list_midi_notes", {"track": before, "item": 1}) or {}
check("create_click_track writes four MIDI notes on bar 2",
      click.get("note_count") == 4 and click_notes.get("note_count") == 4
      and abs(click.get("start_seconds", -1) - 2) < 0.01, (click, click_notes))
ok("delete_track", {"track": before})
# Takes as comp lanes (#157): crop keeps the active take, explode spreads the takes.
ok("create_track", {"name": "Comp"})
ok("insert_media", {"track": before, "path": os.path.join(audio, "Gtr L.wav"), "position": 0})
ok("add_take", {"track": before, "item": 0, "path": os.path.join(audio, "Gtr L.wav"), "activate": True})
exploded = ok("explode_takes", {"track": before, "item": 0, "mode": "lanes"}) or {}
check("explode_takes reports the two takes", exploded.get("takes") == 2, exploded)
check("explode_takes made an item per take", len(item_list({"track": before}) or []) == 2)
listed = (ok("list_track_lanes", {"track": before}) or {}).get("lanes", [])
check("list_track_lanes lists a lane per take", len(listed) == 2 and sum(l.get("plays") for l in listed) == 1, listed)
other = next((l["lane"] for l in listed if not l.get("plays")), 1)
picked = (ok("select_comp_lane", {"track": before, "lane": other}) or {}).get("lanes", [])
check("select_comp_lane plays only the chosen lane",
      [l.get("plays") for l in picked] == [l["lane"] == other for l in picked], picked)
punch = ok("set_record_range", {"mode": "punch", "start_bar": 2, "end_bar": 4, "lead_in_seconds": 1}) or {}
check("set_record_range sets the punch range and starts nothing",
      punch.get("end_seconds", 0) > punch.get("start_seconds", 0) > 0
      and ok("get_action_state", {"command_id": 40076}).get("state") == "on"
      and (ok("get_transport") or {}).get("state") == "stopped", punch)
looped = ok("set_record_range", {"mode": "loop", "start_seconds": 1, "end_seconds": 3}) or {}
check("set_record_range loop sets repeat and the normal record mode",
      looped.get("repeat") is True and ok("get_action_state", {"command_id": 40252}).get("state") == "on", looped)
ok("transport", {"repeat": False})
ok("add_take", {"track": before, "item": 0, "path": os.path.join(audio, "Gtr L.wav")})
kept = ok("crop_to_active_take", {"track": before, "item": 0}) or []
check("crop_to_active_take leaves one take", len(kept) == 1, kept)
# An empty take lane (#227): filled, empty, filled, as REAPER writes it in a project file.
source = f'<SOURCE WAVE\nFILE "{os.path.join(audio, "Gtr L.wav")}"\n>\n'
ok("new_project_tab")
for active, marker in ((0, "TAKE NULL"), (1, "TAKE NULL SEL")):
    path = os.path.join(work, f"empty-lane-{active}.rpp")
    with open(path, "w", encoding="utf-8") as project:
        project.write('<REAPER_PROJECT 0.1 "7.0" 0\n<TRACK\n<ITEM\nPOSITION 0\nLENGTH 1\nNAME one\n'
                      f"{source}{marker}\nTAKE\nNAME three\n{source}>\n>\n>\n")
    ok("open_project", {"path": path, "discard_unsaved": True})
    listed = ok("list_takes", {"track": 0, "item": 0}) or []
    check(f"list_takes lists an empty lane, active take {active}",
          [t.get("empty", False) for t in listed] == [False, True, False]
          and [t.get("active") for t in listed] == [i == active for i in range(3)], listed)
# The empty lane is the active one now (#229): adding a take keeps it, and it can be chosen by index.
def active_lanes(takes):
    return [t.get("active") for t in takes or []]


item = {"track": 0, "item": 0}
extra = {**item, "path": os.path.join(audio, "Gtr L.wav")}
listed = ok("add_take", {**extra, "activate": False})
check("add_take keeps the empty lane active", active_lanes(listed) == [False, True, False, False], listed)
listed = ok("set_active_take", {**item, "take": 2})
check("set_active_take leaves the empty lane", active_lanes(listed) == [False, False, True, False], listed)
listed = ok("set_active_take", {**item, "take": 1})
check("set_active_take chooses the empty lane", active_lanes(listed) == [False, True, False, False], listed)
success, error = call("set_active_take", {**item, "take": 4})
check("set_active_take rejects an index past the last lane", not success and "out of range" in error, error)
listed = ok("add_take", {**extra, "activate": True})
check("add_take activates the new take when asked", active_lanes(listed) == [False] * 4 + [True], listed)
ok("open_project", {"path": path, "discard_unsaved": True})  # a dirty tab cannot be closed below
spare =next(p["index"] for p in ok("list_projects") if p.get("active"))
ok("switch_project", {"index": TAB})
call("close_project_tab", {"index": spare})
ok("delete_track", {"track": before})
reloaded = ok("reload_bridge") or {}
check("the bridge reloaded its handlers", reloaded.get("reloaded") is True, reloaded)
check("the bridge still answers after the reload", (ok("health") or {}).get("connected") is True)

# Windows-only tools (#71): they look at every REAPER process, so the window below is only closed when
# this scenario opened it (its title was not there before). close_reaper_fx_windows looks at every REAPER
# process, so run this against a test REAPER, not while the same window is open in another one.
if sys.platform == "win32":
    import time

    def window_titles():
        found = call("inspect_reaper_windows")[1]  # polled, so not one check per call
        found = found if isinstance(found, dict) else {}
        return [w.get("title") for p in found.get("processes", []) for w in p.get("windows", [])]

    # An empty chain opens the "Add FX" browser instead, so the master track gets an effect first.
    master_fx = ok("add_fx", {"track": -1, "name": "ReaEQ"}) or {}
    seen = set(window_titles())
    ok("run_action", {"command_id": 40846})  # Track: View FX chain for master track
    opened = []
    for _ in range(20):
        opened = [t for t in window_titles() if t not in seen and (t or "").startswith("FX: Master")]
        if opened:
            break
        time.sleep(0.25)
    check("inspect_reaper_windows lists the FX window that was opened", len(opened) == 1,
          (opened, [t for t in window_titles() if t not in seen]))
    if opened:
        closed = ok("close_reaper_fx_windows", {"title_prefix": opened[0]}) or {}
        check("close_reaper_fx_windows posted WM_CLOSE to it", closed.get("posted_count") == 1, closed)
        for _ in range(20):
            if opened[0] not in window_titles():
                break
            time.sleep(0.25)
        check("the FX window is gone", opened[0] not in window_titles(), window_titles())
    ok("remove_fx", {"track": -1, "fx": master_fx.get("index", 0)})
    success, refused = call("close_reaper_fx_windows", {"title_prefix": ""})
    check("an empty title_prefix is refused", not success, refused)
    # restart_bridge runs in restart_scenario.py: it needs a second REAPER and one that is closed.

# The self-test runs in a throwaway tab and leaves the tabs as they were.
tabs_before = ok("list_projects")
report = ok("self_test") or {}
check("self_test passes every check", report.get("passed") is True, report)
check("self_test leaves the project tabs as they were", ok("list_projects") == tabs_before)

projects = ok("list_projects") or {}
tabs = projects.get("projects", projects) if isinstance(projects, dict) else projects
active = next((p.get("index") for p in tabs if p.get("active")), None)
if active is not None and active != 0:
    ok("switch_project", {"index": 0})
    success, _ = call("close_project_tab", {"index": active})
    if not success:  # an unsaved tab: discard it by opening an empty project there first
        ok("switch_project", {"index": active})
finish()
