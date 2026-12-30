# What the tools do

A tour of the tools by task. Every tool with every argument is in the
[tool reference](reference.md). Track index `-1` is the master track everywhere; edits run inside
REAPER undo blocks.

## Bridge and REAPER

`health` reports whether the bridge heartbeat is fresh. It never waits for a running command: while
one holds REAPER (a long render) it adds `busy` with the command, the seconds it has run and its
limit, and `connected` stays true although REAPER may not update the heartbeat. A command that
cannot get its turn fails after 5 s with `REAPER is busy with <command> (started <n> s ago, limit
<limit> s)`. `busy.over_limit` true means the command ran past its limit and REAPER is likely stuck. `reload_bridge` re-reads the Lua handlers
after an update, without restarting REAPER. `audio_device` reads, closes or opens REAPER's audio
and MIDI devices.

On Windows, three tools work even when REAPER's Lua thread is stuck, because they do not go
through the bridge: `inspect_reaper_windows` reports REAPER processes, visible windows, owned
dialog text and whether the main window responds; `close_reaper_fx_windows` posts `WM_CLOSE` to
visible owned dialogs of that REAPER (the process the heartbeat names) whose title starts with the given `title_prefix`; `restart_bridge` runs the
bridge script again in the REAPER behind the IPC directory (the process the heartbeat names), or
starts that REAPER from `REAPER_MCP_REAPER_EXE` when it is not running. None of them terminates REAPER.

## The call log window

The action list in REAPER has `Script: reaper_mcp_log_window.lua` once the bridge has started. Its
window lists the latest calls the bridge ran, newest first: time, status (`ok`, `error`, or
`refused` while paused), duration in milliseconds and the command. **Pause changes** (or the P
key) makes the bridge refuse every command that may change something, a `batch` with one in it
included; the tools that read, the same ones as with `REAPER_MCP_READ_ONLY`, keep working. **Resume
changes** lifts it. Closing the window (Esc) does not: the pause lasts, also across a restart of
REAPER, until you resume.

![The call log window, paused](img/call-log-window.png)

- The log names the command the server sends to the bridge, which can differ from the tool: the
  analysis of a track shows as `read_audio`. Tools that do not go through the bridge are not listed.
- The log holds the last 200 calls and no arguments, results or error messages.
- The pause takes effect at the next command. A tool that sends several commands may stop halfway
  if you pause while it runs.
- It is a switch for you, not a security boundary: see [Security](security.md).

## Projects and tabs

`get_project_info` (name, tempo, time signature, track count, sample rate, length, and the play
rate: a render lasts length / play rate), `open_project`,
`save_project`, `set_project_sample_rate`. Project tabs: `list_projects`, `switch_project`,
`new_project_tab` and `close_project_tab`. Closing **requires `index`**, keeps the active tab
active and refuses a tab with unsaved changes or the last tab.

