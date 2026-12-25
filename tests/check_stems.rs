//! `check_stems` (#242): generated sets with one fault each are reported with exactly that fault,
//! and a correct set gives none. No REAPER is involved.

use std::{
    fs,
    path::{Path, PathBuf},
};

use reaper_mcp_rs::{
    bridge::BridgeClient,
    policy::Policy,
    server::ReaperMcp,
    stems::{self, Limits},
};
use rmcp::ServiceExt;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const RATE: u32 = 48_000;

struct Dir(PathBuf);

impl Dir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("reaper-mcp-stems-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Clone)]
struct Wav {
    rate: u32,
    bits: u16,
    channels: Vec<Vec<f32>>,
}

impl Wav {
    /// A stereo sine of one second.
    fn tone(hz: f32) -> Self {
        let samples: Vec<f32> = (0..RATE)
            .map(|i| 0.2 * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin())
            .collect();
        Self {
            rate: RATE,
            bits: 24,
            channels: vec![samples.clone(), samples],
        }
    }

    fn write(&self, dir: &Dir, name: &str) -> PathBuf {
        let path = dir.0.join(name);
        let float = self.bits == 32;
        let spec = hound::WavSpec {
            channels: self.channels.len() as u16,
            sample_rate: self.rate,
            bits_per_sample: self.bits,
            sample_format: if float {
                hound::SampleFormat::Float
            } else {
                hound::SampleFormat::Int
            },
        };
        let mut writer = hound::WavWriter::create(&path, spec).unwrap();
        let scale = (1i64 << (self.bits - 1)) as f32;
        for i in 0..self.channels[0].len() {
            for channel in &self.channels {
                if float {
                    writer.write_sample(channel[i]).unwrap();
                } else {
                    let value = (channel[i] * scale).round().min(scale - 1.0) as i32;
                    writer.write_sample(value).unwrap();
                }
            }
        }
        writer.finalize().unwrap();
        path
    }
}

fn set() -> [Wav; 3] {
    [Wav::tone(100.0), Wav::tone(440.0), Wav::tone(1000.0)]
}

fn sum(stems: &[Wav]) -> Wav {
    let mut mix = stems[0].clone();
    for stem in &stems[1..] {
        for (into, from) in mix.channels.iter_mut().zip(&stem.channels) {
            for (a, b) in into.iter_mut().zip(from) {
                *a += b;
            }
        }
    }
    mix
}

fn write_all(dir: &Dir, stems: &[Wav]) -> Vec<PathBuf> {
    stems
        .iter()
        .enumerate()
        .map(|(i, wav)| wav.write(dir, &format!("stem{i}.wav")))
        .collect()
}

fn report(paths: &[PathBuf], mix: Option<&Path>) -> Value {
    serde_json::to_value(stems::check(paths, mix, &Limits::default())).unwrap()
}

/// The kinds of the problems, with the file names they name.
fn problems(report: &Value) -> Vec<(String, Vec<String>)> {
    report["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            let files = p["files"].as_array().unwrap();
            let names = files
                .iter()
                .map(|f| {
                    let path = Path::new(f.as_str().unwrap());
                    path.file_name().unwrap().to_string_lossy().into_owned()
                })
                .collect();
            (p["kind"].as_str().unwrap().to_string(), names)
        })
        .collect()
}

fn one(kind: &str, files: &[&str]) -> Vec<(String, Vec<String>)> {
    vec![(
        kind.to_string(),
        files.iter().map(|f| f.to_string()).collect(),
    )]
}

fn faulty(change: impl FnOnce(&mut Wav)) -> Vec<(String, Vec<String>)> {
    let dir = Dir::new();
    let mut stems = set();
    change(&mut stems[1]);
    problems(&report(&write_all(&dir, &stems), None))
}

#[test]
fn a_correct_set_with_its_mix_has_no_problem() {
    let dir = Dir::new();
    let paths = write_all(&dir, &set());
    let mix = sum(&set()).write(&dir, "mix.wav");
    let result = report(&paths, Some(&mix));
    assert_eq!(problems(&result), vec![], "{result}");
    assert_eq!(result["ok"], json!(true));
    assert_eq!(result["mix"]["matches"], json!(true));
    assert!(result["mix"]["difference_peak_dbfs"].as_f64().unwrap() < -100.0);
}

#[test]
fn another_sample_rate() {
    assert_eq!(
        faulty(|w| {
            w.rate = 44_100;
            w.channels.iter_mut().for_each(|c| c.truncate(44_100));
        }),
        one("sample_rate", &["stem1.wav"])
    );
}

#[test]
fn another_bit_depth() {
    assert_eq!(faulty(|w| w.bits = 16), one("bit_depth", &["stem1.wav"]));
}

#[test]
fn another_length() {
    assert_eq!(
        faulty(|w| w.channels.iter_mut().for_each(|c| c.truncate(40_000))),
        one("length", &["stem1.wav"])
    );
}

