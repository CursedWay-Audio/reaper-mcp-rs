//! `read_project_file`: a project file read without REAPER (#161).

use std::path::Path;

use anyhow::anyhow;
use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::{run_blocking, ReaperMcp};
use crate::{args::*, project_media, rpp};

#[tool_router(router = project_file_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Read a REAPER project file (.rpp) from disk without REAPER and without opening it: tempo, time signature, sample rate, length, and every track with folder depth and parent, fader (dB), pan, mute, solo, phase, master send, item count, FX (name and enabled) and sends (destination, level, mute, mode, channels), plus the master FX. The same shape as project_snapshot where the file holds the same facts; FX names are the plugin names as saved (a renamed FX shows its plugin name). Works while REAPER is closed or busy, for reviewing old projects. media: true adds `media`, to tell whether the project will open on another computer: each file the items use once, with the number of items, whether its path is relative, whether it exists and whether it lies outside the project folder, and totals. A file outside REAPER_MCP_ALLOWED_PATHS is not looked at (exists is null, counted as not_checked). Files held inside plugin states, such as sampler samples, are not listed."
    )]
    async fn read_project_file(
        &self,
        Parameters(args): Parameters<ReadProjectFileArgs>,
    ) -> CallToolResult {
        let policy = self.policy.clone();
        run_blocking(move || {
            let text = std::fs::read_to_string(&args.path)
                .map_err(|error| anyhow!("cannot read {}: {error}", args.path))?;
            let mut summary =
                rpp::summarize(&text).map_err(|why| anyhow!("{}: {why}", args.path))?;
            if args.media == Some(true) {
                let folder = Path::new(&args.path).parent().unwrap_or(Path::new("."));
                let probe = |file: &Path| policy.allows_path(file).then(|| file.is_file());
                summary["media"] = project_media::media(&text, folder, &probe)
                    .map_err(|why| anyhow!("{}: {why}", args.path))?;
            }
            summary["path"] = serde_json::Value::String(args.path);
            Ok(summary)
        })
        .await
    }
}