`get_project_notes` and `set_project_notes` read and write the project notes, title and author
(Project Settings / Notes), saved with the project: a place to leave notes for the next session.
`show_on_load` says whether the saved file opens the notes window on load, which blocks REAPER
(see [Configuration](configuration.md#blocking-windows)); REAPER's API cannot change it, so it is
read from the saved file and is null for a project never saved.

`get_ext_state`, `set_ext_state` and `delete_ext_state` keep named values by section and key.
Scope `project` (the default) is saved in the project file, and `get_ext_state` without a key lists
a section; REAPER keeps project keys in upper case and finds them in any case. Scope `global` is
kept by REAPER for every project, until it quits or, with `persist`, for good; it cannot be listed.

`save_mixer_snapshot` keeps the mixer under a name in the project (ExtState, so it is saved with the
project): per track and the master the fader, pan, mute, solo, phase, main send, channel count, sends,
hardware outputs, FX chain enable and each track FX's enabled state and parameters.
`restore_mixer_snapshot` puts it back in one undo step, finding tracks by GUID (a deleted one is listed
in `missing_tracks`, an FX that is not the same plugin at the same place in `skipped_fx`). Sends and
hardware outputs become what was saved, so ones added since are removed; a send to a deleted track is
listed in `skipped_sends`. `diff_mixer_snapshots` (read only) compares two snapshots, or one with the
mixer as it is now. Envelopes, input, take and item FX are not part of a snapshot.

For comping, `list_track_lanes` shows the fixed item lanes of a track and `select_comp_lane` plays one
of them alone (`explode_takes` with mode `lanes` makes lanes from takes). `set_record_range` prepares a
punch or loop recording of a range given in seconds or bars (time selection, loop, record mode, repeat,
cursor) and reports the armed tracks; it does not start recording.

`import_tab` writes ASCII tab or a chord chart (`| C | Am F | % |`) as a MIDI item. A tab bar lasts one
time signature and a note's time follows its column, after one leading dash of padding; `|: :|` and `xN`
repeat, `7b9` bends (up to 2 semitones) become pitch bends, and every note carries a text event with its
string and fret. `tuning` and `capo` set the open strings. The tempo is constant.

`project_snapshot` returns the whole project in one call: tracks, folders, faders, FX, sends, item
counts and master FX. Compare two snapshots to see what changed. `read_project_file` reads the same
facts from a saved `.rpp` file without REAPER, so it works while REAPER is closed or busy and on
old projects. It reads the file as saved: unsaved changes are missing, an FX shows its plugin name
and not a name it was renamed to, and sends are listed on their source track from the receives the
file stores. With `media: true` it also lists the media files of the items (each
once, with the number of items, relative or absolute, existing or not, inside the project folder or
not, and totals), to answer whether the project will open on another computer. Only files the
`REAPER_MCP_ALLOWED_PATHS` list allows are looked at; samples loaded inside plugins are not listed. `list_plugins` lists the plugins
in use with their instance count and the VST3 version on disk. REAPER keeps an old DLL loaded
after an update, so a newer version on disk needs a REAPER restart. Like `list_tracks`, `project_snapshot` and `list_items` return pages of 50: give
`limit` and `offset`, and continue at `next_offset` while it is set. A `batch` whose results add up to
more than a size limit gets a note (tool and size) instead of each result that does not fit; every call still runs.

### Staying in your own project

Edits go to the active project tab, and the user or another agent can switch it between two calls.
`expect_project` names the project of a session, by path or file name (with or without `.rpp`);
`expected_project` does the same for one call and overrides it. While another project is active,
every tool that changes something is refused and nothing changes. The bridge checks in the same
step as the edit, also before each call of a `batch`. For `copy_items` and `copy_tracks` the
destination tab counts. Reading tools and `switch_project` are not affected. After saving under a
new name, set it again. After updating the server, run `reload_bridge`: an older bridge cannot
check, so such calls are refused.

## Transport, cursor and undo

`get_transport` reads the play state (stopped, playing, paused, recording), the play position, the
edit cursor in seconds and bar.beat, the time selection, the loop range and whether repeat is on.
`transport` plays, stops, pauses or records (on the armed tracks) and turns repeat on or off.
`set_edit_cursor` moves the cursor to seconds or to a bar and beat; `set_time_selection` sets or
clears the time selection, or with `loop` the loop range, by seconds or bars. With REAPER's default
setting the loop points are linked to the time selection, so the other range follows.
`get_track_meters` reads the live peak and peak hold of tracks (or the master) in dB, per channel,
as REAPER's meters show them. It is for playback only: the meters move while the project plays or
records, and a stopped or paused transport returns silence with a note saying so.

`undo` and `redo` step through REAPER's undo history (`steps`, default one) and return the names of
the steps, for example `MCP: rename track`, so an agent can take back its own edits.

## Tracks and folders

`list_tracks`, `get_track`, `create_track`, `rename_track`, `delete_track`, and `set_track` for the
fader in dB, pan, mute, solo, phase, master send, channel count and the whole FX chain's enable
state. `list_tracks` returns pages (`limit`, `offset`, `next_offset`; 50 tracks by default) so that a big project
fits an MCP client's result size; `name` filters by a part of the name, `folder` keeps the tracks inside one folder
track, and `compact` returns arrays with fewer fields. `describe_track` shows everything that sets the level and sound of one track (fader, pan, FX
chain with pin mappings, envelopes, sends, receives) and notes what acts after the plugins, for
example an active volume envelope that shifts a limiter's ceiling.

`set_track` also sets the track color (`#rrggbb`, or `none`) and recording: `record_arm`,
`record_input` (`{"kind": "audio", "channel": 1, "channels": "stereo"}`, `{"kind": "midi",
"device": "all", "channel": 0}` or `{"kind": "none"}`), `monitor` (`off`, `on`, `tape`) and
`record_mode` (`input`, the track output in stereo or mono, `midi_overdub`, `midi_replace` …).
`list_inputs` names the audio inputs and MIDI devices of the machine. Track descriptions report all
of them.

`set_track` also sets the automation mode (`trim_read`, `read`, `touch`, `write`, `latch`,
`latch_preview`); `set_global_automation_override` overrides it for all tracks (`none` or
`bypass` among others). `set_track_group` puts a track in one of 64 track groups for chosen
parameters (`volume`, `pan`, `mute`, `solo`, `record_arm`, `polarity` …) as lead, follower or both,
and `get_track_groups` reads them back. `select_tracks`, `select_items` and `get_selection` set and
read the selection that some REAPER actions work on.

Folders: `move_track` reorders one track (`before_index`); `set_track_folder_depth` sets the
folder depth (1 starts a folder, 0 normal, -1..-16 closes levels). Reorder first, then set depths;
routing is not changed. `delete_track` with `with_children` also removes the inside of a folder.

Multi-output instruments such as Kontakt: `probe_instrument_outputs` renders a short range of
every output pair to its own file and reports what plays there (loudness, peak, loudest band;
silent pairs are marked), and `create_multiout_tracks` creates one track per output pair, each
fed by a send from the instrument.

## Templates and FX chains

`export_mix_template` writes item-free `.RTrackTemplate` files for the mix groups DRUMS, BASS,
GUITARS, VOCALS, MIX BUS and RETURNS, plus `master.RfxChain` unless `include_master_chain` is
false. It keeps FX, folder contents and the receives inside a group (remapped to template-local
indexes); receives from outside a group are dropped and counted in the result.

`apply_track_fx_template` copies only the static FX state of a named template track to a project
track. It keeps the destination's media, routing, pan, fader and non-FX envelopes. The default
`mode` is `replace`; `append` adds the FX after the existing chain and keeps its automation.

REAPER has no function that writes a plugin preset, so `export_fx_chain` writes the FX of a track
(all, or the ones named in `fx`) to an `.RfxChain` file with the plugin states inside, and
`import_fx_chain` puts such a file on a track (`append` or `replace`). Use a chain file for "this
guitar amp sound"; a whole group with its tracks, routing and FX is a track template.

## FX and parameters

`list_fx`, `add_fx`, `remove_fx`, `move_fx`, `set_fx_enabled`, presets with `list_fx_presets` (names
every preset and leaves the plugin as it was) and `set_fx_preset`, and pin mappings with `get_fx_pins` and `set_fx_pins`.

`set_fx_enabled` takes `enabled` (bypass), `offline` or both. An offline plugin is unloaded, which frees
its memory and keeps its settings; `list_fx` and `list_fx_tree` report it. The render tools
(`render_project`, `render_stems`, `render_variants`, `render_regions`) warn about each offline FX on the
chains they render, take FX included.

`input: true` makes `list_fx`, `add_fx`, `remove_fx`, `move_fx`, `set_fx_enabled` and the parameter,
preset, pin and ReaEQ tools work on the track's record-input chain (what a player hears through while
recording). That chain has no automation envelopes, so `set_fx_envelope` refuses it, and containers in
it are not addressed. On the master track the chain is REAPER's monitoring chain, which is not part of
the project, so it is refused.

`list_fx_params` returns pages the same way (200 parameters by default) with a `name` filter and `compact`.

Parameters: `list_fx_params`, `set_fx_param` and `set_fx_params` (several in one undo step). A
parameter is found by index, exact name or a case-insensitive part of the name, and set by
normalized value, by the number the plugin displays (`display_value`, solved by bisection) or by
its displayed text (`display_text`, for switches and choices). `list_fx_param_choices` lists the
texts a switch can show, and `format_fx_param` shows how the plugin would display a value.

`get_eq_bands` reads the bands of a ReaEQ (type, enabled, frequency, gain, bandwidth in octaves and the Q it
amounts to) so an agent need not know the parameter layout, and `set_eq_band` sets type, frequency, gain, Q
(or `bandwidth_oct`) and enabled of one band in one undo step. The parameters of ReaComp and ReaXcomp are
listed in the MCP resource `reaper-mcp://fx-layouts`.

FX containers (REAPER 7): `create_fx_container` adds one at the end of the chain, or with
`container` inside another container. `move_fx_to_container` moves an FX into a container at any
depth at a position, and `move_fx_out_of_container` moves one back to the top level. `list_fx_tree`
shows the chain as a tree with an address for every FX. An address inside a container works as `fx`
in the other FX tools. Addresses inside containers depend on the FX counts of the chains above, so
they change when FX are added, removed or moved: take them from the tree the move tools return.

Modulation: `set_param_modulation` drives a parameter from an LFO (shape, speed, strength, phase,
tempo sync) and/or an audio control signal (an envelope follower with attack, release and a dB
range, for example from a sidechain on channels 3/4) around a baseline; `set_param_link` makes a
parameter follow another FX parameter with a scale and offset; `get_param_modulation` reads all of
it.

Take FX: every tool in this section, the FX envelope and the modulation tools also take `item`;
with it they work on the FX chain of that item's active take instead of the track's
(`add_fx {"track": 2, "item": 0, "name": "ReaEQ"}`). FX chain files and containers are for tracks
only.

## Sends and routing

`list_sends`, `create_send`, `set_send`, `remove_send`. A send takes `source_channel` and
`dest_channel` (the first channel of a pair: 0 = 1/2, 2 = 3/4, 4 = 5/6 …; this is how a multi-out
plugin feeds several tracks), `mono`, `phase_inverted` and `mode` (0 post-fader, 1 pre-FX,
3 post-FX). REAPER cannot change the destination of a send: create the new one and remove the old
one.

Hardware outputs send a track straight to an output of the audio interface (a click for the drummer,
a headphone mix, outboard gear): `list_hardware_outputs`, `create_hardware_output`,
`set_hardware_output` and `remove_hardware_output` take a 1-based `output_channel` (see
`list_outputs`), `mono`, `source_channel`, level, pan, mute and mode like sends.

## Items and media

`list_items` reports position (also as bar.beat), length, gain, mute, take pan, channel mode,
source file, source channels and the take `start_offset`: a slip edit, so the file's audio appears
at `position - start_offset`. `set_item` changes gain, mute, position, length, `start_offset`,
take pan, channel mode and `source` (play another file). `insert_media` and `delete_item` add and
remove items; `set_items_time_base` sets how items follow tempo changes.

`normalize_items` uses REAPER's own normalization (the calculation behind Item processing >
Normalize): it sets the item gain so that the part of the source an item plays reaches
`target_db` in `peak`, `true_peak`, `lufs_i`, `lufs_m`, `lufs_s` or `rms`. `dry_run` only
reports.