#[test]
fn another_channel_count() {
    assert_eq!(
        faulty(|w| w.channels.truncate(1)),
        one("channels", &["stem1.wav"])
    );
}

#[test]
fn a_silent_file() {
    assert_eq!(
        faulty(|w| w.channels.iter_mut().for_each(|c| c.fill(0.0))),
        one("silent", &["stem1.wav"])
    );
}

#[test]
fn a_sample_at_full_scale() {
    assert_eq!(
        faulty(|w| w.channels[0][10] = 1.0),
        one("clipping", &["stem1.wav"])
    );
}

#[test]
fn a_float_sample_above_full_scale() {
    let dir = Dir::new();
    let mut stems = set();
    stems.iter_mut().for_each(|w| w.bits = 32);
    stems[2].channels[1][5] = 1.3;
    let result = report(&write_all(&dir, &stems), None);
    assert_eq!(problems(&result), one("clipping", &["stem2.wav"]));
}

#[test]
fn two_identical_files() {
    assert_eq!(
        faulty(|w| *w = Wav::tone(100.0)),
        one("identical", &["stem0.wav", "stem1.wav"])
    );
}

#[test]
fn a_file_that_is_no_wav() {
    let dir = Dir::new();
    let mut paths = write_all(&dir, &set());
    let broken = dir.0.join("broken.wav");
    fs::write(&broken, b"not audio").unwrap();
    paths.push(broken);
    assert_eq!(
        problems(&report(&paths, None)),
        one("unreadable", &["broken.wav"])
    );
}

#[test]
fn a_processed_mix_differs_with_the_time_of_the_largest_difference() {
    let dir = Dir::new();
    let paths = write_all(&dir, &set());
    let mut processed = sum(&set());
    processed.channels[1][24_000] += 0.3;
    let mix = processed.write(&dir, "mix.wav");
    let result = report(&paths, Some(&mix));
    assert_eq!(problems(&result), one("mix_differs", &["mix.wav"]));
    assert_eq!(result["mix"]["matches"], json!(false));
    assert_eq!(result["mix"]["largest_difference_seconds"], json!(0.5));
    assert_eq!(result["mix"]["largest_difference_channel"], json!(2));
    assert!(result["mix"]["note"].as_str().unwrap().contains("master"));
    let peak = result["mix"]["difference_peak_dbfs"].as_f64().unwrap();
    assert!((peak - 20.0 * 0.3f64.log10()).abs() < 0.1, "{peak}");
}

#[test]
fn the_limit_for_the_mix_is_a_parameter() {
    let dir = Dir::new();
    let paths = write_all(&dir, &set());
    let mut processed = sum(&set());
    processed.channels[0][100] += 0.01;
    let mix = processed.write(&dir, "mix.wav");
    let limits = Limits {
        mix_difference_db: -30.0,
        ..Limits::default()
    };
    let result = serde_json::to_value(stems::check(&paths, Some(&mix), &limits)).unwrap();
    assert_eq!(problems(&result), vec![]);
}

#[test]
fn a_mix_at_another_rate_is_not_compared() {
    let dir = Dir::new();
    let paths = write_all(&dir, &set());
    let mut mix = sum(&set());
    mix.rate = 44_100;
    let mix = mix.write(&dir, "mix.wav");
    let result = report(&paths, Some(&mix));
    assert_eq!(problems(&result), one("sample_rate", &["mix.wav"]));
    assert_eq!(result["mix"]["compared"], json!(false));
}

async fn call(policy: Policy, arguments: Value) -> Value {
    let dir = Dir::new();
    let client = BridgeClient::with_dir(dir.0.join("ipc")).unwrap();
    let (server_io, client_io) = tokio::io::duplex(1 << 20);
    let (server_read, server_write) = tokio::io::split(server_io);
    let server = tokio::spawn(async move {
        let service = ReaperMcp::with_policy(client, policy)
            .serve((server_read, server_write))
            .await
            .unwrap();
        let _ = service.waiting().await;
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    let send = |value: Value| format!("{value}\n");
    let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": "2025-03-26", "capabilities": {},
        "clientInfo": {"name": "test", "version": "0"}}});
    write.write_all(send(init).as_bytes()).await.unwrap();
    lines.next_line().await.unwrap().unwrap();
    let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    write.write_all(send(note).as_bytes()).await.unwrap();
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "check_stems", "arguments": arguments}});
    write.write_all(send(request).as_bytes()).await.unwrap();
    let mut reply = Value::Null;
    while let Some(line) = lines.next_line().await.unwrap() {
        let value: Value = serde_json::from_str(&line).unwrap();
        if value["id"] == json!(1) {
            reply = value;
            break;
        }
    }
    server.abort();
    assert!(
        !dir.0.join("ipc/request.json").exists(),
        "check_stems must not use the bridge"
    );
    reply["result"].clone()
}

