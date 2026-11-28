//! `audio::analyze`, `audio::compare` and `audio::read` on synthetic signals built in memory.

use std::{f32::consts::TAU, path::PathBuf};

use hound::{SampleFormat, WavSpec, WavWriter};
use reaper_mcp_rs::audio::{self, Audio};

const RATE: u32 = 48_000;

fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} is not within {tolerance} of {expected}"
    );
}

fn sine(freq: f32, amplitude: f32, seconds: f32) -> Vec<f32> {
    (0..(seconds * RATE as f32) as usize)
        .map(|n| amplitude * (TAU * freq * n as f32 / RATE as f32).sin())
        .collect()
}

fn stereo(left: Vec<f32>, right: Vec<f32>) -> Audio {
    Audio {
        rate: RATE,
        channels: vec![left, right],
        integer: false,
    }
}

fn mono(samples: Vec<f32>) -> Audio {
    Audio {
        rate: RATE,
        channels: vec![samples],
        integer: false,
    }
}

struct TempWav(PathBuf);

impl TempWav {
    fn path() -> PathBuf {
        std::env::temp_dir().join(format!("reaper-mcp-{}.wav", uuid::Uuid::new_v4()))
    }
}

impl Drop for TempWav {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Writes interleaved 16-bit samples as a mono or stereo file.
fn wav16(channels: u16, samples: &[i16]) -> TempWav {
    let path = TempWav::path();
    let spec = WavSpec {
        channels,
        sample_rate: RATE,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(&path, spec).unwrap();
    for sample in samples {
        writer.write_sample(*sample).unwrap();
    }
    writer.finalize().unwrap();
    TempWav(path)
}

#[test]
fn frames_and_seconds_follow_the_sample_count() {
    let audio = mono(vec![0.0; 24_000]);
    assert_eq!(audio.frames(), 24_000);
    near(audio.seconds(), 0.5, 1e-9);
}

#[test]
fn an_audio_without_channels_has_no_frames() {
    let audio = Audio {
        rate: RATE,
        channels: vec![],
        integer: false,
    };
    assert_eq!(audio.frames(), 0);
}

#[test]
fn silence_reads_as_the_floor_with_no_overloads_or_warnings() {
    let a = audio::analyze(&stereo(vec![0.0; RATE as usize], vec![0.0; RATE as usize]));
    near(a.peak_dbfs, -240.0, 1e-6);
    near(a.rms_dbfs, -240.0, 1e-6);
    assert_eq!(a.overloaded_samples, 0);
    assert!(a.warnings.is_empty(), "{:?}", a.warnings);
}

#[test]
fn a_mono_sine_has_the_peak_rms_and_crest_of_its_amplitude() {
    let a = audio::analyze(&mono(sine(1000.0, 0.5, 2.0)));
    near(a.peak_dbfs, -6.02, 0.01);
    near(a.rms_dbfs, -9.03, 0.01);
    near(a.crest_db, 3.01, 0.01);
    assert_eq!(a.channels, 1);
    near(a.seconds, 2.0, 1e-6);
}

#[test]
fn halving_the_amplitude_lowers_every_level_by_six_decibels() {
    let loud = audio::analyze(&mono(sine(1000.0, 0.5, 3.0)));
    let quiet = audio::analyze(&mono(sine(1000.0, 0.25, 3.0)));
    near(loud.peak_dbfs - quiet.peak_dbfs, 6.02, 0.01);
    near(loud.rms_dbfs - quiet.rms_dbfs, 6.02, 0.01);
    near(loud.integrated_lufs - quiet.integrated_lufs, 6.02, 0.1);
    near(loud.crest_db, quiet.crest_db, 0.01);
}

#[test]
fn a_mono_file_has_no_side_signal_to_measure() {
    let a = audio::analyze(&mono(sine(1000.0, 0.5, 1.0)));
    assert_eq!(a.side_to_mid_db, f64::NEG_INFINITY);
}

#[test]
fn identical_channels_have_no_side_energy() {
    let tone = sine(1000.0, 0.5, 1.0);
    let a = audio::analyze(&stereo(tone.clone(), tone));
    assert!(a.side_to_mid_db < -60.0, "{}", a.side_to_mid_db);
}

#[test]
fn opposite_channels_have_no_mid_energy() {
    let tone = sine(1000.0, 0.5, 1.0);
    let inverted = tone.iter().map(|v| -v).collect();
    let a = audio::analyze(&stereo(tone, inverted));
    assert!(a.side_to_mid_db > 60.0, "{}", a.side_to_mid_db);
}

#[test]
fn a_hard_panned_signal_has_equal_mid_and_side_energy() {
    let tone = sine(1000.0, 0.5, 1.0);
    let silent = vec![0.0; tone.len()];
    let a = audio::analyze(&stereo(tone, silent));
    near(a.side_to_mid_db, 0.0, 0.01);
}

#[test]
fn a_float_sample_above_full_scale_is_counted_as_an_overload() {
    let mut samples = vec![0.1; 1000];
    samples[10] = 1.5;
    samples[20] = -2.0;
    let a = audio::analyze(&mono(samples));
    assert_eq!(a.overloaded_samples, 2);
    assert!(
        a.warnings.iter().any(|w| w.contains("float file")),
        "{:?}",
        a.warnings
    );
    near(a.peak_dbfs, 20.0 * 2f64.log10(), 0.01);
}

#[test]
fn a_float_sample_exactly_at_full_scale_is_not_an_overload_but_has_no_headroom() {
    let mut samples = vec![0.1; 1000];
    samples[5] = 1.0;
    let a = audio::analyze(&mono(samples));
    assert_eq!(a.overloaded_samples, 0);
    assert!(
        a.warnings.iter().any(|w| w.contains("leaves no headroom")),
        "{:?}",
        a.warnings
    );
}

#[test]
fn an_integer_file_counts_samples_at_full_scale_as_already_clipped() {
    let audio = Audio {
        rate: RATE,
        channels: vec![vec![1.0, -1.0, 0.1, 0.1]],
        integer: true,
    };
    let a = audio::analyze(&audio);
    assert_eq!(a.overloaded_samples, 2);
    assert!(
        a.warnings
            .iter()
            .any(|w| w.contains("integer file") && w.contains("float32")),
        "{:?}",
        a.warnings
    );
}

#[test]
fn overloaded_percent_is_taken_over_all_samples_of_all_channels() {
    let audio = stereo(vec![2.0, 0.0, 0.0, 0.0], vec![2.0, 0.0, 0.0, 0.0]);
    let a = audio::analyze(&audio);
    assert_eq!(a.overloaded_samples, 2);
    near(a.overloaded_percent, 25.0, 1e-9);
}

#[test]
fn a_quiet_signal_has_no_headroom_warning() {
    let a = audio::analyze(&mono(sine(1000.0, 0.1, 1.0)));
    assert!(a.warnings.is_empty(), "{:?}", a.warnings);
}

#[test]
fn the_report_has_nine_mix_bands_and_thirty_one_third_octave_bands() {
    let a = audio::analyze(&mono(sine(1000.0, 0.5, 1.0)));
    assert_eq!(a.bands.len(), 9);
    assert_eq!(a.third_octave.len(), 31);
}

#[test]
fn a_100_hz_tone_lands_in_the_100_hz_band_and_the_bass_mix_band() {
    let a = audio::analyze(&mono(sine(100.0, 0.5, 4.0)));
    let loudest = a
        .third_octave
        .iter()
        .max_by(|x, y| x.db.total_cmp(&y.db))
        .unwrap();
    assert_eq!(loudest.name, "100");
    let strongest = a.bands.iter().max_by(|x, y| x.db.total_cmp(&y.db)).unwrap();
    assert_eq!(strongest.name, "bass 60-120");
}

#[test]
fn a_3_khz_tone_lands_in_the_presence_mix_band() {
    let a = audio::analyze(&mono(sine(3000.0, 0.5, 4.0)));
    let strongest = a.bands.iter().max_by(|x, y| x.db.total_cmp(&y.db)).unwrap();
    assert_eq!(strongest.name, "presence 2-4k");
}

#[test]
fn comparing_a_signal_with_itself_shows_no_difference() {
    let tone = sine(1000.0, 0.5, 3.0);
    let c = audio::compare(&mono(tone.clone()), &mono(tone));
    near(c.loudness_difference_lu, 0.0, 1e-9);
    near(c.crest_difference_db, 0.0, 1e-9);
    for band in &c.third_octave {
        near(band.difference_db, 0.0, 1e-9);
    }
}

#[test]
fn compare_reports_the_second_file_minus_the_first_for_loudness() {
    let a = mono(sine(1000.0, 0.5, 3.0));
    let b = mono(sine(1000.0, 0.25, 3.0));
    let forward = audio::compare(&a, &b);
    let backward = audio::compare(&b, &a);
    near(forward.loudness_difference_lu, -6.02, 0.1);
    near(backward.loudness_difference_lu, 6.02, 0.1);
}

#[test]
fn compare_shows_more_energy_where_the_second_file_has_a_extra_tone() {
    let base = sine(1000.0, 0.3, 4.0);
    let extra = sine(4000.0, 0.3, 4.0);
    let mixed: Vec<f32> = base.iter().zip(&extra).map(|(x, y)| x + y).collect();
    let c = audio::compare(&mono(base), &mono(mixed));
    let at_4k = c.third_octave.iter().find(|b| b.name == "4000").unwrap();
    assert!(at_4k.difference_db > 10.0, "{}", at_4k.difference_db);
}

// Reading files ----------------------------------------------------------------------------------

#[test]
fn read_scales_16_bit_samples_to_plus_minus_one() {
    let wav = wav16(1, &[16384, -16384, 0, i16::MIN]);
    let audio = audio::read(&wav.0, None, None).unwrap();
    assert_eq!(audio.channels[0], vec![0.5, -0.5, 0.0, -1.0]);
}

#[test]
fn read_marks_integer_files_as_integer() {
    let wav = wav16(1, &[1, 2, 3]);
    assert!(audio::read(&wav.0, None, None).unwrap().integer);
}

#[test]
fn read_marks_float_files_as_not_integer() {
    let path = TempWav::path();
    let spec = WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    let mut writer = WavWriter::create(&path, spec).unwrap();
    writer.write_sample(0.25f32).unwrap();
    writer.finalize().unwrap();
    let wav = TempWav(path);
    let audio = audio::read(&wav.0, None, None).unwrap();
    assert!(!audio.integer);
    assert_eq!(audio.channels[0], vec![0.25]);
}

#[test]
fn read_reads_24_bit_files() {
    let path = TempWav::path();
    let spec = WavSpec {
        channels: 1,
        sample_rate: RATE,
        bits_per_sample: 24,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(&path, spec).unwrap();
    writer.write_sample(1 << 22).unwrap();
    writer.finalize().unwrap();
    let wav = TempWav(path);
    assert_eq!(
        audio::read(&wav.0, None, None).unwrap().channels[0],
        vec![0.5]
    );
}

#[test]
fn read_deinterleaves_channels() {
    let wav = wav16(2, &[100, -100, 200, -200]);
    let audio = audio::read(&wav.0, None, None).unwrap();
    assert_eq!(audio.channels.len(), 2);
    assert_eq!(audio.frames(), 2);
    assert!(audio.channels[0][0] > 0.0 && audio.channels[1][0] < 0.0);
    assert_eq!(audio.rate, RATE);
}

#[test]
fn read_with_only_a_start_reads_to_the_end() {
    let wav = wav16(1, &vec![100; RATE as usize * 2]);
    let audio = audio::read(&wav.0, Some(1.0), None).unwrap();
    near(audio.seconds(), 1.0, 1e-6);
}

#[test]
fn read_clamps_an_end_past_the_file_length() {
    let wav = wav16(1, &vec![100; RATE as usize]);
    let audio = audio::read(&wav.0, None, Some(60.0)).unwrap();
    near(audio.seconds(), 1.0, 1e-6);
}

#[test]
fn read_treats_a_negative_start_as_the_beginning() {
    let wav = wav16(1, &vec![100; RATE as usize]);
    let audio = audio::read(&wav.0, Some(-5.0), None).unwrap();
    near(audio.seconds(), 1.0, 1e-6);
}

#[test]
fn read_rejects_a_range_that_starts_after_it_ends() {
    let wav = wav16(1, &vec![100; RATE as usize]);
    let error = audio::read(&wav.0, Some(0.8), Some(0.2)).err().unwrap();
    assert!(error.to_string().contains("empty time range"), "{error}");
}

#[test]
fn read_rejects_a_start_past_the_end_of_the_file() {
    let wav = wav16(1, &vec![100; RATE as usize]);
    let error = audio::read(&wav.0, Some(5.0), None).err().unwrap();
    assert!(error.to_string().contains("empty time range"), "{error}");
}

#[test]
fn read_names_a_file_that_does_not_exist() {
    let error = audio::read(&TempWav::path(), None, None).err().unwrap();
    assert!(error.to_string().contains("cannot open"), "{error}");
}

#[test]
fn read_rejects_a_file_that_is_not_a_wav() {
    let path = TempWav::path();
    std::fs::write(&path, b"this is not a wave file").unwrap();
    let wav = TempWav(path);
    assert!(audio::read(&wav.0, None, None).is_err());
}
