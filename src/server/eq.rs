//! EQ band tools (#165): ReaEQ bands without knowing its parameter layout.

use anyhow::{anyhow, bail};
use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::{run_blocking, ReaperMcp};
use crate::{args::*, bridge::bridge_tool, bridge::LONG_TIMEOUT, eq};

/// The bridge's arguments: `q` is turned into the width ReaEQ takes.
fn bridge_args(args: &SetEqBandArgs) -> anyhow::Result<serde_json::Value> {
    let mut out = serde_json::to_value(args)?;
    if let Some(q) = args.q {
        if args.bandwidth_oct.is_some() {
            bail!("give q or bandwidth_oct, not both");
        }
        out.as_object_mut()
            .ok_or_else(|| anyhow!("arguments are not an object"))?
            .insert("bandwidth_oct".into(), eq::bandwidth_of_q(q)?.into());
    }
    Ok(out)
}

#[tool_router(router = eq_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Read the bands of a ReaEQ (on a track, or on a take FX chain with item): per band its index, name, type, enabled, frequency, gain, bandwidth (octaves, each with parameter index, normalized and shown value) and the Q that width amounts to. Change them with set_eq_band."
    )]
    async fn get_eq_bands(&self, Parameters(args): Parameters<FxRef>) -> CallToolResult {
        bridge_tool(&self.bridge, "get_eq_bands", to_args(&args)).await
    }

    #[tool(
        description = "Set one band of a ReaEQ in one undo step: band (index from get_eq_bands), and any of type (low_shelf, high_shelf, band, band_alt, band_alt2, low_pass, high_pass, all_pass, notch, band_pass, parallel_band_pass), frequency (Hz), gain_db, q or bandwidth_oct, enabled. Values are the ones ReaEQ shows; all are checked before anything changes. Returns the band as it is now."
    )]
    async fn set_eq_band(&self, Parameters(args): Parameters<SetEqBandArgs>) -> CallToolResult {
        let bridge = self.bridge.clone();
        run_blocking(move || {
            let args = bridge_args(&args)?;
            bridge.call("set_eq_band", args, LONG_TIMEOUT)
        })
        .await
    }
}
