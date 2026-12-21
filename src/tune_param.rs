//! `tune_param`: a bounded search of one FX parameter for a measured target (#158). The search is
//! pure; REAPER sits behind [`Port`] (a fake in tests).

use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};

use crate::measure_change::{done, first_error, rollback, undo_after, Port};

const MAX_STEPS: usize = 20;

pub struct Search {
    /// The `set_fx_param` arguments without the value.
    pub param: Value,
    /// A number in the analysis, for example `rms_dbfs`.
    pub metric: String,
    pub target: f64,
    pub tolerance: f64,
    /// The normalized range searched.
    pub min: f64,
    pub max: f64,
    /// The most values tried.
    pub max_steps: usize,
}

fn metric(port: &dyn Port, search: &Search) -> Result<f64> {
    port.measure()?[&search.metric]
        .as_f64()
        .ok_or_else(|| anyhow!("the analysis has no number named {}", search.metric))
}

/// Writes one value, as one undo step.
fn set(port: &dyn Port, search: &Search, value: f64) -> Result<()> {
    let mut args = search.param.clone();
    args["value"] = json!(value);
    let batch = port.apply(&[json!({"tool": "set_fx_param", "args": args})])?;
    if done(&batch) == 0 {
        bail!("setting the parameter failed: {}", first_error(&batch));
    }
    Ok(())
}

/// Tries both ends of the range, then halves it while the target lies between them; assumes the
/// metric moves one way with the parameter. Returns (value, measured) of each trial.
fn trials(port: &dyn Port, search: &Search, steps: &mut usize) -> Result<Vec<(f64, f64)>> {
    let mut tried = Vec::new();
    let mut try_value = |value: f64, tried: &mut Vec<(f64, f64)>| -> Result<(f64, bool)> {
        set(port, search, value)?;
        *steps += 1;
        let measured = metric(port, search)?;
        tried.push((value, measured));
        let hit = (measured - search.target).abs() <= search.tolerance;
        Ok((measured - search.target, hit))
    };
    let (low_miss, hit) = try_value(search.min, &mut tried)?;
    if hit {
        return Ok(tried);
    }
    let (high_miss, hit) = try_value(search.max, &mut tried)?;
    if hit || (low_miss < 0.0) == (high_miss < 0.0) {
        return Ok(tried);
    }
    let (mut low, mut high) = (search.min, search.max);
    while tried.len() < search.max_steps {
        let middle = (low + high) / 2.0;
        let (miss, hit) = try_value(middle, &mut tried)?;
        if hit {
            break;
        }
        if (miss < 0.0) == (low_miss < 0.0) {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok(tried)
}

/// Searches for the value that brings the metric within `tolerance` of the target. The trials are
/// undone; a value that reaches it is then set as one undo step, otherwise nothing changes.
pub fn run(port: &dyn Port, search: &Search) -> Result<Value> {
    let (min, max) = (search.min, search.max);
    if !(0.0..=1.0).contains(&min) || !(0.0..=1.0).contains(&max) || min >= max {
        bail!("min and max must be normalized values from 0 to 1, min below max");
    }
    if !(2..=MAX_STEPS).contains(&search.max_steps) {
        bail!("max_steps must be 2 to {MAX_STEPS}");
    }
    if !(search.tolerance > 0.0 && search.target.is_finite()) {
        bail!("target must be a number and tolerance above 0");
    }
    let before = metric(port, search)?;
    let mut steps = 0;
    let tried = match trials(port, search, &mut steps) {
        Ok(tried) => tried,
        Err(error) => return Err(undo_after(port, steps, error)),
    };
    rollback(port, steps)?;
    let miss = |measured: f64| (measured - search.target).abs();
    let (value, measured) = tried
        .iter()
        .copied()
        .min_by(|a, b| miss(a.1).total_cmp(&miss(b.1)))
        .ok_or_else(|| anyhow!("nothing was tried"))?;
    let reached = miss(measured) <= search.tolerance;
    if reached {
        set(port, search, value)?;
    }
    let trials: Vec<Value> = tried
        .iter()
        .map(|(value, measured)| json!({"value": value, "measured": measured}))
        .collect();
    Ok(json!({
        "metric": search.metric,
        "target": search.target,
        "before": before,
        "reached": reached,
        "value": value,
        "measured": measured,
        "trials": trials,
    }))
}

#[cfg(test)]
#[path = "tune_param_test.rs"]
mod tests;