`split_items` splits every item of the given tracks that crosses a position (seconds, or bar and
beat); the right part plays on from where the left part stops. `set_item` also sets fades (length
and shape: `linear`, `fast_start`, `fast_end`, `fast_start_steep`, `fast_end_steep`,
`slow_start_end`, `slow_start_end_steep`), the take's play rate with or without preserving pitch,
and its pitch in semitones; `list_items` reports them.

Takes: `list_takes`, `add_take` (another file as a new take; the active take stays unless
`activate`), `reverse_items` (reverse the active take as a new take, keeping the original),
`freeze_item_fx` (render the item with its take and track FX into a new active take, keeping the original),
`glue_items` (glue the given items of one track into one new item, rendered with their FX; the glued
item ends up selected, other items keep their selection), `explode_takes` (spread the takes of one item
into items in place, in order, on new tracks or in the fixed lanes of its track, for comping),
`crop_to_active_take` (delete all takes but the active one) and `set_active_take`. Stretch markers (`list_stretch_markers`, `set_stretch_markers`)
pin a source position to a position on the item, so the audio between markers stretches; take
markers (`list_take_markers`, `set_take_markers`) are named points in a take's source. Both set
tools replace the markers of the active take; an empty list removes them.

`set_media_offline` closes (or reopens) the file of every item that plays it, so the file can be
rewritten; otherwise REAPER holds it open (`PermissionError` on Windows). Without `path` it acts on
all media of the project.

