//! Arguments of the MIDI editing tools. Times are project seconds and channels 0-15, as in
//! `list_midi_notes`.

use super::*;

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct CreateClickTrackArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// First project bar to click, starting at 1 (default 1).
    #[serde(default = "default_start_bar")]
    pub(crate) start_bar: u32,
    /// Number of bars to click, from 1 to 512.
    pub(crate) bars: u32,
}

fn default_start_bar() -> u32 {
    1
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct NoteChange {
    /// Note index from `list_midi_notes`.
    pub(crate) index: u32,
    /// New pitch, 0-127.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pitch: Option<i32>,
    /// New velocity, 1-127.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) velocity: Option<i32>,
    /// New MIDI channel, 0-15.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) channel: Option<i32>,
    /// New start in project seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// New end in project seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// Mute or unmute the note.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) muted: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetMidiNotesArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based index of the MIDI item on the track.
    pub(crate) item: i32,
    /// The notes to change, by index; fields that are not given keep their value.
    pub(crate) notes: Vec<NoteChange>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct DeleteMidiNotesArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based index of the MIDI item on the track.
    pub(crate) item: i32,
    /// Note indexes from `list_midi_notes`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) indexes: Option<Vec<u32>>,
    /// Instead of indexes: delete the notes of this pitch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pitch: Option<i32>,
    /// Instead of indexes: delete notes starting at or after this time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// Instead of indexes: delete notes starting before this time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// Delete every note.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) all: Option<bool>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MidiEventKind {
    Cc,
    PitchBend,
    Program,
    ChannelPressure,
    Aftertouch,
    Sysex,
    Text,
    Lyric,
    Marker,
    Cue,
    Copyright,
    TrackName,
    Instrument,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CcShape {
    Square,
    Linear,
    Slow,
    FastStart,
    FastEnd,
    Bezier,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct MidiEvent {
    /// Event kind.
    pub(crate) kind: MidiEventKind,
    /// Project time in seconds.
    pub(crate) time_seconds: f64,
    /// MIDI channel 0-15 for channel events (default 0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) channel: Option<i32>,
    /// cc: controller number 0-127.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) controller: Option<i32>,
    /// cc, channel_pressure, aftertouch: 0-127; pitch_bend: -8192 to 8191 (0 = center).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) value: Option<i32>,
    /// program: program number 0-127.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) program: Option<i32>,
    /// aftertouch: the note pitch 0-127.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pitch: Option<i32>,
    /// cc: curve from this event to the next one of the same controller.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) shape: Option<CcShape>,
    /// text, lyric, marker, cue, copyright, track_name, instrument: the text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) text: Option<String>,
    /// sysex: the bytes in hex without F0 and F7, for example "7E 7F 09 01".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) data: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct ListMidiEventsArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based index of the MIDI item on the track.
    pub(crate) item: i32,
    /// Only these kinds (default: all events except notes).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) kinds: Option<Vec<MidiEventKind>>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct AddMidiEventsArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based index of the MIDI item on the track.
    pub(crate) item: i32,
    /// The events to add.
    pub(crate) events: Vec<MidiEvent>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct DeleteMidiEventsArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based index of the MIDI item on the track.
    pub(crate) item: i32,
    /// Only events of this kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) kind: Option<MidiEventKind>,
    /// Only CC events of this controller.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) controller: Option<i32>,
    /// Only events at or after this time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// Only events before this time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// Delete every event that is not a note.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) all: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct QuantizeMidiArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based index of the MIDI item on the track.
    pub(crate) item: i32,
    /// `grid` (the project grid, default), `1/1` … `1/64`, or triplets `1/4T`, `1/8T`, `1/16T`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) grid: Option<String>,
    /// How far to move toward the grid, 0-100 percent (default 100).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) strength: Option<f64>,
    /// Quantize note ends too (default false: the length is kept).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) ends: Option<bool>,
    /// Only notes of this pitch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pitch: Option<i32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct HumanizeMidiArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based index of the MIDI item on the track.
    pub(crate) item: i32,
    /// Largest shift of a note start, earlier or later, in milliseconds (0-1000).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) timing_ms: Option<f64>,
    /// Largest change of a note length, shorter or longer, in percent (0-99).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) length_percent: Option<f64>,
    /// Largest change of a velocity, lower or higher (0-127); results stay within 1-127.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) velocity: Option<f64>,
    /// Seed of the random numbers: the same seed on the same notes gives the same result. Default:
    /// a new seed, returned in the result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) seed: Option<u32>,
    /// Only notes of this pitch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pitch: Option<i32>,
    /// Only notes starting at or after this project time in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// Only notes starting before this project time in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct TransposeMidiArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based index of the MIDI item on the track.
    pub(crate) item: i32,
    /// Semitones to add to every note, from -127 to 127.
    pub(crate) semitones: i32,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MidiScale {
    Major,
    Minor,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SnapMidiToScaleArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based index of the MIDI item on the track.
    pub(crate) item: i32,
    /// Scale tonic as a MIDI pitch class, 0 = C through 11 = B.
    pub(crate) root: i32,
    /// The major or natural minor scale.
    pub(crate) scale: MidiScale,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ChordStyle {
    /// All notes of a chord start together.
    Block,
    /// The notes start one after another, `strum_ms` apart.
    Strum,
    /// The notes play one at a time, cycling up through the chord.
    Arpeggio,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct ChordProgressionArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Chord names in order, for example ["C", "Am7", "F/C", "G7"]. Root A-G with # or b; qualities
    /// maj, m (min, -), 7, maj7 (M7), m7, dim, dim7, aug (+), sus2, sus4, 6, m6, 9, add9, 5; an
    /// optional slash bass such as F/C.
    pub(crate) chords: Vec<String>,
    /// Tempo in beats per minute, greater than 0. Constant: the project's tempo map is not read.
    pub(crate) bpm: f64,
    /// Beats in a bar (default 4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) beats_per_bar: Option<u32>,
    /// Beats each chord lasts (default: beats_per_bar).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) beats_per_chord: Option<f64>,
    /// Project time in seconds where the item starts (default 0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// How a chord is played (default block).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) style: Option<ChordStyle>,
    /// Octave of the chord roots, -1 to 9; 4 puts C at middle C, 60 (default 3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) octave: Option<i32>,
    /// Velocity 1-127 (default 90).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) velocity: Option<i32>,
    /// strum: delay between successive notes in milliseconds (default 25).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) strum_ms: Option<f64>,
    /// arpeggio: length of each note in beats (default 0.5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) arpeggio_step_beats: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct ImportTabArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// The ASCII tab or chord chart, lines separated by newlines.
    pub(crate) text: String,
    /// Tempo; default: the project tempo at its start.
    pub(crate) bpm: Option<f64>,
    /// Beats per bar; default: the project time signature.
    pub(crate) numerator: Option<u32>,
    /// Beat note (4, 8, ...); default: the project time signature.
    pub(crate) denominator: Option<u32>,
    /// Project time where the item starts (default 0).
    pub(crate) start_seconds: Option<f64>,
    /// Open strings from the lowest, for example ["D2","A2","D3","G3","B3","E4"].
    pub(crate) tuning: Option<Vec<String>>,
    /// Capo fret, added to every string.
    pub(crate) capo: Option<u8>,
    /// Root octave of chart chords (default 3).
    pub(crate) octave: Option<i32>,
    /// Velocity 1-127 (default 90).
    pub(crate) velocity: Option<i32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MidiEditOperation {
    Legato,
    ScaleVelocity,
    RampVelocity,
    RemoveOverlaps,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct EditMidiArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based index of the MIDI item on the track.
    pub(crate) item: i32,
    /// MIDI edit operation to apply.
    pub(crate) operation: MidiEditOperation,
    /// scale_velocity: percent of the current velocity, above 0 up to 1000 (80 softens, 120 pushes);
    /// results are kept within 1-127.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) percent: Option<f64>,
    /// ramp_velocity: velocity 1-127 of the first onset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) from_velocity: Option<i32>,
    /// ramp_velocity: velocity 1-127 of the last onset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) to_velocity: Option<i32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct DiscoverDrumMapArgs {
    /// Zero-based track index from `list_tracks`; -1 is the master track.
    pub(crate) track: i32,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct TransientsToMidiArgs {
    /// Track of the audio item.
    pub(crate) track: i32,
    /// Item index on that track; its active take is read, with take FX, volume and pitch.
    pub(crate) item: i32,
    /// Track that gets the new MIDI item.
    #[serde(skip_serializing)]
    pub(crate) to_track: i32,
    /// Pitch of every note, 0-127 (General MIDI: 36 kick, 38 snare).
    #[serde(skip_serializing)]
    pub(crate) pitch: u8,
    /// MIDI channel 0-15 (default 0).
    #[serde(skip_serializing)]
    pub(crate) channel: Option<u8>,
    /// Length of each note in seconds, cut at the next note (default 0.05).
    #[serde(skip_serializing)]
    pub(crate) note_seconds: Option<f64>,
    /// 0 to 1: higher catches softer attacks (default 0.5), as in split_at_transients.
    #[serde(skip_serializing)]
    pub(crate) sensitivity: Option<f64>,
    /// Shortest distance between two notes in seconds (default 0.05).
    #[serde(skip_serializing)]
    pub(crate) min_gap_seconds: Option<f64>,
    /// Attacks peaking under this level get no note (default -60).
    #[serde(skip_serializing)]
    pub(crate) threshold_dbfs: Option<f64>,
    /// How long after an attack its peak is looked for, in seconds (default 0.03).
    #[serde(skip_serializing)]
    pub(crate) peak_seconds: Option<f64>,
    /// Peak level that gives velocity 1 (default -36).
    #[serde(skip_serializing)]
    pub(crate) quiet_dbfs: Option<f64>,
    /// Peak level that gives velocity 127 (default 0).
    #[serde(skip_serializing)]
    pub(crate) loud_dbfs: Option<f64>,
    /// true (the default) only reports the notes; false writes them.
    #[serde(skip_serializing)]
    pub(crate) dry_run: Option<bool>,
}
