//! The render tools: the whole mix, stems and variants. Each waits for REAPER and reports progress.

use std::time::Duration;

use rmcp::{
    handler::server::wrapper::Parameters, model::CallToolResult, service::RequestContext, tool,
    tool_router, RoleServer,
};

use super::ReaperMcp;
use crate::{args::*, bridge::bridge_tool_checked, render_check};

#[tool_router(router = render_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Render the whole project master mix to directory/name.<ext> in the project's saved render format or the one named by format (flac and mp3 too; only WAV files are checked for silence and length). sample_rate sets the rate of this render; the result states the rate of the written files and warns when it is not the project's and was not asked for. Deletes an old file with that name first (overwrite=false keeps it), lists the written files and warns when one is missing, silent (peak below -90 dBFS), much shorter than the range, or fed by an offline or missing source (refuse_offline=true refuses instead). Offline media whose file exists is brought online first and listed in brought_online. Never writes the project file unless fresh or save_after asks; project_dirty_before/after say whether the tab has unsaved changes. Blocks until the render finishes."
    )]
    async fn render_project(
        &self,
        Parameters(args): Parameters<RenderProjectArgs>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let timeout = Duration::from_secs(args.timeout_seconds.unwrap_or(1800));
        bridge_tool_checked(
            &self.bridge,
            "render_project",
            to_args(&args),
            timeout,
            render_check::check,
            Some(&context),
        )
        .await
    }

    #[tool(
        description = "Render the given tracks as separate stem files (each track's own output including its children), using the project's saved render format and sample rate (format and sample_rate change them for this render; the result states the sample_rate of the written files and warns when it is not the project's and was not asked for). Deletes old stems with the same names first (overwrite=false keeps them), lists the written files, warns when one is missing, silent, much shorter than the range or fed by an offline or missing source (refuse_offline=true refuses instead; offline media whose file exists is brought online first, see brought_online), reports project_dirty_before/after and restores render settings and track selection afterwards. Never writes the project file unless fresh or save_after asks. Blocks until done."
    )]
    async fn render_stems(
        &self,
        Parameters(args): Parameters<RenderStemsArgs>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let timeout = Duration::from_secs(args.timeout_seconds.unwrap_or(3600));
        bridge_tool_checked(
            &self.bridge,
            "render_stems",
            to_args(&args),
            timeout,
            render_check::check,
            Some(&context),
        )
        .await
    }

    #[tool(
        description = "Render the same tracks as stems several times with different tracks muted or unmuted per variant (for example live only, trigger only, both). Saves and reopens the project before each render (unless fresh=false) and restores the original mutes at the end. With fresh=false the project file is not written unless save_after asks."
    )]
    async fn render_variants(
        &self,
        Parameters(args): Parameters<RenderVariantsArgs>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let timeout = Duration::from_secs(args.timeout_seconds.unwrap_or(3600));
        bridge_tool_checked(
            &self.bridge,
            "render_variants",
            to_args(&args),
            timeout,
            |_| {},
            Some(&context),
        )
        .await
    }
}