## Musical time, tempo and markers

Move by musical time instead of seconds, which leave the grid as soon as the tempo is not round.
`move_items` moves the items of tracks (or one item) by bars, beats, the project grid or note
values (`1/4`..`1/64`), optionally snapped to a grid, with the automation points
(`include_envelopes`) and folder contents (`with_children`); `dry_run` shows the positions first.
`set_item_position` puts one item at a bar and beat; `get_grid` shows tempo, time signature, grid
size and the length of a bar.

`set_tempo_map` writes tempo markers given in quarter notes (the unit of a MIDI file or a Cubase
tempo track), so MIDI placed by seconds lands on the bars of the audio. `add_markers` adds markers
and regions by project seconds with an optional `#rrggbb` color; `list_markers` lists them. Each marker can also change the time signature (`numerator`, `denominator`); `get_tempo_map`
lists the markers with their bar.beat position and the signature in effect, and `get_grid` with
`seconds` or `bar` reports the tempo and signature at that point. `set_marker` changes one marker
or region by its number (name, position, end, color) and `delete_marker` removes one.
`go_to_marker` moves the edit cursor (and the play position while playing) to a marker or region
by number or name, and `get_markers_at` names the last marker at or before a time and the region
around it, at the edit cursor by default.

## MIDI

`create_midi_item`, `add_midi_notes` and `list_midi_notes` (start and end in project seconds,
pitch, velocity, note count per pitch, `pitch` filter). `discover_drum_map` reads a track's MIDI
note map (pitch, name, channel) from an instrument that exposes note names or a loaded note name
file; it is empty when the track has none. `drum_pattern` adds hits from equal-length
`x`/`-` grids. Each row uses an explicit MIDI pitch; tempo, start, step and note length define timing. Optional `swing` (50-75, default 50 = straight; 66.7 = triplet) moves every odd step to that percent of its step pair.
Optional `groove: "shuffle"` applies the same 66.7% timing; provide either `swing` or `groove`.
`set_midi_notes` changes notes by index
(pitch, velocity, channel, start, end, mute) and `delete_midi_notes` removes them by index, by pitch
and time range, or all. MIDI channels are 0-15 in these tools.

