//! The access rules of `crate::policy` applied to the tool surface: hidden tools and checked calls.

use std::sync::Arc;

use anyhow::anyhow;
use rmcp::{
    handler::server::{router::tool::ToolRouter, tool::ToolCallContext},
    model::{CallToolRequestParams, CallToolResponse},
    service::RequestContext,
    RoleServer,
};

use super::{tool_result, ReaperMcp};
use crate::{bridge::BridgeClient, policy::Policy};

impl ReaperMcp {
    /// Every tool: the core set below and the areas kept in their own modules.
    pub(crate) fn tool_router() -> ToolRouter<Self> {
        Self::core_router()
            + Self::transport_router()
            + Self::takes_router()
            + Self::listing_router()
            + Self::transfer_router()
            + Self::markers_router()
            + Self::midi_router()
            + Self::automation_router()
            + Self::groups_router()
            + Self::outputs_router()
            + Self::regions_router()
            + Self::containers_router()
            + Self::analysis_router()
            + Self::notes_router()
            + Self::mixer_snapshots_router()
            + Self::actions_router()
            + Self::batch_router()
            + Self::chords_router()
            + Self::eq_router()
            + Self::tab_router()
            + Self::render_router()
            + Self::diagnostics_router()
            + Self::project_file_router()
            + Self::stems_router()
    }

    /// A server with the given access rules.
    pub fn with_policy(bridge: BridgeClient, policy: Policy) -> Self {
        let mut router = Self::tool_router();
        let hidden: Vec<String> = router
            .list_all()
            .into_iter()
            .map(|tool| tool.name.to_string())
            .filter(|name| !policy.offers(name))
            .collect();
        for name in &hidden {
            router.remove_route(name);
        }
        Self {
            bridge,
            policy: Arc::new(policy),
            router,
            hidden: Arc::new(hidden),
        }
    }

    /// Runs a call after the policy allowed it; a refused call never reaches its tool.
    pub(super) async fn checked_call(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, rmcp::ErrorData> {
        let args = request
            .arguments
            .clone()
            .map_or(serde_json::Value::Null, serde_json::Value::Object);
        let name = request.name.as_ref();
        if self.router.has_route(name) || self.hidden.iter().any(|hidden| hidden == name) {
            if let Err(refusal) = self.policy.check(name, &args) {
                return Ok(tool_result(Err(anyhow!(refusal))).into());
            }
        }
        let call = ToolCallContext::new(self, request, context);
        self.router.call(call).await
    }
}
