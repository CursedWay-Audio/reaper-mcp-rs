//! The media a saved project uses and how it addresses them (#244), no REAPER and no disk.

use std::path::Path;

use reaper_mcp_rs::project_media::media;
use serde_json::{json, Value};

/// An item with one source per take.
fn item(sources: &[&str]) -> String {
    let takes: Vec<String> = sources
        .iter()
        .map(|file| format!("<SOURCE WAVE\nFILE \"{file}\"\n>\n"))
        .collect();
    format!("<ITEM\nPOSITION 0\nLENGTH 1\n{}>\n", takes.join("TAKE\n"))
}

fn project(items: &[String]) -> String {
    format!("<REAPER_PROJECT 0.1\n<TRACK\n{}>\n>\n", items.concat())
}

fn run(text: &str, probe: impl Fn(&Path) -> Option<bool>) -> Value {
    media(text, Path::new("/songs/one"), &probe).unwrap()
}

fn entry<'a>(result: &'a Value, path: &str) -> &'a Value {
    result["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == path)
        .unwrap_or_else(|| panic!("no {path} in {result}"))
}

#[test]
fn each_file_is_listed_once_with_its_items_addressing_and_existence() {
    let text = project(&[
        item(&["Media/a.wav"]),
        item(&["Media/a.wav", "Media/a.wav"]),
        item(&["/songs/one/b.wav"]),
        item(&["Media/gone.wav"]),
        item(&["/elsewhere/c.wav"]),
        item(&["../two/d.wav"]),
    ]);
    let result = run(&text, |path| Some(!path.ends_with("gone.wav")));
    assert_eq!(result["files"].as_array().unwrap().len(), 5);
    assert_eq!(
        *entry(&result, "Media/a.wav"),
        json!({"path": "Media/a.wav", "items": 2, "relative": true, "exists": true,
               "outside_project": false})
    );
    assert_eq!(entry(&result, "/songs/one/b.wav")["relative"], false);
    assert_eq!(entry(&result, "/songs/one/b.wav")["outside_project"], false);
    assert_eq!(entry(&result, "Media/gone.wav")["exists"], false);
    assert_eq!(entry(&result, "/elsewhere/c.wav")["outside_project"], true);
    assert_eq!(entry(&result, "../two/d.wav")["outside_project"], true);
    assert_eq!(entry(&result, "../two/d.wav")["relative"], true);
    assert_eq!(
        result["totals"],
        json!({"files": 5, "relative": 3, "absolute": 2, "missing": 1,
               "outside_project": 2, "not_checked": 0})
    );
}

#[test]
fn a_file_the_probe_may_not_look_at_is_reported_as_not_checked() {
    let text = project(&[item(&["a.wav"]), item(&["/elsewhere/c.wav"])]);
    let result = run(&text, |path| path.starts_with("/songs").then_some(true));
    assert_eq!(entry(&result, "/elsewhere/c.wav")["exists"], Value::Null);
    assert_eq!(result["totals"]["not_checked"], 1);
    assert_eq!(result["totals"]["missing"], 0);
}

#[test]
fn nested_and_midi_file_sources_count_and_in_project_midi_does_not() {
    let section = "<ITEM\n<SOURCE SECTION\n<SOURCE WAVE\nFILE \"s.wav\"\n>\n>\n>\n";
    let midi_file = "<ITEM\n<SOURCE MIDI\nFILE \"m.mid\"\n>\n>\n";
    let in_project = "<ITEM\n<SOURCE MIDI\nHASDATA 1 960 QN\n>\n>\n";
    let result = run(
        &project(&[section.into(), midi_file.into(), in_project.into()]),
        |_| Some(true),
    );
    assert_eq!(result["totals"]["files"], 2, "{result}");
    entry(&result, "s.wav");
    entry(&result, "m.mid");
}

#[test]
fn windows_paths_are_absolute_on_any_system_and_backslashes_separate() {
    let text = project(&[item(&[r"C:\Audio\a.wav"]), item(&[r"Media\b.wav"])]);
    let seen = std::cell::RefCell::new(Vec::new());
    let result = run(&text, |path| {
        seen.borrow_mut().push(path.to_path_buf());
        Some(true)
    });
    assert_eq!(entry(&result, r"C:\Audio\a.wav")["relative"], false);
    assert_eq!(entry(&result, r"C:\Audio\a.wav")["outside_project"], true);
    assert_eq!(entry(&result, r"Media\b.wav")["outside_project"], false);
    #[cfg(unix)]
    assert!(seen
        .borrow()
        .contains(&Path::new("/songs/one/Media/b.wav").to_path_buf()));
}

#[test]
fn a_project_given_without_a_folder_is_in_the_working_directory() {
    let inside = std::env::current_dir().unwrap().join("b.wav");
    let text = project(&[
        item(&["/elsewhere/c.wav"]),
        item(&[&inside.display().to_string()]),
    ]);
    let result = media(&text, Path::new(""), &|_| Some(true)).unwrap();
    assert_eq!(entry(&result, "/elsewhere/c.wav")["outside_project"], true);
    assert_eq!(
        entry(&result, &inside.display().to_string())["outside_project"],
        false
    );
}

#[test]
fn a_windows_folder_holds_its_files_whatever_the_case() {
    let text = project(&[item(&[r"c:\songs\one\a.wav"]), item(&[r"D:\b.wav"])]);
    let result = media(&text, Path::new(r"C:\Songs\One"), &|_| Some(true)).unwrap();
    assert_eq!(
        entry(&result, r"c:\songs\one\a.wav")["outside_project"],
        false
    );
    assert_eq!(entry(&result, r"D:\b.wav")["outside_project"], true);
}