`list_midi_events`, `add_midi_events` and `delete_midi_events` handle everything that is not a
note: CC (with the curve to the next point: `square`, `linear`, `slow`, `fast_start`, `fast_end`,
`bezier`), pitch bend (-8192 to 8191), program change, channel pressure, poly aftertouch, text,
lyric, marker, cue and sysex events (bytes in hex without F0 and F7). `quantize_midi` moves note
starts toward the project grid or a note value (triplets too) with a strength in percent, keeping
lengths unless `ends` is true.

`humanize_midi` loosens notes at random within limits: starts move by up to `timing_ms` either way,
lengths change by up to `length_percent` and velocities by up to `velocity` (kept within 1-127), and
no note moves before the item start. The random numbers come from `seed`: the same seed on the same
notes gives the same result, and the result reports the seed used. `pitch` and a range of note
starts (`start_seconds`, `end_seconds`) limit which notes change.

`transpose_midi` adds `semitones` to every note and rejects the whole edit if any pitch would leave
0-127. `snap_midi_to_scale` moves every note to the nearest pitch in `major` or natural `minor`,
with `root` set to a pitch class from 0 (C) to 11 (B). Equal-distance choices use the lower pitch.
`edit_midi` with `operation: "legato"` sets each note end to the next later note start. Notes that
start together share that next onset, and notes at the final onset keep their existing lengths.
`edit_midi` with `operation: "scale_velocity"` multiplies every velocity by `percent` (80 softens, 120
pushes) and keeps the result within 1-127. `ramp_velocity` sets velocities linearly by note start,
from `from_velocity` at the first onset to `to_velocity` at the last (notes that start
together get the same value, and a single onset gets `from_velocity`). `remove_overlaps` ends a note at the next
onset of the same pitch when it would still be sounding; notes of other pitches and equal onsets are
left alone. All operations act on every note of the item and report how many notes changed.

