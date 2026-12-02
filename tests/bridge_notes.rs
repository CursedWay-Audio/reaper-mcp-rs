//! Project notes, title and author, and ExtState: notes and state an agent leaves for the next
//! session (#54).
#![cfg(unix)]

mod common;

use serde_json::json;

#[test]
fn project_notes_title_and_author_are_written_and_read_back() {
    let reaper = reaper!();
    let set = reaper.ok(
        "set_project_notes",
        json!({"notes": "Mix v3\nvocal too loud in the chorus", "title": "Song", "author": "Andrei"}),
    );
    assert_eq!(set["notes"], "Mix v3\nvocal too loud in the chorus");
    let notes = reaper.ok("get_project_notes", json!({}));
    assert_eq!(notes["notes"], "Mix v3\nvocal too loud in the chorus");
    assert_eq!(notes["title"], "Song");
    assert_eq!(notes["author"], "Andrei");
    // Only the given fields change.
    reaper.ok("set_project_notes", json!({"title": "Song (final)"}));
    let notes = reaper.ok("get_project_notes", json!({}));
    assert_eq!(notes["notes"], "Mix v3\nvocal too loud in the chorus");
    assert_eq!(notes["title"], "Song (final)");
}

#[test]
fn set_project_notes_needs_a_field() {
    let reaper = reaper!();
    let error = reaper.call_err("set_project_notes", json!({}));
    assert!(error.contains("notes, title or author"), "{error}");
}

#[test]
fn get_project_notes_reports_the_show_on_load_flag_of_the_saved_file() {
    let reaper = reaper!();
    let path = reaper.dir.join("notes.rpp");
    std::fs::write(
        &path,
        "<REAPER_PROJECT 0.1 \"7.0\"\n  <NOTES 1 2\n    |Read me first\n  >\n>\n",
    )
    .unwrap();
    reaper.ok("open_project", json!({"path": path.to_str().unwrap()}));
    let notes = reaper.ok("get_project_notes", json!({}));
    assert_eq!(notes["show_on_load"], true);

    std::fs::write(&path, "<REAPER_PROJECT 0.1 \"7.0\"\n  <NOTES 0 2\n  >\n>\n").unwrap();
    let notes = reaper.ok("get_project_notes", json!({}));
    assert_eq!(notes["show_on_load"], false);
}

#[test]
fn get_project_notes_has_no_flag_for_an_unsaved_project() {
    let reaper = reaper!();
    let notes = reaper.ok("get_project_notes", json!({}));
    assert!(notes["show_on_load"].is_null(), "{notes}");
}

#[test]
fn project_ext_state_is_set_listed_and_deleted() {
    let reaper = reaper!();
    reaper.ok(
        "set_ext_state",
        json!({"section": "agent", "key": "todo", "value": "fix the snare"}),
    );
    reaper.ok(
        "set_ext_state",
        json!({"section": "agent", "key": "mix", "value": "v3"}),
    );
    let one = reaper.ok("get_ext_state", json!({"section": "agent", "key": "todo"}));
    assert_eq!(one["value"], "fix the snare");
    assert_eq!(one["scope"], "project");
    let all = reaper.ok("get_ext_state", json!({"section": "agent"}));
    // REAPER keeps project keys in upper case and finds them in any case.
    assert_eq!(all["values"], json!({"TODO": "fix the snare", "MIX": "v3"}));
    reaper.ok(
        "delete_ext_state",
        json!({"section": "agent", "key": "todo"}),
    );
    let all = reaper.ok("get_ext_state", json!({"section": "agent"}));
    assert_eq!(all["values"], json!({"MIX": "v3"}));
    let missing = reaper.ok("get_ext_state", json!({"section": "agent", "key": "todo"}));
    assert!(missing["value"].is_null(), "{missing}");
}

#[test]
fn global_ext_state_is_set_read_and_deleted() {
    let reaper = reaper!();
    let set = reaper.ok(
        "set_ext_state",
        json!({"scope": "global", "section": "agent", "key": "last_project", "value": "song.rpp",
               "persist": true}),
    );
    assert_eq!(set["persist"], true);
    let read = reaper.ok(
        "get_ext_state",
        json!({"scope": "global", "section": "agent", "key": "last_project"}),
    );
    assert_eq!(read["value"], "song.rpp");
    reaper.ok(
        "delete_ext_state",
        json!({"scope": "global", "section": "agent", "key": "last_project"}),
    );
    let read = reaper.ok(
        "get_ext_state",
        json!({"scope": "global", "section": "agent", "key": "last_project"}),
    );
    assert!(read["value"].is_null(), "{read}");
}

#[test]
fn ext_state_checks_its_arguments() {
    let reaper = reaper!();
    let error = reaper.call_err(
        "get_ext_state",
        json!({"scope": "global", "section": "agent"}),
    );
    assert!(error.contains("key"), "{error}");
    let error = reaper.call_err(
        "set_ext_state",
        json!({"scope": "everywhere", "section": "a", "key": "b", "value": "c"}),
    );
    assert!(error.contains("scope"), "{error}");
    let error = reaper.call_err(
        "set_ext_state",
        json!({"section": "", "key": "b", "value": "c"}),
    );
    assert!(error.contains("section"), "{error}");
}
