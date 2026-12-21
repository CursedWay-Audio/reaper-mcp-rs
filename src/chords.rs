//! Chord names to MIDI notes (#156): parsing, voicing and timing as pure functions.
//!
//! The tempo is constant: every time comes from one `bpm`, so a progression over a tempo change
//! in the project does not follow the project's tempo map.

/// A parsed chord: the root and bass as pitch classes (0 = C) and the intervals above the root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub root: u8,
    pub intervals: &'static [u8],
    pub bass: Option<u8>,
}

/// How the notes of a chord are laid out in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Block,
    Strum,
    Arpeggio,
}

/// Timing and voicing of a progression. `beats_per_chord` defaults to `beats_per_bar`.
#[derive(Debug, Clone)]
pub struct Params {
    pub bpm: f64,
    pub beats_per_bar: u32,
    pub beats_per_chord: Option<f64>,
    pub start_seconds: f64,
    pub style: Style,
    pub octave: i32,
    pub velocity: i32,
    pub strum_ms: f64,
    pub arpeggio_step_beats: f64,
}

impl Params {
    pub fn new(bpm: f64) -> Self {
        Self {
            bpm,
            beats_per_bar: 4,
            beats_per_chord: None,
            start_seconds: 0.0,
            style: Style::Block,
            octave: 3,
            velocity: 90,
            strum_ms: 25.0,
            arpeggio_step_beats: 0.5,
        }
    }
}

/// One note to write, in project seconds.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PlannedNote {
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub pitch: u8,
    pub velocity: i32,
}

/// Chord qualities: the suffix after the root and the intervals above it in semitones.
const QUALITIES: &[(&[&str], &[u8])] = &[
    (&["", "maj", "M"], &[0, 4, 7]),
    (&["m", "min", "-"], &[0, 3, 7]),
    (&["7"], &[0, 4, 7, 10]),
    (&["maj7", "M7"], &[0, 4, 7, 11]),
    (&["m7"], &[0, 3, 7, 10]),
    (&["dim"], &[0, 3, 6]),
    (&["dim7"], &[0, 3, 6, 9]),
    (&["aug", "+"], &[0, 4, 8]),
    (&["sus2"], &[0, 2, 7]),
    (&["sus4"], &[0, 5, 7]),
    (&["6"], &[0, 4, 7, 9]),
    (&["m6"], &[0, 3, 7, 9]),
    (&["9"], &[0, 4, 7, 10, 14]),
    (&["add9"], &[0, 4, 7, 14]),
    (&["5"], &[0, 7]),
];

/// The most notes one progression may produce, so a tiny arpeggio step cannot flood the bridge.
const MAX_NOTES: usize = 20_000;

/// A note name (`C`, `F#`, `Bb`) at the start of `text`: its pitch class and the rest.
pub(crate) fn parse_note(text: &str) -> Option<(u8, &str)> {
    let mut chars = text.chars();
    let letter = match chars.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    Some(match rest.chars().next() {
        Some('#') => ((letter + 1) % 12, &rest[1..]),
        Some('b') => ((letter + 11) % 12, &rest[1..]),
        _ => (letter, rest),
    })
}

/// Parses a chord name such as `C`, `F#m7`, `Bbmaj7`, `Asus4` or `F/C`.
pub fn parse_chord(name: &str) -> Result<Chord, String> {
    let unknown = || format!("unknown chord {name:?}");
    let (head, bass) = match name.trim().split_once('/') {
        Some((head, bass)) => {
            let (pc, rest) = parse_note(bass).ok_or_else(unknown)?;
            if !rest.is_empty() {
                return Err(unknown());
            }
            (head, Some(pc))
        }
        None => (name.trim(), None),
    };
    let (root, quality) = parse_note(head).ok_or_else(unknown)?;
    let (_, intervals) = QUALITIES
        .iter()
        .find(|(suffixes, _)| suffixes.contains(&quality))
        .ok_or_else(unknown)?;
    Ok(Chord {
        root,
        intervals,
        bass,
    })
}

fn to_pitch(value: i32) -> Result<u8, String> {
    u8::try_from(value)
        .ok()
        .filter(|pitch| *pitch <= 127)
        .ok_or_else(|| format!("pitch {value} is outside 0-127; use another octave"))
}

