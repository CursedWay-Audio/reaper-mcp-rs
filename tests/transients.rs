//! Transient detection on synthetic audio with known hits and gaps (#154).

use std::f32::consts::TAU;

use reaper_mcp_rs::audio::Audio;
use reaper_mcp_rs::transients::find_transients;

const RATE: u32 = 1000;

fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} is not within {tolerance} of {expected}"
    );
}

fn tone(frames: usize, amplitude: f32) -> Vec<f32> {
    (0..frames)
        .map(|n| amplitude * (TAU * 100.0 * n as f32 / RATE as f32).sin())
        .collect()
}

fn mono(samples: Vec<f32>) -> Audio {
    Audio {
        rate: RATE,
        channels: vec![samples],
        integer: false,
    }
}

/// Hits at 0.5, 1.5 and 2.5 s, each 0.2 s long, with silence between them.
fn hits() -> Vec<f32> {
    let mut samples = vec![0.0f32; 3 * RATE as usize];
    let hit = tone(200, 0.5);
    for start in [500usize, 1500, 2500] {
        samples[start..start + hit.len()].copy_from_slice(&hit);
    }
    samples
}

#[test]
fn known_hits_are_found_with_silence_between_them() {
    let positions = find_transients(&mono(hits()), 0.5, 0.05);
    assert_eq!(positions.len(), 3, "{positions:?}");
    for (found, expected) in positions.iter().zip([0.5, 1.5, 2.5]) {
        near(*found, expected, 0.006);
    }
}

#[test]
fn a_steady_tone_has_no_transients_and_a_hit_at_the_start_is_not_a_split() {
    assert!(find_transients(&mono(tone(2_000, 0.5)), 0.5, 0.05).is_empty());
    let mut samples = vec![0.0f32; 2 * RATE as usize];
    samples[..200].copy_from_slice(&tone(200, 0.5));
    samples[1000..1200].copy_from_slice(&tone(200, 0.5));
    let positions = find_transients(&mono(samples), 0.5, 0.05);
    assert_eq!(positions.len(), 1, "{positions:?}");
    near(positions[0], 1.0, 0.006);
}

#[test]
fn sensitivity_decides_how_small_a_rise_counts() {
    // A quiet tone at 0.1 jumps to 0.5 at 0.5 s: a rise of about 14 dB.
    let mut samples = tone(2_000, 0.1);
    samples[500..1_500].copy_from_slice(&tone(1_000, 0.5));
    assert!(find_transients(&mono(samples.clone()), 0.0, 0.05).is_empty());
    let half = find_transients(&mono(samples.clone()), 0.5, 0.05);
    assert_eq!(half.len(), 1, "{half:?}");
    near(half[0], 0.5, 0.006);
    let high = find_transients(&mono(samples), 1.0, 0.05);
    assert_eq!(high.len(), 1, "{high:?}");
    near(high[0], 0.5, 0.006);
}

#[test]
fn hits_closer_than_the_minimum_gap_are_merged_into_one() {
    let mut samples = vec![0.0f32; RATE as usize];
    let hit = tone(50, 0.5);
    samples[500..550].copy_from_slice(&hit);
    samples[600..650].copy_from_slice(&hit);
    let both = find_transients(&mono(samples.clone()), 0.5, 0.05);
    assert_eq!(both.len(), 2, "{both:?}");
    near(both[0], 0.5, 0.006);
    near(both[1], 0.6, 0.006);
    let one = find_transients(&mono(samples), 0.5, 0.15);
    assert_eq!(one.len(), 1, "{one:?}");
    near(one[0], 0.5, 0.006);
}

#[test]
fn a_hit_on_one_channel_is_found_and_empty_audio_has_none() {
    let samples = hits();
    let stereo = Audio {
        rate: RATE,
        channels: vec![vec![0.0; samples.len()], samples],
        integer: false,
    };
    assert_eq!(find_transients(&stereo, 0.5, 0.05).len(), 3);
    let empty = Audio {
        rate: RATE,
        channels: vec![vec![]],
        integer: false,
    };
    assert!(find_transients(&empty, 0.5, 0.05).is_empty());
}
