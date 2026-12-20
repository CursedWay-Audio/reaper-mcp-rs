//! MCP resources: reference data an agent reads instead of guessing (#163).

use rmcp::model::{ListResourcesResult, ReadResourceResult, Resource, ResourceContents};

/// Platform and genre loudness and true-peak figures, also read by the skill's master recipe.
pub(crate) const LOUDNESS_TARGETS_URI: &str = "reaper-mcp://loudness-targets";
const LOUDNESS_TARGETS: &str = include_str!("../../skills/reaper-mcp/loudness-targets.json");

pub(crate) fn list() -> ListResourcesResult {
    ListResourcesResult::with_all_items(vec![Resource::new(
        LOUDNESS_TARGETS_URI,
        "loudness-targets",
    )
    .with_title("Loudness targets")
    .with_description(
        "Integrated loudness (LUFS) and true-peak (dBTP) figures: the level each streaming \
         platform and broadcast standard plays at, and typical ranges of commercial masters by \
         genre. Compare analyze_audio results against them.",
    )
    .with_mime_type("application/json")
    .with_size(LOUDNESS_TARGETS.len() as u64)])
}

pub(crate) fn read(uri: &str) -> Result<ReadResourceResult, rmcp::ErrorData> {
    if uri != LOUDNESS_TARGETS_URI {
        return Err(rmcp::ErrorData::resource_not_found(
            format!("no resource {uri}; see resources/list"),
            None,
        ));
    }
    Ok(ReadResourceResult::new(vec![ResourceContents::text(
        LOUDNESS_TARGETS,
        uri,
    )
    .with_mime_type("application/json")]))
}
