//! The attacks of a single-drum track as notes (#241): a pure decision over the samples.

use serde::Serialize;

use crate::audio::Audio;
use crate::transients;

/// How attacks are found and how their level becomes a velocity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// As for [`transients::find_transients`].
    pub sensitivity: f64,
    pub min_gap_seconds: f64,
    /// An attack that peaks under this level is not a hit (bleed, noise).
    pub threshold_dbfs: f64,
    /// How long after an attack its peak is looked for.
    pub peak_seconds: f64,
    /// A hit peaking at or under this level gets velocity 1.
    pub quiet_dbfs: f64,
    /// A hit peaking at or over this level gets velocity 127.
    pub loud_dbfs: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sensitivity: transients::DEFAULT_SENSITIVITY,
            min_gap_seconds: transients::DEFAULT_MIN_GAP_SECONDS,
            threshold_dbfs: -60.0,
            peak_seconds: 0.03,
            quiet_dbfs: -36.0,
            loud_dbfs: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Hit {
    /// Seconds from the start of the audio.
    pub time_seconds: f64,
    pub peak_dbfs: f64,
    pub velocity: u8,
}

/// The hits of the audio in time order. Unlike a split point, a hit that already sounds at the
/// start of the audio counts. The level is checked before the minimum gap, so a quiet rise under
/// the threshold cannot hide the hit that follows it.
pub fn find_hits(audio: &Audio, settings: &Settings) -> Vec<Hit> {
    let frames = audio.frames();
    let rate = f64::from(audio.rate);
    let frame = |seconds: f64| ((seconds * rate).round() as usize).min(frames);
    let peak = |from: f64, to: f64| {
        let (from, to) = (frame(from), frame(to));
        audio
            .channels
            .iter()
            .flat_map(|c| &c[from..to.max(from)])
            .fold(0.0f32, |m, v| m.max(v.abs()))
    };
    let dbfs = |value: f32| 20.0 * f64::from(value).max(1e-12).log10();
    let window = settings.peak_seconds.max(1.0 / rate);
    let mut rises = transients::find_transients(audio, settings.sensitivity, 0.0);
    if peak(0.0, transients::WINDOW_SECONDS) >= transients::FLOOR {
        rises.insert(0, 0.0);
    }
    let mut times: Vec<f64> = Vec::new();
    for (i, &time) in rises.iter().enumerate() {
        let apart = times
            .last()
            .is_none_or(|last| time - last >= settings.min_gap_seconds);
        // Up to the next rise only, so a quiet rise does not pass on the level of the hit after it.
        let next = rises.get(i + 1).copied().unwrap_or(f64::INFINITY);
        if apart && dbfs(peak(time, (time + window).min(next))) >= settings.threshold_dbfs {
            times.push(time);
        }
    }
    times
        .iter()
        .enumerate()
        .map(|(i, &time)| {
            let next = times.get(i + 1).copied().unwrap_or(f64::INFINITY);
            let peak_dbfs = dbfs(peak(time, (time + window).min(next)));
            Hit {
                time_seconds: time,
                peak_dbfs,
                velocity: velocity(peak_dbfs, settings.quiet_dbfs, settings.loud_dbfs),
            }
        })
        .collect()
}

/// Linear in dB from 1 at `quiet` to 127 at `loud`.
fn velocity(level: f64, quiet: f64, loud: f64) -> u8 {
    let position = ((level - quiet) / (loud - quiet)).clamp(0.0, 1.0);
    (1.0 + position * 126.0).round() as u8
}
