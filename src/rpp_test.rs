use serde_json::json;

use super::*;

fn fixture() -> Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/small-project.rpp"
    ))
    .unwrap();
    summarize(&text).unwrap()
}

#[test]
fn reads_tempo_meter_sample_rate_and_length() {
    let project = fixture();
    assert_eq!(project["tempo_bpm"], json!(140.0));
    assert_eq!(project["time_signature"], json!([7, 8]));
    assert_eq!(project["sample_rate"], json!(48000));
    // The last item ends at 10 + 2 seconds.
    assert_eq!(project["length_seconds"], json!(12.0));
    assert_eq!(project["track_count"], json!(4));
}

#[test]
fn reads_tracks_with_folders_fader_and_state() {
    let project = fixture();
    let tracks = project["tracks"].as_array().unwrap();
    let names: Vec<&str> = tracks.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Drums", "Kick In", "Snare", r#"Reverb "Hall" Bus"#]);
    assert_eq!(tracks[0]["folder_depth"], json!(1));
    assert_eq!(tracks[0]["parent"], json!(null));
    assert_eq!(tracks[1]["parent"], json!(0));
    assert_eq!(tracks[2]["folder_depth"], json!(-1));
    assert_eq!(tracks[2]["parent"], json!(0));
    assert_eq!(tracks[3]["parent"], json!(null));
    assert_eq!(tracks[0]["volume_db"], json!(-6.02));
    assert_eq!(tracks[1]["volume_db"], json!(0.0));
    assert_eq!(
        tracks[2]["volume_db"],
        json!(null),
        "a fader at zero is -inf dB"
    );
    assert_eq!(tracks[1]["pan"], json!(-0.25));
    assert_eq!(tracks[1]["mute"], json!(true));
    assert_eq!(tracks[2]["solo"], json!(true));
    assert_eq!(tracks[1]["phase_inverted"], json!(true));
    assert_eq!(tracks[3]["master_send"], json!(false));
    assert_eq!(tracks[1]["items"], json!(2));
}

#[test]
fn reads_fx_chains_with_their_bypass_state() {
    let project = fixture();
    assert_eq!(
        project["tracks"][1]["fx"],
        json!([
            {"name": "VST: ReaEQ (Cockos)", "enabled": true},
            {"name": "JS: utility/volume", "enabled": false},
        ])
    );
    assert_eq!(project["tracks"][0]["fx"], json!([]));
    assert_eq!(
        project["master_fx"],
        json!([{"name": "VST: ReaLimit (Cockos)", "enabled": true}])
    );
}

#[test]
fn sends_are_listed_on_their_source_track() {
    let project = fixture();
    assert_eq!(
        project["tracks"][1]["sends"],
        json!([{"to": r#"Reverb "Hall" Bus"#, "to_index": 3, "volume_db": -12.04, "mute": true,
            "mode": 3, "source_channel": 0, "dest_channel": 0}])
    );
    assert_eq!(
        project["tracks"][2]["sends"],
        json!([{"to": r#"Reverb "Hall" Bus"#, "to_index": 3, "volume_db": 0.0, "mute": false,
            "mode": 0, "source_channel": 2, "dest_channel": 0}])
    );
    assert_eq!(project["tracks"][3]["sends"], json!([]));
}

#[test]
fn a_backslash_is_literal_and_a_trailing_one_does_not_swallow_the_quote() {
    assert_eq!(
        tokens(r#"NAME "C:\dir\" 5 "C:\Users\x""#),
        ["NAME", r"C:\dir\", "5", r"C:\Users\x"]
    );
}

#[test]
fn a_name_with_a_double_quote_is_written_with_single_quotes() {
    assert_eq!(
        tokens(r#"NAME 'Say "hi" now' next"#),
        ["NAME", r#"Say "hi" now"#, "next"]
    );
}

#[test]
fn a_backtick_token_may_hold_both_other_quotes() {
    assert_eq!(
        tokens(r#"NAME `it's "x"` next"#),
        ["NAME", r#"it's "x""#, "next"]
    );
}

#[test]
fn folder_children_keep_their_parent_until_the_folder_closes() {
    // Kick In (depth 0) sits inside Drums; Snare (depth -1) is the last child and closes it.
    let project = fixture();
    let parents: Vec<Value> = project["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["parent"].clone())
        .collect();
    assert_eq!(parents, [json!(null), json!(0), json!(0), json!(null)]);
}

#[test]
fn quoted_tokens_keep_their_spaces() {
    assert_eq!(
        tokens(r#"NAME "Kick In" 'single q' `a "b"` plain"#),
        ["NAME", "Kick In", "single q", r#"a "b""#, "plain"]
    );
}

#[test]
fn a_file_that_is_not_a_project_is_refused() {
    assert!(summarize("<TRACK\n>\n")
        .unwrap_err()
        .contains("REAPER_PROJECT"));
    assert!(summarize("<REAPER_PROJECT 0.1\n  <TRACK\n")
        .unwrap_err()
        .contains("unclosed"));
    assert!(summarize("hello").is_err());
}
