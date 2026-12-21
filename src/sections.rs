//! Song sections from markers or regions (#153): which spans to measure and how each differs from
//! the one before. Pure functions.

use rmcp::schemars;
use serde_json::{json, Map, Value};

use crate::measure_change;

/// Where the sections come from.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum SectionBy {
    /// Each named region is a section.
    Regions,
    /// Each marker starts a section that ends at the next marker.
    Markers,
}

/// One span in project seconds; `end` is `None` when it runs to the end of the audio.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub name: String,
    pub start: f64,
    pub end: Option<f64>,
}

/// The sections of a `list_markers` result, in timeline order.
pub fn sections(markers: &Value, by: SectionBy) -> Vec<Section> {
    let mut found: Vec<(Option<&str>, f64, Option<f64>, i64)> = markers
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| (m["is_region"] == true) == (by == SectionBy::Regions))
        .filter_map(|m| {
            let position = m["position"].as_f64().filter(|p| p.is_finite())?;
            let name = m["name"].as_str().filter(|n| !n.trim().is_empty());
            let end = m["region_end"].as_f64();
            Some((name, position, end, m["number"].as_i64().unwrap_or(0)))
        })
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    match by {
        SectionBy::Regions => found
            .into_iter()
            .filter_map(|(name, start, end, _)| {
                let end = end.filter(|e| e.is_finite() && *e > start)?;
                Some(Section {
                    name: name?.to_owned(),
                    start,
                    end: Some(end),
                })
            })
            .collect(),
        SectionBy::Markers => found
            .iter()
            .enumerate()
            .filter_map(|(i, (name, start, _, number))| {
                let end = found.get(i + 1).map(|next| next.1);
                (end != Some(*start)).then(|| Section {
                    name: name.map_or_else(|| format!("marker {number}"), str::to_owned),
                    start: *start,
                    end,
                })
            })
            .collect(),
    }
}

/// The parts of the sections inside `from..to`; a section with nothing inside is dropped.
pub fn clip(sections: Vec<Section>, from: Option<f64>, to: Option<f64>) -> Vec<Section> {
    sections
        .into_iter()
        .filter_map(|mut s| {
            s.start = from.map_or(s.start, |from| s.start.max(from));
            s.end = match (s.end, to) {
                (Some(end), Some(to)) => Some(end.min(to)),
                (end, to) => end.or(to),
            };
            s.end.is_none_or(|end| end > s.start).then_some(s)
        })
        .collect()
}

/// `b - a` in dB for each mixing band both analyses have.
fn band_delta(a: &Value, b: &Value) -> Map<String, Value> {
    let level = |v: &Value, name: &str| {
        v["bands"]
            .as_array()?
            .iter()
            .find(|band| band["name"] == name)?["db"]
            .as_f64()
    };
    b["bands"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|band| {
            let name = band["name"].as_str()?;
            let delta = band["db"].as_f64()? - level(a, name)?;
            Some((name.to_owned(), json!(delta)))
        })
        .collect()
}

/// Gives every row after the first `delta_previous`: its numbers minus those of the row before.
/// A row that carries an error, or follows one, gets none.
pub fn add_deltas(rows: &mut [Value]) {
    for i in 1..rows.len() {
        let (before, rest) = rows.split_at_mut(i);
        let (previous, row) = (&before[i - 1], &mut rest[0]);
        if previous.get("error").is_some() || row.get("error").is_some() {
            continue;
        }
        let mut delta = measure_change::delta(previous, row);
        delta["bands"] = Value::Object(band_delta(previous, row));
        row["delta_previous"] = delta;
    }
}

#[cfg(test)]
#[path = "sections_test.rs"]
mod tests;
