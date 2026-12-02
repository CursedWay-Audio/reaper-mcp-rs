"""Checks the REAPER API coverage tables against the Lua bridge.

Counts the ReaScript functions the bridge calls (`reaper.X` in lua/), per area of the API, and
compares them with the "Functions used" column of the tables in docs/src/api-coverage.md and
README.md and with the total in the text. Prints the counts; exits 1 when a table is out of date.

    python3 scripts/check-api-coverage.py
"""
import glob
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# Areas in the order the first matching rule wins; anything else is "UI, themes, docking, other".
AREAS = [
    ("Control surfaces", r"^CSurf_"),
    ("Track FX", r"^TrackFX_"),
    ("Take FX", r"^TakeFX_"),
    ("MIDI", r"^MIDI_|^midi_|^MIDIEditor|^GetSetMIDI|MIDI(?!_)"),
    ("Envelopes", r"Envelope"),
    ("Sends and receives", r"TrackSend|HardwareOutput|GetTrackNumSends|GetTrackReceive"),
    ("Markers, regions, tempo", r"Marker|Region|TimeMap|Tempo|TimeSig|SetEditCurPos|beat|Beat|QN"),
    ("Media items and takes", r"MediaItem|Take|Item|CF_"),
    ("Tracks", r"Track|Master|Folder"),
    ("Project, transport, undo", r"Project|Undo|Play|Record|Pause|Stop|Loop|Cursor|Selected|Main_|Time|GoTo|Sample"),
    ("Render and audio", r"PCM_|Accessor|Audio_|CalcMedia|Render|GetPeak|ValidatePtr|LICE|Loudness|Peak"),
    ("Actions", r"Command|Action|kbd_|Toggle"),
    ("ExtState and config", r"ExtState|ConfigVar|Preference|ResourcePath|GetExePath|GetOS|GetAppVersion|get_config|SetConfig"),
]
OTHER = "UI, themes, docking, other"


def area_of(function):
    for name, pattern in AREAS:
        if re.search(pattern, function):
            return name
    return OTHER


def counts():
    with open(os.path.join(ROOT, "docs", "reascript-functions.txt")) as f:
        api = {line.strip() for line in f if line.strip() and not line.startswith("#")}
    used = set()
    for path in glob.glob(os.path.join(ROOT, "lua", "**", "*.lua"), recursive=True):
        with open(path) as f:
            text = f.read()
        used |= set(re.findall(r"reaper\.([A-Za-z_0-9]+)", text))
        # fx_call(chain, "Name") calls TrackFX_Name or TakeFX_Name, whichever chain it gets.
        for call in re.finditer(r"fx_call\(\w+,([^)]*)", text):
            for name in re.findall(r'"([A-Za-z]+)"', call.group(1)):
                if name == "CopyToTrack":  # moving within a track's chain
                    used.add("TrackFX_CopyToTrack")
                elif name == "CopyToTake":  # moving within a take's chain
                    used.add("TakeFX_CopyToTake")
                else:
                    used |= {"TrackFX_" + name, "TakeFX_" + name}
    table = {name: [0, 0] for name, _ in AREAS}
    table[OTHER] = [0, 0]
    for function in api:
        entry = table[area_of(function)]
        entry[1] += 1
        if function in used:
            entry[0] += 1
    return table, len(used & api), len(api)


def check(path, table, used, total):
    """Problems in one document's table and total."""
    with open(path) as f:
        text = f.read()
    problems = []
    for name, (n_used, n_total) in table.items():
        row = re.search(r"^\| " + re.escape(name) + r"[^|]*\| (\d+) / (\d+) \|", text, re.M)
        if not row:
            problems.append(f"{path}: no row for {name}")
        elif (int(row.group(1)), int(row.group(2))) != (n_used, n_total):
            problems.append(f"{path}: {name} says {row.group(1)} / {row.group(2)}, the bridge uses {n_used} / {n_total}")
    stated = re.search(r"calls (\d+) of them", text)
    if not stated or int(stated.group(1)) != used:
        problems.append(f"{path}: the total should say the bridge calls {used} of the {total} functions")
    return problems


def main():
    table, used, total = counts()
    print(f"the bridge calls {used} of {total} ReaScript functions ({round(100 * used / total)}%)")
    for name, (n_used, n_total) in table.items():
        print(f"  {name}: {n_used} / {n_total}")
    problems = []
    for doc in ("docs/src/api-coverage.md", "README.md"):
        problems += check(os.path.join(ROOT, doc), table, used, total)
    for problem in problems:
        print("out of date:", problem)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
