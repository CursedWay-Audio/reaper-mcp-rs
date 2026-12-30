//! `expect_project`: the project this session means to change (#280).

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};
use serde_json::json;

use super::{tool_result, ReaperMcp};
use crate::args::ExpectProjectArgs;

#[tool_router(router = expect_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Name the project this session works on, by path or file name (with or without .rpp; see list_projects). From then on every tool that changes something is refused, changing nothing, while another project is active (for copy_items and copy_tracks: while the destination tab is another one), so that a tab switched by the user or another agent does not get the edits. The bridge checks in the same step as the edit. Reading tools and switch_project are not affected, and expected_project on one call overrides it. Without project the check is off. Set it again after saving under a new name."
    )]
    async fn expect_project(
        &self,
        Parameters(args): Parameters<ExpectProjectArgs>,
    ) -> CallToolResult {
        let project = args.project.filter(|project| !project.is_empty());
        self.bridge.expect_for_session(project.clone());
        tool_result(Ok(json!({ "expected_project": project })))
    }
}
