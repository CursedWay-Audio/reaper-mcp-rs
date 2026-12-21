//! `measure_change`: measure, change, measure again, and undo the change unless it met a
//! requirement. The decisions are pure functions; REAPER sits behind [`Port`] (a fake in tests).

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Map, Value};

/// What a measured number has to satisfy for a change to be kept.
#[derive(Debug, Clone)]
pub struct Require {
    /// A number in the analysis, for example `integrated_lufs` or `peak_dbfs`.
    pub metric: String,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// What `run` needs from REAPER.
pub trait Port {
    /// The analysis of what is being measured.
    fn measure(&self) -> Result<Value>;
    /// Runs the calls as a batch and returns its result.
    fn apply(&self, calls: &[Value]) -> Result<Value>;
    /// Undoes `steps` undo steps and returns the result of the undo.
    fn undo(&self, steps: usize) -> Result<Value>;
}

/// What the analysis says about the read, not about the sound.
const READ_FIELDS: &[&str] = &[
    "seconds",
    "start_seconds",
    "end_seconds",
    "sample_rate",
    "channels",
];

/// `after - before` for each number both analyses have.
pub fn delta(before: &Value, after: &Value) -> Value {
    let mut out = Map::new();
    for (key, after) in after.as_object().into_iter().flatten() {
        if READ_FIELDS.contains(&key.as_str()) {
            continue;
        }
        let both = before.get(key).and_then(Value::as_f64).zip(after.as_f64());
        if let Some((before, after)) = both.filter(|(b, a)| b.is_finite() && a.is_finite()) {
            out.insert(key.clone(), json!(after - before));
        }
    }
    Value::Object(out)
}

fn metric(analysis: &Value, require: &Require) -> Result<f64> {
    analysis
        .get(&require.metric)
        .and_then(Value::as_f64)
        .ok_or_else(|| anyhow!("the analysis has no number named {}", require.metric))
}

/// Whether the measured metric lies in the range (the bounds count). Refuses a range without a
/// bound, an empty range and a metric the analysis does not have.
pub fn check(analysis: &Value, require: &Require) -> Result<bool> {
    if require.min.is_none() && require.max.is_none() {
        bail!("require needs min, max or both");
    }
    if require
        .min
        .zip(require.max)
        .is_some_and(|(min, max)| min > max)
    {
        bail!("require: min is above max");
    }
    let value = metric(analysis, require)?;
    Ok(require.min.is_none_or(|min| value >= min) && require.max.is_none_or(|max| value <= max))
}

/// How many calls of a batch result worked, one undo step each.
pub(crate) fn done(batch: &Value) -> usize {
    let results = batch.get("results").and_then(Value::as_array);
    results
        .into_iter()
        .flatten()
        .filter(|r| r.get("ok") == Some(&json!(true)))
        .count()
}

pub(crate) fn first_error(batch: &Value) -> String {
    let results = batch.get("results").and_then(Value::as_array);
    results
        .into_iter()
        .flatten()
        .find_map(|r| r.get("error").and_then(Value::as_str))
        .unwrap_or("a call failed")
        .to_string()
}

/// Undoes `steps` steps; the names of the steps undone. Fewer than asked is an error: the history
/// ran out, so the change is only partly undone.
pub(crate) fn rollback(port: &dyn Port, steps: usize) -> Result<Value> {
    if steps == 0 {
        return Ok(json!([]));
    }
    let result = port.undo(steps).context("the undo failed")?;
    let undone = result["undone"].clone();
    let count = undone.as_array().map_or(0, Vec::len);
    if count < steps {
        bail!("only {count} of {steps} steps could be undone ({undone}); check the undo history");
    }
    Ok(undone)
}

/// `error` with what became of the edits: undone, or not and why.
pub(crate) fn undo_after(port: &dyn Port, steps: usize, error: anyhow::Error) -> anyhow::Error {
    match rollback(port, steps) {
        Ok(_) => anyhow!("{error:#}; the change is undone"),
        Err(undo) => anyhow!("{error:#}; the change is still applied: {undo:#}"),
    }
}

/// Measures, applies `calls`, measures again and keeps the change if `require` is met (or absent).
/// A change that misses it, or fails half way, is undone.
pub fn run(port: &dyn Port, calls: &[Value], require: Option<&Require>) -> Result<Value> {
    if calls.is_empty() {
        bail!("calls must not be empty");
    }
    let before = port.measure()?;
    // A metric that cannot be read is found out before anything is changed.
    if let Some(require) = require {
        check(&before, require)?;
    }
    let batch = port.apply(calls).context(
        "the batch did not report back; its edits may be applied: check the undo history",
    )?;
    let steps = done(&batch);
    if steps < calls.len() {
        let error = anyhow!("a call failed: {}", first_error(&batch));
        return Err(undo_after(port, steps, error));
    }
    let measured = port.measure().and_then(|after| {
        let met = require.map(|r| check(&after, r)).transpose()?;
        Ok((after, met))
    });
    let (after, met) = match measured {
        Ok(measured) => measured,
        Err(error) => return Err(undo_after(port, steps, error)),
    };
    let kept = met != Some(false);
    let undone = if kept {
        json!([])
    } else {
        rollback(port, steps)?
    };
    Ok(json!({
        "delta": delta(&before, &after),
        "before": before,
        "after": after,
        "met": met,
        "kept": kept,
        "undone": undone,
        "batch": batch,
    }))
}

#[cfg(test)]
#[path = "measure_change_test.rs"]
mod tests;
