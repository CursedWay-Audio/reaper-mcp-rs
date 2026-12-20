//! Finding silent stretches in audio (#154): a pure decision over the samples, no REAPER access.

use serde::Serialize;

use crate::audio::Audio;

/// Length of one envelope window: a stretch counts as silent only when every sample of the window
/// is quiet, so the zero crossings of a loud low note never read as silence.
const WINDOW_SECONDS: f64 = 0.005;

/// A silent stretch, in seconds from the start of the audio.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Span {
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub duration_seconds: f64,
}

/// The silent stretches of `audio` that last at least `min_seconds`. A window is silent when its
/// peak over all channels is below `threshold_dbfs`. `pad_seconds` is kept as sound on each side
/// of every non-silent stretch, so a cut along a span never clips an attack or a tail; a span that
/// the padding shrinks below `min_seconds` is dropped.
pub fn find_silence(
    audio: &Audio,
    threshold_dbfs: f64,
    min_seconds: f64,
    pad_seconds: f64,
) -> Vec<Span> {
    let frames = audio.frames();
    let rate = f64::from(audio.rate);
    let window = ((WINDOW_SECONDS * rate).round() as usize).max(1);
    let threshold = 10f64.powf(threshold_dbfs / 20.0) as f32;
    let pad = pad_seconds.max(0.0);
    let min = min_seconds.max(0.0);
    let mut spans = Vec::new();
    let mut start: Option<usize> = None;
    let mut close = |from: usize, to: usize| {
        let (start_seconds, end_seconds) = (from as f64 / rate + pad, to as f64 / rate - pad);
        // A span at the very start or end of the audio has no sound on that side to protect.
        let start_seconds = if from == 0 { 0.0 } else { start_seconds };
        let end_seconds = if to == frames {
            to as f64 / rate
        } else {
            end_seconds
        };
        let duration_seconds = end_seconds - start_seconds;
        if duration_seconds > 0.0 && duration_seconds >= min {
            spans.push(Span {
                start_seconds,
                end_seconds,
                duration_seconds,
            });
        }
    };
    for from in (0..frames).step_by(window) {
        let to = (from + window).min(frames);
        let loud = audio
            .channels
            .iter()
            .flat_map(|c| &c[from..to])
            .any(|v| v.abs() >= threshold);
        match (loud, start) {
            (false, None) => start = Some(from),
            (true, Some(s)) => {
                close(s, from);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        close(s, frames);
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 s at 1 kHz: 0.1 s of sound, 0.4 s of silence, 0.1 s of sound, 0.4 s of silence.
    fn gapped() -> Audio {
        let mut samples = vec![0.0f32; 1000];
        for (i, s) in samples.iter_mut().enumerate() {
            if i < 100 || (500..600).contains(&i) {
                *s = if i % 2 == 0 { 0.5 } else { -0.5 };
            }
        }
        Audio {
            rate: 1000,
            channels: vec![samples.clone(), samples],
            integer: false,
        }
    }

    fn bounds(spans: &[Span]) -> Vec<(f64, f64)> {
        spans
            .iter()
            .map(|s| {
                (
                    (s.start_seconds * 1e6).round() / 1e6,
                    (s.end_seconds * 1e6).round() / 1e6,
                )
            })
            .collect()
    }

    #[test]
    fn known_gaps_are_found() {
        let spans = find_silence(&gapped(), -40.0, 0.1, 0.0);
        assert_eq!(bounds(&spans), vec![(0.1, 0.5), (0.6, 1.0)]);
        assert!((spans[0].duration_seconds - 0.4).abs() < 1e-9);
    }

    #[test]
    fn a_gap_shorter_than_the_minimum_is_ignored() {
        assert!(find_silence(&gapped(), -40.0, 0.5, 0.0).is_empty());
    }

    #[test]
    fn padding_keeps_sound_around_the_hits_and_drops_spans_it_closes() {
        let spans = find_silence(&gapped(), -40.0, 0.1, 0.05);
        // The tail of the audio has no sound after it, so only its start moves.
        assert_eq!(bounds(&spans), vec![(0.15, 0.45), (0.65, 1.0)]);
        // A 0.4 s gap padded by 0.2 s on both sides is gone; the tail keeps its far side.
        assert_eq!(
            bounds(&find_silence(&gapped(), -40.0, 0.1, 0.2)),
            vec![(0.8, 1.0)]
        );
    }

    #[test]
    fn audio_that_starts_silent_reports_its_first_span_from_zero() {
        let audio = Audio {
            rate: 1000,
            channels: vec![vec![0.0; 300]],
            integer: false,
        };
        assert_eq!(
            bounds(&find_silence(&audio, -60.0, 0.1, 0.05)),
            vec![(0.0, 0.3)]
        );
    }

    #[test]
    fn the_threshold_decides_what_is_quiet() {
        // 0.5 is -6 dBFS: silent against a -3 dBFS threshold, sound against -40.
        assert_eq!(find_silence(&gapped(), -3.0, 0.1, 0.0).len(), 1);
        assert!(find_silence(&gapped(), -3.0, 2.0, 0.0).is_empty());
    }

    #[test]
    fn a_quiet_channel_does_not_hide_a_loud_one() {
        let mut audio = gapped();
        audio.channels[1] = vec![0.0; 1000];
        assert_eq!(find_silence(&audio, -40.0, 0.1, 0.0).len(), 2);
    }

    #[test]
    fn empty_audio_has_no_spans() {
        let audio = Audio {
            rate: 1000,
            channels: vec![vec![]],
            integer: false,
        };
        assert!(find_silence(&audio, -40.0, 0.0, 0.0).is_empty());
    }
}
