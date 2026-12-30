# Tool reference

All 182 tools with their arguments, generated from the tool definitions. To change a
description, edit `src/server/mod.rs` or `src/args/` and run
`REAPER_MCP_UPDATE_DOCS=1 cargo test`.

Track indexes start at 0; `-1` is the master track.

## `add_fx`

Append an FX to a track by name, or with item to that item's active take (take FX). Returns the new FX index and parameter count. When the name is not found the error lists the closest installed names, or says the plugin is installed but failed to load. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `name` (required) | string | FX name as REAPER shows it, for example `VST: ReaEQ (Cockos)` or just `ReaEQ`. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `add_markers`

Add markers (a position) and regions (a position and an end) by name at project times in seconds, for navigating a long project. Existing markers are kept unless clear is true. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `clear` | boolean | Delete all existing markers and regions first (default false). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `markers` (required) | array | Markers and regions to add. |

## `add_midi_events`

Add MIDI events to an item: CC (with an optional curve shape), pitch bend, program change, channel pressure, poly aftertouch, text, lyric, marker, cue or sysex. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `events` (required) | array | The events to add. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `track` (required) | integer | Zero-based track index. |

## `add_midi_notes`

Add notes to an existing MIDI item (times in project seconds). Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `notes` (required) | array |  |
| `track` (required) | integer |  |

## `add_take`

Add a take that plays another audio file to an item (for comp takes or alternatives). The active take, or active empty take lane, stays unless activate is true. Returns the takes. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `activate` | boolean | Make the new take the active one (default false: the current take stays active). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `path` (required) | string | Absolute path of the audio file the new take plays. |
| `track` (required) | integer | Zero-based track index. |

## `analyze_audio`

Analyse a rendered WAV file: integrated loudness (LUFS), loudness range, sample peak, samples above full scale (overloads), crest factor, stereo width and the spectrum in third-octave and coarse mixing bands. Reads 32-bit float files without cutting off levels above 0 dBFS. Warns about overloads and missing headroom.

| Argument | Type | Description |
|---|---|---|
| `end_seconds` | number | Analyse only up to this time in seconds (default: end of the file). |
| `path` (required) | string | Absolute path of a WAV file (16, 24 or 32-bit integer, or 32-bit float). |
| `start_seconds` | number | Analyse only from this time in seconds (default: start of the file). |

## `analyze_item`

Analyse an item's active take without rendering (offline media whose file exists is brought online first, see brought_online), read through REAPER's audio accessor (with take FX, take volume and pitch, item volume and fades, not track FX): integrated and maximum short-term loudness, loudness range, sample peak, true peak, crest factor, stereo width, spectrum in third-octave and coarse mixing bands, and a peak overview in project time that shows where the item is loud or silent. Seconds count from the item start. Set by to regions or markers to get one row per song section inside the item, in project time, each with delta_previous (its numbers minus those of the section before, bands included).

| Argument | Type | Description |
|---|---|---|
| `by` | SectionBy | Analyse the item once per song section (`regions` or `markers`), cut to the item. |
| `end_seconds` | number | End in seconds from the item start; default: the item end. |
| `item` (required) | integer | Item index on the track; its active take is read, with take FX, volume and pitch. |
| `peak_windows` | integer | Number of windows in the peak overview (default 20). |
| `start_seconds` | number | Start in seconds from the item start; default: the item start. |
| `track` (required) | integer |  |

## `analyze_track`

Analyse a track's items without rendering (offline media whose file exists is brought online first, see brought_online), read through REAPER's audio accessor in project time (the items as the track plays them, before track FX, sends and the fader; render for the processed sound): integrated and maximum short-term loudness, loudness range, sample peak, true peak, crest factor, stereo width, spectrum in third-octave and coarse mixing bands, and a peak overview that shows where the track is loud or silent. Set by to regions (every named region) or markers (every marker starts a section ending at the next) to get one row per song section with absolute bounds and delta_previous (its numbers minus those of the section before, bands included); the rows are in regions or sections. A section that cannot be read carries an error instead of its metrics.

| Argument | Type | Description |
|---|---|---|
| `by` | SectionBy | Analyse each section separately: `regions` (every named region) or `markers` (every marker starts a section that ends at the next one). Default: the whole range. |
| `by_regions` | boolean | Older form of `by: "regions"`. |
| `end_seconds` | number | End in project seconds; default: the end of the track's last item. |
| `peak_windows` | integer | Number of windows in the peak overview (default 20). |
| `start_seconds` | number | Start in project seconds; default: the project start. |
| `track` (required) | integer |  |

## `apply_track_fx_template`

Apply static FX state from a named source track in an exported .RTrackTemplate. mode defaults to replace (existing behavior); append adds source FX after the destination chain and preserves all existing FX automation. Both modes preserve destination media, routing, pan and fader. Source timeline automation is never copied. Target -1 is the master track. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `mode` | string | FX chain operation: replace (default) or append source FX after existing FX. |
| `source_track` (required) | string | Exact source track name inside the template. |
| `target_track` (required) | integer | Zero-based destination track index; -1 addresses the master track. |
| `template_path` (required) | string | Path to an exported .RTrackTemplate file. |

## `audio_device`

Read, close, or open REAPER's audio and MIDI devices. Reports observed running state before and after the action; open/close do not imply the device successfully changed state. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `action` (required) | AudioDeviceAction | Read status or close/open REAPER's audio and MIDI devices. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |

## `batch`

