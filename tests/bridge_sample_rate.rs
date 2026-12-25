//! The sample rate of renders (#274): a rate for one render, the rate of the written files in the
//! result, and a warning when it is not the project's rate.
#![cfg(unix)]

mod common;

use common::FakeReaper;
use serde_json::{json, Value};

fn out_dir(reaper: &FakeReaper) -> String {
    reaper.dir.to_str().unwrap().to_string()
}

/// A 48 kHz project with a track "A" and a saved render rate (0 = not set).
fn project(reaper: &FakeReaper, saved_render_rate: u32) {
    let path = reaper.dir.join("rate.rpp");
    std::fs::write(
        &path,
        format!("<REAPER_PROJECT\n  RENDER_FMT 0 2 {saved_render_rate}\n>\n"),
    )
    .unwrap();
    reaper.ok(
        "open_project",
        json!({"path": path, "discard_unsaved": true}),
    );
    reaper.tracks(&["A"]);
    reaper.ok("set_project_sample_rate", json!({"sample_rate": 48000}));
}

const RENDERS: [&str; 3] = ["render_project", "render_stems", "render_regions"];

fn render(reaper: &FakeReaper, tool: &str, extra: Value) -> Value {
    let mut args = match tool {
        "render_project" => json!({"name": "mix"}),
        "render_stems" => json!({"tracks": [0]}),
        _ => json!({}),
    };
    args["directory"] = json!(out_dir(reaper));
    for (key, value) in extra.as_object().unwrap() {
        args[key] = value.clone();
    }
    if tool == "render_regions" {
        reaper.ok(
            "add_markers",
            json!({"markers": [{"name": "all", "position_seconds": 0, "end_seconds": 1}]}),
        );
    }
    reaper.ok(tool, args)
}

fn written_rate(result: &Value) -> String {
    let path = result["files"][0]["path"].as_str().unwrap();
    let content = std::fs::read_to_string(path).unwrap();
    content.split("srate=").nth(1).unwrap().trim().to_string()
}

fn rate_warnings(result: &Value) -> Vec<&str> {
    result["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .filter(|w| w.contains("Hz"))
        .collect()
}

#[test]
fn a_saved_render_rate_unlike_the_project_rate_is_named_in_a_warning() {
    for tool in RENDERS {
        let reaper = reaper!();
        project(&reaper, 44100);
        let result = render(&reaper, tool, json!({}));
        assert_eq!(result["sample_rate"], 44100, "{tool}: {result}");
        let warnings = rate_warnings(&result);
        assert_eq!(warnings.len(), 1, "{tool}: {result}");
        assert!(
            warnings[0].contains("44100 Hz") && warnings[0].contains("48000 Hz"),
            "{tool}: {warnings:?}"
        );
    }
}

#[test]
fn a_given_rate_is_used_without_a_warning_and_the_saved_one_is_put_back() {
    for tool in RENDERS {
        for (rate, format) in [(48000, None), (32000, Some("mp3"))] {
            let reaper = reaper!();
            project(&reaper, 44100);
            let before = reaper.ok("get_render_settings", json!({}));
            let mut extra = json!({"sample_rate": rate});
            if let Some(format) = format {
                extra["format"] = json!(format);
            }
            let result = render(&reaper, tool, extra);
            assert_eq!(result["sample_rate"], rate, "{tool}: {result}");
            assert_eq!(written_rate(&result), rate.to_string(), "{tool}");
            assert_eq!(rate_warnings(&result), Vec::<&str>::new(), "{tool}");
            assert_eq!(reaper.ok("get_render_settings", json!({})), before);
        }
    }
}

#[test]
fn without_a_saved_rate_the_project_rate_is_rendered_and_nothing_warns() {
    for tool in RENDERS {
        let reaper = reaper!();
        project(&reaper, 0);
        let result = render(&reaper, tool, json!({}));
        assert_eq!(result["sample_rate"], 48000, "{tool}: {result}");
        assert_eq!(rate_warnings(&result), Vec::<&str>::new(), "{tool}");
    }
}

/// REAPER writes a rate into the saved render settings when the project's rate is not in force.
#[test]
fn a_render_does_not_leave_a_render_rate_behind() {
    for tool in RENDERS {
        let reaper = reaper!();
        reaper.tracks(&["A"]);
        let before = reaper.ok("get_render_settings", json!({}));
        let result = render(&reaper, tool, json!({}));
        assert_eq!(result["sample_rate"], 44100, "{tool}: {result}");
        assert_eq!(
            reaper.ok("get_render_settings", json!({})),
            before,
            "{tool}"
        );
    }
}

#[test]
fn an_mp3_states_no_more_than_48_khz() {
    let reaper = reaper!();
    project(&reaper, 0);
    let result = render(
        &reaper,
        "render_stems",
        json!({"sample_rate": 96000, "format": "mp3"}),
    );
    assert_eq!(result["sample_rate"], 48000, "{result}");
}

#[test]
fn every_variant_takes_the_rate_and_states_it() {
    let reaper = reaper!();
    project(&reaper, 44100);
    reaper.ok("save_project", json!({}));
    let result = reaper.ok(
        "render_variants",
        json!({"directory": out_dir(&reaper), "tracks": [0], "variants": [{"name": "full"}],
               "fresh": false, "sample_rate": 48000}),
    );
    let render = &result["variants"][0]["render"];
    assert_eq!(render["sample_rate"], 48000, "{result}");
    assert_eq!(rate_warnings(render), Vec::<&str>::new(), "{result}");
}

#[test]
fn a_rate_reaper_cannot_have_is_refused() {
    let reaper = reaper!();
    project(&reaper, 44100);
    for rate in [json!(100), json!(44100.5), json!("48000"), json!(true)] {
        let error = reaper.call_err(
            "render_stems",
            json!({"directory": out_dir(&reaper), "tracks": [0], "sample_rate": rate}),
        );
        assert!(
            error.contains("sample_rate must be a whole number"),
            "{rate}: {error}"
        );
    }
}
