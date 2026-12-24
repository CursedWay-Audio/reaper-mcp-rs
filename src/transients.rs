//! Finding transients (attacks) in audio (#154): a pure decision over the samples, no REAPER access.

use crate::audio::Audio;

/// Length of one envelope window: a hit is a rise between two of these, so its position is found
/// to within one window.
pub const WINDOW_SECONDS: f64 = 0.005;

/// A window quieter than this (-60 dBFS) cannot start a transient.
pub const FLOOR: f32 = 0.001;

/// Smallest rise a transient must make at sensitivity 0 (only clear attacks), in dB.
const HARDEST_RISE_DB: f64 = 24.0;

/// Smallest rise a transient must make at sensitivity 1 (even soft attacks), in dB.
const EASIEST_RISE_DB: f64 = 3.0;

/// Sensitivity when the caller gives none.
pub const DEFAULT_SENSITIVITY: f64 = 0.5;

/// Shortest distance between two attacks when the caller gives none, in seconds.
pub const DEFAULT_MIN_GAP_SECONDS: f64 = 0.05;

/// The positions (seconds from the start of the audio) of attacks that rise clearly above the
/// previous window. `sensitivity` runs from 0 (only large rises count) to 1 (small rises count
/// too) and is clamped to that range. `min_gap_seconds` is the shortest distance between two
/// positions: a rise closer than that to the previous one is ignored. A hit already sounding in
/// the first window has no attack to report.
pub fn find_transients(audio: &Audio, sensitivity: f64, min_gap_seconds: f64) -> Vec<f64> {
    let frames = audio.frames();
    let rate = f64::from(audio.rate);
    let window = ((WINDOW_SECONDS * rate).round() as usize).max(1);
    let rise_db =
        HARDEST_RISE_DB - (HARDEST_RISE_DB - EASIEST_RISE_DB) * sensitivity.clamp(0.0, 1.0);
    let ratio = 10f64.powf(rise_db / 20.0) as f32;
    let gap = min_gap_seconds.max(0.0);
    let peak = |from: usize, to: usize| {
        audio
            .channels
            .iter()
            .flat_map(|c| &c[from..to])
            .fold(0.0f32, |m, v| m.max(v.abs()))
    };
    let mut positions = Vec::new();
    let mut previous = if frames > 0 {
        peak(0, window.min(frames))
    } else {
        0.0
    };
    let mut last = f64::NEG_INFINITY;
    for from in (window..frames).step_by(window) {
        let to = (from + window).min(frames);
        let current = peak(from, to);
        let time = from as f64 / rate;
        if current >= FLOOR && current >= previous * ratio && time - last >= gap {
            positions.push(time);
            last = time;
        }
        previous = current;
    }
    positions
}