Run several tools in one call: calls is a list of {tool, args}. Stops at the first error unless continue_on_error is true. Each call has its own undo step. Sends progress notifications ("n of m: tool") when the client asks for them. A total deadline (the sum of the calls' usual limits, at most timeout_seconds) applies between calls: when it passes, the result holds the calls done so far, an error for each of the rest, and deadline_exceeded true. A result that would take the total over a size limit is replaced by a note with the tool and size; every call still runs, and errors are always shown. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `calls` (required) | array |  |
| `continue_on_error` | boolean | Keep going after a failed call (default false: stop at the first error). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `timeout_seconds` | integer | Give up waiting after this many seconds (default 3600). |

## `check_stems`

Check a set of stems (WAV files) before delivery, without REAPER. Give `stems` (a list) or `directory` (its .wav files, not the subfolders), and optionally `mix`, and the `sample_rate` and `bit_depth` every file must have. Reports a sample rate, bit depth, length or channel count unlike the other stems, silent files, samples at or above 0 dBFS, two files with the same audio, unreadable files, and with a mix the difference between the sum of the stems and the mix, with the time of the largest difference. A mix with processing on the master cannot match the sum: that is reported as mix_differs, not as a failed call.

| Argument | Type | Description |
|---|---|---|
| `bit_depth` | integer | Bits per sample every file must have (16, 24 or 32; integer and float are not told apart); without it the stems are only compared. |
| `clip_db` | number | Samples at or above this level in dBFS are reported. Default 0. |
| `directory` | string | Absolute path of a folder; every .wav file directly in it is a stem (the mix is left out). |
| `mix` | string | Absolute path of the mix WAV that the stems should add up to. |
| `mix_difference_db` | number | The mix differs when a sample is further from the sum than this level in dBFS. Default -60. |
| `sample_rate` | integer | Sample rate in Hz every file must have; without it the stems are only compared with each other. |
| `silence_db` | number | A file with a peak at or below this level in dBFS is silent. Default -90. |
| `stems` | array | Absolute paths of the stem WAV files; instead of `directory`. |

## `chord_progression`

Write a chord progression as a new MIDI item on a track: chord names (root A-G with # or b; maj, m, 7, maj7, m7, dim, dim7, aug, sus2, sus4, 6, m6, 9, add9, 5; slash bass such as F/C) become root-position notes, one chord after another, each lasting beats_per_chord (default beats_per_bar, default 4). style is block (default), strum (strum_ms apart, default 25) or arpeggio (arpeggio_step_beats per note, default 0.5, cycling up through the chord). octave sets the root register (default 3, root C3 = 48) and velocity the loudness (default 90). The tempo is constant: times come from bpm, not from the project's tempo map. The item spans the whole progression from start_seconds (default 0). Every chord and parameter is checked before anything is written, so a bad chord is rejected and no item is created. Returns the new item index, so list_midi_notes can read it back. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `arpeggio_step_beats` | number | arpeggio: length of each note in beats (default 0.5). |
| `beats_per_bar` | integer | Beats in a bar (default 4). |
| `beats_per_chord` | number | Beats each chord lasts (default: beats_per_bar). |
| `bpm` (required) | number | Tempo in beats per minute, greater than 0. Constant: the project's tempo map is not read. |
| `chords` (required) | array | Chord names in order, for example ["C", "Am7", "F/C", "G7"]. Root A-G with # or b; qualities maj, m (min, -), 7, maj7 (M7), m7, dim, dim7, aug (+), sus2, sus4, 6, m6, 9, add9, 5; an optional slash bass such as F/C. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `octave` | integer | Octave of the chord roots, -1 to 9; 4 puts C at middle C, 60 (default 3). |
| `start_seconds` | number | Project time in seconds where the item starts (default 0). |
| `strum_ms` | number | strum: delay between successive notes in milliseconds (default 25). |
| `style` | ChordStyle | How a chord is played (default block). |
| `track` (required) | integer | Zero-based track index. |
| `velocity` | integer | Velocity 1-127 (default 90). |

## `close_project_tab`

Close the project tab with the given index (see list_projects). The index is required; the previously active tab stays active. Refuses if that tab has unsaved changes or if it is the last tab. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `index` (required) | integer | Zero-based project tab index from `list_projects`. Required: only the tab you name is closed. |

## `close_reaper_fx_windows`

Post WM_CLOSE only to visible, owned #32770 dialogs of the REAPER behind this server's IPC directory (the process the heartbeat names; another REAPER is left alone; a heartbeat that names none closes nothing) whose title starts exactly with title_prefix (for example 'VST3: MyPlugin (Vendor) - Track '). Reports messages posted, not verified closure; never targets REAPER's main window or other dialogs. Windows only.

| Argument | Type | Description |
|---|---|---|
| `title_prefix` (required) | string | Exact start of the dialog title to close, for example "VST3: MyPlugin (Vendor) - Track ". Must not be empty. |

## `compare_audio`

Frequency and level comparison of two WAV files, for example your render against a professional reference. File B is turned to the loudness of A, so the per-band differences (third-octave and coarse mixing bands) describe tone, not volume; positive means B has more energy there. Also loudness, crest, width and overload differences. Use a_start_seconds and b_start_seconds to line up files that start at different times.

| Argument | Type | Description |
|---|---|---|
| `a` (required) | string | Reference file A (for example the professional mix or stem). |
| `a_start_seconds` | number | Start time in A in seconds (default 0). Use it with b_start_seconds to line up the two files. |
| `b` (required) | string | File B, compared against A (for example your render). |
| `b_start_seconds` | number | Start time in B in seconds (default 0). |
| `duration_seconds` | number | Length of the compared part in seconds (default: as much as both files have after their start). |

## `copy_items`

Copy items (MIDI and audio) from a track of one open project tab to a track of another, by tab index, without switching tabs. Keeps position, length, takes, MIDI notes and CC, fades and time base; audio files are referenced by full path. Notes are stored in quarter notes, so pass copy_tempo_map when the destination's tempo differs (the result warns about it). Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `copy_tempo_map` | boolean | Replace the destination's tempo and time-signature markers with the source's first, so notes (stored in quarter notes) fall at the same times and bars (default false). |
| `dest_project` (required) | integer | Project tab to copy to; may equal `source_project`. |
| `dest_track` (required) | integer | Zero-based index of the track in that project; the copies are added to it. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `items` | array | Zero-based indexes of the items to copy (`list_items`); every item of the track when omitted. |
| `offset_seconds` | number | Shift every copy by this many seconds (default 0: same position). |
| `source_project` (required) | integer | Project tab to copy from (index from `list_projects`). |
| `source_track` (required) | integer | Zero-based index of the track in that project. |

## `copy_tracks`

Copy tracks of one open project tab to the end of another, by tab index, without switching tabs: name, color, folder structure (a folder comes with its children), fader, pan, FX with their state, envelopes, items (files by full path) and the sends between the copied tracks. Hardware outputs are copied with the track. Sends to or from tracks that are not copied are listed in skipped_sends; what is not copied (automation items, automation on receives, freeze data, track groups) is named in warnings. Pass copy_tempo_map when the destination's tempo differs. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `copy_tempo_map` | boolean | Replace the destination's tempo and time-signature markers with the source's first (default false). |
| `dest_project` (required) | integer | Project tab to copy to; may equal `source_project`. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `source_project` (required) | integer | Project tab to copy from (index from `list_projects`). |
| `tracks` (required) | array | Zero-based indexes of the tracks to copy; a folder track brings everything inside it. |

## `create_click_track`

Create a MIDI click source on a track from the project's tempo map and time signatures. The MIDI notes need an instrument to produce audio. Clicks use MIDI channel 10; downbeats use a higher pitch and velocity. start_bar is 1-based (1-100000) and defaults to 1; bars must be 1-512. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `bars` (required) | integer | Number of bars to click, from 1 to 512. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `start_bar` | integer | First project bar to click, starting at 1 (default 1). |
| `track` (required) | integer | Zero-based track index. |

## `create_fx_container`

Add an empty FX container (REAPER 7+) at the end of a track's FX chain, or with `container` at the end of another container at any depth. Returns it with its address. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `container` | integer | Container to create it in (top-level index or address from list_fx_tree); default: the top level of the chain. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `name` | string | Name shown for the container. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `create_hardware_output`

Send a track straight to a hardware output (for a click track, a headphone mix or outboard gear). Returns the new hardware output. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `mode` | integer | 0 post-fader (default), 1 pre-FX, 3 post-FX. |
| `mono` | boolean | Mix to mono on the output channel. |
| `mute` | boolean |  |
| `output_channel` | integer | First output channel, starting at 1 (see `list_outputs`); default 1. |
| `pan` | number | Pan from -1 to 1. |
| `source_channel` | integer | First track channel to send, 0 = channels 1/2, 2 = 3/4 …; -1 sends no audio. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |
| `volume_db` | number | Level in dB (0 = unity). |

## `create_midi_item`

Create an empty MIDI item on a track between two project times. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `end_seconds` (required) | number |  |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `start_seconds` (required) | number |  |
| `track` (required) | integer |  |

## `create_multiout_tracks`

Route a multi-out instrument (Kontakt with Krimh, ML Drums ...) to separate tracks: gives the instrument track enough channels and creates one track per output pair right after it (optionally in a new folder), each receiving its pair through a send. Use probe_instrument_outputs first to see which pairs carry which drum. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `folder` | string | Put the new tracks into a new folder track with this name. |
| `instrument_to_parent` | boolean | false turns off the instrument's own send to its parent, so only the new tracks are heard. |
| `outputs` (required) | array | One new track per output pair, created right after the instrument in this order. |
| `send_mode` | integer | Send mode: 0 post-fader (default), 1 pre-FX, 3 post-FX before the fader. |
| `track` (required) | integer | Track with the multi-out instrument (Kontakt, ML Drums ...). |

## `create_send`

Create a send between two tracks, optionally with level (dB) and pan. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `dest_channel` | integer | First destination channel of the pair (0 = channels 1/2). |
| `destination` (required) | integer | Destination track index. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `mode` | integer | Where the send taps the track: 0 = post-fader, 1 = pre-FX, 3 = post-FX before the fader. |
| `mono` | boolean |  |
| `pan` | number |  |
| `phase_inverted` | boolean |  |
| `source` (required) | integer | Source track index. |
| `source_channel` | integer | First source channel of the pair: 0 = channels 1/2, 2 = 3/4, 4 = 5/6 ...; -1 = no audio. |
| `volume_db` | number |  |

## `create_track`

Create a named track at the end of the current REAPER project. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `name` (required) | string | Name to assign to the new track. |

## `crop_to_active_take`

Keep only the active take of an item and delete the other takes (REAPER's crop to active take). Returns the takes that are left. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `track` (required) | integer | Zero-based track index. |

## `delete_automation_item`

Delete one automation item from an envelope. Returns the remaining automation items. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `envelope` (required) | ParamRef | Track envelope name (`Volume`, `Pan` …), or with `fx` the parameter name or index. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` | integer | FX index when the envelope belongs to an FX parameter. |
| `index` (required) | integer | Automation item index from `list_automation_items`. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `delete_envelope`

Delete a track envelope (Volume, Pan …) or an FX parameter envelope with all its points and automation items: the lane is removed from the track. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `envelope` (required) | ParamRef | Track envelope name (`Volume`, `Pan` …), or with `fx` the parameter name or index. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` | integer | FX index when the envelope belongs to an FX parameter. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `delete_ext_state`

Delete an ExtState key, in the project (default) or global scope. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `key` (required) | string |  |
| `scope` | string | "project" (default) or "global". |
| `section` (required) | string |  |

## `delete_item`

Delete one media item from a track (indexes from list_items). Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `track` (required) | integer | Zero-based track index. |

## `delete_marker`

Delete one marker or region by its number. Returns the remaining markers. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `is_region` | boolean | Pick the region (true) or the marker (false) when both have this number; default: the marker. |
| `number` (required) | integer | The marker or region number REAPER shows (`number` in `list_markers`). |

## `delete_midi_events`

Delete non-note MIDI events matching a kind, a CC controller and/or a time range, or all of them. Returns how many were deleted. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `all` | boolean | Delete every event that is not a note. |
| `controller` | integer | Only CC events of this controller. |
| `end_seconds` | number | Only events before this time. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `kind` | MidiEventKind | Only events of this kind. |
| `start_seconds` | number | Only events at or after this time. |
| `track` (required) | integer | Zero-based track index. |

## `delete_midi_notes`

Delete MIDI notes by index, or every note matching a pitch and/or time range, or all notes. Returns how many were deleted. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `all` | boolean | Delete every note. |
| `end_seconds` | number | Instead of indexes: delete notes starting before this time. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `indexes` | array | Note indexes from `list_midi_notes`. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `pitch` | integer | Instead of indexes: delete the notes of this pitch. |
| `start_seconds` | number | Instead of indexes: delete notes starting at or after this time. |
| `track` (required) | integer | Zero-based track index. |

## `delete_mixer_snapshot`

Delete a mixer snapshot from the current project. Fails when the name is invalid or no snapshot has that name. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `name` (required) | string | Snapshot name; saving under an existing name replaces it. |

## `delete_track`

Delete a track. With with_children also everything inside a folder track. The master track cannot be deleted. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `track` (required) | integer | Zero-based track index from `list_tracks` (the master track cannot be deleted). |
| `with_children` | boolean | For a folder track: also delete everything inside it. Default false (the children stay). |

## `describe_track`

Everything that sets the level and sound of one track: fader, pan, whole-chain FX enable state, FX chain with pin mappings, automation envelopes (volume, pan, mute, plugin parameters), sends, receives, parent. Notes call out what acts after the plugins, such as an active volume envelope that shifts a limiter's ceiling.

| Argument | Type | Description |
|---|---|---|
| `track` (required) | integer | Zero-based track index from `list_tracks`; -1 is the master track. |

## `diff_mixer_snapshots`

Compare mixer snapshot a with snapshot b, or with the mixer as it is now when b is omitted. Returns changes (track, field, from, to; volume_db, pan, mute, solo, phase_inverted, fx_enabled, fx_enabled:&lt;name&gt;, fx when the chain changed, fx_param:&lt;fx&gt;:&lt;param&gt; as normalized values, main_send, channels, send:&lt;destination&gt; and hardware_output:&lt;channel&gt;, each with .setting when it changed), added_tracks and removed_tracks. Changes nothing.

| Argument | Type | Description |
|---|---|---|
| `a` (required) | string | The snapshot to compare from. |
| `b` | string | The snapshot to compare to; omitted compares with the mixer as it is now. |

## `discover_drum_map`

Read the track's MIDI note map (drum map) for pitches 0-127: pitch, name and channel of every note name, from an instrument that exposes them or a loaded note name file. channel -1 names all channels; 0-15 names one channel. Empty when the track has no note names.

| Argument | Type | Description |
|---|---|---|
| `track` (required) | integer | Zero-based track index from `list_tracks`; -1 is the master track. |

## `drum_pattern`

Add a grid-based MIDI pattern to an existing item. Each row gives an explicit MIDI pitch and an equal-length grid of x hits and - rests; beat timing uses the supplied tempo, start, step and note length; optional swing (50-75 percent) delays odd steps. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `groove` | string | Named groove applied as swing. `shuffle` places off-beats at 66.7% of each pair. |
| `item` (required) | integer | Zero-based MIDI item index on the track. |
| `note_length_beats` (required) | number | Note duration in quarter-note beats; must not exceed `step_beats`. |
| `rows` (required) | array | Rows with explicit MIDI pitch and equal-length `x`/`-` grid. |
| `start_seconds` (required) | number | Pattern start in project seconds. |
| `step_beats` (required) | number | Distance between grid cells in quarter-note beats. |
| `swing` | number | Swing as the percent of each step pair at which the off-beat (odd) step lands: 50 is straight (default), 66.7 is triplet, up to 75. Note lengths are unchanged. |
| `tempo_bpm` (required) | number | Tempo used to convert beat positions to seconds. |
| `track` (required) | integer | Zero-based track index. |
| `velocity` | integer | MIDI velocity, 1-127 (default 100). |

## `duplicate_items`

Repeat items of one track after themselves: count copies of the block, each shifted by one more offset_seconds (default: the block's length, so the copies follow it back to back). Takes, MIDI, fades and FX are kept. Returns the new items' positions. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `count` | integer | How many copies to make (default 1, at most 256). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `items` (required) | array | Zero-based indexes of the items to repeat (`list_items`), treated as one block. |
| `offset_seconds` | number | Shift between one copy and the next, in seconds. Default: the length of the block, so the copies follow it back to back. |
| `track` (required) | integer | Zero-based track index. |

## `edit_midi`

Edit all notes of a MIDI item. operation=legato sets each note end to the next later note start (notes at the same start share that onset; the final onset keeps its lengths). scale_velocity multiplies velocities by percent (kept within 1-127). ramp_velocity sets velocity linearly by note start from from_velocity (first onset) to to_velocity (last onset). remove_overlaps ends a note at the next onset of the same pitch when it would still sound. Returns the number of notes changed. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `from_velocity` | integer | ramp_velocity: velocity 1-127 of the first onset. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `operation` (required) | MidiEditOperation | MIDI edit operation to apply. |
| `percent` | number | scale_velocity: percent of the current velocity, above 0 up to 1000 (80 softens, 120 pushes); results are kept within 1-127. |
| `to_velocity` | integer | ramp_velocity: velocity 1-127 of the last onset. |
| `track` (required) | integer | Zero-based track index. |

## `expect_project`

Name the project this session works on, by path or file name (with or without .rpp; see list_projects). From then on every tool that changes something is refused, changing nothing, while another project is active (for copy_items and copy_tracks: while the destination tab is another one), so that a tab switched by the user or another agent does not get the edits. The bridge checks in the same step as the edit. Reading tools and switch_project are not affected, and expected_project on one call overrides it. Without project the check is off. Set it again after saving under a new name.

| Argument | Type | Description |
|---|---|---|
| `project` | string | Path or file name of the project; leave out to switch the check off. |

## `explode_takes`

Spread the takes of one item into items of their own (REAPER's explode takes): in_place, in_order, tracks (a new track per extra take) or lanes (the fixed lanes of the track, for comping). The original item is replaced. Returns the mode, the number of takes and the tracks added. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `mode` (required) | ExplodeMode | `in_place`: one item per take at the same position; `in_order`: one after another; `tracks`: a new track for every take after the first; `lanes`: fixed lanes of the track (comp lanes). |
| `track` (required) | integer | Zero-based track index. |

## `export_fx_chain`

Write the FX of a track (all, or the ones named in fx) to an .RfxChain file with the plugin states inside: the way to keep a plugin sound (an amp setting, a vocal chain) as a file. REAPER has no function that writes plugin preset files. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` | array | Only these plugins: FX indexes or parts of their names. Default: the whole chain. |
| `path` (required) | string | Path of the `.RfxChain` file to write. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `export_midi_item`

Write the active MIDI take of an item to a format-0 .mid file with the take's own resolution and the project tempo and time signature at the item, so the notes keep their place. Muted events are left out. Acts on the active project tab. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `overwrite` | boolean | Replace the file when it exists (default false: the call fails). |
| `path` (required) | string | Absolute path of the .mid file to write. |
| `track` (required) | integer |  |

## `export_mix_template`

Export item-free REAPER track templates for named mix groups (default: DRUMS, BASS, GUITARS, VOCALS, MIX BUS, RETURNS). Preserves track FX, envelopes, folder descendants and internal receives; receives from tracks outside a group are omitted and reported. Also exports the master chain to master.RfxChain by default; set include_master_chain=false to skip it. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `directory` (required) | string | Destination directory for the .RTrackTemplate files. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `groups` | array | Optional track groups. Defaults to DRUMS, BASS, GUITARS, VOCALS, MIX BUS, RETURNS. |
| `include_master_chain` | boolean | Whether to also write the active project's master FX chain to master.RfxChain (defaults to true). |

## `find_silence`

List the silent stretches of an item's active take (read only; REAPER's audio accessor, with take FX, take volume and pitch). A stretch is silent while its peak over all channels stays below threshold_dbfs (default -50) for at least min_seconds (default 0.25); pad_seconds of sound is kept on each side so a cut along a span never clips an attack or a tail. Returns the spans in project seconds with their durations; nothing is split or deleted.

| Argument | Type | Description |
|---|---|---|
| `end_seconds` | number | End in seconds from the item start; default: the item end. |
| `item` (required) | integer | Item index on the track; its active take is read, with take FX, volume and pitch. |
| `min_seconds` | number | Shortest silence to report, in seconds (default 0.25). |
| `pad_seconds` | number | Sound kept on each side of a silence, in seconds, so a cut never clips an attack or a tail (default 0). |
| `start_seconds` | number | Start in seconds from the item start; default: the item start. |
| `threshold_dbfs` | number | Peak level in dBFS below which audio counts as silent (default -50). |
| `track` (required) | integer |  |

## `format_fx_param`

Show the text a plugin displays for a normalized parameter value, without changing the parameter.

| Argument | Type | Description |
|---|---|---|
| `fx` (required) | integer |  |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `param` (required) | ParamRef | Parameter index or name. |
| `track` (required) | integer |  |
| `value` (required) | number | Normalized value 0..1 to format. |

## `freeze_item_fx`

Render an item with its take and track FX into a new take (REAPER's apply FX to items, stereo), keeping the original as another take. The frozen take becomes active. Returns the item's takes. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `track` (required) | integer | Zero-based track index. |

## `get_action_state`

Read an action's name and on/off state (on, off, or null for an action without one), by numeric ID or named command.

| Argument | Type | Description |
|---|---|---|
| `command_id` (required) | ActionId | Numeric action ID or a named command such as `_SWS_SAVEALLSELTRK`. |

## `get_envelope_points`

Read the points of a track, FX parameter or take envelope: time, value (value_db for volume), shape and tension, with a time range, limit and offset. The result can be given to set_envelope_points unchanged; a part of the envelope carries start and end so that only that part is replaced. Points inside automation items are not included.

| Argument | Type | Description |
|---|---|---|
| `end` | number | Only points up to this time in seconds (inclusive). |
| `envelope` (required) | ParamRef | Envelope name (`Volume`, `Pan` …; take: `Volume`, `Pan`, `Mute`, `Pitch`), or with `fx` the parameter name or index. |
| `fx` | integer | FX index when the envelope belongs to an FX parameter. |
| `item` | integer | Item index on the track: read an envelope of its active take (with `fx`, of a take FX). |
| `limit` | integer | Most points to return (default 1000); points that share a time are not split. |
| `offset` | integer | Points to skip, from `next_offset`; an offset between points that share a time moves back to the first of them (the result says which). |
| `start` | number | Only points from this time in seconds (inclusive). |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `get_eq_bands`

Read the bands of a ReaEQ (on a track, or on a take FX chain with item): per band its index, name, type, enabled, frequency, gain, bandwidth (octaves, each with parameter index, normalized and shown value) and the Q that width amounts to. Change them with set_eq_band.

| Argument | Type | Description |
|---|---|---|
| `fx` (required) | integer | Zero-based FX index from `list_fx`. |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `get_ext_state`

Read ExtState: named values scripts keep by section and key. Scope project (default) is saved in the project file; without a key it lists every key of the section. REAPER keeps project keys in upper case and finds them in any case. Scope global is kept by REAPER for every project and needs a key. A missing key reads as value null.

| Argument | Type | Description |
|---|---|---|
| `key` | string | Key to read; without it every key of the section (project scope only). |
| `scope` | string | "project" (default): saved in the project file. "global": saved in REAPER's settings. |
| `section` (required) | string |  |

## `get_fx_pins`

Read an FX's pin mappings: which track channels (bitmask) feed each input pin and receive each output pin.

| Argument | Type | Description |
|---|---|---|
| `fx` (required) | integer | Zero-based FX index from `list_fx`. |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `get_grid`

Project tempo, time signature, grid size and the length of a bar in seconds: what one grid step or one bar means before moving anything. Give seconds or a bar to read the tempo and time signature in effect there.

| Argument | Type | Description |
|---|---|---|
| `bar` | integer | Alternative to seconds: bar number, starting at 1. |
| `beat` | number | Beat within the bar, starting at 1. Default 1. |
| `seconds` | number | Report the tempo and time signature in effect at this time in seconds (default: the project start). |

## `get_markers_at`

The last marker at or before a time and the region around it (null when there is none), at the edit cursor by default: where in the song a position is.

| Argument | Type | Description |
|---|---|---|
| `seconds` | number | Project time in seconds; default: the edit cursor. |

## `get_param_modulation`

Read the modulation of an FX parameter: on/off and baseline, the LFO (shape, speed, strength, phase, tempo sync), the audio control signal (attack, release, dB range, channel) and a parameter link.

| Argument | Type | Description |
|---|---|---|
| `fx` (required) | integer | FX index, or an address inside a container from `list_fx_tree`. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `param` (required) | ParamRef | Parameter index or name. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `get_project_info`

Read the current REAPER project: name, path, tempo, time signature, length, play rate (a render lasts length / play rate), sample rate and track count.

No arguments.

## `get_project_notes`

Read the project notes, title and author (Project Settings / Notes), and show_on_load: whether the saved project file opens the notes window on load, which blocks REAPER until it is closed (null for a project never saved). REAPER's API cannot change show_on_load.

No arguments.

## `get_region_render_matrix`

Read the region render matrix: every region (number, name, position, end) with the tracks it renders (-1 = master mix).

No arguments.

## `get_render_settings`

Read the project's current render settings (output folder, pattern, sample rate, bounds).

No arguments.

## `get_selection`

Read the selected tracks and items (track indexes, and track and item index pairs).

No arguments.

## `get_tempo_map`

List the tempo map: every tempo and time signature marker with its time (seconds and bar.beat), BPM and the time signature in effect there.

No arguments.

## `get_track`

Read one track in detail: fader, pan, mute/solo, whole-chain FX enabled state, folder depth, parent, channels, FX/send/receive/item counts. Track -1 is master.

| Argument | Type | Description |
|---|---|---|
| `track` (required) | integer | Zero-based track index from `list_tracks`; -1 is the master track. |

## `get_track_groups`

List the track groups a track belongs to, with the parameters it leads and follows in each.

| Argument | Type | Description |
|---|---|---|
| `track` (required) | integer | Zero-based track index from `list_tracks`; -1 is the master track. |

## `get_track_meters`

Read the live peak meters while the project plays or records: per track and channel (the first eight) the current peak and the held peak in dB (-150 is silence), and the loudest of each. Playback only: when the transport is stopped or paused the meters do not move and the result says so. Pick tracks (-1 is the master) or read all; reset_hold clears the held peak after reading. Read only.

| Argument | Type | Description |
|---|---|---|
| `reset_hold` | boolean | Clear the peak hold of the chosen tracks after reading it (default false). |
| `tracks` | array | Track indexes from `list_tracks`; -1 is the master track. Default: every track. |

## `get_transport`

Read the transport: state (stopped, playing, paused, recording), play position, edit cursor (seconds and bar.beat), time selection and loop range (null when empty) and whether repeat is on.

No arguments.

## `glue_items`

Glue the given items of one track into one new item, rendered with their FX (REAPER's glue, ignoring the time selection). Other items keep their selection; the glued item ends up selected. Returns its index, position and length. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `items` (required) | array | Zero-based indexes of the items to glue (`list_items`). |
| `track` (required) | integer | Zero-based track index. |

## `go_to_marker`

Move the edit cursor (and the play position while playing) to a marker or region, given by number or name. Returns the cursor position and the marker. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `is_region` | boolean | true for a region, false for a marker; without it a marker is preferred. |
| `name` | string | Marker or region name; with number, both must match. |
| `number` | integer | Marker or region number, as REAPER shows it (list_markers). |

## `health`

Check whether the REAPER Lua bridge is running. Never waits for a running command: while one holds REAPER (a long render) it reports busy {command, seconds, limit_seconds, over_limit} and connected stays true even though the heartbeat stops; only busy past its limit looks frozen. With a stale heartbeat and nothing running it adds dialog: {title, text, buttons, process_id} when a modal REAPER dialog is open (Windows; never pressed), null when none, "unknown" elsewhere.

No arguments.

## `humanize_midi`

Humanize MIDI notes: move starts by up to timing_ms earlier or later, change lengths by up to length_percent and velocities by up to velocity, at random but seeded (the same seed on the same notes gives the same result; the seed is returned). Optionally only one pitch or notes starting in a time range. Notes never start before the item. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `end_seconds` | number | Only notes starting before this project time in seconds. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `length_percent` | number | Largest change of a note length, shorter or longer, in percent (0-99). |
| `pitch` | integer | Only notes of this pitch. |
| `seed` | integer | Seed of the random numbers: the same seed on the same notes gives the same result. Default: a new seed, returned in the result. |
| `start_seconds` | number | Only notes starting at or after this project time in seconds. |
| `timing_ms` | number | Largest shift of a note start, earlier or later, in milliseconds (0-1000). |
| `track` (required) | integer | Zero-based track index. |
| `velocity` | number | Largest change of a velocity, lower or higher (0-127); results stay within 1-127. |

## `import_fx_chain`

Put the FX of an .RfxChain file on a track, after its existing FX (append) or instead of them (replace). Plugin states come with the file. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `mode` | string | `append` (default, after the FX the track has) or `replace`. |
| `path` (required) | string | Path of an `.RfxChain` file. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `import_midi`

Put the notes and CC of a .mid file on a track as a new MIDI item whose tick 0 is at position_seconds (a first note later in the file stays later) and whose end is the file's end of track. Tempo and time signature in the file are ignored unless import_tempo_map is true, which replaces the project tempo map with the file's (position_seconds must be 0); otherwise set the project tempo map first (set_tempo_map). Prefer this to insert_media for MIDI files. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `import_tempo_map` | boolean | Replace the project tempo map with the file's tempo and time signature events (needs position_seconds 0). Default false: the notes keep their quarter-note places at the project tempo. |
| `path` (required) | string | Absolute path of the .mid file. |
| `position_seconds` | number | Project time of the file's first tick in seconds (default 0). A first note later in the file stays later. |
| `track` (required) | integer |  |

## `import_tab`

Write a part from ASCII tab or a chord chart as a new MIDI item. Tab: systems of 4-7 string lines such as e|-0---3-|, highest string on top; a bar lasts one time signature (default the project's) and a note starts at its column's share of the bar, after one leading dash of padding; |: :| and xN repeat; 7b9 bends (up to 2 semitones, r releases) become pitch bends with one channel per string; x is skipped; each note gets a text event 's&lt;string&gt; f&lt;fret&gt;'. tuning lists the open strings from the lowest (default standard guitar, bass for 4-5 lines), capo raises them. Chart: lines like | C | Am F | % | N.C. |, chords sharing their bar, / holding the one before. The tempo is constant: bpm, default the project tempo. Everything is parsed before anything is written; lines that are neither are listed in ignored_lines. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `bpm` | number | Tempo; default: the project tempo at its start. |
| `capo` | integer | Capo fret, added to every string. |
| `denominator` | integer | Beat note (4, 8, ...); default: the project time signature. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `numerator` | integer | Beats per bar; default: the project time signature. |
| `octave` | integer | Root octave of chart chords (default 3). |
| `start_seconds` | number | Project time where the item starts (default 0). |
| `text` (required) | string | The ASCII tab or chord chart, lines separated by newlines. |
| `track` (required) | integer | Zero-based track index. |
| `tuning` | array | Open strings from the lowest, for example ["D2","A2","D3","G3","B3","E4"]. |
| `velocity` | integer | Velocity 1-127 (default 90). |

## `insert_automation_item`

Insert an automation item on an existing track or FX parameter envelope: from the envelope points in its range, or as a new instance of a pool. Returns the automation items. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `envelope` (required) | ParamRef | Track envelope name (`Volume`, `Pan` …), or with `fx` the parameter name or index. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` | integer | FX index when the envelope belongs to an FX parameter. |
| `length` (required) | number | Length in seconds. |
| `pool_id` | integer | Pool to make a new instance of (shares its contents); default: a new item from the envelope points in its range. |
| `position` (required) | number | Position in project seconds. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `insert_media`

Put an audio file on a track as a new item at a position in seconds. Returns position and length in seconds; for a MIDI file also length_qn in quarter notes. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `path` (required) | string | Absolute path of the audio file. |
| `position` | number | Item position in seconds (default 0). |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `inspect_reaper_windows`

Inspect REAPER process windows and visible owned dialogs without using the Lua bridge. Reports window titles, class names, static child text, and whether the main window responds.

No arguments.

## `list_automation_items`

List the automation items on a track or FX parameter envelope: pool, position, length, start offset, rate, baseline, amplitude, loop.

| Argument | Type | Description |
|---|---|---|
| `envelope` (required) | ParamRef | Track envelope name (`Volume`, `Pan` …), or with `fx` the parameter name or index. |
| `fx` | integer | FX index when the envelope belongs to an FX parameter. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `list_fx`

List the FX chain of a track, or with item of that item's active take (take FX), with indexes, names, bypass and offline state and parameter counts. The other FX tools take the same item argument, and input for the record-input chain.

| Argument | Type | Description |
|---|---|---|
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: list the FX of its active take instead of the track's. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `list_fx_param_choices`

List the distinct texts a choice parameter can show (shapes, modes, styles) with the normalized value for each.

| Argument | Type | Description |
|---|---|---|
| `fx` (required) | integer |  |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `param` (required) | ParamRef | Parameter index or name. |
| `steps` | integer | Sampling resolution across 0..1 (default 400). |
| `track` (required) | integer |  |

## `list_fx_params`

List the parameters of an FX with names, normalized values and formatted values (real units). Returns 200 parameters by default; `next_offset` is set when more remain. `name` filters by a part of the name. `compact` returns each parameter as an array.

| Argument | Type | Description |
|---|---|---|
| `compact` | boolean | Return each parameter as an array `[index, name, normalized, formatted, min, max]` (the field names come once in `columns`). |
| `fx` (required) | integer | Zero-based FX index from `list_fx`. |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `limit` | integer | Return at most this many parameters (default 200). When parameters remain, `next_offset` says where to continue. |
| `name` | string | Only parameters whose name contains this text (any case). |
| `offset` | integer | Skip this many parameters first. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `list_fx_presets`

List the presets of an FX by name, with the count and the current preset (empty when the parameters no longer match it). REAPER only names the current preset, so each one is selected in turn and the plugin is put back as it was.

| Argument | Type | Description |
|---|---|---|
| `fx` (required) | integer | Zero-based FX index from `list_fx`. |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `list_fx_tree`

List a track's FX as a tree: containers with the FX inside them, each with its address. An address inside a container works as `fx` in the other FX tools.

| Argument | Type | Description |
|---|---|---|
| `track` (required) | integer | Zero-based track index from `list_tracks`; -1 is the master track. |

## `list_hardware_outputs`

List a track's hardware outputs: output channel (1-based) and its name, mono, source channel, level, pan, mute, mode.

| Argument | Type | Description |
|---|---|---|
| `track` (required) | integer | Zero-based track index from `list_tracks`; -1 is the master track. |

## `list_inputs`

List the audio inputs (1-based channel and name) and MIDI input devices (index and name) REAPER can record from, for set_track record_input.

No arguments.

## `list_items`

List media items on a track with position, length, gain, mute, take pan, take channel mode, source channel count and source file. Take pan acts before the track FX. Returns 50 items by default (`item_count` says how many there are); `next_offset` is set when more remain.

| Argument | Type | Description |
|---|---|---|
| `limit` | integer | Return at most this many items (default 50). When items remain, `next_offset` says where to continue. |
| `offset` | integer | Skip the items before this index. |
| `track` (required) | integer | Zero-based track index from `list_tracks`; -1 is the master track. |

## `list_markers`

List project markers and regions with list index, marker number, name, position and region end (seconds) and color.

No arguments.

## `list_midi_events`

List the non-note MIDI events of an item in time order: CC (with shape), pitch bend (-8192..8191), program change, channel pressure, poly aftertouch, text, lyric, marker, cue and sysex (hex).

| Argument | Type | Description |
|---|---|---|
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `kinds` | array | Only these kinds (default: all events except notes). |
| `track` (required) | integer | Zero-based track index. |

## `list_midi_notes`

List the notes of a MIDI item: start/end in project seconds, pitch, velocity, channel, plus the note count per pitch (always for all notes). Returns 500 notes by default; `next_offset` is set when more remain. `compact` returns each note as an array.

| Argument | Type | Description |
|---|---|---|
| `compact` | boolean | Return each note as an array `[index, start_seconds, end_seconds, pitch, velocity, channel, muted]` (the field names come once in `columns`): about a quarter of the size. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track (`list_items`). |
| `limit` | integer | Return at most this many notes (default 500). When notes remain, `next_offset` says where to continue. |
| `offset` | integer | Skip this many notes first. |
| `pitch` | integer | Only notes of this MIDI pitch (the per-pitch counts always cover all notes). |
| `track` (required) | integer | Zero-based track index. |

## `list_mixer_snapshots`

List mixer snapshots saved in the current project's ExtState, sorted by name.

No arguments.

## `list_outputs`

List the audio outputs of the machine (1-based channel and name), for hardware outputs.

No arguments.

## `list_plugins`

Plugins used in the project (instances, first tracks) with the VST3 version found on disk; scope "installed" lists every plugin REAPER has installed (name, type, vendor, instrument or effect; filter by name and kind) so an instrument can be chosen for add_fx. REAPER keeps old DLLs loaded after an update, so restart it when the version on disk is newer than expected.

| Argument | Type | Description |
|---|---|---|
| `filter` | string | Only plugins whose name contains this text. |
| `kind` | string | With scope "installed": only "instrument" or only "effect" plugins. |
| `scope` | string | "project" (default): plugins used in the project. "installed": every plugin REAPER has installed. |

## `list_projects`

List open project tabs with path, dirty state and track count. All other tools act on the active tab.

No arguments.

## `list_sends`

List sends and receives of a track.

| Argument | Type | Description |
|---|---|---|
| `track` (required) | integer | Zero-based track index from `list_tracks`; -1 is the master track. |

## `list_stretch_markers`

List the stretch markers of an item's active take: position on the item and the source position that plays there.

| Argument | Type | Description |
|---|---|---|
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `track` (required) | integer | Zero-based track index. |

## `list_take_envelopes`

List the envelopes of an item's active take (Volume, Pan, Mute, Pitch, take FX parameters) with their state, point count and value range.

| Argument | Type | Description |
|---|---|---|
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `track` (required) | integer | Zero-based track index. |

## `list_take_markers`

List the take markers of an item's active take: source position, name and color.

| Argument | Type | Description |
|---|---|---|
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `track` (required) | integer | Zero-based track index. |

## `list_takes`

List the takes of an item: name, source file and which one is active.

| Argument | Type | Description |
|---|---|---|
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `track` (required) | integer | Zero-based track index. |

## `list_track_envelopes`

List automation envelopes of a track: volume, trim, pan, width and mute envelopes and plugin parameter envelopes, with active state, point count and value range (dB for volume).

| Argument | Type | Description |
|---|---|---|
| `include_all_parameters` | boolean | Also scan every plugin parameter for automation (slow on plugins with thousands of MIDI parameters). |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `list_track_lanes`

List the fixed item lanes of a track: per lane its name, whether it plays and the item indexes on it. explode_takes with mode lanes makes lanes from takes.

| Argument | Type | Description |
|---|---|---|
| `track` (required) | integer | Zero-based track index. |

## `list_tracks`

List REAPER tracks with zero-based indexes, names, GUIDs, volume and more. Returns 50 tracks by default; `next_offset` is set when more remain. `name` filters by a part of the name, `folder` keeps the tracks inside one folder track. `compact` returns each track as an array with fewer fields.

| Argument | Type | Description |
|---|---|---|
| `compact` | boolean | Return each track as an array `[index, name, guid, parent_index, folder_depth, volume_db, pan, mute, solo, fx_count, item_count]` (the field names come once in `columns`). |
| `folder` | integer | Only the tracks inside this folder track (its index), at any depth. |
| `limit` | integer | Return at most this many tracks (default 50). When tracks remain, `next_offset` says where to continue. |
| `name` | string | Only tracks whose name contains this text (any case). |
| `offset` | integer | Skip the tracks before this index. |

## `measure_change`

Measure, change, measure again, and undo the change unless it worked: runs the calls (as batch does) between two analyses of a track, or of one item when item is given (as analyze_track or analyze_item: items before track FX and the fader, so it sees edits to items, takes and take FX, not track FX or the fader). Returns before, after, their delta and the batch result. With require {metric, min and/or max} (a number of the analysis, such as integrated_lufs or peak_dbfs) the change is kept only when the second measurement is within the range; otherwise it is undone (kept false, and the undone steps are named). A call that fails undoes the calls before it and reports the error. Each call that works counts as one undo step, so put edits only in calls. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `calls` (required) | array | The edits, as for `batch`: a list of {tool, args}. Each call that works is one undo step, so list edits only (a read-only call would make the rollback undo too much). |
| `end_seconds` | number | End in the same time base; default: the end. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` | integer | Item index on the track: measure that item like `analyze_item` (with take FX); omit to measure the track like `analyze_track` (the items, before track FX and the fader). |
| `require` | MeasureRequire | Keep the change only when the measured `metric` of the second measurement is within `min` and `max` (at least one of them); otherwise it is undone. |
| `start_seconds` | number | Start in project seconds (track) or seconds from the item start (item); default: the start. |
| `track` (required) | integer | The track to measure, before and after. |

## `move_fx`

Move an FX to another position in the same chain; to_index is its final index. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer | Current zero-based FX index. |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `to_index` (required) | integer | Final zero-based FX index in the chain. |
| `track` (required) | integer |  |

## `move_fx_out_of_container`

Move an FX from inside a container (its address from list_fx_tree) to the top level of the track's chain, at a position (default: the end). Returns the FX tree. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer | Address of the FX inside a container, from list_fx_tree. |
| `position` | integer | Top-level position to put it at, from 0 (default: the end of the chain). |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `move_fx_to_container`

Move an FX (top-level index or address from list_fx_tree) into a container at any depth, at a position inside it (default: the end). Moving a container into itself or into a container inside it is refused. Addresses inside containers change after a move: use the returned FX tree. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `container` (required) | integer | Container: top-level index or address from list_fx_tree, at any depth. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer | FX to move: top-level index or address from list_fx_tree. |
| `position` | integer | Position inside the container, from 0 (default: the end). |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `move_items`

Move the items of tracks (or one item) in musical time: by bars, beats, the project grid or note values, optionally snapped to a grid, with the automation points. Negative values move earlier. dry_run only reports the from/to positions as seconds and bar.beat. Prefer this to moving by seconds: it stays on the grid. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `dry_run` | boolean | Only report what would move. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `include_envelopes` | boolean | Move the automation points of the tracks by the same musical distance (default true). |
| `item` | integer | Move only this item (index from `list_items`); needs exactly one track. |
| `snap_to` | string | Round every new position to this grid (same units as `unit`). |
| `tracks` (required) | array | Zero-based indexes of the tracks whose items move. |
| `unit` | string | `bar`, `beat`, `grid` (the project grid), `1/1`, `1/2`, `1/4`, `1/8`, `1/16`, `1/32` or `1/64`. Default `bar`. |
| `value` (required) | number | How many units to move: positive later, negative earlier, fractions allowed (0.5 bar). |
| `with_children` | boolean | Also move everything inside the folder tracks listed. |

## `move_track`

Move one track before another position (0-based `before_index`; the track count moves it to the end). Folder state is left alone: reorder first, then call set_track_folder_depth. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `before_index` (required) | integer | Zero-based index the track should end up before; the track count moves it to the end. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `index` (required) | integer | Zero-based index of the track to move (from `list_tracks`). |

## `new_project_tab`

Open a new empty project tab and make it active (the other tabs stay open). Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |

## `normalize_items`

Normalize the audio items of the chosen tracks with REAPER's own normalization (the one behind Item processing &gt; Normalize): the item gain is set so that the part of the source the item plays reaches target_db in peak, true_peak, lufs_i, lufs_m, lufs_s or rms. Replaces the existing item gain; take volume is kept. Use dry_run to see the gains first, exclude_tracks to skip drums or a reference. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `dry_run` | boolean | Only report what would change. |
| `exclude_tracks` | array | Zero-based track indexes to leave alone. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `mode` | string | peak (default), true_peak, lufs_i, lufs_m, lufs_s or rms. |
| `target_db` (required) | number | Normalization target in dB (0 or lower): dBFS for peak and true_peak, LUFS for the lufs modes, dB for rms. |
| `tracks` | array | Zero-based track indexes to normalize (default: every track). |

## `open_project`

Open an .rpp project in REAPER. Refuses when the current project has unsaved changes unless discard_unsaved is true. Loading can take minutes for heavy projects. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `discard_unsaved` | boolean | Open even if the current project has unsaved changes (they are lost). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `path` (required) | string | Absolute path of the .rpp file to open. |

## `probe_instrument_outputs`

Find out what a multi-out instrument plays on each output pair: renders every pair (outputs 1/2, 3/4 ...) of the track to its own file through temporary tracks, measures them and reports loudness, peak and the loudest frequency band per pair (silent pairs are marked). Temporary tracks are removed and the track's channels and mute are restored. Render a short busy range (start_seconds/end_seconds). Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `channels` | integer | How many instrument channels to probe; default: the largest output count of the track's FX. |
| `directory` (required) | string | Folder for the probe files (one WAV per output pair). |
| `end_seconds` | number |  |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `start_seconds` | number |  |
| `track` (required) | integer | Track with the multi-out instrument; it must have MIDI to play in the range. |

## `project_snapshot`

The whole project in one call: tracks with folder structure, fader, pan, mute, FX, sends and item counts, plus the master FX. Compare two snapshots to see what changed. Returns 50 tracks by default (`track_count` says how many there are); `next_offset` is set when more remain.

| Argument | Type | Description |
|---|---|---|
| `limit` | integer | Return at most this many tracks (default 50). When tracks remain, `next_offset` says where to continue. |
| `offset` | integer | Skip the tracks before this index. |

## `quantize_midi`

Quantize MIDI note starts to the project grid or a note value (1/1 to 1/64, triplets) with a strength in percent; lengths are kept unless ends is true. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `ends` | boolean | Quantize note ends too (default false: the length is kept). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `grid` | string | `grid` (the project grid, default), `1/1` … `1/64`, or triplets `1/4T`, `1/8T`, `1/16T`. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `pitch` | integer | Only notes of this pitch. |
| `strength` | number | How far to move toward the grid, 0-100 percent (default 100). |
| `track` (required) | integer | Zero-based track index. |

## `read_project_file`

Read a REAPER project file (.rpp) from disk without REAPER and without opening it: tempo, time signature, sample rate, length, and every track with folder depth and parent, fader (dB), pan, mute, solo, phase, master send, item count, FX (name and enabled) and sends (destination, level, mute, mode, channels), plus the master FX. The same shape as project_snapshot where the file holds the same facts; FX names are the plugin names as saved (a renamed FX shows its plugin name). Works while REAPER is closed or busy, for reviewing old projects. media: true adds `media`, to tell whether the project will open on another computer: each file the items use once, with the number of items, whether its path is relative, whether it exists and whether it lies outside the project folder, and totals. A file outside REAPER_MCP_ALLOWED_PATHS is not looked at (exists is null, counted as not_checked). Files held inside plugin states, such as sampler samples, are not listed.

| Argument | Type | Description |
|---|---|---|
| `media` | boolean | Also list the media files the items use and how the project addresses them (default false). |
| `path` (required) | string | Absolute path of the .rpp file to read. |

## `redo`

Redo steps undone before (default one). Returns the names of the redone steps and the next undo and redo. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `steps` | integer | How many steps to undo or redo (default 1). Stops early when the history ends. |

## `reload_bridge`

Re-read the bridge's Lua handlers inside REAPER after the bridge files were updated, without restarting REAPER.

No arguments.

## `remove_fx`

Delete an FX from a track by index. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer | Zero-based FX index from `list_fx`. |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `remove_hardware_output`

Remove a hardware output from a track. Returns the remaining hardware outputs. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `index` (required) | integer | Hardware output index from `list_hardware_outputs`. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `remove_send`

Remove one send from a track. The later sends of that track move down by one index; the result lists the sends that remain. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `send_index` (required) | integer | Send index from `list_sends`. |
| `source` (required) | integer | Source track index. |

## `rename_track`

Rename a REAPER track by its zero-based index from list_tracks. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `index` (required) | integer | Zero-based track index from `list_tracks`. |
| `name` (required) | string | New track name. |

## `render_project`

Render the whole project master mix to directory/name.&lt;ext&gt; in the project's saved render format or the one named by format (flac and mp3 too; only WAV files are checked for silence and length). sample_rate sets the rate of this render; the result states the rate of the written files and warns when it is not the project's and was not asked for. Deletes an old file with that name first (overwrite=false keeps it), lists the written files and warns when one is missing, silent (peak below -90 dBFS), much shorter than the range, or fed by an offline or missing source (refuse_offline=true refuses instead). Offline media whose file exists is brought online first and listed in brought_online. Never writes the project file unless fresh or save_after asks; project_dirty_before/after say whether the tab has unsaved changes. Blocks until the render finishes. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `bitrate_kbps` | integer | MP3 bit rate in kbps, only with format `mp3` (default 128). |
| `directory` (required) | string | Output directory. |
| `end_seconds` | number | Render only up to this time (seconds). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `format` | string | Output format: `pcm16`, `pcm24`, `float32` (WAV; keeps levels above 0 dBFS), `flac`, `mp3` or a raw base64 render config. Default: the project's saved format. |
| `fresh` | boolean | Save the project and open it again before rendering, so the render sees the saved state (default false). This writes the project file. |
| `mono` | boolean | Render one channel (default: the project's channel count). |
| `name` (required) | string | File name without extension; the extension comes from the project's render format. |
| `overwrite` | boolean | Delete the files this render is about to write (default true). REAPER itself never overwrites: it writes `NAME-001.wav` and leaves the old file, which a caller would then read by mistake. |
| `refuse_offline` | boolean | Refuse to render when an item that feeds the render has an offline or missing source (default false: the render runs and the result carries a warning naming the item). |
| `sample_rate` | integer | Sample rate in Hz of this render only; the saved render settings are put back. Default: the saved render rate (the result warns when it is not the project's). |
| `save_after` | boolean | Save the project after the render (default false). Without it and `fresh` the project file is not written. |
| `start_seconds` | number | Render only from this time (seconds); give together with end_seconds. Default: the whole project. |
| `tail_seconds` | number | Keep rendering this long after the end of the range, for reverb and delay tails; 0 turns the tail off. Default: the project's tail setting. |
| `timeout_seconds` | integer | Give up waiting after this many seconds (default 1800). |

## `render_regions`

Render every region to its own file, through the master mix or the region render matrix. Deletes the files about to be written first (overwrite=false keeps them), lists the written files and warns when one is missing or silent. Blocks until done. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `bitrate_kbps` | integer | MP3 bit rate in kbps, only with format `mp3` (default 128). |
| `directory` (required) | string | Output directory. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `format` | string | Output format: `pcm16`, `pcm24`, `float32`, `flac`, `mp3` or a raw base64 render config. Default: the project's. |
| `mono` | boolean | Render one channel (default: the project's channel count). |
| `overwrite` | boolean | Delete the files this render is about to write (default true). |
| `pattern` | string | File name pattern with REAPER wildcards; default `$region` (with the matrix `$region-$track`). |
| `sample_rate` | integer | Sample rate in Hz of this render only; the saved render settings are put back. Default: the saved render rate (the result warns when it is not the project's). |
| `tail_seconds` | number | Keep rendering this long after the end of the range, for reverb and delay tails; 0 turns the tail off. Default: the project's tail setting. |
| `timeout_seconds` | integer | Give up waiting after this many seconds (default 1800). |
| `use_matrix` | boolean | Render the tracks the region render matrix assigns to each region instead of the master mix. |

## `render_stems`

Render the given tracks as separate stem files (each track's own output including its children), using the project's saved render format and sample rate (format and sample_rate change them for this render; the result states the sample_rate of the written files and warns when it is not the project's and was not asked for). Deletes old stems with the same names first (overwrite=false keeps them), lists the written files, warns when one is missing, silent, much shorter than the range or fed by an offline or missing source (refuse_offline=true refuses instead; offline media whose file exists is brought online first, see brought_online), reports project_dirty_before/after and restores render settings and track selection afterwards. Never writes the project file unless fresh or save_after asks. Blocks until done. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `bitrate_kbps` | integer | MP3 bit rate in kbps, only with format `mp3` (default 128). |
| `directory` (required) | string | Output directory. |
| `end_seconds` | number | Render only up to this time (seconds). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `format` | string | Output format: `pcm16`, `pcm24`, `float32` (WAV; keeps levels above 0 dBFS), `flac`, `mp3` or a raw base64 render config. Default: the project's saved format. |
| `fresh` | boolean | Save the project and open it again before rendering, so the render sees the saved state (default false). This writes the project file. |
| `mono` | boolean | Render one channel (default: the project's channel count). |
| `overwrite` | boolean | Delete the files this render is about to write (default true). REAPER itself never overwrites: it writes `NAME-001.wav` and leaves the old file, which a caller would then read by mistake. |
| `pattern` | string | File name pattern; defaults to `$track`. |
| `refuse_offline` | boolean | Refuse to render when an item that feeds the render has an offline or missing source (default false: the render runs and the result carries a warning naming the item). |
| `sample_rate` | integer | Sample rate in Hz of this render only; the saved render settings are put back. Default: the saved render rate (the result warns when it is not the project's). |
| `save_after` | boolean | Save the project after the render (default false). Without it and `fresh` the project file is not written. |
| `start_seconds` | number | Render only from this time (seconds); give together with end_seconds. Default: the whole project. |
| `tail_seconds` | number | Keep rendering this long after the end of the range, for reverb and delay tails; 0 turns the tail off. Default: the project's tail setting. |
| `timeout_seconds` | integer | Give up waiting after this many seconds (default 3600). |
| `tracks` (required) | array | Zero-based indexes of the tracks to render, each as its own file named after the track. |

## `render_variants`

Render the same tracks as stems several times with different tracks muted or unmuted per variant (for example live only, trigger only, both). Saves and reopens the project before each render (unless fresh=false) and restores the original mutes at the end. With fresh=false the project file is not written unless save_after asks. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `bitrate_kbps` | integer | MP3 bit rate in kbps, only with format `mp3` (default 128). |
| `directory` (required) | string | Output directory. |
| `end_seconds` | number |  |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `format` | string |  |
| `fresh` | boolean | Save and reopen the project before each render (default true). This writes the project file. |
| `mono` | boolean | Render one channel (default: the project's channel count). |
| `overwrite` | boolean | Delete the files a render is about to write (default true). |
| `pattern` | string | File name pattern, default `$track-{variant}`. |
| `sample_rate` | integer | Sample rate in Hz of this render only; the saved render settings are put back. Default: the saved render rate (the result warns when it is not the project's). |
| `save_after` | boolean | Save the project after the render (default false). Without it and `fresh` the project file is not written. |
| `start_seconds` | number |  |
| `tail_seconds` | number | Keep rendering this long after the end of the range, for reverb and delay tails; 0 turns the tail off. Default: the project's tail setting. |
| `timeout_seconds` | integer | Give up waiting after this many seconds (default 3600). |
| `tracks` (required) | array | Zero-based indexes of the tracks to render as stems in every variant. |
| `variants` (required) | array |  |

## `restart_bridge`

Run the bridge script again in the REAPER behind this server's IPC directory (the process the heartbeat names, by posting the bridge's own action to its main window; another REAPER is left alone), then wait up to 60 s for the heartbeat: connected says whether it came. When that REAPER is not running it is started from the path in REAPER_MCP_REAPER_EXE (with the same resource directory); without the variable the call fails. With several REAPERs and a heartbeat that names none (an older bridge) nothing is touched. Never closes or kills a process. Windows only.

No arguments.

## `restore_mixer_snapshot`

Put the mixer back as a snapshot saved it, in one undo step. Tracks are found by their GUID, so a moved or renamed track is still found; a deleted track is listed in missing_tracks. An FX is restored only when the plugin at the same place has the saved name; others are listed in skipped_fx. Sends and hardware outputs become what was saved (missing ones are created, extra ones removed); a send to a deleted track is listed in skipped_sends. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `name` (required) | string | Snapshot name; saving under an existing name replaces it. |

## `reverse_items`

Add a take with the active take's content reversed, keeping the original as another take. The reversed take becomes active. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `track` (required) | integer | Zero-based track index. |

## `run_action`

Run a REAPER action by numeric ID or named command. Escape hatch for features without a dedicated tool; prefer adding a real tool. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `command_id` (required) | ActionId | Numeric action ID or a named command such as `_SWS_SAVEALLSELTRK`. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |

## `save_mixer_snapshot`

Save the mixer under a name in the project (ExtState, saved with the project): per track and the master the fader, pan, mute, solo, phase, FX chain enable, main send, channel count, sends, hardware outputs and each track FX's enabled state and parameters. Not media, envelopes, input, take or item FX. The same name replaces the snapshot. For a safe A/B of a mix: save, change, restore_mixer_snapshot or diff_mixer_snapshots. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `name` (required) | string | Snapshot name; saving under an existing name replaces it. |

## `save_project`

Save the current project in place, or save a copy to `path` (the project keeps its own path, unless `switch` is true: then the saved file becomes the open project, like Save project as). A missing folder of `path` is created. Returns `path` (the file written) and `project_path`; fails when the copy was not written. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `path` | string | Save a copy to this path instead of saving in place. |
| `switch` | boolean | With path: make the saved file the open project of this tab, like File &gt; Save project as (a later plain save writes to it). Default false: the open project keeps its own path. |

## `search_actions`

Search REAPER's action list (main section) for actions whose name holds every word of the query, in any order and case. Returns command_id, name, named_command for scripts and extensions, and state (on, off, or null for an action without an on/off state). truncated is true when more actions matched than the limit.

| Argument | Type | Description |
|---|---|---|
| `limit` | integer | Most actions to return (default 50). |
| `query` (required) | string | Words that must all be in the action's name, in any order and case. |

## `select_comp_lane`

Comp by lane: play only this fixed item lane of a track (one undo step). Returns the lanes. To mix parts of several takes, split the items first (split_items); choosing comp areas within a lane is not covered. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `lane` (required) | integer | Zero-based lane from `list_track_lanes`. |
| `track` (required) | integer | Zero-based track index. |

## `select_items`

Select items by track and item index (replacing the selection, or adding with add=true); an empty list clears it. Returns the selection. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `add` | boolean | Add to the current selection instead of replacing it. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `items` (required) | array | Items to select by track and item index; an empty list clears the selection. |

## `select_tracks`

Select tracks (replacing the selection, or adding with add=true); an empty list clears it. Some REAPER actions work on the selected tracks. Returns the selection. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `add` | boolean | Add to the current selection instead of replacing it. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `tracks` (required) | array | Zero-based track indexes to select; an empty list clears the selection. |

## `self_test`

Run a self-test against this REAPER: open a throwaway project tab, create a track, add ReaEQ, insert a generated tone, render one second, discard the project and close the tab, then report each check and whether your own tabs are as they were. Leaves no project or file behind. Stops without changing anything when the new tab cannot be told from yours. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |

## `set_action_state`

Switch a toggle action on or off: it runs only when its state differs from the one asked for, so calling twice is safe. Refuses an action without an on/off state (use run_action). Returns the state and whether it changed. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `command_id` (required) | ActionId | Numeric action ID or a named command such as `_SWS_SAVEALLSELTRK`. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `on` (required) | boolean | The state wanted: the action runs only when its state differs. |

## `set_active_take`

Choose the active take of an item by its index from list_takes, an empty take lane included. Returns the takes. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `take` (required) | integer | Zero-based take index from `list_takes`. |
| `track` (required) | integer | Zero-based track index. |

## `set_automation_item`

Change an automation item: position, length, start offset, rate, baseline, amplitude or loop. Returns the automation items. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `amplitude` | number | Amplitude, -1 to 1. |
| `baseline` | number | Baseline, 0 to 1. |
| `envelope` (required) | ParamRef | Track envelope name (`Volume`, `Pan` …), or with `fx` the parameter name or index. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` | integer | FX index when the envelope belongs to an FX parameter. |
| `index` (required) | integer | Automation item index from `list_automation_items`. |
| `length` | number | Length in seconds. |
| `loop` | boolean | Loop the contents over the item length. |
| `play_rate` | number | Playback rate of the contents. |
| `position` | number | Position in project seconds. |
| `start_offset` | number | Start offset into the contents in seconds. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `set_edit_cursor`

Move the edit cursor to a time in seconds or to a bar and beat. Returns the transport state. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `bar` | integer | Alternative to seconds: bar number, starting at 1. |
| `beat` | number | Beat within the bar, starting at 1 (fractions allowed). Default 1. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `move_view` | boolean | Scroll the arrange view to the cursor (default false). |
| `seconds` | number | Position in seconds. |
| `seek_play` | boolean | While playing, jump playback to the cursor (default false). |

## `set_envelope_active`

Switch an automation envelope on or off without deleting its points, to check what it does to the level. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `active` (required) | boolean | true switches the envelope on, false off (the points are kept). |
| `envelope` (required) | string | Track envelope name (`Volume`, `Pan`, `Mute`, `Trim Volume`, `Volume (Pre-FX)` ...), or the parameter name when `fx` is given. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` | integer | Plugin index when the envelope belongs to a plugin parameter. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `set_envelope_points`

Write automation points to a track envelope (Volume with value_db, Pan, or an FX parameter with fx), or with item to a take envelope. Replaces the existing points unless clear is false; start and end replace only that time range. A missing Volume or Pan envelope is created; the fader and pan stay as they were (reported as fader_db_before and fader_db_after), so the level heard is envelope plus fader. Use set_envelope_active to switch the envelope on or off. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `clear` | boolean | Delete the existing points first (default true). |
| `end` | number | Replace only the points up to this time in seconds (inclusive). |
| `envelope` (required) | value | `Volume` or `Pan` (created and shown if it does not exist), or, with `fx`, the parameter name or index. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` | integer | FX index when the envelope belongs to an FX parameter. |
| `item` | integer | Item index on the track: write an envelope of its active take (with `fx`, of a take FX). Point times then count from the item start. |
| `points` (required) | array |  |
| `start` | number | Replace only the points from this time in seconds (inclusive). |
| `track` (required) | integer |  |

## `set_eq_band`

Set one band of a ReaEQ in one undo step: band (index from get_eq_bands), and any of type (low_shelf, high_shelf, band, band_alt, band_alt2, low_pass, high_pass, all_pass, notch, band_pass, parallel_band_pass), frequency (Hz), gain_db, q or bandwidth_oct, enabled. Values are the ones ReaEQ shows; all are checked before anything changes. Returns the band as it is now. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `band` (required) | integer | Band index from `get_eq_bands`, starting at 0. |
| `bandwidth_oct` | number | Width in octaves, as ReaEQ shows it. |
| `enabled` | boolean |  |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `frequency` | number | Frequency in Hz. |
| `fx` (required) | integer | Zero-based FX index from `list_fx`. |
| `gain_db` | number | Gain in dB. |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `q` | number | Q; give this or bandwidth_oct. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |
| `type` | string | Band type, for example `band`, `low_shelf`, `high_pass` or `notch`. |

## `set_ext_state`

Set an ExtState value, for state an agent keeps for the next session: scope project (default) is saved with the project, scope global is kept by REAPER for every project (until REAPER quits, or for good with persist). Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `key` (required) | string |  |
| `persist` | boolean | Global scope: true keeps the value after REAPER restarts (default false). |
| `scope` | string | "project" (default): saved in the project file. "global": saved in REAPER's settings. |
| `section` (required) | string |  |
| `value` (required) | string |  |

## `set_fx_enabled`

Enable or bypass an FX (enabled), or take it offline and back (offline: unloads the plugin, keeps its settings; renders skip it and warn). Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `enabled` | boolean | false bypasses the FX. Give this, `offline` or both. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer |  |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `offline` | boolean | true unloads the plugin to free its memory and keeps its settings; false loads it again. |
| `track` (required) | integer |  |

## `set_fx_envelope`

Replace the automation envelope of an FX parameter with the given points (normalized values). Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer |  |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `param` (required) | ParamRef | Parameter index or name. |
| `points` (required) | array | Replaces all existing points of the parameter's automation envelope. |
| `track` (required) | integer |  |

## `set_fx_param`

Set one FX parameter by index or name, with value (0..1), display_value (plugin units, e.g. -18 for -18 dB) or display_text (e.g. Clean). The result shows the formatted value. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `display_text` | string | Text the plugin shows, for choice and switch parameters (for example "Clean" or "On"). |
| `display_value` | number | Number as the plugin shows it, in the plugin's own unit (for example -18 for "-18.0 dB", 1200 for "1.2 kHz"). Solved by bisection; the result shows the achieved formatted value. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer |  |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `param` (required) | ParamRef | Parameter index or name. |
| `track` (required) | integer |  |
| `value` | number | Normalized value from 0 to 1. |

## `set_fx_params`

Set many parameters of one FX at once. Each entry uses value (0..1), display_value (plugin units) or display_text. Per-entry failures are reported. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer |  |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `params` (required) | array | Parameters to set; a failed entry is reported and the rest still apply. |
| `track` (required) | integer |  |

## `set_fx_pins`

Set FX pin mappings (track-channel bitmask per input or output pin), for example to run a mono plugin on one channel of a stereo track. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer |  |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `pins` (required) | array |  |
| `track` (required) | integer |  |

## `set_fx_preset`

Load a named FX preset (as REAPER lists it for the plugin). Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer |  |
| `input` | boolean | Work on the record-input FX chain of the track (monitoring while recording) instead of its FX chain. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `preset` (required) | string | Preset name as REAPER lists it for the plugin. |
| `track` (required) | integer |  |

## `set_global_automation_override`

Set the global automation override for all tracks (none, trim_read, read, touch, write, latch, bypass). Track modes are set with set_track automation_mode. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `mode` (required) | AutomationOverride | `none` lets each track use its own mode; `bypass` turns all automation off. |

## `set_hardware_output`

Change a hardware output of a track: output channel, mono, source channel, level, pan, mute, mode. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `index` (required) | integer | Hardware output index from `list_hardware_outputs`. |
| `mode` | integer | 0 post-fader, 1 pre-FX, 3 post-FX. |
| `mono` | boolean | Mix to mono on the output channel. |
| `mute` | boolean |  |
| `output_channel` | integer | First output channel, starting at 1. |
| `pan` | number | Pan from -1 to 1. |
| `source_channel` | integer | First track channel to send, 0 = channels 1/2, 2 = 3/4 …; -1 sends no audio. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |
| `volume_db` | number | Level in dB (0 = unity). |

## `set_item`

Change one media item: gain (dB), mute, position, length, fades (length and shape), active take pan, channel mode, start offset, play rate, preserve pitch, pitch, source file, item color or active take color (`#rrggbb` or `none`). Only the given fields change. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `channel_mode` | string | Active take channel mode: normal, reverse_stereo, mono_mix, left or right. |
| `color` | string | Item color as `#rrggbb`, or `none` to remove the custom color. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fade_in` | number | Fade-in length in seconds (0 removes the fade). |
| `fade_in_shape` | FadeShape | Fade-in curve. |
| `fade_out` | number | Fade-out length in seconds (0 removes the fade). |
| `fade_out_shape` | FadeShape | Fade-out curve. |
| `item` (required) | integer | Zero-based item index on the track, from `list_items`. |
| `length` | number | Item length in seconds. |
| `mute` | boolean |  |
| `pitch` | number | Active take pitch in semitones (-12 one octave down, 12 one octave up; fractions allowed). |
| `play_rate` | number | Active take playback rate: 0.5 half speed, 1 normal, 2 double speed. |
| `position` | number | Item position on the timeline in seconds (use `move_items` or `set_item_position` for bars and beats). |
| `preserve_pitch` | boolean | Keep the pitch when the play rate changes. |
| `set_length` | boolean | With `source`: set the item length to the new file's length (default true). |
| `source` | string | Path of an audio file to play instead of the current source. |
| `start_offset` | number | Start offset of the take in its file (a slip edit), seconds. The audio appears on the timeline at position - start_offset; 0 plays the file from its start at the item position. |
| `take_color` | string | Active take color as `#rrggbb`, or `none` to remove the custom color. |
| `take_pan` | number | Active take pan from -1 (left) to 1 (right); acts before the track FX. |
| `track` (required) | integer | Zero-based track index from `list_tracks`. |
| `volume_db` | number | Item gain in dB (0 = unity). |

## `set_item_position`

Put one item at an absolute position given as bar and beat (or seconds), optionally snapped to a grid. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `bar` | integer | Bar number, starting at 1. |
| `beat` | number | Beat within the bar, starting at 1 (fractions allowed). Default 1. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `seconds` | number | Alternative to bar: a position in seconds. |
| `snap_to` | string | Round the position to this grid (`bar`, `beat`, `1/16` ...). |
| `track` (required) | integer |  |

## `set_items_time_base`

Set the time base of the items of the chosen tracks: time (stay at their seconds when the tempo map changes, the safe setting for recorded audio), beats, beats_position or default. Use before set_tempo_map on a project whose items must not move. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `time_base` | string | `time` (default: items stay at their position in seconds when the tempo map changes), `beats`, `beats_position` (only the position follows the beats) or `default` (the project's setting). |
| `tracks` | array | Zero-based track indexes (default: every track). |

## `set_marker`

Change one marker or region by its number: name, position, end (regions) or color. Fields that are not given keep their value. Returns all markers. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `color` | string | New color as `#rrggbb`. |
| `end_seconds` | number | New end in project seconds (regions only). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `is_region` | boolean | Pick the region (true) or the marker (false) when both have this number; default: the marker. |
| `name` | string | New name (an empty string clears it). |
| `number` (required) | integer | The marker or region number REAPER shows (`number` in `list_markers`). |
| `position_seconds` | number | New position in project seconds. |

## `set_media_offline`

Set every item that plays a media file offline (REAPER closes the file, so it can be overwritten) or online again; without path, all media of the project. Use before rewriting a WAV the project plays. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `offline` (required) | boolean | true closes the file (so it can be overwritten), false opens it again. |
| `path` | string | Path of the media file the items play. Default: all media of the project. |

## `set_midi_notes`

Change MIDI notes by index (from list_midi_notes): pitch, velocity, channel, start, end, mute. Fields that are not given keep their value. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `notes` (required) | array | The notes to change, by index; fields that are not given keep their value. |
| `track` (required) | integer | Zero-based track index. |

## `set_param_link`

Link an FX parameter to another FX parameter on the same track (it follows with a scale and offset), or remove the link with active=false. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `active` | boolean | false removes the link. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer | FX whose parameter follows. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `offset` | number | Offset added to the follower, -1 to 1. |
| `param` (required) | ParamRef | Parameter that follows, index or name. |
| `scale` | number | How far the follower moves per unit of the leader (negative inverts). |
| `source_fx` | integer | FX that leads (required unless active is false). |
| `source_param` | ParamRef | Parameter that leads, index or name. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `set_param_modulation`

Modulate an FX parameter with an LFO and/or an audio control signal (an envelope follower, for example from a sidechain), or turn modulation off. Fields that are not given keep their value. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `acs` | AcsSettings | Audio control signal (envelope follower) settings; fields that are not given keep their value. |
| `active` | boolean | Turn the parameter's modulation on or off (turning on an LFO or ACS turns it on). |
| `baseline` | number | Base value the modulation moves around, 0 to 1. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer | FX index, or an address inside a container from `list_fx_tree`. |
| `item` | integer | Item index on the track: work on the FX of its active take instead of the track's. |
| `lfo` | LfoSettings | LFO settings; fields that are not given keep their value. |
| `param` (required) | ParamRef | Parameter index or name. |
| `track` (required) | integer | Zero-based track index; -1 is the master track. |

## `set_project_notes`

Set the project notes, title or author; only the given fields change. The notes are saved with the project, a place to leave notes for the next session. Returns them. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `author` | string |  |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `notes` | string | The project notes (Project Settings / Notes); replaces them. |
| `title` | string |  |

## `set_project_sample_rate`

Set the project sample rate in Hz (Project Settings, 'Project sample rate'), for example 48000 or 96000. Marks the project as using its own rate. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `sample_rate` (required) | integer | Project sample rate in Hz, a whole number such as 44100, 48000 or 96000. |

## `set_record_range`

Prepare recording of one range without starting it: sets the time selection and loop to the range (seconds or bars), then mode punch turns on time selection auto-punch and puts the cursor lead_in_seconds before it, mode loop sets the normal record mode, repeat on and the cursor at the start. Returns what was set, the armed tracks and a warning when none is armed. Start with transport record. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `end_bar` | integer | Bar the range ends at (its start), so bars 2 to 4 are two bars. |
| `end_seconds` | number |  |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `lead_in_seconds` | number | Punch only: put the edit cursor this long before the range. |
| `mode` (required) | RecordRangeMode |  |
| `start_bar` | integer | First bar of the range, starting at 1. |
| `start_seconds` | number | Range start in seconds; give with end_seconds, or give bars instead. |

## `set_region_render_matrix`

Add tracks to (or remove them from) a region in the region render matrix; clear empties the region first. Returns the matrix. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `clear` | boolean | Remove every track from the region first. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `region` (required) | integer | Region number as REAPER shows it (`number` in `list_markers`). |
| `remove` | boolean | Remove these tracks from the region instead of adding them. |
| `tracks` (required) | array | Track indexes to add (or remove); -1 is the master mix. |

## `set_send`

Change level, pan, mute, source/destination channel pair, mono or phase of an existing send. Channel pairs are given by their first channel: 0 = 1/2, 2 = 3/4, 4 = 5/6 ... (a multi-out plugin such as Kontakt sends its outputs on channel pairs). Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `dest_channel` | integer | First destination channel of the pair (0 = channels 1/2). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `mode` | integer | Where the send taps the track: 0 = post-fader, 1 = pre-FX, 3 = post-FX before the fader. |
| `mono` | boolean |  |
| `mute` | boolean |  |
| `pan` | number |  |
| `phase_inverted` | boolean |  |
| `send_index` (required) | integer | Send index from `list_sends`. |
| `source` (required) | integer | Source track index. |
| `source_channel` | integer | First source channel of the pair: 0 = channels 1/2, 2 = 3/4, 4 = 5/6 ...; -1 = no audio. |
| `volume_db` | number |  |

## `set_stretch_markers`

Replace the stretch markers of an item's active take (an empty list removes them). Moving a marker's source_position away from its position stretches the audio between markers. Returns the markers. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `markers` (required) | array | The stretch markers of the active take; replaces the existing ones, an empty list removes them. |
| `track` (required) | integer | Zero-based track index. |

## `set_take_envelope_points`

Write the points of a take envelope of an item's active take (Volume with value_db, Pan, Mute, Pitch in semitones), creating it if missing. Times are seconds from the item start. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `clear` | boolean | Delete the existing points first (default true); an empty list then clears the envelope. |
| `envelope` (required) | TakeEnvelopeName | Take envelope of the active take: `Volume`, `Pan`, `Mute` or `Pitch` (created if missing). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `points` (required) | array | Points with times in seconds from the item start; Volume takes `value_db`, Pitch semitones as `value`. |
| `track` (required) | integer | Zero-based track index. |

## `set_take_markers`

Replace the take markers of an item's active take (named points in its source, an empty list removes them). Returns the markers. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based item index from `list_items`. |
| `markers` (required) | array | The take markers of the active take; replaces the existing ones, an empty list removes them. |
| `track` (required) | integer | Zero-based track index. |

## `set_tempo_map`

Write the project tempo map from markers given in quarter notes (the unit of a MIDI file or a Cubase tempo track): the first marker at 0, each marker's time follows from the tempi before it. Replaces the existing tempo markers unless clear is false. Use it before importing MIDI so notes land on the same bars as the audio. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `clear` | boolean | Remove the existing tempo markers first (default true). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `markers` (required) | array | Tempo markers in increasing quarter-note order, the first at 0. |

## `set_time_selection`

Set or clear the time selection, or with loop=true the loop range, by seconds or by bars and beats. With REAPER's default setting (loop points linked to time selection) the other range follows. Returns the transport state with both ranges. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `clear` | boolean | Remove the time selection (or, with loop, the loop range). |
| `end_bar` | integer | Alternative to end_seconds: bar number, starting at 1 (bar 5 ends the range at the start of bar 5). |
| `end_beat` | number | Beat within end_bar, starting at 1. Default 1. |
| `end_seconds` | number | End in seconds. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `loop` | boolean | Set the loop range instead of the time selection (default false). |
| `start_bar` | integer | Alternative to start_seconds: bar number, starting at 1. |
| `start_beat` | number | Beat within start_bar, starting at 1. Default 1. |
| `start_seconds` | number | Start in seconds. |

## `set_track`

Change track name, fader (dB), pan, mute, solo, phase, master send, channel count, the whole FX-chain enabled state, color, record arm, record input, monitoring, record mode, visibility in the track list and mixer, height or screen layouts. Only the given fields change. Track -1 is master. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `automation_mode` | AutomationMode | Track automation mode. |
| `channels` | integer | Number of track channels (even, 2-128), for example 34 so a multi-out instrument such as Kontakt can feed separate kit tracks through sends from channel pairs. |
| `color` | string | Track color as `#rrggbb`, or `none` to remove the custom color. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx_enabled` | boolean | Whether the track's entire FX chain is enabled. |
| `height` | number | Track height in pixels in the arrange view (0 = the default height, up to 2000). |
| `master_send` | boolean | Whether the track feeds its parent / master. |
| `mcp_layout` | string | Mixer screen layout of the track by name ("" = the theme default). |
| `monitor` | Monitor | Input monitoring: `off`, `on`, or `tape` (not while playing). |
| `mute` | boolean |  |
| `name` | string |  |
| `pan` | number | Pan from -1 (left) to 1 (right). |
| `phase_inverted` | boolean |  |
| `record_arm` | boolean | Arm the track for recording. |
| `record_input` | RecordInput | What the track records from; see `list_inputs` for the inputs of this machine. |
| `record_mode` | RecordMode | What recording captures: the input, the track output, or MIDI overdub / replace. |
| `show_in_mixer` | boolean | Show the track in the mixer. |
| `show_in_tcp` | boolean | Show the track in the track control panel (arrange view). |
| `solo` | boolean |  |
| `tcp_layout` | string | Arrange-view screen layout of the track by name ("" = the theme default). |
| `track` (required) | integer | Zero-based track index from `list_tracks`; -1 is the master track. |
| `volume_db` | number | Track fader in dB (0 = unity). |

## `set_track_folder_depth`

Set a track's folder depth: 1 starts a folder (the following tracks are its children), 0 is a normal track, -1 or lower closes that many folder levels after this track. Routing is not changed: a child with its parent send on feeds the folder track. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `depth` (required) | integer | 1 starts a folder, 0 is a normal track, -1 (or lower, down to -16) closes that many folder levels. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `index` (required) | integer | Zero-based track index. |

## `set_track_group`

Add a track to a track group (1-64) for some parameters (volume, pan, mute, solo, record_arm …) as lead, follower or both, or remove it with member=false. Returns the track's groups. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `group` (required) | integer | Group number, 1-64. |
| `member` | boolean | false removes the track from the group for these parameters (default true). |
| `params` (required) | array | Which parameters the group links. |
| `role` | GroupRole | `lead` (changes on this track move the group), `follow`, or `both` (default). |
| `track` (required) | integer | Zero-based track index. |

## `snap_midi_to_scale`

Snap every note in a MIDI item to the nearest pitch in a major or natural minor scale. Ties choose the lower pitch. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `root` (required) | integer | Scale tonic as a MIDI pitch class, 0 = C through 11 = B. |
| `scale` (required) | MidiScale | The major or natural minor scale. |
| `track` (required) | integer | Zero-based track index. |

## `split_at_transients`

Find where sound attacks in an item's active take (read through REAPER's audio accessor, with take FX, take volume and pitch) and optionally split the item there. A transient is a 5 ms window whose peak over all channels rises clearly above the previous window: sensitivity runs 0 to 1 (default 0.5) and higher catches softer attacks (at 0.5 a rise of about 14 dB, at 0 a rise of 24 dB, at 1 a rise of 3 dB). min_gap_seconds (default 0.05) ignores a rise closer than that to the previous position, so one ringing hit gives one split. A hit already sounding at the item start is not a split. Returns the split positions in project seconds; dry_run (default true) only reports them, set dry_run false to split the item at every position in one undo step. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `dry_run` | boolean | true (the default) only reports the positions; false splits the item at them. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Item index on the track; its active take is read, with take FX, volume and pitch. |
| `min_gap_seconds` | number | Shortest distance between two split positions in seconds (default 0.05). |
| `sensitivity` | number | 0 to 1: higher catches softer attacks (default 0.5: 14 dB rise, 0: 24 dB, 1: 3 dB). |
| `track` (required) | integer |  |

## `split_items`

Split every item of the given tracks that crosses a position (seconds, or bar and beat). The right part plays on from where the left part stops. Returns how many items were split. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `bar` | integer | Alternative to seconds: bar number, starting at 1. |
| `beat` | number | Beat within the bar, starting at 1 (fractions allowed). Default 1. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `seconds` | number | Split position in seconds. |
| `tracks` (required) | array | Zero-based indexes of the tracks whose items are split. |

## `strip_silence`

Cut the silent stretches out of an item and delete them (finds them like find_silence: peak below threshold_dbfs, default -50, for at least min_seconds, default 0.25; pad_seconds of sound is kept on each side). The item is split at the silence and the pieces next to each cut get fade_seconds fades (default 0.01) that lie inside the silence, so sound is never faded; a silence at the item's start or end is cut flush, a silence shorter than twice the fade or covering the whole item is left alone. The pieces are not moved: gaps remain where the silence was. dry_run (default true) only reports the cuts, in project seconds, and what they would remove; set dry_run false to apply them (one undo step). Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `dry_run` | boolean | true (the default) only reports the cuts; false splits the item and deletes the silence. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fade_seconds` | number | Fade length in seconds on each side of a cut, kept inside the silence (default 0.01). |
| `item` (required) | integer | Item index on the track; its active take is read, with take FX, volume and pitch. |
| `min_seconds` | number | Shortest silence to cut, in seconds (default 0.25). |
| `pad_seconds` | number | Sound kept on each side of a silence, in seconds (default 0). |
| `threshold_dbfs` | number | Peak level in dBFS below which audio counts as silent (default -50). |
| `track` (required) | integer |  |

## `switch_project`

Make another open project tab the active one.

| Argument | Type | Description |
|---|---|---|
| `index` (required) | integer | Zero-based project tab index from `list_projects`. |

## `transients_to_midi`

Write the attacks of an item of one drum (a close-miked kick, snare or tom, or an exported trigger track) as MIDI notes of one pitch on another track, in one new MIDI item over the same time span and in one undo step. Attacks are found as by split_at_transients (sensitivity, min_gap_seconds), a hit at the item start included; each note starts at its attack's project time (found to within 5 ms) and is not quantized (quantize_midi does that). The velocity follows the peak within peak_seconds (default 0.03) after the attack: 1 at quiet_dbfs (default -36) or below, 127 at loud_dbfs (default 0) or above, linear in dB between. An attack peaking under threshold_dbfs (default -60) is left out. Bleed from other drums gives false notes: raise the threshold; this is not for a full mix, chords or melody. dry_run (default true) only reports the count, times, peaks and velocities. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `channel` | integer | MIDI channel 0-15 (default 0). |
| `dry_run` | boolean | true (the default) only reports the notes; false writes them. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Item index on that track; its active take is read, with take FX, volume and pitch. |
| `loud_dbfs` | number | Peak level that gives velocity 127 (default 0). |
| `min_gap_seconds` | number | Shortest distance between two notes in seconds (default 0.05). |
| `note_seconds` | number | Length of each note in seconds, cut at the next note (default 0.05). |
| `peak_seconds` | number | How long after an attack its peak is looked for, in seconds (default 0.03). |
| `pitch` (required) | integer | Pitch of every note, 0-127 (General MIDI: 36 kick, 38 snare). |
| `quiet_dbfs` | number | Peak level that gives velocity 1 (default -36). |
| `sensitivity` | number | 0 to 1: higher catches softer attacks (default 0.5), as in split_at_transients. |
| `threshold_dbfs` | number | Attacks peaking under this level get no note (default -60). |
| `to_track` (required) | integer | Track that gets the new MIDI item. |
| `track` (required) | integer | Track of the audio item. |

## `transport`

Play, stop, pause or record, and/or turn repeat on or off. Record starts recording on the armed tracks. Returns the transport state afterwards. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `action` | TransportAction | `play`, `stop`, `pause` (toggles pause) or `record` (starts recording on armed tracks). |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `repeat` | boolean | Turn repeat (loop playback) on or off. |

## `transpose_midi`

Transpose every note in a MIDI item by semitones. Rejects changes that would put a pitch outside 0-127. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `item` (required) | integer | Zero-based index of the MIDI item on the track. |
| `semitones` (required) | integer | Semitones to add to every note, from -127 to 127. |
| `track` (required) | integer | Zero-based track index. |

## `tune_param`

Search one take FX parameter for a measured target: sets it, measures the track (as analyze_track, between start_seconds and end_seconds when given: take FX count, track FX and the fader do not) and repeats, first at min and max and then halving the range, at most max_steps values. Assumes the metric moves one way with the parameter. When a value comes within tolerance of target it is left set, as one undo step (reached true); otherwise nothing is changed (reached false) and the closest value and every trial are reported, so a target out of range shows after two trials. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `end_seconds` | number | End of the measured stretch; default: the end. |
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `fx` (required) | integer | Zero-based take FX index from `list_fx`. |
| `item` (required) | integer | Item index on the track: the FX is on its active take. |
| `max` | number | Highest normalized value tried (default 1). |
| `max_steps` | integer | The most values tried, 2 to 20 (default 10). |
| `metric` (required) | string | A number of the analysis, such as integrated_lufs, rms_dbfs or peak_dbfs. |
| `min` | number | Lowest normalized value tried (default 0). |
| `param` (required) | ParamRef | Parameter index or name. |
| `start_seconds` | number | Start of the measured stretch of the track in project seconds; default: the start. |
| `target` (required) | number | The value the metric should reach. |
| `tolerance` | number | How close is close enough (default 0.5). |
| `track` (required) | integer |  |

## `undo`

Undo the last steps in REAPER's undo history (default one). Returns the names of the undone steps and the next undo and redo. Checks expected_project when given.

| Argument | Type | Description |
|---|---|---|
| `expected_project` | string | Path or file name of the project to change; when another one is active the call is refused and nothing changes. |
| `steps` | integer | How many steps to undo or redo (default 1). Stops early when the history ends. |