`duplicate_items` repeats items of one track after themselves: `count` copies of the block, each shifted
by one more `offset_seconds` (default: the block's length, so the copies follow it back to back); takes,
MIDI, fades and FX are kept.

`copy_tracks` copies tracks of one open project tab to the end of another, without switching tabs: name,
color, folder structure (a folder comes with its children), fader, pan, FX with their state, envelopes,
items and the sends between the copied tracks. Hardware outputs are copied with the track. Sends to or from tracks that are not copied are listed in
`skipped_sends`; automation items, automation on receives, freeze data and track groups are not copied and are named in
`warnings`. `copy_tempo_map` works as in `copy_items`.

`copy_items` copies items (MIDI and audio) from a track of one open project tab to a track of another,
by tab index (`list_projects`), without switching tabs: position, length, takes, notes, CC, fades and
time base are kept. Notes are stored in quarter notes, so when the tempos differ the copy sounds at other
times; the result warns, and `copy_tempo_map` first replaces the destination's tempo and time-signature
markers with the source's. `export_midi_item` writes the active tab's MIDI item to a format-0 `.mid`
file (the take's resolution, the project tempo and time signature at the item; muted events are left
out). `import_midi` puts a `.mid` file on a track as one MIDI item whose tick 0 is at `position_seconds`:
unlike `insert_media`, a first note that is later in the file does not slide to the insert position,
and the item ends at the file's end of track.

## Automation

`set_envelope_points` writes the points of a track envelope: `Volume` with `value_db`, `Pan`, or an
FX parameter with `fx`; a missing envelope is created and shown. REAPER resets the fader or pan
when it creates a Volume or Pan envelope, so the tool puts them back and returns `fader_db_before`
and `fader_db_after`. The envelope holds only the points you give, so the level heard is envelope
plus fader: do not repeat the fader level in the points. `set_fx_envelope` does the same
for one FX parameter. `list_track_envelopes` lists volume, trim, pan, width, mute and plugin
envelopes with their state and range; `set_envelope_active` switches one on or off without
deleting it, and `delete_envelope` removes a track or FX parameter envelope with its lane.

`get_envelope_points` reads the points of a track, FX parameter or take envelope (`item`, and `fx`
for a take FX): time, `value_db` for volume or `value` for the rest, `shape` and `tension`, with
`start`, `end`, `limit` and `offset`. Its result can be given to `set_envelope_points` unchanged.
A part of the envelope (a time range or a page) carries `start` and `end`, so writing it back
replaces only that part. Points inside automation items are not returned.

Take envelopes: `set_take_envelope_points` writes the Volume (`value_db`), Pan, Mute or Pitch
(semitones) envelope of an item's active take, creating it if missing; point times are seconds
from the item start. `list_take_envelopes` lists them.

Automation items on an existing track or FX parameter envelope: `insert_automation_item` (from the
envelope points in its range, or as a new instance of a pool with `pool_id`), `set_automation_item`
(position, length, start offset, rate, baseline, amplitude, loop), `delete_automation_item` and
`list_automation_items`.

## Rendering

`get_render_settings`, `render_project`, `render_stems` and `render_variants`. Render tools delete
the files they are about to write (`overwrite: false` keeps them), because REAPER never overwrites
and writes `NAME-001.wav` next to the old file, which a caller then reads by mistake. The names
come from REAPER, so they are right for any format and for wildcard patterns. `format` takes
`pcm16`, `pcm24`, `float32` (WAV), `flac`, `mp3` (`bitrate_kbps`, default 128) or a raw render
configuration; `sample_rate`, `mono` and `tail_seconds` change the sample rate, the channels and the
tail for this render only. The saved render sample rate is not always the project's (in a project
whose sample rate was never set REAPER renders at 44100 Hz and saves that as the render rate), so
every render result, `render_regions` included, states the `sample_rate` of the written files and
warns when it differs from the project's and no `sample_rate` was given. The result also
lists the written files with their sizes and warns when one is missing. Each written WAV is
measured (`peak_dbfs`, `seconds`; other formats are marked `not_measured`) and a warning names a file that rendered silent (peak below
-90 dBFS) or is much shorter than the render range. Before rendering, the items that feed the
render are checked. Offline media whose file exists (REAPER can leave it offline after a switch
between project tabs) is brought online and listed in `brought_online`; `analyze_item` and
`analyze_track` do the same. A source that is still offline, or a missing file, adds a warning
naming item, track and file, and `refuse_offline: true` stops the render instead. The result carries
`project_dirty_before` and `project_dirty_after`. A render never writes the project file unless
asked: `fresh: true` saves and reopens the project before rendering, and `save_after: true` saves it
after the render (the project must have been saved once). Without them a change the render leaves in
the project, such as a track added by REAPER's "add rendered files to project" option, stays unsaved
in the tab. `render_variants` renders the same stems several times with different tracks muted per
variant and restores the mutes; `fresh` is on by default there, so it saves unless `fresh: false`.

