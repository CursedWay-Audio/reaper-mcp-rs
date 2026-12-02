//! Analysis of an item or a track without rendering.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::{run_blocking, ReaperMcp};
use crate::{args::*, reaper_audio};

const PEAK_WINDOWS: usize = 20;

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
}
