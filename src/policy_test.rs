use std::{ffi::OsString, fs};

use serde_json::json;

use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("reaper-mcp-policy-{name}-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn allow(dirs: &[&Path]) -> Policy {
    let list = std::env::join_paths(dirs).unwrap();
    Policy::from_vars(None, None, Some(list))
}

#[test]
fn without_variables_everything_is_allowed() {
    let policy = Policy::from_vars(None, None, None);
    assert!(policy.offers("run_action"));
    assert!(policy.offers("delete_track"));
    assert!(policy
        .check("open_project", &json!({"path": "relative.rpp"}))
        .is_ok());
}

#[test]
fn read_only_offers_only_tools_that_change_nothing() {
    let policy = Policy::from_vars(Some("1".into()), None, None);
    assert!(policy.offers("list_tracks"));
    assert!(policy.offers("project_snapshot"));
    assert!(!policy.offers("delete_track"));
    assert!(!policy.offers("save_project"));
    assert!(!policy.offers("run_action"));
    let error = policy.check("set_track", &json!({"track": 0})).unwrap_err();
    assert!(error.contains("read-only"), "{error}");
}

#[test]
fn read_only_checks_every_call_of_a_batch() {
    let policy = Policy::from_vars(Some("true".into()), None, None);
    let reads = json!({"calls": [{"tool": "list_tracks"}, {"tool": "get_grid", "args": {}}]});
    assert!(policy.check("batch", &reads).is_ok());
    let mixed =
        json!({"calls": [{"tool": "list_tracks"}, {"tool": "delete_track", "args": {"track": 0}}]});
    let error = policy.check("batch", &mixed).unwrap_err();
    assert!(error.contains("batch call 1 (delete_track)"), "{error}");
}

#[test]
fn measure_change_is_checked_like_a_batch_and_is_not_read_only() {
    let policy = Policy::from_vars(None, Some(OsString::from("0")), None);
    let action = json!({"calls": [{"tool": "run_action", "args": {"action": 40001}}]});
    let error = policy.check("measure_change", &action).unwrap_err();
    assert!(error.contains("batch call 0 (run_action)"), "{error}");
    let read_only = Policy::from_vars(Some("true".into()), None, None);
    assert!(!read_only.offers("measure_change"));
}

#[test]
fn a_batch_cannot_hide_a_batch() {
    let policy = Policy::open();
    let nested = json!({"calls": [{"tool": "batch", "args": {"calls": []}}]});
    assert!(policy.check("batch", &nested).is_err());
    let inside = json!({"calls": [{"tool": "measure_change", "args": {}}]});
    assert!(policy.check("batch", &inside).is_err());
    assert!(policy.check("measure_change", &inside).is_err());
}

#[test]
fn actions_can_be_switched_off() {
    for value in ["0", "false", "NO"] {
        let policy = Policy::from_vars(None, Some(OsString::from(value)), None);
        assert!(!policy.offers("run_action"), "{value}");
        assert!(!policy.offers("set_action_state"), "{value}");
        assert!(policy.offers("get_action_state"), "{value}");
        let batch = json!({"calls": [{"tool": "run_action", "args": {"action": 40001}}]});
        let error = policy.check("batch", &batch).unwrap_err();
        assert!(error.contains("REAPER_MCP_ALLOW_ACTIONS"), "{error}");
    }
    assert!(Policy::from_vars(None, Some("1".into()), None).offers("run_action"));
}