`render_regions` renders every region to its own file (pattern `$region` by default), through the
master mix or, with `use_matrix`, through the region render matrix, with the same safe behaviour:
the files REAPER is about to write are deleted first and the written files are listed.
`get_region_render_matrix` and `set_region_render_matrix` read and set which tracks each region
renders (-1 is the master mix).

## Audio analysis

These work on WAV files and need no REAPER. `analyze_audio` reports integrated loudness, loudness
range, sample peak, samples above full scale, crest factor, stereo width and the spectrum in
third-octave and mixing bands, for a whole file or a time range. `compare_audio` compares two
files (for example a render against a reference) with the second turned to the loudness of the
first, so the band differences describe tone and not volume. Render analysis files as `float32`
(`render_project` and `render_stems` take a `format`) so that levels above 0 dBFS are not cut off.

`analyze_item` and `analyze_track` give the same numbers without a render: the bridge reads the
audio through REAPER's audio accessors at the project sample rate and the server analyses it. An
item is read from its active take, with take FX, take volume and pitch, in seconds from the item
start; a track is read in project time as its items play, before track FX, sends and the fader
(render to hear those). Both add `peaks`, an overview of `peak_windows` (default 20) stretches in
project time with the peak of each and `silent` below -60 dBFS, to find where something is loud or
quiet. One call reads at most 30 minutes. The numbers include the maximum short-term (3 s)
loudness and the true peak between the samples (4x oversampling).

Mixing decisions are often per section. `by: "regions"` measures every named region and `by:
"markers"` lets each marker start a section that ends at the next one (the last runs to the end of
the audio). There is one row per section, in project time (`analyze_item` cuts the sections to the
item), and every row after the first has `delta_previous`: its numbers, bands included, minus those
of the section before.

`measure_change` closes the loop on an edit: it analyses a track (or one item, with `item`), runs
`calls` as `batch` does, analyses again and returns `before`, `after` and their `delta`. With
`require` (`metric`, and `min` and/or `max`) the change is kept only when the second measurement is
in the range, for example `{"metric": "integrated_lufs", "min": -16, "max": -14}`; otherwise it is
undone and `kept` is false. A call that fails undoes the calls before it. It measures like
`analyze_track` and `analyze_item`, so it sees edits to items, takes and take FX, not track FX or the
fader. Each call that works counts as one undo step: put edits only in `calls`.

`tune_param` searches one take FX parameter for a measured target, for example the value that brings
the track to `rms_dbfs` -18 (measured like `analyze_track`, optionally between `start_seconds` and
`end_seconds`): it tries `min` and `max`, then halves the range, at most `max_steps`
times. A value within `tolerance` stays set as one undo step; otherwise nothing changes.

`find_silence` (read only) lists the silent stretches of an item's active take: where the peak over
all channels stays below `threshold_dbfs` (default -50) for at least `min_seconds` (default 0.25).
`pad_seconds` keeps that much sound on each side of a span so a cut never clips an attack or a
tail. The spans come in project seconds.

