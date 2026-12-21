//! Arguments of the split, take, stretch marker and take marker tools.

use super::*;

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SplitItemsArgs {
    /// Zero-based indexes of the tracks whose items are split.
    pub(crate) tracks: Vec<i32>,
    /// Split position in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) seconds: Option<f64>,
    /// Alternative to seconds: bar number, starting at 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bar: Option<i32>,
    /// Beat within the bar, starting at 1 (fractions allowed). Default 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) beat: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct ItemRefArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based item index from `list_items`.
    pub(crate) item: i32,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct AddTakeArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based item index from `list_items`.
    pub(crate) item: i32,
    /// Absolute path of the audio file the new take plays.
    pub(crate) path: String,
    /// Make the new take the active one (default false: the current take stays active).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) activate: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ExplodeMode {
    InPlace,
    InOrder,
    Tracks,
    Lanes,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct ExplodeTakesArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based item index from `list_items`.
    pub(crate) item: i32,
    /// `in_place`: one item per take at the same position; `in_order`: one after another;
    /// `tracks`: a new track for every take after the first; `lanes`: fixed lanes of the track (comp lanes).
    pub(crate) mode: ExplodeMode,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetActiveTakeArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based item index from `list_items`.
    pub(crate) item: i32,
    /// Zero-based take index from `list_takes`.
    pub(crate) take: i32,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct StretchMarker {
    /// Position on the item in seconds from its start.
    pub(crate) position: f64,
    /// Position in the source that plays there (seconds); default: the same as position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_position: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetStretchMarkersArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based item index from `list_items`.
    pub(crate) item: i32,
    /// The stretch markers of the active take; replaces the existing ones, an empty list removes them.
    pub(crate) markers: Vec<StretchMarker>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct TakeMarker {
    /// Position in the take's source in seconds.
    pub(crate) source_position: f64,
    /// Marker name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    /// Color as `#rrggbb`; default color when missing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) color: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetTakeMarkersArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based item index from `list_items`.
    pub(crate) item: i32,
    /// The take markers of the active take; replaces the existing ones, an empty list removes them.
    pub(crate) markers: Vec<TakeMarker>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct TrackLanesArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SelectCompLaneArgs {
    /// Zero-based track index.
    pub(crate) track: i32,
    /// Zero-based lane from `list_track_lanes`.
    pub(crate) lane: u32,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RecordRangeMode {
    /// Auto-punch: recording only writes inside the range.
    Punch,
    /// Repeat the range, each pass a new take.
    Loop,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetRecordRangeArgs {
    pub(crate) mode: RecordRangeMode,
    /// Range start in seconds; give with end_seconds, or give bars instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// First bar of the range, starting at 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_bar: Option<i32>,
    /// Bar the range ends at (its start), so bars 2 to 4 are two bars.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_bar: Option<i32>,
    /// Punch only: put the edit cursor this long before the range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) lead_in_seconds: Option<f64>,
}
