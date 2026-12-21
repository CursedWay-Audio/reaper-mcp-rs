//! Analysis of an item or a track without rendering.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::{run_blocking, ReaperMcp};
use crate::{args::*, reaper_audio};

const PEAK_WINDOWS: usize = 20;
const DEFAULT_THRESHOLD_DBFS: f64 = -50.0;
const DEFAULT_MIN_SILENCE_SECONDS: f64 = 0.25;
const DEFAULT_FADE_SECONDS: f64 = 0.01;
const DEFAULT_SENSITIVITY: f64 = 0.5;
const DEFAULT_MIN_GAP_SECONDS: f64 = 0.05;

#[tool_router(router = analysis_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Analyse an item's active take without rendering, read through REAPER's audio accessor (with take FX, take volume and pitch, not track FX): integrated loudness, loudness range, sample peak, crest factor, stereo width, spectrum in third-octave and coarse mixing bands, and a peak overview in project time that shows where the item is loud or silent. Seconds count from the item start."
    )]
    async fn analyze_item(&self, Parameters(args): Parameters<AnalyzeItemArgs>) -> CallToolResult {
        let bridge = self.bridge.clone();
        let windows = args.peak_windows.unwrap_or(PEAK_WINDOWS);
        run_blocking(move || reaper_audio::analyze(&bridge, to_args(&args), windows)).await
    }

    #[tool(
        description = "Analyse a track's items without rendering, read through REAPER's audio accessor in project time (the items as the track plays them, before track FX, sends and the fader; render for the processed sound): integrated loudness, loudness range, sample peak, crest factor, stereo width, spectrum in third-octave and coarse mixing bands, and a peak overview that shows where the track is loud or silent."
    )]
    async fn analyze_track(
        &self,
        Parameters(args): Parameters<AnalyzeTrackArgs>,
    ) -> CallToolResult {
        let bridge = self.bridge.clone();
        let windows = args.peak_windows.unwrap_or(PEAK_WINDOWS);
        run_blocking(move || reaper_audio::analyze(&bridge, to_args(&args), windows)).await
    }

    #[tool(
        description = "List the silent stretches of an item's active take (read only; REAPER's audio accessor, with take FX, take volume and pitch). A stretch is silent while its peak over all channels stays below threshold_dbfs (default -50) for at least min_seconds (default 0.25); pad_seconds of sound is kept on each side so a cut along a span never clips an attack or a tail. Returns the spans in project seconds with their durations; nothing is split or deleted."
    )]
    async fn find_silence(&self, Parameters(args): Parameters<FindSilenceArgs>) -> CallToolResult {
        let bridge = self.bridge.clone();
        let (threshold, min, pad) = (
            args.threshold_dbfs.unwrap_or(DEFAULT_THRESHOLD_DBFS),
            args.min_seconds.unwrap_or(DEFAULT_MIN_SILENCE_SECONDS),
            args.pad_seconds.unwrap_or(0.0),
        );
        run_blocking(move || {
            reaper_audio::find_silence(&bridge, to_args(&args), threshold, min, pad)
        })
        .await
    }

    #[tool(
        description = "Cut the silent stretches out of an item and delete them (finds them like find_silence: peak below threshold_dbfs, default -50, for at least min_seconds, default 0.25; pad_seconds of sound is kept on each side). The item is split at the silence and the pieces next to each cut get fade_seconds fades (default 0.01) that lie inside the silence, so sound is never faded; a silence at the item's start or end is cut flush, a silence shorter than twice the fade or covering the whole item is left alone. The pieces are not moved: gaps remain where the silence was. dry_run (default true) only reports the cuts, in project seconds, and what they would remove; set dry_run false to apply them (one undo step)."
    )]
    async fn strip_silence(
        &self,
        Parameters(args): Parameters<StripSilenceArgs>,
    ) -> CallToolResult {
        let bridge = self.bridge.clone();
        let find = (
            args.threshold_dbfs.unwrap_or(DEFAULT_THRESHOLD_DBFS),
            args.min_seconds.unwrap_or(DEFAULT_MIN_SILENCE_SECONDS),
            args.pad_seconds.unwrap_or(0.0),
        );
        let fade = args.fade_seconds.unwrap_or(DEFAULT_FADE_SECONDS);
        let dry_run = args.dry_run.unwrap_or(true);
        run_blocking(move || {
            reaper_audio::strip_silence(&bridge, to_args(&args), find, fade, dry_run)
        })
        .await
    }

    #[tool(
        description = "Find where sound attacks in an item's active take (read through REAPER's audio accessor, with take FX, take volume and pitch) and optionally split the item there. A transient is a 5 ms window whose peak over all channels rises clearly above the previous window: sensitivity runs 0 to 1 (default 0.5) and higher catches softer attacks (at 0.5 a rise of about 14 dB, at 0 a rise of 24 dB, at 1 a rise of 3 dB). min_gap_seconds (default 0.05) ignores a rise closer than that to the previous position, so one ringing hit gives one split. A hit already sounding at the item start is not a split. Returns the split positions in project seconds; dry_run (default true) only reports them, set dry_run false to split the item at every position in one undo step."
    )]
    async fn split_at_transients(
        &self,
        Parameters(args): Parameters<SplitAtTransientsArgs>,
    ) -> CallToolResult {
        let bridge = self.bridge.clone();
        let sensitivity = args.sensitivity.unwrap_or(DEFAULT_SENSITIVITY);
        let min_gap = args.min_gap_seconds.unwrap_or(DEFAULT_MIN_GAP_SECONDS);
        let dry_run = args.dry_run.unwrap_or(true);
        run_blocking(move || {
            reaper_audio::split_at_transients(
                &bridge,
                to_args(&args),
                sensitivity,
                min_gap,
                dry_run,
            )
        })
        .await
    }
}
