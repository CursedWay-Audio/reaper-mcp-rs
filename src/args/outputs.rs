//! Arguments of the hardware output tools.

use super::*;

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct CreateHardwareOutputArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// First output channel, starting at 1 (see `list_outputs`); default 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) output_channel: Option<i32>,
    /// Mix to mono on the output channel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mono: Option<bool>,
    /// First track channel to send, 0 = channels 1/2, 2 = 3/4 …; -1 sends no audio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_channel: Option<i32>,
    /// Level in dB (0 = unity).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) volume_db: Option<f64>,
    /// Pan from -1 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pan: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mute: Option<bool>,
    /// 0 post-fader (default), 1 pre-FX, 3 post-FX.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mode: Option<i32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetHardwareOutputArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Hardware output index from `list_hardware_outputs`.
    pub(crate) index: i32,
    /// First output channel, starting at 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) output_channel: Option<i32>,
    /// Mix to mono on the output channel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mono: Option<bool>,
    /// First track channel to send, 0 = channels 1/2, 2 = 3/4 …; -1 sends no audio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_channel: Option<i32>,
    /// Level in dB (0 = unity).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) volume_db: Option<f64>,
    /// Pan from -1 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pan: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mute: Option<bool>,
    /// 0 post-fader, 1 pre-FX, 3 post-FX.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mode: Option<i32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct HardwareOutputRefArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Hardware output index from `list_hardware_outputs`.
    pub(crate) index: i32,
}
