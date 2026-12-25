//! `check_stems` (#242): whether a set of stems is ready to hand over. Files only, no REAPER.
//!
//! The files are read one at a time and added into the sum as they come, so memory holds one stem
//! and the sum, however many stems there are.

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::audio::{self, Audio};

/// The levels the checks compare with.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// A file whose peak is at or below this level is silent.
    pub silence_db: f64,
    /// Samples at or above this level are reported.
    pub clip_db: f64,
    /// The mix differs from the sum of the stems when any sample is further off than this level.
    pub mix_difference_db: f64,
    /// The sample rate and bits per sample every file must have; None only compares the stems.
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u16>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            silence_db: -90.0,
            clip_db: 0.0,
            mix_difference_db: -60.0,
            sample_rate: None,
            bit_depth: None,
        }
    }
}

/// Stands for silence, since JSON has no infinity.
const FLOOR_DB: f64 = -200.0;

const MASTER_NOTE: &str = "the mix is not the sum of the stems; a mix with processing or a fader \
    move on the master cannot match it, otherwise a stem is missing, extra or changed";

#[derive(Debug, Serialize)]
pub struct Problem {
    /// sample_rate, bit_depth, length, channels, silent, clipping, identical, unreadable or
    /// mix_differs.
    pub kind: &'static str,
    pub files: Vec<String>,
    pub detail: String,
}

#[derive(Debug, Serialize)]
pub struct Stem {
    pub path: String,
    pub sample_rate: u32,
    pub bits: u16,
    pub float: bool,
    pub channels: usize,
    pub seconds: f64,
    pub peak_dbfs: f64,
    #[serde(skip)]
    frames: usize,
}

#[derive(Debug, Default, Serialize)]
pub struct Mix {
    pub path: String,
    pub compared: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matches: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difference_peak_dbfs: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difference_rms_dbfs: Option<f64>,
    /// The RMS of the difference against the RMS of the mix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difference_to_mix_db: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub largest_difference_seconds: Option<f64>,
    /// Counted from 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub largest_difference_channel: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub ok: bool,
    pub problems: Vec<Problem>,
    pub stems: Vec<Stem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mix: Option<Mix>,
}

