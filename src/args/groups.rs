//! Arguments of the automation override, track group and selection tools.

use super::*;

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AutomationOverride {
    None,
    TrimRead,
    Read,
    Touch,
    Write,
    Latch,
    Bypass,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetGlobalAutomationOverrideArgs {
    /// `none` lets each track use its own mode; `bypass` turns all automation off.
    pub(crate) mode: AutomationOverride,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum GroupParam {
    MediaEdit,
    Volume,
    VolumeVca,
    Pan,
    Width,
    Mute,
    Solo,
    RecordArm,
    Polarity,
    AutomationMode,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum GroupRole {
    Lead,
    Follow,
    Both,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetTrackGroupArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Group number, 1-64.
    pub(crate) group: u32,
    /// Which parameters the group links.
    pub(crate) params: Vec<GroupParam>,
    /// `lead` (changes on this track move the group), `follow`, or `both` (default).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) role: Option<GroupRole>,
    /// false removes the track from the group for these parameters (default true).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) member: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SelectTracksArgs {
    /// Zero-based track indexes to select; an empty list clears the selection.
    pub(crate) tracks: Vec<i32>,
    /// Add to the current selection instead of replacing it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) add: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SelectItemsArgs {
    /// Items to select by track and item index; an empty list clears the selection.
    pub(crate) items: Vec<ItemRefArgs>,
    /// Add to the current selection instead of replacing it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) add: Option<bool>,
}
