//! `batch`: several tools in one bridge command, with progress and a total deadline (#128).

use std::time::Duration;

use rmcp::{
    handler::server::wrapper::Parameters, model::CallToolResult, service::RequestContext, tool,
    tool_router, RoleServer,
};
use serde_json::{json, Value};

use super::ReaperMcp;
use crate::{
    args::*,
    bridge::{bridge_tool_checked, LONG_TIMEOUT},
    paging::PageSizes,
    policy::READ_ONLY_TOOLS,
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

/// The largest total of results (characters of JSON) a `batch` returns in full.
const RESULT_LIMIT: usize = 60_000;
const RESULT_LIMIT_VARIABLE: &str = "REAPER_MCP_BATCH_RESULT_LIMIT";

fn result_limit(value: Option<String>) -> usize {
    value
        .and_then(|value| value.trim().parse().ok())
        .filter(|limit| *limit > 0)
        .unwrap_or(RESULT_LIMIT)
}

/// Leaves out each successful result that would take the results of a batch over `limit`
/// characters, with a note in its place; only the entries that are kept count. Errors stay in full.
fn limit_results(value: &mut Value, limit: usize) {
    let Some(results) = value["results"].as_array_mut() else {
        return;
    };
    let mut total = 0;
    for entry in results {
        let size = serde_json::to_string_pretty(entry).map_or(0, |text| text.len());
        if total + size <= limit || entry["ok"] != true {
            total += size;
            continue;
        }
        // Only a call that changes nothing may be made again.
        let advice = if entry["tool"]
            .as_str()
            .is_some_and(|tool| READ_ONLY_TOOLS.contains(&tool))
        {
            "call the tool alone to read it"
        } else {
            "the call was done, do not repeat it"
        };
        *entry = json!({
            "tool": entry["tool"],
            "ok": true,
            "omitted": format!(
                "result of {size} characters left out: the batch passed its limit of {limit}; {advice}"
            ),
        });
    }
}

fn bound_results(value: &mut Value) {
    limit_results(
        value,
        result_limit(std::env::var(RESULT_LIMIT_VARIABLE).ok()),
    );
}

#[tool_router(router = batch_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Run several tools in one call: calls is a list of {tool, args}. Stops at the first error unless continue_on_error is true. Each call has its own undo step. Sends progress notifications (\"n of m: tool\") when the client asks for them. A total deadline (the sum of the calls' usual limits, at most timeout_seconds) applies between calls: when it passes, the result holds the calls done so far, an error for each of the rest, and deadline_exceeded true. A result that would take the total over a size limit is replaced by a note with the tool and size; every call still runs, and errors are always shown."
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
            bound_results,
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
    fn results_over_the_limit_become_notes_but_errors_stay_in_full() {
        let long = "x".repeat(600);
        let error = "e".repeat(200);
        let mut value = json!({"results": [
            {"tool": "list_tracks", "ok": true, "result": "small"},
            {"tool": "list_tracks", "ok": true, "result": long},
            {"tool": "add_fx", "ok": false, "error": error},
            {"tool": "create_track", "ok": true, "result": long},
            {"tool": "list_tracks", "ok": true, "result": "small"},
        ], "total": 5});
        limit_results(&mut value, 450);
        let results = &value["results"];
        assert_eq!(results[0]["result"], "small");
        assert_eq!(results[1]["tool"], "list_tracks");
        assert!(results[1].get("result").is_none());
        let note = results[1]["omitted"].as_str().unwrap();
        assert!(note.contains("characters"), "{note}");
        assert!(note.contains("call the tool alone to read it"), "{note}");
        assert_eq!(results[2]["error"], error);
        let note = results[3]["omitted"].as_str().unwrap();
        assert!(note.contains("do not repeat it"), "{note}");
        assert!(!note.contains("call the tool alone"), "{note}");
        assert_eq!(
            results[4]["result"], "small",
            "a later result that fits still arrives"
        );
        assert_eq!(value["total"], 5);
    }

    #[test]
    fn results_under_the_limit_are_left_alone() {
        let value = json!({"results": [{"tool": "a", "ok": true, "result": [1, 2]}]});
        let mut bounded = value.clone();
        limit_results(&mut bounded, 1000);
        assert_eq!(bounded, value);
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
