//! `batch`: several tools in one bridge command, with progress and a total deadline (#128).

use std::time::Duration;

use rmcp::{
    handler::server::wrapper::Parameters, model::CallToolResult, service::RequestContext, tool,
    tool_router, RoleServer,
};
use serde_json::json;

use super::ReaperMcp;
use crate::{
    args::*,
    bridge::{bridge_tool_checked, LONG_TIMEOUT},
    paging::PageSizes,
};

/// The longest a `batch` may run when its caller gives no `timeout_seconds`.
const BATCH_CAP: Duration = Duration::from_secs(3600);

/// What one call may take: a render as long as the cap, any other call `LONG_TIMEOUT` (many tools
/// run that long on a heavy project, so a smaller figure would skip calls that used to finish).
fn call_limit(tool: &str) -> Duration {
    if tool.starts_with("render") {
        BATCH_CAP
    } else {
        LONG_TIMEOUT
    }
}

/// The total deadline of a batch: the sum of its calls' limits, at most `cap`.
fn deadline(calls: &[BatchCall], cap: Duration) -> Duration {
    calls
        .iter()
        .map(|call| call_limit(&call.tool))
        .sum::<Duration>()
        .min(cap)
}

#[tool_router(router = batch_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Run several tools in one call: calls is a list of {tool, args}. Stops at the first error unless continue_on_error is true. Each call has its own undo step. Sends progress notifications (\"n of m: tool\") when the client asks for them. A total deadline (the sum of the calls' usual limits, at most timeout_seconds) applies between calls: when it passes, the result holds the calls done so far, an error for each of the rest, and deadline_exceeded true."
    )]
    async fn batch(
        &self,
        Parameters(args): Parameters<BatchArgs>,
        context: RequestContext<RoleServer>,
    ) -> CallToolResult {
        let cap = Duration::from_secs(args.timeout_seconds.unwrap_or(3600));
        let mut bridge_args = serde_json::to_value(&args).unwrap_or_else(|_| json!({}));
        if let Some(calls) = bridge_args["calls"].as_array_mut() {
            let sizes = PageSizes::from_env();
            for call in calls {
                let tool = call["tool"].as_str().unwrap_or_default().to_owned();
                sizes.fill(&tool, &mut call["args"]);
            }
        }
        bridge_args["deadline_seconds"] = json!(deadline(&args.calls, cap).as_secs());
        bridge_tool_checked(
            &self.bridge,
            "batch",
            bridge_args,
            cap,
            |_| {},
            Some(&context),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calls(tools: &[&str]) -> Vec<BatchCall> {
        tools
            .iter()
            .map(|tool| BatchCall {
                tool: tool.to_string(),
                args: None,
            })
            .collect()
    }

    #[test]
    fn the_deadline_is_the_sum_of_the_limits_up_to_the_cap() {
        let cap = Duration::from_secs(3600);
        assert_eq!(
            deadline(&calls(&["list_tracks"; 3]), cap),
            Duration::from_secs(900)
        );
        assert_eq!(
            deadline(&calls(&["open_project"]), cap),
            Duration::from_secs(300)
        );
        assert_eq!(
            deadline(&calls(&["render_stems", "render_project"]), cap),
            cap
        );
        assert_eq!(
            deadline(&calls(&["open_project"]), Duration::from_secs(60)),
            Duration::from_secs(60)
        );
    }
}
