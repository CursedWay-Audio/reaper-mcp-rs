//! Arguments of the rendering and audio analysis tools.

use super::*;

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct RenderProjectArgs {
    /// Output directory.
    pub(crate) directory: String,
    /// File name without extension; the extension comes from the project's render format.
    pub(crate) name: String,
    /// Sample rate in Hz of this render only; the saved render settings are put back. Default: the
    /// saved render rate (the result warns when it is not the project's).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sample_rate: Option<u32>,
    /// Render only from this time (seconds); give together with end_seconds. Default: the whole project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// Render only up to this time (seconds).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// Output format: `pcm16`, `pcm24`, `float32` (WAV; keeps levels above 0 dBFS), `flac`, `mp3` or a raw
    /// base64 render config.
    /// Default: the project's saved format.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
    /// MP3 bit rate in kbps, only with format `mp3` (default 128).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bitrate_kbps: Option<u32>,
    /// Render one channel (default: the project's channel count).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mono: Option<bool>,
    /// Keep rendering this long after the end of the range, for reverb and delay tails; 0 turns the
    /// tail off. Default: the project's tail setting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tail_seconds: Option<f64>,
    /// Delete the files this render is about to write (default true). REAPER itself never overwrites:
    /// it writes `NAME-001.wav` and leaves the old file, which a caller would then read by mistake.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) overwrite: Option<bool>,
    /// Save the project and open it again before rendering, so the render sees the saved state (default false).
    /// This writes the project file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fresh: Option<bool>,
    /// Save the project after the render (default false). Without it and `fresh` the project file is not written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save_after: Option<bool>,
    /// Refuse to render when an item that feeds the render has an offline or missing source (default false:
    /// the render runs and the result carries a warning naming the item).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) refuse_offline: Option<bool>,
    /// Give up waiting after this many seconds (default 1800).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) timeout_seconds: Option<u64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct RenderStemsArgs {
    /// Output directory.
    pub(crate) directory: String,
    /// Zero-based indexes of the tracks to render, each as its own file named after the track.
    pub(crate) tracks: Vec<u32>,
    /// File name pattern; defaults to `$track`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pattern: Option<String>,
    /// Render only from this time (seconds); give together with end_seconds. Default: the whole project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// Render only up to this time (seconds).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// Output format: `pcm16`, `pcm24`, `float32` (WAV; keeps levels above 0 dBFS), `flac`, `mp3` or a raw
    /// base64 render config.
    /// Default: the project's saved format.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
    /// MP3 bit rate in kbps, only with format `mp3` (default 128).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bitrate_kbps: Option<u32>,
    /// Sample rate in Hz of this render only; the saved render settings are put back. Default: the
    /// saved render rate (the result warns when it is not the project's).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sample_rate: Option<u32>,
    /// Render one channel (default: the project's channel count).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mono: Option<bool>,
    /// Keep rendering this long after the end of the range, for reverb and delay tails; 0 turns the
    /// tail off. Default: the project's tail setting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tail_seconds: Option<f64>,
    /// Delete the files this render is about to write (default true). REAPER itself never overwrites:
    /// it writes `NAME-001.wav` and leaves the old file, which a caller would then read by mistake.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) overwrite: Option<bool>,
    /// Save the project and open it again before rendering, so the render sees the saved state (default false).
    /// This writes the project file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fresh: Option<bool>,
    /// Save the project after the render (default false). Without it and `fresh` the project file is not written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save_after: Option<bool>,
    /// Refuse to render when an item that feeds the render has an offline or missing source (default false:
    /// the render runs and the result carries a warning naming the item).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) refuse_offline: Option<bool>,
    /// Give up waiting after this many seconds (default 3600).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) timeout_seconds: Option<u64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct RenderVariant {
    /// Name of the variant, used in the file names (`{variant}` in the pattern).
    pub(crate) name: String,
    /// Tracks to mute for this variant: names or zero-based indexes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mute: Option<Vec<serde_json::Value>>,
    /// Tracks to unmute for this variant: names or indexes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) unmute: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct RenderVariantsArgs {
    /// Output directory.
    pub(crate) directory: String,
    /// Zero-based indexes of the tracks to render as stems in every variant.
    pub(crate) tracks: Vec<u32>,
    pub(crate) variants: Vec<RenderVariant>,
    /// File name pattern, default `$track-{variant}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pattern: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
    /// MP3 bit rate in kbps, only with format `mp3` (default 128).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bitrate_kbps: Option<u32>,
    /// Sample rate in Hz of this render only; the saved render settings are put back. Default: the
    /// saved render rate (the result warns when it is not the project's).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sample_rate: Option<u32>,
    /// Render one channel (default: the project's channel count).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mono: Option<bool>,
    /// Keep rendering this long after the end of the range, for reverb and delay tails; 0 turns the
    /// tail off. Default: the project's tail setting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tail_seconds: Option<f64>,
    /// Save and reopen the project before each render (default true). This writes the project file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fresh: Option<bool>,
    /// Save the project after the render (default false). Without it and `fresh` the project file is not written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save_after: Option<bool>,
    /// Delete the files a render is about to write (default true).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) overwrite: Option<bool>,
    /// Give up waiting after this many seconds (default 3600).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) timeout_seconds: Option<u64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct AnalyzeAudioArgs {
    /// Absolute path of a WAV file (16, 24 or 32-bit integer, or 32-bit float).
    pub(crate) path: String,
    /// Analyse only from this time in seconds (default: start of the file).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// Analyse only up to this time in seconds (default: end of the file).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct CompareAudioArgs {
    /// Reference file A (for example the professional mix or stem).
    pub(crate) a: String,
    /// File B, compared against A (for example your render).
    pub(crate) b: String,
    /// Start time in A in seconds (default 0). Use it with b_start_seconds to line up the two files.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) a_start_seconds: Option<f64>,
    /// Start time in B in seconds (default 0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) b_start_seconds: Option<f64>,
    /// Length of the compared part in seconds (default: as much as both files have after their start).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) duration_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SetRegionRenderMatrixArgs {
    /// Region number as REAPER shows it (`number` in `list_markers`).
    pub(crate) region: i32,
    /// Track indexes to add (or remove); -1 is the master mix.
    pub(crate) tracks: Vec<i32>,
    /// Remove these tracks from the region instead of adding them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) remove: Option<bool>,
    /// Remove every track from the region first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) clear: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct RenderRegionsArgs {
    /// Output directory.
    pub(crate) directory: String,
    /// File name pattern with REAPER wildcards; default `$region` (with the matrix `$region-$track`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) pattern: Option<String>,
    /// Render the tracks the region render matrix assigns to each region instead of the master mix.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) use_matrix: Option<bool>,
    /// Output format: `pcm16`, `pcm24`, `float32`, `flac`, `mp3` or a raw base64 render config. Default: the
    /// project's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
    /// MP3 bit rate in kbps, only with format `mp3` (default 128).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bitrate_kbps: Option<u32>,
    /// Sample rate in Hz of this render only; the saved render settings are put back. Default: the
    /// saved render rate (the result warns when it is not the project's).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sample_rate: Option<u32>,
    /// Render one channel (default: the project's channel count).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mono: Option<bool>,
    /// Keep rendering this long after the end of the range, for reverb and delay tails; 0 turns the
    /// tail off. Default: the project's tail setting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) tail_seconds: Option<f64>,
    /// Delete the files this render is about to write (default true).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) overwrite: Option<bool>,
    /// Give up waiting after this many seconds (default 1800).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) timeout_seconds: Option<u64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct AnalyzeItemArgs {
    pub(crate) track: i32,
    /// Item index on the track; its active take is read, with take FX, volume and pitch.
    pub(crate) item: i32,
    /// Analyse the item once per song section (`regions` or `markers`), cut to the item.
    #[serde(skip_serializing)]
    pub(crate) by: Option<crate::sections::SectionBy>,
    /// Start in seconds from the item start; default: the item start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// End in seconds from the item start; default: the item end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// Number of windows in the peak overview (default 20).
    #[serde(skip_serializing)]
    pub(crate) peak_windows: Option<usize>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct FindSilenceArgs {
    pub(crate) track: i32,
    /// Item index on the track; its active take is read, with take FX, volume and pitch.
    pub(crate) item: i32,
    /// Start in seconds from the item start; default: the item start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// End in seconds from the item start; default: the item end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// Peak level in dBFS below which audio counts as silent (default -50).
    #[serde(skip_serializing)]
    pub(crate) threshold_dbfs: Option<f64>,
    /// Shortest silence to report, in seconds (default 0.25).
    #[serde(skip_serializing)]
    pub(crate) min_seconds: Option<f64>,
    /// Sound kept on each side of a silence, in seconds, so a cut never clips an attack or a tail (default 0).
    #[serde(skip_serializing)]
    pub(crate) pad_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct StripSilenceArgs {
    pub(crate) track: i32,
    /// Item index on the track; its active take is read, with take FX, volume and pitch.
    pub(crate) item: i32,
    /// Peak level in dBFS below which audio counts as silent (default -50).
    #[serde(skip_serializing)]
    pub(crate) threshold_dbfs: Option<f64>,
    /// Shortest silence to cut, in seconds (default 0.25).
    #[serde(skip_serializing)]
    pub(crate) min_seconds: Option<f64>,
    /// Sound kept on each side of a silence, in seconds (default 0).
    #[serde(skip_serializing)]
    pub(crate) pad_seconds: Option<f64>,
    /// Fade length in seconds on each side of a cut, kept inside the silence (default 0.01).
    #[serde(skip_serializing)]
    pub(crate) fade_seconds: Option<f64>,
    /// true (the default) only reports the cuts; false splits the item and deletes the silence.
    #[serde(skip_serializing)]
    pub(crate) dry_run: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct SplitAtTransientsArgs {
    pub(crate) track: i32,
    /// Item index on the track; its active take is read, with take FX, volume and pitch.
    pub(crate) item: i32,
    /// 0 to 1: higher catches softer attacks (default 0.5: 14 dB rise, 0: 24 dB, 1: 3 dB).
    #[serde(skip_serializing)]
    pub(crate) sensitivity: Option<f64>,
    /// Shortest distance between two split positions in seconds (default 0.05).
    #[serde(skip_serializing)]
    pub(crate) min_gap_seconds: Option<f64>,
    /// true (the default) only reports the positions; false splits the item at them.
    #[serde(skip_serializing)]
    pub(crate) dry_run: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct AnalyzeTrackArgs {
    pub(crate) track: i32,
    /// Analyse each section separately: `regions` (every named region) or `markers` (every marker
    /// starts a section that ends at the next one). Default: the whole range.
    #[serde(skip_serializing)]
    pub(crate) by: Option<crate::sections::SectionBy>,
    /// Older form of `by: "regions"`.
    #[serde(skip_serializing)]
    pub(crate) by_regions: Option<bool>,
    /// Start in project seconds; default: the project start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// End in project seconds; default: the end of the track's last item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// Number of windows in the peak overview (default 20).
    #[serde(skip_serializing)]
    pub(crate) peak_windows: Option<usize>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct TuneParamArgs {
    pub(crate) track: i32,
    /// Item index on the track: the FX is on its active take.
    pub(crate) item: i32,
    /// Zero-based take FX index from `list_fx`.
    pub(crate) fx: u32,
    /// Parameter index or name.
    pub(crate) param: ParamRef,
    /// A number of the analysis, such as integrated_lufs, rms_dbfs or peak_dbfs.
    pub(crate) metric: String,
    /// The value the metric should reach.
    pub(crate) target: f64,
    /// How close is close enough (default 0.5).
    pub(crate) tolerance: Option<f64>,
    /// Lowest normalized value tried (default 0).
    pub(crate) min: Option<f64>,
    /// Highest normalized value tried (default 1).
    pub(crate) max: Option<f64>,
    /// The most values tried, 2 to 20 (default 10).
    pub(crate) max_steps: Option<usize>,
    /// Start of the measured stretch of the track in project seconds; default: the start.
    pub(crate) start_seconds: Option<f64>,
    /// End of the measured stretch; default: the end.
    pub(crate) end_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct MeasureChangeArgs {
    /// The edits, as for `batch`: a list of {tool, args}. Each call that works is one undo step,
    /// so list edits only (a read-only call would make the rollback undo too much).
    pub(crate) calls: Vec<BatchCall>,
    /// The track to measure, before and after.
    pub(crate) track: i32,
    /// Item index on the track: measure that item like `analyze_item` (with take FX); omit to
    /// measure the track like `analyze_track` (the items, before track FX and the fader).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) item: Option<i32>,
    /// Start in project seconds (track) or seconds from the item start (item); default: the start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) start_seconds: Option<f64>,
    /// End in the same time base; default: the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end_seconds: Option<f64>,
    /// Keep the change only when the measured `metric` of the second measurement is within
    /// `min` and `max` (at least one of them); otherwise it is undone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) require: Option<MeasureRequire>,
}

#[derive(Debug, Deserialize, Serialize, schemars::JsonSchema)]
pub(crate) struct MeasureRequire {
    /// A number of the analysis, for example integrated_lufs, peak_dbfs, rms_dbfs, crest_db,
    /// loudness_range_lu or side_to_mid_db.
    pub(crate) metric: String,
    /// The lowest value to keep the change.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) min: Option<f64>,
    /// The highest value to keep the change.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) max: Option<f64>,
}
