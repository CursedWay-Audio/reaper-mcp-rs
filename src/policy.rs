//! What the server lets a client do (#152): a path allow-list, a read-only mode and a switch for
//! running REAPER actions. The checks live in the server, before a call reaches the bridge, so a
//! client cannot get around them.
//!
//! - `REAPER_MCP_ALLOWED_PATHS`: directories separated like `PATH` (`:` on Linux and macOS, `;` on
//!   Windows). Every path argument must resolve, symlinks followed, inside one of them.
//! - `REAPER_MCP_READ_ONLY=1`: only the tools in [`READ_ONLY_TOOLS`] are offered and run.
//! - `REAPER_MCP_ALLOW_ACTIONS=0`: `run_action` and `set_action_state` are not offered or run.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use serde_json::Value;

use crate::profile::{parse_disabled, Profile};

/// Tools that read REAPER, a project or a file and change nothing. A tool missing here is treated
/// as one that changes something, so a new tool is hidden in read-only mode until it is listed.
pub const READ_ONLY_TOOLS: &[&str] = &[
    "analyze_audio",
    "analyze_item",
    "analyze_track",
    "check_stems",
    "compare_audio",
    "describe_track",
    "diff_mixer_snapshots",
    "discover_drum_map",
    "find_silence",
    "format_fx_param",
    "get_action_state",
    "get_ext_state",
    "get_eq_bands",
    "get_envelope_points",
    "get_fx_pins",
    "get_grid",
    "get_markers_at",
    "get_param_modulation",
    "get_project_info",
    "get_project_notes",
    "get_region_render_matrix",
    "get_render_settings",
    "get_selection",
    "get_tempo_map",
    "get_track",
    "get_track_groups",
    "get_track_meters",
    "get_transport",
    "health",
    "inspect_reaper_windows",
    "list_automation_items",
    "list_fx",
    "list_fx_param_choices",
    "list_fx_params",
    "list_fx_presets",
    "list_fx_tree",
    "list_hardware_outputs",
    "list_inputs",
    "list_items",
    "list_markers",
    "list_midi_events",
    "list_midi_notes",
    "list_mixer_snapshots",
    "list_outputs",
    "list_plugins",
    "list_projects",
    "list_sends",
    "list_stretch_markers",
    "list_take_envelopes",
    "list_take_markers",
    "list_takes",
    "list_track_envelopes",
    "list_track_lanes",
    "list_tracks",
    "project_snapshot",
    "read_project_file",
    "search_actions",
];

/// Tools that run a REAPER action, switched off by `REAPER_MCP_ALLOW_ACTIONS=0`.
pub const ACTION_TOOLS: &[&str] = &["run_action", "set_action_state"];

/// The arguments of each tool that name a file or a directory on disk.
pub const PATH_ARGS: &[(&str, &[&str])] = &[
    ("add_take", &["path"]),
    ("analyze_audio", &["path"]),
    ("apply_track_fx_template", &["template_path"]),
    ("check_stems", &["directory", "mix"]),
    ("compare_audio", &["a", "b"]),
    ("export_fx_chain", &["path"]),
    ("export_midi_item", &["path"]),
    ("export_mix_template", &["directory"]),
    ("import_fx_chain", &["path"]),
    ("import_midi", &["path"]),
    ("insert_media", &["path"]),
    ("open_project", &["path"]),
    ("probe_instrument_outputs", &["directory"]),
    ("read_project_file", &["path"]),
    ("render_project", &["directory"]),
    ("render_regions", &["directory"]),
    ("render_stems", &["directory"]),
    ("render_variants", &["directory"]),
    ("save_project", &["path"]),
    ("set_item", &["source"]),
    ("set_media_offline", &["path"]),
];

/// Arguments that become part of a file name under a checked directory: they must not climb out
/// of it (`..`) or name another place (an absolute path).
pub const NAME_ARGS: &[(&str, &[&str])] = &[
    ("render_project", &["name"]),
    ("render_regions", &["pattern"]),
    ("render_stems", &["pattern"]),
    ("render_variants", &["pattern"]),
];

/// `1`, `true` or `yes` (any case).
fn truthy(value: &Option<OsString>) -> bool {
    value.as_ref().is_some_and(|v| {
        matches!(
            v.to_string_lossy().trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes"
        )
    })
}

/// `0`, `false` or `no` (any case).
fn falsy(value: &Option<OsString>) -> bool {
    value.as_ref().is_some_and(|v| {
        matches!(
            v.to_string_lossy().trim().to_ascii_lowercase().as_str(),
            "0" | "false" | "no"
        )
    })
}

