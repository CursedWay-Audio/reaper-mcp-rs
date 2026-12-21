//! MCP resources: reference data an agent reads instead of guessing (#163).

use rmcp::model::{ListResourcesResult, ReadResourceResult, Resource, ResourceContents};

/// Platform and genre loudness and true-peak figures, also read by the skill's master recipe.
pub(crate) const LOUDNESS_TARGETS_URI: &str = "reaper-mcp://loudness-targets";
const LOUDNESS_TARGETS: &str = include_str!("../../skills/reaper-mcp/loudness-targets.json");
/// The parameters of ReaComp and ReaXcomp (#165).
pub(crate) const FX_LAYOUTS_URI: &str = "reaper-mcp://fx-layouts";
const FX_LAYOUTS: &str = include_str!("../../skills/reaper-mcp/fx-layouts.json");

pub(crate) fn list() -> ListResourcesResult {
    let layouts = Resource::new(FX_LAYOUTS_URI, "fx-layouts")
        .with_title("ReaComp and ReaXcomp parameters")
        .with_description("Parameter index, name and range of ReaComp and of each ReaXcomp band.")
        .with_mime_type("application/json")
        .with_size(FX_LAYOUTS.len() as u64);
    ListResourcesResult::with_all_items(vec![layouts, Resource::new(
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
    let text = match uri {
        LOUDNESS_TARGETS_URI => LOUDNESS_TARGETS,
        FX_LAYOUTS_URI => FX_LAYOUTS,
        _ => {
            return Err(rmcp::ErrorData::resource_not_found(
                format!("no resource {uri}; see resources/list"),
                None,
            ))
        }
    };
    Ok(ReadResourceResult::new(vec![ResourceContents::text(
        text, uri,
    )
    .with_mime_type("application/json")]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fx_layouts_are_listed_and_give_the_reaxcomp_band_stride() {
        assert!(list().resources.iter().any(|r| r.uri == FX_LAYOUTS_URI));
        assert!(read(FX_LAYOUTS_URI).is_ok());
        assert!(read("reaper-mcp://nothing").is_err());
        let data: serde_json::Value = serde_json::from_str(FX_LAYOUTS).unwrap();
        let bands = data["ReaXcomp"]["band_parameters"].as_array().unwrap();
        assert_eq!(
            bands.len() as u64,
            data["ReaXcomp"]["parameters_per_band"].as_u64().unwrap()
        );
    }
}
