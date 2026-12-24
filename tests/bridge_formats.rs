//! Render formats other than WAV, tail and mono (#243).
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

/// What REAPER's MP3 configuration looks like at 320 kbps (read from a real REAPER).
const MP3_320: &str = "bDNwbUABAAAAAAAAAgAAAP////8EAAAAgAAAAAAAAAA=";

fn out_dir(reaper: &FakeReaper) -> String {
    reaper.dir.to_str().unwrap().to_string()
}

fn content(result: &Value) -> String {
    std::fs::read_to_string(result["files"][0]["path"].as_str().unwrap()).unwrap()
}

#[test]
fn a_second_flac_or_mp3_render_replaces_the_file_without_a_warning() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    for (format, extension) in [("flac", "flac"), ("mp3", "mp3")] {
        for (tool, args, name) in [
            ("render_project", json!({"name": "mix"}), "mix"),
            ("render_stems", json!({"tracks": [0]}), "A"),
        ] {
            let mut args = args;
            args["directory"] = json!(out_dir(&reaper));
            args["format"] = json!(format);
            reaper.ok(tool, args.clone());
            let second = reaper.ok(tool, args);
            let path = format!("{}/{name}.{extension}", out_dir(&reaper));
            assert_eq!(second["files"][0]["path"], path.as_str(), "{second}");
            assert!(second["files"][0]["bytes"].is_number(), "{second}");
            assert_eq!(second["removed_old_files"], json!([path]), "{second}");
            assert_eq!(second["warnings"], json!([]), "{second}");
            assert!(!reaper.dir.join(format!("{name}-001.{extension}")).exists());
        }
    }
}

#[test]
fn a_pattern_with_other_wildcards_lists_the_files_reaper_names() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let result = reaper.ok(
        "render_stems",
        json!({"directory": out_dir(&reaper), "tracks": [0], "pattern": "$track-$year"}),
    );
    let path = format!("{}/A-2000.wav", out_dir(&reaper));
    assert_eq!(result["files"][0]["path"], path.as_str(), "{result}");
    assert_eq!(result["warnings"], json!([]), "{result}");
}

#[test]
fn bitrate_mono_and_tail_apply_to_the_render_and_are_put_back() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let before = reaper.ok("get_render_settings", json!({}));
    let result = reaper.ok(
        "render_project",
        json!({"directory": out_dir(&reaper), "name": "mix", "format": "mp3", "bitrate_kbps": 320,
               "mono": true, "tail_seconds": 1.5, "start_seconds": 0, "end_seconds": 2}),
    );
    let written = content(&result);
    assert!(written.contains(&format!("format={MP3_320}")), "{written}");
    assert!(
        written.contains("channels=1 tailflag=63 tailms=1500"),
        "{written}"
    );
    assert_eq!(result["expected_seconds"], 3.5, "{result}");
    assert_eq!(reaper.ok("get_render_settings", json!({})), before);
    let plain = reaper.ok(
        "render_project",
        json!({"directory": out_dir(&reaper), "name": "plain", "format": "pcm16"}),
    );
    let written = content(&plain);
    assert!(
        written.contains("channels=0 tailflag=0 tailms=0"),
        "{written}"
    );
}

#[test]
fn a_bitrate_needs_mp3_and_a_rate_mp3_has() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    for (args, message) in [
        (
            json!({"format": "flac", "bitrate_kbps": 192}),
            "only for mp3",
        ),
        (
            json!({"format": "mp3", "bitrate_kbps": 200}),
            "bitrate_kbps must be one of",
        ),
        (json!({"tail_seconds": -1}), "tail_seconds"),
    ] {
        let mut args = args;
        args["directory"] = json!(out_dir(&reaper));
        args["name"] = json!("mix");
        let error = reaper.call_err("render_project", args);
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn an_mp3_stem_render_leaves_the_render_sample_rate_alone() {
    let reaper = reaper!();
    reaper.tracks(&["A"]);
    let before = reaper.ok("get_render_settings", json!({}));
    reaper.ok(
        "render_stems",
        json!({"directory": out_dir(&reaper), "tracks": [0], "format": "mp3"}),
    );
    assert_eq!(reaper.ok("get_render_settings", json!({})), before);
}