/// The access rules of one server process.
#[derive(Debug, Clone, Default)]
pub struct Policy {
    read_only: bool,
    allow_actions: bool,
    /// `None`: no allow-list. Each entry is canonical (symlinks resolved).
    allowed_paths: Option<Vec<PathBuf>>,
    /// Allow-list entries that do not exist, so they allow nothing (reported by `health`).
    missing_paths: Vec<PathBuf>,
    /// The tool subset of `REAPER_MCP_PROFILE` (#151).
    profile: Profile,
    /// Tools named in `REAPER_MCP_DISABLED_TOOLS`.
    disabled: Vec<String>,
    /// Why `REAPER_MCP_PROFILE` was not applied (an unknown name), reported by `health`.
    profile_error: Option<String>,
}

impl Policy {
    /// Everything allowed: the behaviour without any of the variables.
    pub fn open() -> Self {
        Self {
            allow_actions: true,
            ..Self::default()
        }
    }

    /// From `REAPER_MCP_READ_ONLY`, `REAPER_MCP_ALLOW_ACTIONS`, `REAPER_MCP_ALLOWED_PATHS`,
    /// `REAPER_MCP_PROFILE` and `REAPER_MCP_DISABLED_TOOLS`.
    pub fn from_env() -> Self {
        let mut policy = Self::from_vars(
            std::env::var_os("REAPER_MCP_READ_ONLY"),
            std::env::var_os("REAPER_MCP_ALLOW_ACTIONS"),
            std::env::var_os("REAPER_MCP_ALLOWED_PATHS"),
        );
        let profile = std::env::var("REAPER_MCP_PROFILE").unwrap_or_default();
        let disabled = std::env::var("REAPER_MCP_DISABLED_TOOLS").unwrap_or_default();
        // An unknown profile must not silently hide tools: fall back to `full` and say so.
        match Profile::parse(&profile) {
            Ok(profile) => policy.profile = profile,
            Err(error) => policy.profile_error = Some(error),
        }
        policy.disabled = parse_disabled(&disabled);
        policy
    }

    /// The same rules with a tool profile and a list of disabled tools.
    pub fn with_tools(mut self, profile: Profile, disabled: Vec<String>) -> Self {
        self.profile = profile;
        self.disabled = disabled;
        self.profile_error = None;
        self
    }

    /// The same as [`Policy::from_env`], from given values.
    pub fn from_vars(
        read_only: Option<OsString>,
        allow_actions: Option<OsString>,
        allowed_paths: Option<OsString>,
    ) -> Self {
        let mut policy = Self {
            read_only: truthy(&read_only),
            allow_actions: !falsy(&allow_actions),
            ..Self::default()
        };
        if let Some(list) = allowed_paths.filter(|list| !list.is_empty()) {
            let mut allowed = Vec::new();
            for entry in std::env::split_paths(&list) {
                if entry.as_os_str().is_empty() {
                    continue;
                }
                match entry.canonicalize() {
                    Ok(path) => allowed.push(path),
                    Err(_) => policy.missing_paths.push(entry),
                }
            }
            policy.allowed_paths = Some(allowed);
        }
        policy
    }

    /// Whether the allow-list lets the server look at this file.
    pub fn allows_path(&self, path: &Path) -> bool {
        self.allowed_paths.as_ref().is_none_or(|allowed| {
            resolve(path).is_ok_and(|real| allowed.iter().any(|root| real.starts_with(root)))
        })
    }

    /// Whether the tool is offered at all under these rules.
    pub fn offers(&self, tool: &str) -> bool {
        if !self.profile.includes(tool) || self.disabled.iter().any(|name| name == tool) {
            return false;
        }
        if self.read_only && tool != "batch" && !READ_ONLY_TOOLS.contains(&tool) {
            return false;
        }
        self.allow_actions || !ACTION_TOOLS.contains(&tool)
    }

