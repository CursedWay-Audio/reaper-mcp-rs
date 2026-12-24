//! The attacks of a single drum as notes (#241), on synthetic hits at known times and levels.

use std::f32::consts::TAU;

use reaper_mcp_rs::audio::Audio;
use reaper_mcp_rs::drum_notes::{find_hits, Settings};

const RATE: u32 = 48_000;
/// (time in seconds, peak amplitude): a soft to loud run.
const HITS: [(f64, f32); 4] = [(0.0, 0.1), (0.5031, 0.2), (1.2517, 0.4), (2.0009, 0.8)];

/// A kick-like hit: a 120 Hz to 50 Hz sweep that decays.
fn add_hit(samples: &mut [f32], at: f64, amplitude: f32) {
    let from = (at * f64::from(RATE)).round() as usize;
    let mut phase = 0.0f32;
    for i in 0..(RATE / 4) as usize {
        let t = i as f32 / RATE as f32;
        phase += TAU * (50.0 + 70.0 * (-t * 30.0).exp()) / RATE as f32;
        if let Some(s) = samples.get_mut(from + i) {
            *s += amplitude * phase.sin() * (-t * 18.0).exp();
        }
    }
}

fn kick(hits: &[(f64, f32)]) -> Audio {
    let mut samples = vec![0.0f32; 3 * RATE as usize];
    for (at, amplitude) in hits {
        add_hit(&mut samples, *at, *amplitude);
    }
    Audio {
        rate: RATE,
        channels: vec![samples],
        integer: false,
    }
}

#[test]
fn every_hit_is_within_5_ms_and_velocities_rise_with_the_level() {
    let hits = find_hits(&kick(&HITS), &Settings::default());
    assert_eq!(hits.len(), HITS.len(), "{hits:?}");
    for (hit, (time, _)) in hits.iter().zip(HITS) {
        assert!((hit.time_seconds - time).abs() <= 0.005, "{hits:?}");
    }
    assert!(
        hits.windows(2).all(|w| w[0].velocity < w[1].velocity),
        "{hits:?}"
    );
    assert!(hits[0].peak_dbfs < hits[3].peak_dbfs);
}

#[test]
fn velocity_runs_between_the_two_levels_the_caller_gives() {
    let audio = kick(&HITS);
    let peak = find_hits(&audio, &Settings::default())[3].peak_dbfs;
    let loud = Settings {
        quiet_dbfs: peak - 20.0,
        loud_dbfs: peak,
        ..Settings::default()
    };
    let hits = find_hits(&audio, &loud);
    assert_eq!(hits[3].velocity, 127);
    // The first hit is 18 dB under the loudest: 2 of the 20 dB above the quiet level.
    assert!((12..=16).contains(&hits[0].velocity), "{hits:?}");
    let all_above = Settings {
        quiet_dbfs: -80.0,
        loud_dbfs: -60.0,
        ..Settings::default()
    };
    assert!(find_hits(&audio, &all_above)
        .iter()
        .all(|h| h.velocity == 127));
    let all_below = Settings {
        quiet_dbfs: -1.0,
        loud_dbfs: 0.0,
        ..Settings::default()
    };
    assert!(find_hits(&audio, &all_below)
        .iter()
        .all(|h| h.velocity == 1));
}

#[test]
fn hits_under_the_threshold_are_left_out_and_do_not_hide_the_next_one() {
    // Bleed at -26 dBFS just before a real hit, closer than the minimum gap.
    let audio = kick(&[(0.48, 0.05), (0.5, 0.8)]);
    let settings = Settings {
        threshold_dbfs: -12.0,
        peak_seconds: 0.015,
        ..Settings::default()
    };
    let hits = find_hits(&audio, &settings);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert!((hits[0].time_seconds - 0.5).abs() <= 0.005, "{hits:?}");
}

#[test]
fn a_longer_minimum_gap_merges_hits() {
    let audio = kick(&[(0.5, 0.5), (0.8, 0.5)]);
    assert_eq!(find_hits(&audio, &Settings::default()).len(), 2);
    let settings = Settings {
        min_gap_seconds: 0.5,
        ..Settings::default()
    };
    assert_eq!(find_hits(&audio, &settings).len(), 1);
}

#[test]
fn silence_and_empty_audio_have_no_hits() {
    assert!(find_hits(&kick(&[]), &Settings::default()).is_empty());
    let empty = Audio {
        rate: RATE,
        channels: vec![Vec::new()],
        integer: false,
    };
    assert!(find_hits(&empty, &Settings::default()).is_empty());
}
