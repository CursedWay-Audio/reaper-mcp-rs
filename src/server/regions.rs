//! Region render matrix and rendering by regions.

use std::time::Duration;

use rmcp::{
    handler::server::wrapper::Parameters, model::CallToolResult, service::RequestContext, tool,
    tool_router, RoleServer,
};
use serde_json::json;

use super::ReaperMcp;
use crate::{
    args::*,
    bridge::{bridge_tool, bridge_tool_checked},
    render_check,
};

#[tool_router(router = regions_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Read the region render matrix: every region (number, name, position, end) with the tracks it renders (-1 = master mix)."
    )]
    async fn get_region_render_matrix(&self) -> CallToolResult {
        bridge_tool(&self.bridge, "get_region_render_matrix", json!({})).await
    }

    #[tool(
        description = "Add tracks to (or remove them from) a region in the region render matrix; clear empties the region first. Returns the matrix."
    )]
    async fn set_region_render_matrix(
        &self,
        Parameters(args): Parameters<SetRegionRenderMatrixArgs>,
    ) -> CallToolResult {
        bridge_tool(&self.bridge, "set_region_render_matrix", to_args(&args)).await
    }

    #[tool(
        description = "Render every region to its own file, through the master mix or the region render matrix. Deletes the files about to be written first (overwrite=false keeps them), lists the written files and warns when one is missing or silent. Blocks until done."
    )]
    async fn render_regions(
        &self,
        Parameters(args): Parameters<RenderRegionsArgs>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let timeout = Duration::from_secs(args.timeout_seconds.unwrap_or(1800));
        bridge_tool_checked(
            &self.bridge,
            "render_regions",
            to_args(&args),
            timeout,
            render_check::check,
            Some(&context),
        )
        .await
    }
}
