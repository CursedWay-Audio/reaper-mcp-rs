//! Checks the files a render wrote: a render of an offline or muted-out source is valid audio
//! that is all zeros, and REAPER reports no error for it.

use std::path::Path;

use anyhow::Result;
use serde_json::{json, Value};

/// Below this peak a rendered file counts as silent.
pub const SILENT_DBFS: f64 = -90.0;
/// A file shorter than this share of the expected length is reported.
const SHORT_SHARE: f64 = 0.9;

/// Peak (dBFS, floored at -200) and length (seconds) of a WAV file, read one sample at a time.
pub fn scan(path: &Path) -> Result<(f64, f64)> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let peak = match spec.sample_format {
        hound::SampleFormat::Float => f64::from(
            reader
                .samples::<f32>()
                .try_fold(0.0f32, |peak, sample| sample.map(|s| peak.max(s.abs())))?,
        ),
        hound::SampleFormat::Int => {
            let full_scale = f64::from(1u32 << (spec.bits_per_sample - 1));
            f64::from(reader.samples::<i32>().try_fold(0i32, |peak, sample| {
                sample.map(|s| peak.max(s.saturating_abs()))
            })?) / full_scale
        }
    };
    let seconds = f64::from(reader.duration()) / f64::from(spec.sample_rate);
    Ok(((20.0 * peak.log10()).max(-200.0), seconds))
}

/// Adds `peak_dbfs` and `seconds` to each written file of a render result and a warning for a
/// file that is silent or much shorter than `expected_seconds`. A written file that is not WAV is
/// marked `not_measured`; files that cannot be read are left alone.
pub fn check(result: &mut Value) {
    let expected = result["expected_seconds"].as_f64();
    let mut warnings = Vec::new();
    if let Some(files) = result["files"].as_array_mut() {
        for file in files {
            let Some(path) = file["path"].as_str().map(str::to_owned) else {
                continue;
            };
            let wav = Path::new(&path)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("wav"));
            if !wav && file["missing"] != true {
                file["not_measured"] = json!("only WAV files are checked for silence and length");
                continue;
            }
            let Ok((peak, seconds)) = scan(Path::new(&path)) else {
                continue;
            };
            file["peak_dbfs"] = json!((peak * 10.0).round() / 10.0);
            file["seconds"] = json!((seconds * 1000.0).round() / 1000.0);
            if peak < SILENT_DBFS {
                warnings.push(format!(
                    "{path} rendered silent (peak {peak:.0} dBFS): a source may be offline or the track muted"
                ));
            }
            if let Some(expected) = expected.filter(|e| *e > 0.0 && seconds < e * SHORT_SHARE) {
                warnings.push(format!(
                    "{path} is {seconds:.1} s long, much shorter than the {expected:.1} s render range"
                ));
            }
        }
    }
    if warnings.is_empty() {
        return;
    }
    match result["warnings"].as_array_mut() {
        Some(list) => list.extend(warnings.into_iter().map(Value::from)),
        None => result["warnings"] = json!(warnings),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(samples: &[i16], rate: u32) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("reaper-mcp-check-{}.wav", uuid::Uuid::new_v4()));
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        for sample in samples {
            writer.write_sample(*sample).unwrap();
        }
        writer.finalize().unwrap();
        path
    }

    fn result_for(path: &Path, expected: f64) -> Value {
        json!({"files": [{"path": path, "bytes": 1}], "expected_seconds": expected, "warnings": []})
    }

    #[test]
    fn a_silent_file_gets_a_warning() {
        let path = wav(&[0; 4800], 48000);
        let mut result = result_for(&path, 0.1);
        check(&mut result);
        let _ = std::fs::remove_file(&path);
        let warnings = result["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].as_str().unwrap().contains("rendered silent"));
        assert_eq!(result["files"][0]["peak_dbfs"], -200.0);
    }

    #[test]
    fn a_file_with_sound_is_clean_and_reports_its_peak_and_length() {
        let path = wav(&[16384; 4800], 48000);
        let mut result = result_for(&path, 0.1);
        check(&mut result);
        let _ = std::fs::remove_file(&path);
        assert!(
            result["warnings"].as_array().unwrap().is_empty(),
            "{result}"
        );
        assert_eq!(result["files"][0]["peak_dbfs"], -6.0);
        assert_eq!(result["files"][0]["seconds"], 0.1);
    }

    #[test]
    fn a_file_much_shorter_than_the_range_gets_a_warning() {
        let path = wav(&[16384; 4800], 48000);
        let mut result = result_for(&path, 10.0);
        check(&mut result);
        let _ = std::fs::remove_file(&path);
        let warnings = result["warnings"].as_array().unwrap();
        assert!(
            warnings[0].as_str().unwrap().contains("much shorter"),
            "{warnings:?}"
        );
    }

    #[test]
    fn a_file_that_is_not_wav_says_it_was_not_measured_and_gets_no_warning() {
        let mut result = json!({"files": [{"path": "/tmp/mix.flac", "bytes": 1}], "warnings": []});
        check(&mut result);
        assert_eq!(
            result["files"][0]["not_measured"],
            "only WAV files are checked for silence and length"
        );
        assert_eq!(result["warnings"], json!([]));
    }

    #[test]
    fn a_missing_or_unreadable_file_is_skipped() {
        let mut result =
            json!({"files": [{"path": "/no/such.wav", "missing": true}], "warnings": []});
        check(&mut result);
        assert!(result["warnings"].as_array().unwrap().is_empty());
    }
}
