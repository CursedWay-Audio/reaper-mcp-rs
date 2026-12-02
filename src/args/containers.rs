//! Arguments of the FX container, parameter modulation and parameter link tools.

use super::*;

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct CreateFxContainerArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Name shown for the container.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    /// Container to create it in (top-level index or address from list_fx_tree); default: the top
    /// level of the chain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) container: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct MoveFxToContainerArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// FX to move: top-level index or address from list_fx_tree.
    pub(crate) fx: u32,
    /// Container: top-level index or address from list_fx_tree, at any depth.
    pub(crate) container: u32,
    /// Position inside the container, from 0 (default: the end).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) position: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct MoveFxOutOfContainerArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Address of the FX inside a container, from list_fx_tree.
    pub(crate) fx: u32,
    /// Top-level position to put it at, from 0 (default: the end of the chain).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) position: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct ParamTargetArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Item index on the track: work on the FX of its active take instead of the track's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) item: Option<i32>,
    /// FX index, or an address inside a container from `list_fx_tree`.
    pub(crate) fx: i32,
    /// Parameter index or name.
    pub(crate) param: ParamRef,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LfoShape {
    Sine,
    Square,
    SawLeft,
    SawRight,
    Triangle,
    Random,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct LfoSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) shape: Option<LfoShape>,
    /// Speed in Hz, or with tempo_sync in REAPER's beat units.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) speed: Option<f64>,
    /// Depth, 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) strength: Option<f64>,
    /// Start phase, 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) phase: Option<f64>,
    /// Direction: -1 down, 0 centered, 1 up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) direction: Option<f64>,
    /// Sync the speed to the project tempo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tempo_sync: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct AcsSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active: Option<bool>,
    /// Attack in ms.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) attack: Option<f64>,
    /// Release in ms.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) release: Option<f64>,
    /// Depth, 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) strength: Option<f64>,
    /// Lowest level that moves the parameter, in dB.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) min_db: Option<f64>,
    /// Level that moves it fully, in dB.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) max_db: Option<f64>,
    /// First input channel of the FX to follow (0 = 1/2, 2 = 3/4 for a sidechain).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) channel: Option<f64>,
    /// Follow both channels of the pair.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) stereo: Option<bool>,
    /// Direction: -1 down, 0 centered, 1 up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) direction: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetParamModulationArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Item index on the track: work on the FX of its active take instead of the track's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) item: Option<i32>,
    /// FX index, or an address inside a container from `list_fx_tree`.
    pub(crate) fx: i32,
    /// Parameter index or name.
    pub(crate) param: ParamRef,
    /// Turn the parameter's modulation on or off (turning on an LFO or ACS turns it on).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active: Option<bool>,
    /// Base value the modulation moves around, 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) baseline: Option<f64>,
    /// LFO settings; fields that are not given keep their value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) lfo: Option<LfoSettings>,
    /// Audio control signal (envelope follower) settings; fields that are not given keep their value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) acs: Option<AcsSettings>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetParamLinkArgs {
    /// Zero-based track index; -1 is the master track.
    pub(crate) track: i32,
    /// Item index on the track: work on the FX of its active take instead of the track's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) item: Option<i32>,
    /// FX whose parameter follows.
    pub(crate) fx: i32,
    /// Parameter that follows, index or name.
    pub(crate) param: ParamRef,
    /// FX that leads (required unless active is false).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_fx: Option<i32>,
    /// Parameter that leads, index or name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_param: Option<ParamRef>,
    /// How far the follower moves per unit of the leader (negative inverts).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) scale: Option<f64>,
    /// Offset added to the follower, -1 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) offset: Option<f64>,
    /// false removes the link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active: Option<bool>,
}
