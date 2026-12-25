//! `check_stems`: a set of stems checked on disk without REAPER (#242).

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};
use serde_json::json;

use super::{round_json, run_blocking, ReaperMcp};
use crate::{
    args::*,
    stems::{self, Limits},
};

#[tool_router(router = stems_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Check a set of stems (WAV files) before delivery, without REAPER. Give `stems` (a list) or `directory` (its .wav files, not the subfolders), and optionally `mix`, and the `sample_rate` and `bit_depth` every file must have. Reports a sample rate, bit depth, length or channel count unlike the other stems, silent files, samples at or above 0 dBFS, two files with the same audio, unreadable files, and with a mix the difference between the sum of the stems and the mix, with the time of the largest difference. A mix with processing on the master cannot match the sum: that is reported as mix_differs, not as a failed call."
    )]
    async fn check_stems(&self, Parameters(args): Parameters<CheckStemsArgs>) -> CallToolResult {
        let policy = self.policy.clone();
        run_blocking(move || {
            let mix = args.mix.as_deref().map(Path::new);
            let paths = match (args.stems, args.directory) {
                (Some(list), None) => list.into_iter().map(PathBuf::from).collect(),
                (None, Some(directory)) => stems::wav_files(Path::new(&directory), mix)?,
                _ => return Err(anyhow!("give either `stems` or `directory`")),
            };
            if paths.is_empty() {
                return Err(anyhow!("no stems: the list or the folder has no .wav file"));
            }
            // A listed file, or a link found in the folder, may point outside the allowed paths.
            for path in &paths {
                policy
                    .check("check_stems", &json!({ "mix": path }))
                    .map_err(|refusal| anyhow!(refusal.replacen("mix", "stem", 1)))?;
            }
            let defaults = Limits::default();
            let limits = Limits {
                silence_db: args.silence_db.unwrap_or(defaults.silence_db),
                clip_db: args.clip_db.unwrap_or(defaults.clip_db),
                mix_difference_db: args.mix_difference_db.unwrap_or(defaults.mix_difference_db),
                sample_rate: args.sample_rate,
                bit_depth: args.bit_depth,
            };
            let report = stems::check(&paths, mix, &limits);
            rounded(report)
        })
        .await
    }
}

fn rounded(report: stems::Report) -> Result<serde_json::Value> {
    Ok(round_json(serde_json::to_value(report)?, 3))
}
