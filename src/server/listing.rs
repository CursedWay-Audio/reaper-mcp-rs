//! The paged list tools (#237): `list_tracks` and `list_fx_params`.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::{to_args, ReaperMcp};
use crate::{args::*, bridge::bridge_tool, paging::PageSizes};

#[tool_router(router = listing_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "List REAPER tracks with zero-based indexes, names, GUIDs, volume and more. Returns 50 tracks by default; `next_offset` is set when more remain. `name` filters by a part of the name, `folder` keeps the tracks inside one folder track. `compact` returns each track as an array with fewer fields."
    )]
    async fn list_tracks(&self, Parameters(args): Parameters<ListTracksArgs>) -> CallToolResult {
        let mut args = to_args(&args);
        PageSizes::from_env().fill("list_tracks", &mut args);
        bridge_tool(&self.bridge, "list_tracks", args).await
    }

    #[tool(
        description = "List the parameters of an FX with names, normalized values and formatted values (real units). Returns 200 parameters by default; `next_offset` is set when more remain. `name` filters by a part of the name. `compact` returns each parameter as an array."
    )]
    async fn list_fx_params(
        &self,
        Parameters(args): Parameters<ListFxParamsArgs>,
    ) -> CallToolResult {
        let mut args = to_args(&args);
        PageSizes::from_env().fill("list_fx_params", &mut args);
        bridge_tool(&self.bridge, "list_fx_params", args).await
    }
}
