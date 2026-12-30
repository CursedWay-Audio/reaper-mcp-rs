//! Tool profiles and the disable list (#151): fewer tool schemas for the client to load.
//!
//! - `REAPER_MCP_PROFILE`: `full` (the default), `mixing`, `midi`, `render` or `analysis`. A profile
//!   offers [`BASE_TOOLS`] and the tools of its area; every other tool is hidden and refused.
//! - `REAPER_MCP_DISABLED_TOOLS`: tool names separated by commas, hidden on top of the profile.
//!
//! A name that no tool has is harmless: the tool lists in a profile are checked against the real
//! tool set by `tests/tool_profiles.rs`.

/// Offered by every profile: orientation, selection, undo and the one-call batch.
pub const BASE_TOOLS: &[&str] = &[
    "batch",
    "describe_track",
    "expect_project",
    "get_project_info",
    "get_selection",
    "get_track",
    "get_transport",
    "health",
    "list_items",
    "list_tracks",
    "project_snapshot",
    "redo",
    "reload_bridge",
    "save_project",
    "search_actions",
    "select_items",
    "select_tracks",
    "self_test",
    "transport",
    "undo",
];

const MIXING_TOOLS: &[&str] = &[
    "add_fx",
    "analyze_track",
    "apply_track_fx_template",
    "create_fx_container",
    "create_hardware_output",
    "create_multiout_tracks",
    "create_send",
    "create_track",
    "delete_envelope",
    "delete_track",
    "delete_mixer_snapshot",
    "diff_mixer_snapshots",
    "export_fx_chain",
    "export_mix_template",
    "format_fx_param",
    "freeze_item_fx",
    "get_eq_bands",
    "set_eq_band",
    "get_fx_pins",
    "get_param_modulation",
    "get_track_groups",
    "get_track_meters",
    "import_fx_chain",
    "list_fx",
    "list_fx_param_choices",
    "list_fx_params",
    "list_fx_presets",
    "list_fx_tree",
    "list_mixer_snapshots",
    "list_hardware_outputs",
    "list_inputs",
    "list_outputs",
    "list_plugins",
    "list_sends",
    "get_envelope_points",
    "list_track_envelopes",
    "measure_change",
    "tune_param",
    "move_fx",
    "move_fx_out_of_container",
    "move_fx_to_container",
    "move_track",
    "probe_instrument_outputs",
    "remove_fx",
    "remove_hardware_output",
    "remove_send",
    "rename_track",
    "restore_mixer_snapshot",
    "save_mixer_snapshot",
    "set_envelope_active",
    "set_envelope_points",
    "set_fx_enabled",
    "set_fx_envelope",
    "set_fx_param",
    "set_fx_params",
    "set_fx_pins",
    "set_fx_preset",
    "set_global_automation_override",
    "set_hardware_output",
    "set_param_link",
    "set_param_modulation",
    "set_send",
    "set_track",
    "set_track_folder_depth",
    "set_track_group",
];

const MIDI_TOOLS: &[&str] = &[
    "add_fx",
    "add_markers",
    "add_midi_events",
    "add_midi_notes",
    "create_click_track",
    "chord_progression",
    "copy_items",
    "copy_tracks",
    "create_midi_item",
    "create_track",
    "delete_item",
    "delete_marker",
    "delete_midi_events",
    "delete_midi_notes",
    "discover_drum_map",
    "drum_pattern",
    "duplicate_items",
    "edit_midi",
    "crop_to_active_take",
    "explode_takes",
    "list_track_lanes",
    "select_comp_lane",
    "set_record_range",
    "export_midi_item",
    "get_eq_bands",
    "set_eq_band",
    "get_grid",
    "get_tempo_map",
    "glue_items",
    "go_to_marker",
    "humanize_midi",
    "import_midi",
    "import_tab",
    "list_fx",
    "list_fx_params",
    "list_markers",
    "list_midi_events",
    "list_midi_notes",
    "list_plugins",
    "move_items",
    "quantize_midi",
    "snap_midi_to_scale",
    "transients_to_midi",
    "transpose_midi",
    "rename_track",
    "reverse_items",
    "set_edit_cursor",
    "set_fx_param",
    "set_item",
    "set_item_position",
    "set_marker",
    "set_midi_notes",
    "set_tempo_map",
    "set_time_selection",
    "set_track",
    "split_at_transients",
    "split_items",
    "strip_silence",
];

const RENDER_TOOLS: &[&str] = &[
    "analyze_audio",
    "analyze_item",
    "analyze_track",
    "audio_device",
    "check_stems",
    "compare_audio",
    "find_silence",
    "get_region_render_matrix",
    "get_render_settings",
    "list_markers",
    "list_projects",
    "new_project_tab",
    "open_project",
    "render_project",
    "render_regions",
    "render_stems",
    "render_variants",
    "set_marker",
    "set_project_sample_rate",
    "set_region_render_matrix",
    "set_time_selection",
    "switch_project",
];

const ANALYSIS_TOOLS: &[&str] = &[
    "analyze_audio",
    "analyze_item",
    "analyze_track",
    "check_stems",
    "compare_audio",
    "find_silence",
    "format_fx_param",
    "get_action_state",
    "get_ext_state",
    "get_eq_bands",
    "get_fx_pins",
    "get_grid",
    "get_markers_at",
    "get_param_modulation",
    "get_project_notes",
    "get_region_render_matrix",
    "get_render_settings",
    "get_tempo_map",
    "get_track_groups",
    "get_track_meters",
    "list_fx",
    "list_fx_params",
    "list_hardware_outputs",
    "list_markers",
    "list_midi_notes",
    "list_sends",
    "list_take_envelopes",
    "list_take_markers",
    "list_takes",
    "get_envelope_points",
    "list_track_envelopes",
    "list_track_lanes",
    "read_project_file",
];

/// A named subset of the tool set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Profile {
    /// Every tool.
    #[default]
    Full,
    Mixing,
    Midi,
    Render,
    Analysis,
}

impl Profile {
    /// From the value of `REAPER_MCP_PROFILE`; empty means `full`.
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "full" => Ok(Self::Full),
            "mixing" => Ok(Self::Mixing),
            "midi" => Ok(Self::Midi),
            "render" => Ok(Self::Render),
            "analysis" => Ok(Self::Analysis),
            other => Err(format!(
                "unknown REAPER_MCP_PROFILE {other:?}; use full, mixing, midi, render or analysis"
            )),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Mixing => "mixing",
            Self::Midi => "midi",
            Self::Render => "render",
            Self::Analysis => "analysis",
        }
    }

    /// The tools of the area, without [`BASE_TOOLS`]; empty for `full`, which offers everything.
    pub fn tools(self) -> &'static [&'static str] {
        match self {
            Self::Full => &[],
            Self::Mixing => MIXING_TOOLS,
            Self::Midi => MIDI_TOOLS,
            Self::Render => RENDER_TOOLS,
            Self::Analysis => ANALYSIS_TOOLS,
        }
    }

    /// Whether the profile offers the tool.
    pub fn includes(self, tool: &str) -> bool {
        self == Self::Full || BASE_TOOLS.contains(&tool) || self.tools().contains(&tool)
    }
}

/// From the value of `REAPER_MCP_DISABLED_TOOLS`: names separated by commas.
pub fn parse_disabled(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
#[path = "profile_test.rs"]
mod tests;
