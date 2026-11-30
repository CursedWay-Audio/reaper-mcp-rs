//! Arguments of the take envelope, automation item and delete envelope tools.

use super::*;

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) enum TakeEnvelopeName {
    Volume,
    Pan,
    Mute,
    Pitch,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetTakeEnvelopePointsArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based item index from `list_items`.
    pub(crate) item: i32,
    /// Take envelope of the active take: `Volume`, `Pan`, `Mute` or `Pitch` (created if missing).
    pub(crate) envelope: TakeEnvelopeName,
    /// Points with times in seconds from the item start; Volume takes `value_db`, Pitch semitones as `value`.
    pub(crate) points: Vec<AutomationPoint>,
    /// Delete the existing points first (default true); an empty list then clears the envelope.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) clear: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct EnvelopeRefArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Track envelope name (`Volume`, `Pan` …), or with `fx` the parameter name or index.
    pub(crate) envelope: ParamRef,
    /// FX index when the envelope belongs to an FX parameter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fx: Option<i32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct InsertAutomationItemArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Track envelope name (`Volume`, `Pan` …), or with `fx` the parameter name or index.
    pub(crate) envelope: ParamRef,
    /// FX index when the envelope belongs to an FX parameter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fx: Option<i32>,
    /// Position in project seconds.
    pub(crate) position: f64,
    /// Length in seconds.
    pub(crate) length: f64,
    /// Pool to make a new instance of (shares its contents); default: a new item from the envelope points in its range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pool_id: Option<i32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetAutomationItemArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Track envelope name (`Volume`, `Pan` …), or with `fx` the parameter name or index.
    pub(crate) envelope: ParamRef,
    /// FX index when the envelope belongs to an FX parameter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fx: Option<i32>,
    /// Automation item index from `list_automation_items`.
    pub(crate) index: u32,
    /// Position in project seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) position: Option<f64>,
    /// Length in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) length: Option<f64>,
    /// Start offset into the contents in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_offset: Option<f64>,
    /// Playback rate of the contents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) play_rate: Option<f64>,
    /// Baseline, 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) baseline: Option<f64>,
    /// Amplitude, -1 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) amplitude: Option<f64>,
    /// Loop the contents over the item length.
    #[serde(rename = "loop", skip_serializing_if = "Option::is_none")]
    pub(crate) is_loop: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct AutomationItemRefArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Track envelope name (`Volume`, `Pan` …), or with `fx` the parameter name or index.
    pub(crate) envelope: ParamRef,
    /// FX index when the envelope belongs to an FX parameter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fx: Option<i32>,
    /// Automation item index from `list_automation_items`.
    pub(crate) index: u32,
}