/// The `.wav` files directly in a folder, by name, without the mix.
pub fn wav_files(directory: &Path, mix: Option<&Path>) -> Result<Vec<PathBuf>> {
    let mix = mix.and_then(|m| m.canonicalize().ok());
    let cannot = || format!("cannot read the folder {}", directory.display());
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory).with_context(cannot)? {
        let path = entry.with_context(cannot)?.path();
        let wav = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("wav"));
        if wav && path.is_file() && (mix.is_none() || path.canonicalize().ok() != mix) {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn db(amplitude: f64) -> f64 {
    (20.0 * amplitude.log10()).max(FLOOR_DB)
}

fn open(path: &Path) -> Result<(Audio, u16)> {
    let bits = hound::WavReader::open(path)
        .with_context(|| format!("cannot open {}", path.display()))?
        .spec()
        .bits_per_sample;
    Ok((audio::read(path, None, None)?, bits))
}

/// Equal for files that hold the same audio.
fn fingerprint(audio: &Audio) -> u64 {
    let mut hasher = DefaultHasher::new();
    (audio.rate, audio.channels.len(), audio.frames()).hash(&mut hasher);
    for sample in audio.channels.iter().flatten() {
        sample.to_bits().hash(&mut hasher);
    }
    hasher.finish()
}

/// Samples at or above the limit. The largest positive value of an integer file is one step below
/// full scale, so the limit is never set higher than that.
fn clipped(audio: &Audio, bits: u16, clip_db: f64) -> usize {
    let mut limit = 10f64.powf(clip_db / 20.0);
    if audio.integer {
        limit = limit.min(1.0 - 0.5f64.powi(i32::from(bits) - 1));
    }
    let limit = limit as f32;
    let all = audio.channels.iter().flatten();
    all.filter(|v| v.abs() >= limit).count()
}

/// The stems added up. A mono stem goes to every channel.
#[derive(Default)]
struct Sum {
    channels: Vec<Vec<f64>>,
}

impl Sum {
    fn add(&mut self, audio: &Audio) {
        let count = audio.channels.len().max(self.channels.len());
        // A mono sum so far belongs to every channel of the first wider stem.
        while self.channels.len() < count {
            let spread = match self.channels.as_slice() {
                [mono] => mono.clone(),
                _ => Vec::new(),
            };
            self.channels.push(spread);
        }
        for (index, into) in self.channels.iter_mut().enumerate() {
            let from = match audio.channels.as_slice() {
                [mono] => Some(mono),
                all => all.get(index),
            };
            let Some(from) = from else { continue };
            if into.len() < from.len() {
                into.resize(from.len(), 0.0);
            }
            for (a, b) in into.iter_mut().zip(from) {
                *a += f64::from(*b);
            }
        }
    }
}

/// Compares the mix with the sum; a shorter side counts as silence after its end.
fn compare(mix: &Audio, sum: &Sum, limits: &Limits, report: &mut Mix) {
    let (mut peak, mut at, mut channel) = (0.0f64, 0usize, 0usize);
    let (mut error, mut signal, mut samples) = (0.0f64, 0.0f64, 0usize);
    for (index, mixed) in mix.channels.iter().enumerate() {
        let summed = &sum.channels[index.min(sum.channels.len() - 1)];
        for i in 0..mixed.len().max(summed.len()) {
            let value = f64::from(mixed.get(i).copied().unwrap_or(0.0));
            let difference = (value - summed.get(i).copied().unwrap_or(0.0)).abs();
            if difference > peak {
                (peak, at, channel) = (difference, i, index);
            }
            error += difference * difference;
            signal += value * value;
            samples += 1;
        }
    }
    let samples = samples.max(1) as f64;
    let rms = db((error / samples).sqrt());
    report.compared = true;
    report.matches = Some(db(peak) <= limits.mix_difference_db);
    report.difference_peak_dbfs = Some(db(peak));
    report.difference_rms_dbfs = Some(rms);
    report.difference_to_mix_db = Some(rms - db((signal / samples).sqrt()));
    report.largest_difference_seconds = Some(at as f64 / f64::from(mix.rate));
    report.largest_difference_channel = Some(channel + 1);
}

/// What differs from the expected rate, as a detail; None when it fits or none is expected.
fn wrong_rate(rate: u32, expected: Option<u32>) -> Option<String> {
    let want = expected.filter(|want| *want != rate)?;
    Some(format!("{rate} Hz, expected {want} Hz"))
}

fn wrong_depth(bits: u16, float: bool, expected: Option<u16>) -> Option<String> {
    let want = expected.filter(|want| *want != bits)?;
    Some(format!("{}, expected {want}-bit", depth(bits, float)))
}

fn depth(bits: u16, float: bool) -> String {
    format!("{bits}-bit {}", if float { "float" } else { "integer" })
}

/// Reports every stem for which `wrong` has something to say.
fn unexpected(
    problems: &mut Vec<Problem>,
    stems: &[Stem],
    kind: &'static str,
    wrong: impl Fn(&Stem) -> Option<String>,
) {
    for stem in stems {
        if let Some(detail) = wrong(stem) {
            problems.push(Problem {
                kind,
                files: vec![stem.path.clone()],
                detail,
            });
        }
    }
}

/// Reports the stems whose property differs from that of most stems (the first on a tie).
fn odd_ones<T: PartialEq>(
    problems: &mut Vec<Problem>,
    stems: &[Stem],
    kind: &'static str,
    property: impl Fn(&Stem) -> T,
    show: impl Fn(&Stem) -> String,
) {
    let mut usual: Option<(&Stem, usize)> = None;
    for stem in stems {
        let same = stems
            .iter()
            .filter(|s| property(s) == property(stem))
            .count();
        if usual.is_none_or(|(_, most)| same > most) {
            usual = Some((stem, same));
        }
    }
    let Some((usual, _)) = usual else { return };
    for stem in stems.iter().filter(|s| property(s) != property(usual)) {
        problems.push(Problem {
            kind,
            files: vec![stem.path.clone()],
            detail: format!("{}, the others have {}", show(stem), show(usual)),
        });
    }
}

pub fn check(paths: &[PathBuf], mix: Option<&Path>, limits: &Limits) -> Report {
    let mut problems = Vec::new();
    let mut stems = Vec::new();
    let mut sum = Sum::default();
    let mut seen: Vec<(u64, String)> = Vec::new();
    let mut unreadable = 0usize;
    for path in paths {
        let name = path.display().to_string();
        let (audio, bits) = match open(path) {
            Ok(opened) => opened,
            Err(error) => {
                unreadable += 1;
                problems.push(Problem {
                    kind: "unreadable",
                    files: vec![name],
                    detail: format!("{error:#}"),
                });
                continue;
            }
        };
        let all = audio.channels.iter().flatten();
        let peak = db(f64::from(all.fold(0.0f32, |m, v| m.max(v.abs()))));
        if peak <= limits.silence_db {
            problems.push(Problem {
                kind: "silent",
                files: vec![name.clone()],
                detail: format!("peak {peak:.1} dBFS"),
            });
        } else {
            let print = fingerprint(&audio);
            if let Some((_, first)) = seen.iter().find(|(other, _)| *other == print) {
                problems.push(Problem {
                    kind: "identical",
                    files: vec![first.clone(), name.clone()],
                    detail: "both files hold the same audio".into(),
                });
            } else {
                seen.push((print, name.clone()));
            }
        }
        let over = clipped(&audio, bits, limits.clip_db);
        if over > 0 {
            problems.push(Problem {
                kind: "clipping",
                files: vec![name.clone()],
                detail: format!("{over} samples at or above {} dBFS", limits.clip_db),
            });
        }
        sum.add(&audio);
        stems.push(Stem {
            path: name,
            sample_rate: audio.rate,
            bits,
            float: !audio.integer,
            channels: audio.channels.len(),
            seconds: audio.seconds(),
            peak_dbfs: peak,
            frames: audio.frames(),
        });
    }

    match limits.sample_rate {
        Some(_) => unexpected(&mut problems, &stems, "sample_rate", |s| {
            wrong_rate(s.sample_rate, limits.sample_rate)
        }),
        None => odd_ones(
            &mut problems,
            &stems,
            "sample_rate",
            |s| s.sample_rate,
            |s| format!("{} Hz", s.sample_rate),
        ),
    }
    match limits.bit_depth {
        Some(_) => unexpected(&mut problems, &stems, "bit_depth", |s| {
            wrong_depth(s.bits, s.float, limits.bit_depth)
        }),
        None => odd_ones(
            &mut problems,
            &stems,
            "bit_depth",
            |s| (s.bits, s.float),
            |s| depth(s.bits, s.float),
        ),
    }
    // Compared in seconds, so a file at another rate is not also reported as another length.
    odd_ones(
        &mut problems,
        &stems,
        "length",
        |s| (s.seconds * 1000.0).round() as u64,
        |s| format!("{:.3} s ({} samples)", s.seconds, s.frames),
    );
    odd_ones(
        &mut problems,
        &stems,
        "channels",
        |s| s.channels,
        |s| format!("{} channels", s.channels),
    );

    let mix = mix.map(|path| check_mix(path, &stems, &sum, unreadable, limits, &mut problems));
    Report {
        ok: problems.is_empty(),
        problems,
        stems,
        mix,
    }
}

fn check_mix(
    path: &Path,
    stems: &[Stem],
    sum: &Sum,
    unreadable: usize,
    limits: &Limits,
    problems: &mut Vec<Problem>,
) -> Mix {
    let mut report = Mix {
        path: path.display().to_string(),
        ..Mix::default()
    };
    let mut problem = |kind, detail: String| {
        problems.push(Problem {
            kind,
            files: vec![path.display().to_string()],
            detail,
        });
    };
    let (mix, bits) = match open(path) {
        Ok(opened) => opened,
        Err(error) => {
            report.note = Some("not compared: the mix cannot be read".into());
            problem("unreadable", format!("{error:#}"));
            return report;
        }
    };
    if let Some(detail) = wrong_rate(mix.rate, limits.sample_rate) {
        problem("sample_rate", detail);
    }
    if let Some(detail) = wrong_depth(bits, !mix.integer, limits.bit_depth) {
        problem("bit_depth", detail);
    }
    if let Some(stem) = stems.iter().find(|s| s.sample_rate != mix.rate) {
        report.note = Some("not compared: the sample rates differ".into());
        // A stem at an odd rate is already reported; this is about the mix.
        if limits.sample_rate.is_none() && stems.iter().all(|s| s.sample_rate != mix.rate) {
            problem(
                "sample_rate",
                format!("{} Hz, the stems have {} Hz", mix.rate, stem.sample_rate),
            );
        }
        return report;
    }
    let widest = stems.iter().map(|s| s.channels).max().unwrap_or(0);
    if stems.is_empty() || unreadable > 0 {
        report.note = Some("not compared: not every stem could be read".into());
    } else if widest != 1 && widest != mix.channels.len() {
        report.note = Some("not compared: the channel counts differ".into());
        problem(
            "channels",
            format!("{} channels, the stems have {widest}", mix.channels.len()),
        );
    } else {
        compare(&mix, sum, limits, &mut report);
        if report.matches == Some(false) {
            report.note = Some(MASTER_NOTE.into());
            problem(
                "mix_differs",
                format!(
                    "peak difference {:.1} dBFS at {:.3} s; {MASTER_NOTE}",
                    report.difference_peak_dbfs.unwrap_or(FLOOR_DB),
                    report.largest_difference_seconds.unwrap_or(0.0)
                ),
            );
        }
    }
    report
}
