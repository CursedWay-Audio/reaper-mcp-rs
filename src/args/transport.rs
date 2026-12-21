//! Arguments of the transport, edit cursor, time selection and undo tools.

use super::*;

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TransportAction {
    Play,
    Stop,
    Pause,
    Record,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct TransportArgs {
    /// `play`, `stop`, `pause` (toggles pause) or `record` (starts recording on armed tracks).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) action: Option<TransportAction>,
    /// Turn repeat (loop playback) on or off.
    #[serde(rename = "repeat", skip_serializing_if = "Option::is_none")]
    pub(crate) repeat: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetEditCursorArgs {
    /// Position in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) seconds: Option<f64>,
    /// Alternative to seconds: bar number, starting at 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bar: Option<i32>,
    /// Beat within the bar, starting at 1 (fractions allowed). Default 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) beat: Option<f64>,
    /// Scroll the arrange view to the cursor (default false).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) move_view: Option<bool>,
    /// While playing, jump playback to the cursor (default false).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) seek_play: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetTimeSelectionArgs {
    /// Set the loop range instead of the time selection (default false).
    #[serde(rename = "loop", skip_serializing_if = "Option::is_none")]
    pub(crate) is_loop: Option<bool>,
    /// Remove the time selection (or, with loop, the loop range).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) clear: Option<bool>,
    /// Start in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// End in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// Alternative to start_seconds: bar number, starting at 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_bar: Option<i32>,
    /// Beat within start_bar, starting at 1. Default 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_beat: Option<f64>,
    /// Alternative to end_seconds: bar number, starting at 1 (bar 5 ends the range at the start of bar 5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_bar: Option<i32>,
    /// Beat within end_bar, starting at 1. Default 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_beat: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct UndoArgs {
    /// How many steps to undo or redo (default 1). Stops early when the history ends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) steps: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct GetTrackMetersArgs {
    /// Track indexes from `list_tracks`; -1 is the master track. Default: every track.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tracks: Option<Vec<i32>>,
    /// Clear the peak hold of the chosen tracks after reading it (default false).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reset_hold: Option<bool>,
}
