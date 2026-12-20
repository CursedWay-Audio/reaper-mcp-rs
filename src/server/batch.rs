//! `batch`: several tools in one bridge command, with progress and a total deadline (#128).

use std::time::Duration;

use rmcp::{
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ProgressNotificationParam},
    service::RequestContext,
    tool, tool_router, RoleServer,
};
use serde_json::json;

use super::{support::tool_result, ReaperMcp};
use crate::{
    args::*,
    bridge::{BridgeClient, LONG_TIMEOUT, REQUEST_TIMEOUT},
};

/// The longest a `batch` may run when its caller gives no `timeout_seconds`.
const BATCH_CAP: Duration = Duration::from_secs(3600);

/// Tools that wait longer than an ordinary call: their own limit in the server is `LONG_TIMEOUT`
/// or more (a render takes as long as the cap).
fn call_limit(tool: &str) -> Duration {
    match tool {
        t if t.starts_with("render") => BATCH_CAP,
        "open_project" | "save_project" | "switch_project" | "new_project_tab" | "add_fx"
        | "set_fx_params" | "describe_track" | "run_action" | "audio_device" => LONG_TIMEOUT,
        _ => REQUEST_TIMEOUT,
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
        bridge_args["deadline_seconds"] = json!(deadline(&args.calls, cap).as_secs());
        let token = context.meta.get_progress_token();
        let peer = context.peer.clone();
        let bridge: BridgeClient = self.bridge.clone();
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel::<String>();
        let forward = tokio::spawn(async move {
            let mut step = 0.0;
            while let Some(message) = receiver.recv().await {
                let Some(token) = token.clone() else { continue };
                step += 1.0;
                let _ = peer
                    .notify_progress(
                        ProgressNotificationParam::new(token, step).with_message(message),
                    )
                    .await;
            }
        });
        let result = tokio::task::spawn_blocking(move || {
            bridge.call_progress("batch", bridge_args, cap, &mut |message| {
                let _ = sender.send(message);
            })
        })
        .await
        .map_err(|e| anyhow::anyhow!("REAPER IPC worker stopped unexpectedly: {e}"))
        .and_then(|result| result);
        let _ = forward.await;
        tool_result(result)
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
            Duration::from_secs(15)
        );
        assert_eq!(
            deadline(&calls(&["open_project", "list_tracks"]), cap),
            Duration::from_secs(305)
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