fn content(result: &Value) -> Value {
    assert_eq!(result["isError"], json!(false), "{result}");
    serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
}

#[tokio::test]
async fn the_tool_reads_a_folder_and_leaves_the_mix_out_of_the_stems() {
    let dir = Dir::new();
    write_all(&dir, &set());
    let mix = sum(&set()).write(&dir, "mix.wav");
    fs::write(dir.0.join("notes.txt"), b"not a stem").unwrap();
    let result = content(
        &call(
            Policy::open(),
            json!({"directory": dir.0.display().to_string(), "mix": mix.display().to_string()}),
        )
        .await,
    );
    assert_eq!(result["stems"].as_array().unwrap().len(), 3, "{result}");
    assert_eq!(result["ok"], json!(true), "{result}");
}

#[tokio::test]
async fn the_tool_takes_a_list_and_thresholds() {
    let dir = Dir::new();
    let paths: Vec<String> = write_all(&dir, &set())
        .iter()
        .map(|p| p.display().to_string())
        .collect();
    let result = content(&call(Policy::open(), json!({"stems": paths, "clip_db": -20})).await);
    assert_eq!(problems(&result).len(), 3, "{result}");
    assert!(problems(&result).iter().all(|(kind, _)| kind == "clipping"));
}

#[tokio::test]
async fn neither_a_list_nor_a_folder_is_an_error() {
    let result = call(Policy::open(), json!({})).await;
    assert_eq!(result["isError"], json!(true), "{result}");
}

#[tokio::test]
async fn every_listed_stem_must_be_inside_the_allowed_paths() {
    let allowed = Dir::new();
    let outside = Dir::new();
    let inside = Wav::tone(100.0).write(&allowed, "in.wav");
    let other = Wav::tone(200.0).write(&outside, "out.wav");
    let policy = Policy::from_vars(None, None, Some(allowed.0.clone().into()));
    let result = call(
        policy,
        json!({"stems": [inside.display().to_string(), other.display().to_string()]}),
    )
    .await;
    assert_eq!(result["isError"], json!(true), "{result}");
    assert!(result["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("outside the allowed paths"));
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_out_of_an_allowed_folder_is_refused() {
    let allowed = Dir::new();
    let outside = Dir::new();
    let other = Wav::tone(200.0).write(&outside, "out.wav");
    std::os::unix::fs::symlink(other, allowed.0.join("link.wav")).unwrap();
    let policy = Policy::from_vars(None, None, Some(allowed.0.clone().into()));
    let result = call(
        policy,
        json!({"directory": allowed.0.display().to_string()}),
    )
    .await;
    assert_eq!(result["isError"], json!(true), "{result}");
}

/// A set that agrees with itself can still be at the wrong rate or depth for delivery.
#[tokio::test]
async fn files_unlike_the_expected_rate_and_bit_depth_are_reported() {
    let dir = Dir::new();
    let mut stems = set();
    for stem in &mut stems {
        stem.rate = 44_100;
    }
    write_all(&dir, &stems);
    let arguments = json!({"directory": dir.0.display().to_string()});
    let result = content(&call(Policy::open(), arguments.clone()).await);
    assert_eq!(result["ok"], json!(true), "{result}");

    let mut wanted = arguments.clone();
    wanted["sample_rate"] = json!(48_000);
    wanted["bit_depth"] = json!(16);
    let result = content(&call(Policy::open(), wanted).await);
    let found = problems(&result);
    let kinds: Vec<&str> = found.iter().map(|(kind, _)| kind.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "sample_rate",
            "sample_rate",
            "sample_rate",
            "bit_depth",
            "bit_depth",
            "bit_depth"
        ],
        "{result}"
    );
    assert_eq!(
        result["problems"][0]["detail"],
        "44100 Hz, expected 48000 Hz"
    );
    assert_eq!(
        result["problems"][3]["detail"],
        "24-bit integer, expected 16-bit"
    );

    let mut right = arguments;
    right["sample_rate"] = json!(44_100);
    right["bit_depth"] = json!(24);
    let result = content(&call(Policy::open(), right).await);
    assert_eq!(result["ok"], json!(true), "{result}");
}

#[tokio::test]
async fn a_mix_unlike_the_expected_rate_is_reported_once() {
    let dir = Dir::new();
    write_all(&dir, &set());
    let mut mix = sum(&set());
    mix.rate = 44_100;
    let mix = mix.write(&dir, "mix.wav");
    let arguments = json!({"directory": dir.0.display().to_string(),
        "mix": mix.display().to_string(), "sample_rate": 48_000});
    let result = content(&call(Policy::open(), arguments).await);
    assert_eq!(
        problems(&result),
        one("sample_rate", &["mix.wav"]),
        "{result}"
    );
}