    /// Checks one call before it runs; the error says what was refused and why.
    pub fn check(&self, tool: &str, args: &Value) -> Result<(), String> {
        if !self.offers(tool) {
            return Err(self.refusal(tool));
        }
        if tool == "batch" || tool == "measure_change" {
            let calls = args.get("calls").and_then(Value::as_array);
            for (index, call) in calls.into_iter().flatten().enumerate() {
                let inner = call.get("tool").and_then(Value::as_str).unwrap_or("");
                if inner == "batch" || inner == "measure_change" {
                    return Err(format!(
                        "batch call {index}: {inner} cannot be inside {tool}"
                    ));
                }
                let inner_args = call.get("args").cloned().unwrap_or(Value::Null);
                self.check(inner, &inner_args)
                    .map_err(|error| format!("batch call {index} ({inner}): {error}"))?;
            }
            return Ok(());
        }
        let Some(allowed) = &self.allowed_paths else {
            return Ok(());
        };
        for key in arg_keys(PATH_ARGS, tool) {
            if let Some(value) = args.get(*key).and_then(Value::as_str) {
                check_path(allowed, key, value)?;
            }
        }
        for key in arg_keys(NAME_ARGS, tool) {
            if let Some(value) = args.get(*key).and_then(Value::as_str) {
                check_name(key, value)?;
            }
        }
        // A variant's name becomes part of its files' names (`{variant}` in the pattern).
        if tool == "render_variants" {
            let variants = args.get("variants").and_then(Value::as_array);
            for name in variants.into_iter().flatten().filter_map(|v| v.get("name")) {
                if let Some(name) = name.as_str() {
                    check_name("variant name", name)?;
                }
            }
        }
        Ok(())
    }

    fn refusal(&self, tool: &str) -> String {
        if self.read_only && !READ_ONLY_TOOLS.contains(&tool) {
            format!("{tool} is not available: the server runs read-only (REAPER_MCP_READ_ONLY)")
        } else if self.disabled.iter().any(|name| name == tool) {
            format!("{tool} is switched off (REAPER_MCP_DISABLED_TOOLS)")
        } else if !self.profile.includes(tool) {
            let profile = self.profile.name();
            format!("{tool} is not in the {profile} profile (REAPER_MCP_PROFILE)")
        } else if ACTION_TOOLS.contains(&tool) {
            format!("{tool} is switched off (REAPER_MCP_ALLOW_ACTIONS=0)")
        } else {
            format!("{tool} is not available")
        }
    }

    /// The profile and the disabled tools, with the count of tools offered, for `health`.
    pub fn describe_tools(&self, offered: usize) -> Value {
        serde_json::json!({
            "profile": self.profile.name(),
            "disabled": self.disabled,
            "offered": offered,
            "profile_error": self.profile_error,
        })
    }

    /// The rules as `health` reports them.
    pub fn describe(&self) -> Value {
        serde_json::json!({
            "read_only": self.read_only,
            "allow_actions": self.allow_actions,
            "allowed_paths": self.allowed_paths.as_ref().map(|paths| {
                paths.iter().map(|path| path.display().to_string()).collect::<Vec<_>>()
            }),
            "missing_allowed_paths": self.missing_paths.iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>(),
        })
    }
}

fn arg_keys(table: &'static [(&str, &[&str])], tool: &str) -> &'static [&'static str] {
    table
        .iter()
        .find(|(name, _)| *name == tool)
        .map_or(&[], |(_, keys)| keys)
}

/// The path as it will be opened: the deepest part that exists, with symlinks resolved, and the
/// rest added as plain names. `..` and `.` are refused, since in the part that does not exist yet
/// they cannot be resolved without the file system.
pub fn resolve(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("must be an absolute path".into());
    }
    if climbs(path.as_os_str().to_string_lossy().as_ref()) {
        return Err("must not contain .. or .".into());
    }
    let mut existing = path.to_path_buf();
    let mut rest = Vec::new();
    loop {
        if let Ok(mut resolved) = existing.canonicalize() {
            for part in rest.iter().rev() {
                resolved.push(part);
            }
            return Ok(resolved);
        }
        let Some(name) = existing.file_name().map(|n| n.to_os_string()) else {
            return Err("has no existing parent directory".into());
        };
        rest.push(name);
        if !existing.pop() {
            return Err("has no existing parent directory".into());
        }
    }
}

/// A `..` or `.` part, with either slash as the separator (a Windows path on any system).
fn climbs(value: &str) -> bool {
    value
        .split(['/', '\\'])
        .any(|part| part == ".." || part == ".")
}

fn check_path(allowed: &[PathBuf], key: &str, value: &str) -> Result<(), String> {
    let resolved = resolve(Path::new(value)).map_err(|why| format!("{key} {value:?} {why}"))?;
    if allowed.iter().any(|root| resolved.starts_with(root)) {
        Ok(())
    } else {
        Err(format!(
            "{key} {value:?} is outside the allowed paths (REAPER_MCP_ALLOWED_PATHS)"
        ))
    }
}

fn check_name(key: &str, value: &str) -> Result<(), String> {
    let absolute = value.starts_with(['/', '\\'])
        || Path::new(value).is_absolute()
        || value.as_bytes().get(1) == Some(&b':');
    if absolute || value.split(['/', '\\']).any(|part| part == "..") {
        Err(format!(
            "{key} {value:?} must stay inside the output directory (no .. and no absolute path)"
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
#[path = "policy_test.rs"]
mod tests;
