//! Arguments of the project, transport, marker and batch tools.

use super::*;

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct OpenProjectArgs {
    /// Absolute path of the .rpp file to open.
    pub(crate) path: String,
    /// Open even if the current project has unsaved changes (they are lost).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) discard_unsaved: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct ReadProjectFileArgs {
    /// Absolute path of the .rpp file to read.
    pub(crate) path: String,
    /// Also list the media files the items use and how the project addresses them (default false).
    pub(crate) media: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct CheckStemsArgs {
    /// Absolute paths of the stem WAV files; instead of `directory`.
    pub(crate) stems: Option<Vec<String>>,
    /// Absolute path of a folder; every .wav file directly in it is a stem (the mix is left out).
    pub(crate) directory: Option<String>,
    /// Absolute path of the mix WAV that the stems should add up to.
    pub(crate) mix: Option<String>,
    /// A file with a peak at or below this level in dBFS is silent. Default -90.
    pub(crate) silence_db: Option<f64>,
    /// Sample rate in Hz every file must have; without it the stems are only compared with each other.
    pub(crate) sample_rate: Option<u32>,
    /// Bits per sample every file must have (16, 24 or 32; integer and float are not told apart);
    /// without it the stems are only compared.
    pub(crate) bit_depth: Option<u16>,
    /// Samples at or above this level in dBFS are reported. Default 0.
    pub(crate) clip_db: Option<f64>,
    /// The mix differs when a sample is further from the sum than this level in dBFS. Default -60.
    pub(crate) mix_difference_db: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SaveProjectArgs {
    /// Save a copy to this path instead of saving in place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) path: Option<String>,
    /// With path: make the saved file the open project of this tab, like File > Save project as (a later
    /// plain save writes to it). Default false: the open project keeps its own path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) switch: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AudioDeviceAction {
    Status,
    Close,
    Open,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct AudioDeviceArgs {
    /// Read status or close/open REAPER's audio and MIDI devices.
    pub(crate) action: AudioDeviceAction,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetProjectSampleRateArgs {
    /// Project sample rate in Hz, a whole number such as 44100, 48000 or 96000.
    pub(crate) sample_rate: u32,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct CloseProjectTabArgs {
    /// Zero-based project tab index from `list_projects`. Required: only the tab you name is closed.
    pub(crate) index: u32,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SwitchProjectArgs {
    /// Zero-based project tab index from `list_projects`.
    pub(crate) index: u32,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct RunActionArgs {
    /// Numeric action ID or a named command such as `_SWS_SAVEALLSELTRK`.
    pub(crate) command_id: ActionId,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(untagged)]
pub(crate) enum ActionId {
    Numeric(u32),
    Named(String),
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub(crate) struct CloseFxWindowsArgs {
    /// Exact start of the dialog title to close, for example "VST3: MyPlugin (Vendor) - Track ". Must not be empty.
    pub(crate) title_prefix: String,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct ListPluginsArgs {
    /// Only plugins whose name contains this text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) filter: Option<String>,
    /// "project" (default): plugins used in the project. "installed": every plugin REAPER has installed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) scope: Option<String>,
    /// With scope "installed": only "instrument" or only "effect" plugins.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) kind: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct BatchCall {
    /// Name of any tool except `batch` itself.
    pub(crate) tool: String,
    /// The tool's arguments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) args: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct BatchArgs {
    pub(crate) calls: Vec<BatchCall>,
    /// Keep going after a failed call (default false: stop at the first error).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) continue_on_error: Option<bool>,
    /// Give up waiting after this many seconds (default 3600).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) timeout_seconds: Option<u64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct TempoMarker {
    /// Position in quarter notes from the start of the project (the first marker must be 0).
    pub(crate) quarter_notes: f64,
    /// Tempo in BPM from this position on, 10-960.
    pub(crate) bpm: f64,
    /// Time signature numerator from this position on (omit to keep the current one).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) numerator: Option<i32>,
    /// Time signature denominator from this position on (omit to keep the current one).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) denominator: Option<i32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetTempoMapArgs {
    /// Tempo markers in increasing quarter-note order, the first at 0.
    pub(crate) markers: Vec<TempoMarker>,
    /// Remove the existing tempo markers first (default true).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) clear: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct NewMarker {
    /// Name shown in the ruler and the marker list.
    pub(crate) name: String,
    /// Position in project seconds.
    pub(crate) position_seconds: f64,
    /// End in project seconds. Given, the entry is a region from the position to the end; omitted, a marker.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// Color as a hex string such as "#ff8800" (default: REAPER's color).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) color: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct AddMarkersArgs {
    /// Markers and regions to add.
    pub(crate) markers: Vec<NewMarker>,
    /// Delete all existing markers and regions first (default false).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) clear: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct InsertMediaArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Absolute path of the audio file.
    pub(crate) path: String,
    /// Item position in seconds (default 0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) position: Option<f64>,
}

#[cfg(test)]
#[path = "project_test.rs"]
mod tests;

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetMarkerArgs {
    /// The marker or region number REAPER shows (`number` in `list_markers`).
    pub(crate) number: i32,
    /// Pick the region (true) or the marker (false) when both have this number; default: the marker.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) is_region: Option<bool>,
    /// New name (an empty string clears it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    /// New position in project seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) position_seconds: Option<f64>,
    /// New end in project seconds (regions only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// New color as `#rrggbb`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) color: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct DeleteMarkerArgs {
    /// The marker or region number REAPER shows (`number` in `list_markers`).
    pub(crate) number: i32,
    /// Pick the region (true) or the marker (false) when both have this number; default: the marker.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) is_region: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct GetGridArgs {
    /// Report the tempo and time signature in effect at this time in seconds (default: the project start).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) seconds: Option<f64>,
    /// Alternative to seconds: bar number, starting at 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bar: Option<i32>,
    /// Beat within the bar, starting at 1. Default 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) beat: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetProjectNotesArgs {
    /// The project notes (Project Settings / Notes); replaces them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) author: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct GetExtStateArgs {
    /// "project" (default): saved in the project file. "global": saved in REAPER's settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) scope: Option<String>,
    pub(crate) section: String,
    /// Key to read; without it every key of the section (project scope only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) key: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetExtStateArgs {
    /// "project" (default): saved in the project file. "global": saved in REAPER's settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) scope: Option<String>,
    pub(crate) section: String,
    pub(crate) key: String,
    pub(crate) value: String,
    /// Global scope: true keeps the value after REAPER restarts (default false).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) persist: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct DeleteExtStateArgs {
    /// "project" (default) or "global".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) scope: Option<String>,
    pub(crate) section: String,
    pub(crate) key: String,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct GoToMarkerArgs {
    /// Marker or region number, as REAPER shows it (list_markers).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) number: Option<i32>,
    /// Marker or region name; with number, both must match.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    /// true for a region, false for a marker; without it a marker is preferred.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) is_region: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct MarkersAtArgs {
    /// Project time in seconds; default: the edit cursor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) seconds: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SearchActionsArgs {
    /// Words that must all be in the action's name, in any order and case.
    pub(crate) query: String,
    /// Most actions to return (default 50).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) limit: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetActionStateArgs {
    /// Numeric action ID or a named command such as `_SWS_SAVEALLSELTRK`.
    pub(crate) command_id: ActionId,
    /// The state wanted: the action runs only when its state differs.
    pub(crate) on: bool,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub struct ExpectProjectArgs {
    /// Path or file name of the project; leave out to switch the check off.
    pub project: Option<String>,
}