/// The pitches of a chord in root position, ascending: the root at `12 * (octave + 1)` plus its
/// pitch class (middle C is octave 4). A slash bass is added below the lowest chord note.
pub fn voicing(chord: &Chord, octave: i32) -> Result<Vec<u8>, String> {
    let root = 12 * (octave + 1) + i32::from(chord.root);
    let mut pitches = Vec::new();
    if let Some(bass) = chord.bass {
        // The highest pitch with the bass pitch class that is below the root.
        let below = root - 1;
        pitches.push(to_pitch(below - (below - i32::from(bass)).rem_euclid(12))?);
    }
    for interval in chord.intervals {
        pitches.push(to_pitch(root + i32::from(*interval))?);
    }
    Ok(pitches)
}

/// Seconds per beat and the length of one chord in beats, after checking the parameters.
fn timing(params: &Params) -> Result<(f64, f64), String> {
    if !(params.bpm.is_finite() && params.bpm > 0.0) {
        return Err("bpm must be greater than 0".into());
    }
    if params.beats_per_bar == 0 {
        return Err("beats_per_bar must be at least 1".into());
    }
    let beats = params
        .beats_per_chord
        .unwrap_or(f64::from(params.beats_per_bar));
    if !(beats.is_finite() && beats > 0.0) {
        return Err("beats_per_chord must be greater than 0".into());
    }
    if !(params.start_seconds.is_finite() && params.start_seconds >= 0.0) {
        return Err("start_seconds must be 0 or more".into());
    }
    Ok((60.0 / params.bpm, beats))
}

/// The start and end of the whole progression in project seconds.
pub fn span_seconds(count: usize, params: &Params) -> Result<(f64, f64), String> {
    let (beat, beats) = timing(params)?;
    Ok((
        params.start_seconds,
        params.start_seconds + count as f64 * beats * beat,
    ))
}

/// Lays the chords out in time, one after another, each note ending at the end of its chord's
/// slot. Everything is checked before anything is returned, so a bad chord or parameter yields no
/// notes at all.
pub fn plan_notes(chords: &[Chord], params: &Params) -> Result<Vec<PlannedNote>, String> {
    let (beat, beats) = timing(params)?;
    if chords.is_empty() {
        return Err("give at least one chord".into());
    }
    if !(1..=127).contains(&params.velocity) {
        return Err("velocity must be 1-127".into());
    }
    if !(-1..=9).contains(&params.octave) {
        return Err("octave must be -1 to 9".into());
    }
    if params.style == Style::Strum && !(params.strum_ms.is_finite() && params.strum_ms >= 0.0) {
        return Err("strum_ms must be 0 or more".into());
    }
    let step = params.arpeggio_step_beats * beat;
    if params.style == Style::Arpeggio
        && !(params.arpeggio_step_beats.is_finite() && params.arpeggio_step_beats > 0.0)
    {
        return Err("arpeggio_step_beats must be greater than 0".into());
    }
    let slot = beats * beat;
    let strum = params.strum_ms / 1000.0;
    let mut notes = Vec::new();
    for (i, chord) in chords.iter().enumerate() {
        let pitches = voicing(chord, params.octave)?;
        let from = params.start_seconds + i as f64 * slot;
        let to = from + slot;
        let note = |start: f64, end: f64, pitch: u8| PlannedNote {
            start_seconds: start,
            end_seconds: end,
            pitch,
            velocity: params.velocity,
        };
        match params.style {
            Style::Block => notes.extend(pitches.iter().map(|p| note(from, to, *p))),
            Style::Strum => {
                if (pitches.len() - 1) as f64 * strum >= slot {
                    return Err(format!(
                        "strum_ms {} is too long for the notes of one chord",
                        params.strum_ms
                    ));
                }
                notes.extend(
                    pitches
                        .iter()
                        .enumerate()
                        .map(|(k, p)| note(from + k as f64 * strum, to, *p)),
                );
            }
            Style::Arpeggio => {
                if slot / step > MAX_NOTES as f64 {
                    return Err("arpeggio_step_beats is too small for the chord length".into());
                }
                let mut k = 0;
                while (k as f64) * step < slot - 1e-9 {
                    let start = from + k as f64 * step;
                    notes.push(note(
                        start,
                        (start + step).min(to),
                        pitches[k % pitches.len()],
                    ));
                    k += 1;
                }
            }
        }
        if notes.len() > MAX_NOTES {
            return Err(format!(
                "the progression would have more than {MAX_NOTES} notes"
            ));
        }
    }
    Ok(notes)
}

#[cfg(test)]
#[path = "chords_test.rs"]
mod tests;