#[test]
fn a_path_inside_the_list_is_allowed_also_when_it_does_not_exist_yet() {
    let dir = temp_dir("inside");
    let policy = allow(&[&dir]);
    let existing = dir.join("song.rpp");
    fs::write(&existing, "").unwrap();
    for path in [existing, dir.join("renders/new/mix.wav")] {
        let args = json!({"path": path.display().to_string()});
        assert!(policy.check("save_project", &args).is_ok(), "{path:?}");
    }
    let render = json!({"directory": dir.join("out").display().to_string(), "name": "mix"});
    assert!(policy.check("render_project", &render).is_ok());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_path_outside_the_list_is_refused() {
    let dir = temp_dir("allowed");
    let other = temp_dir("other");
    let policy = allow(&[&dir]);
    let args = json!({"path": other.join("x.rpp").display().to_string()});
    let error = policy.check("open_project", &args).unwrap_err();
    assert!(error.contains("outside the allowed paths"), "{error}");
    let compare = json!({"a": dir.join("a.wav").display().to_string(),
        "b": other.join("b.wav").display().to_string()});
    let error = policy.check("compare_audio", &compare).unwrap_err();
    assert!(error.starts_with("b "), "{error}");
    fs::remove_dir_all(dir).unwrap();
    fs::remove_dir_all(other).unwrap();
}

#[test]
fn relative_paths_and_dot_dot_are_refused_with_a_list() {
    let dir = temp_dir("dots");
    let policy = allow(&[&dir]);
    for value in [
        "song.rpp".to_string(),
        format!("{}/../escape.rpp", dir.display()),
        format!("{}/sub/../../escape.rpp", dir.display()),
    ] {
        let args = json!({"path": value});
        assert!(policy.check("open_project", &args).is_err(), "{value}");
    }
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn a_symlink_out_of_the_list_is_refused() {
    let dir = temp_dir("link");
    let outside = temp_dir("target");
    std::os::unix::fs::symlink(&outside, dir.join("escape")).unwrap();
    let policy = allow(&[&dir]);
    for path in [dir.join("escape/x.rpp"), dir.join("escape")] {
        let args = json!({"path": path.display().to_string()});
        let error = policy.check("open_project", &args).unwrap_err();
        assert!(
            error.contains("outside the allowed paths"),
            "{path:?}: {error}"
        );
    }
    fs::remove_dir_all(dir).unwrap();
    fs::remove_dir_all(outside).unwrap();
}

#[test]
fn a_render_name_cannot_leave_its_directory() {
    let dir = temp_dir("names");
    let policy = allow(&[&dir]);
    let directory = dir.display().to_string();
    for (tool, key, value) in [
        ("render_project", "name", "../mix"),
        ("render_stems", "pattern", "$track/../../x"),
        ("render_regions", "pattern", "/tmp/$region"),
        ("render_variants", "pattern", "..\\$track"),
    ] {
        let args = json!({"directory": directory, key: value});
        assert!(policy.check(tool, &args).is_err(), "{tool} {value}");
    }
    let variant = json!({"directory": directory, "variants": [{"name": "../../x", "mute": []}]});
    assert!(policy.check("render_variants", &variant).is_err());
    let fine = json!({"directory": directory, "pattern": "$track/$region"});
    assert!(policy.check("render_stems", &fine).is_ok());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn paths_inside_a_batch_are_checked() {
    let dir = temp_dir("batch");
    let policy = allow(&[&dir]);
    let batch = json!({"calls": [
        {"tool": "list_tracks"},
        {"tool": "insert_media", "args": {"track": 0, "path": "/etc/passwd"}},
    ]});
    let error = policy.check("batch", &batch).unwrap_err();
    assert!(error.contains("batch call 1 (insert_media)"), "{error}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_missing_list_entry_allows_nothing_and_is_reported() {
    let missing = std::env::temp_dir().join(format!("reaper-mcp-missing-{}", uuid::Uuid::new_v4()));
    let policy = allow(&[&missing]);
    let args = json!({"path": missing.join("x.rpp").display().to_string()});
    assert!(policy.check("open_project", &args).is_err());
    let described = policy.describe();
    assert_eq!(described["allowed_paths"], json!([]));
    assert_eq!(
        described["missing_allowed_paths"][0],
        json!(missing.display().to_string())
    );
}

#[test]
fn with_tools_clears_a_stale_profile_error() {
    let mut policy = Policy::open();
    policy.profile_error = Some("unknown profile".to_string());
    let policy = policy.with_tools(Profile::default(), Vec::new());
    assert!(policy.describe_tools(0)["profile_error"].is_null());
}