`strip_silence` cuts those stretches out of an item: it splits the item at each silence, deletes
the silent piece and gives the pieces next to the cut a short fade (`fade_seconds`, default 10 ms).
The fades lie inside the silence, so a cut removes `fade_seconds` less on each side and no sound is
faded; a silence at the item's start or end is cut flush, and one shorter than twice the fade or
covering the whole item is left alone. The pieces stay where they are (gaps remain). `dry_run` is
on by default and only reports the cuts and the seconds they would remove; pass `dry_run: false`
to apply them as one undo step.

`split_at_transients` finds the attacks in an item and, with `dry_run: false`, splits it at them.
A transient is a 5 ms window whose peak over all channels rises clearly above the previous window;
`sensitivity` (0 to 1, default 0.5) sets how small a rise counts, and `min_gap_seconds` (default
0.05) keeps a ringing hit to one split. The positions come in project seconds; `dry_run` is on by
default and only reports them. A hit already sounding at the item start is not a split.

`transients_to_midi` writes the attacks of one drum (a close-miked kick, snare or tom, or an exported
trigger track) as notes of one pitch into a new MIDI item on `to_track`, in one undo step. It finds
them as `split_at_transients` does, but a hit at the item start counts too. Each note starts at its
attack (within 5 ms) and is not quantized; `quantize_midi` does that. The velocity is 1 at
`quiet_dbfs` (default -36) and 127 at `loud_dbfs` (default 0), linear in dB between, from the peak in
the `peak_seconds` (default 0.03) after the attack. Attacks under `threshold_dbfs` (default -60) get
no note, and `note_seconds` (default 0.05) is the note length. `dry_run` is on by default: it reports
the count and each attack's time, peak and velocity, so choose the levels from it. Bleed from other
drums gives false notes; this is not for a full mix, chords or melody.

To judge the numbers, the server offers the MCP resource `reaper-mcp://loudness-targets` (JSON, the
same file as `skills/reaper-mcp/loudness-targets.json`): the integrated loudness and true-peak
maximum that streaming platforms and broadcast standards play at (Spotify, YouTube, Apple Music,
AES TD1008, EBU R 128, ATSC A/85), each with its source, and typical ranges of commercial masters by
genre as a starting point. The skill's master recipe compares `analyze_audio` against them.

`check_stems` checks a set of stems before delivery, from a list of files or a folder, optionally
with the mix they should add up to. It reports, each with the files concerned: a sample rate, bit
depth, length or channel count unlike that of the other stems; silent files; samples at or above
0 dBFS; two files with the same audio; unreadable files; and `mix_differs`, when the sum of the
stems is not the mix, with the level of the difference and the time of the largest one. A mix with
processing or a fader move on the master cannot match the sum, so `mix_differs` is expected there.
The levels are arguments: `silence_db` (default -90), `clip_db` (0) and `mix_difference_db` (-60).
Files that agree with each other can still be wrong for the delivery: give `sample_rate` and
`bit_depth` to have every file that differs from them reported.

## Batches and actions

`batch` runs a list of `{tool, args}` in one call and stops at the first error
(`continue_on_error` goes on). It runs the Lua handlers directly, so the arguments are the tools'
own. When the client sends a progress token, `batch` reports "n of m: tool" as each call starts,
and every second says how long it has waited and whether REAPER is busy (no heartbeat) or a dialog
is open. A total deadline (the sum of the calls' usual limits, at most `timeout_seconds`) is checked
between calls: past it, the calls not started get an error and `deadline_exceeded` is true. One call
that never returns is still cut by `timeout_seconds`. `open_project`, `render_project`,
`render_stems`, `render_variants` and `render_regions` send the same per-second progress (elapsed
time, busy and dialog notes) when the client sends a progress token.

`run_action` runs a REAPER action by numeric ID or named command: a stop-gap until a feature
gets its own tool.

To find an action and use it safely, `search_actions` looks up REAPER's action list (main section)
by words in the name and reports each action's ID, named command and on/off state.
`get_action_state` reads one action's state, and `set_action_state` switches a toggle action on or
off, running it only when its state differs, so calling it twice does not flip it back.
