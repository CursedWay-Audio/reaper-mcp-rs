//! Self-test of the connected REAPER.

use rmcp::{model::CallToolResult, tool, tool_router};

use super::{run_blocking, ReaperMcp};

#[tool_router(router = diagnostics_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Run a self-test against this REAPER: open a throwaway project tab, create a track, add ReaEQ, insert a generated tone, render one second, discard the project and close the tab, then report each check and whether your own tabs are as they were. Leaves no project or file behind. Stops without changing anything when the new tab cannot be told from yours."
    )]
    async fn self_test(&self) -> CallToolResult {
        let bridge = self.bridge.clone();
        run_blocking(move || crate::self_test::run(&bridge)).await
    }
}
