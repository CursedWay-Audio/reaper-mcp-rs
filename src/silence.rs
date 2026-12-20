//! Finding silent stretches in audio (#154): a pure decision over the samples, no REAPER access.

use serde::Serialize;

use crate::audio::Audio;

/// Length of one envelope window: a stretch counts as silent only when every sample of the window
/// is quiet, so the zero crossings of a loud low note never read as silence.
const WINDOW_SECONDS: f64 = 0.005;

/// Times closer than this (a microsecond) are the same moment.
const EPSILON: f64 = 1e-6;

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

/// A range to cut out of an item, in project seconds, with the fades of the pieces on each side.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cut {
    pub start_seconds: f64,
    pub end_seconds: f64,
    /// Fade-out of the kept piece before the cut (0 when the cut starts at the item start).
    pub fade_out_seconds: f64,
    /// Fade-in of the kept piece after the cut (0 when the cut ends at the item end).
    pub fade_in_seconds: f64,
}

/// The cuts that remove `spans` (project seconds) from an item running `item_start..item_end`.
/// The fades lie inside the silence: a cut inside the item keeps `fade_seconds` of each side of
/// the span, so the kept pieces fade out and in over silence and no sound is touched; a span at
/// the item's start or end is cut flush on that side. A span left empty by that (shorter than
/// twice the fade) and a span covering the whole item are not cut. A fade never exceeds half of
/// the piece it sits on.
pub fn plan_cuts(spans: &[Span], item_start: f64, item_end: f64, fade_seconds: f64) -> Vec<Cut> {
    let fade = fade_seconds.max(0.0);
    let mut cuts: Vec<Cut> = spans
        .iter()
        .filter_map(|span| {
            let at_start = span.start_seconds <= item_start + EPSILON;
            let at_end = span.end_seconds >= item_end - EPSILON;
            if at_start && at_end {
                return None;
            }
            let start = if at_start {
                item_start
            } else {
                span.start_seconds + fade
            };
            let end = if at_end {
                item_end
            } else {
                span.end_seconds - fade
            };
            (end - start > EPSILON).then_some(Cut {
                start_seconds: start,
                end_seconds: end,
                fade_out_seconds: 0.0,
                fade_in_seconds: 0.0,
            })
        })
        .collect();
    for i in 0..cuts.len() {
        let before = if i == 0 {
            item_start
        } else {
            cuts[i - 1].end_seconds
        };
        let after = cuts.get(i + 1).map_or(item_end, |next| next.start_seconds);
        let (start, end) = (cuts[i].start_seconds, cuts[i].end_seconds);
        if start > item_start + EPSILON {
            cuts[i].fade_out_seconds = fade.min((start - before) / 2.0);
        }
        if end < item_end - EPSILON {
            cuts[i].fade_in_seconds = fade.min((after - end) / 2.0);
        }
    }
    cuts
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

    fn span(start: f64, end: f64) -> Span {
        Span {
            start_seconds: start,
            end_seconds: end,
            duration_seconds: end - start,
        }
    }

    fn cut_bounds(cuts: &[Cut]) -> Vec<(f64, f64, f64, f64)> {
        let r = |v: f64| (v * 1e6).round() / 1e6;
        cuts.iter()
            .map(|c| {
                (
                    r(c.start_seconds),
                    r(c.end_seconds),
                    r(c.fade_out_seconds),
                    r(c.fade_in_seconds),
                )
            })
            .collect()
    }

    #[test]
    fn a_span_inside_the_item_is_cut_with_the_fades_kept_in_the_silence() {
        let cuts = plan_cuts(&[span(2.0, 4.0)], 0.0, 10.0, 0.01);
        assert_eq!(cut_bounds(&cuts), vec![(2.01, 3.99, 0.01, 0.01)]);
    }

    #[test]
    fn a_span_at_the_item_start_or_end_is_cut_flush_on_that_side() {
        let start = plan_cuts(&[span(1.0, 2.0)], 1.0, 10.0, 0.01);
        assert_eq!(cut_bounds(&start), vec![(1.0, 1.99, 0.0, 0.01)]);
        let end = plan_cuts(&[span(8.0, 10.0)], 1.0, 10.0, 0.01);
        assert_eq!(cut_bounds(&end), vec![(8.01, 10.0, 0.01, 0.0)]);
    }

    #[test]
    fn a_span_covering_the_whole_item_is_not_cut() {
        assert!(plan_cuts(&[span(1.0, 10.0)], 1.0, 10.0, 0.01).is_empty());
    }

    #[test]
    fn a_span_not_longer_than_twice_the_fade_is_not_cut() {
        assert!(plan_cuts(&[span(2.0, 2.02)], 0.0, 10.0, 0.01).is_empty());
        assert!(plan_cuts(&[span(2.0, 2.01)], 0.0, 10.0, 0.01).is_empty());
        // At the item edge only one side moves, so the same span is cut there.
        assert_eq!(plan_cuts(&[span(0.0, 0.02)], 0.0, 10.0, 0.01).len(), 1);
    }

    #[test]
    fn without_a_fade_the_cut_is_exactly_the_span() {
        let cuts = plan_cuts(&[span(2.0, 4.0)], 0.0, 10.0, 0.0);
        assert_eq!(cut_bounds(&cuts), vec![(2.0, 4.0, 0.0, 0.0)]);
    }

    #[test]
    fn a_fade_never_exceeds_half_of_the_piece_it_sits_on() {
        // The piece before the cut is 0.15 s long: its fade-out is at most 0.075 s.
        let cuts = plan_cuts(&[span(0.05, 3.0)], 0.0, 10.0, 0.1);
        assert_eq!(cut_bounds(&cuts), vec![(0.15, 2.9, 0.075, 0.1)]);
    }

    #[test]
    fn each_cut_gets_the_fades_of_its_own_neighbours() {
        let cuts = plan_cuts(&[span(1.0, 3.0), span(3.5, 5.0)], 0.0, 10.0, 0.1);
        assert_eq!(
            cut_bounds(&cuts),
            vec![(1.1, 2.9, 0.1, 0.1), (3.6, 4.9, 0.1, 0.1)]
        );
    }

    #[test]
    fn no_spans_means_no_cuts() {
        assert!(plan_cuts(&[], 0.0, 10.0, 0.01).is_empty());
    }
}
