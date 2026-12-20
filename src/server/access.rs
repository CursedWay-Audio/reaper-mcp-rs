//! The access rules of `crate::policy` applied to the tool surface: hidden tools and checked calls.

use std::sync::Arc;

use anyhow::anyhow;
use rmcp::{
    handler::server::tool::ToolCallContext,
    model::{CallToolRequestParams, CallToolResponse},
    service::RequestContext,
    RoleServer,
};

use super::{tool_result, ReaperMcp};
use crate::{bridge::BridgeClient, policy::Policy};

impl ReaperMcp {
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
