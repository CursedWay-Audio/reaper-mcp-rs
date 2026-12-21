use std::cell::RefCell;

use anyhow::{bail, Result};
use serde_json::{json, Value};

use super::*;

/// The level is -40 dB at value 0 and rises 40 dB to value 1; `history` is the undo stack.
#[derive(Default)]
struct Fake {
    history: RefCell<Vec<f64>>,
    reject_above: Option<f64>,
}

impl Fake {
    fn value(&self) -> f64 {
        self.history.borrow().last().copied().unwrap_or(0.5)
    }
}

impl Port for Fake {
    fn measure(&self) -> Result<Value> {
        Ok(json!({"rms_dbfs": -40.0 + 40.0 * self.value()}))
    }

    fn apply(&self, calls: &[Value]) -> Result<Value> {
        let value = calls[0]["args"]["value"].as_f64().unwrap();
        if self.reject_above.is_some_and(|limit| value > limit) {
            return Ok(json!({"results": [{"ok": false, "error": "rejected"}]}));
        }
        self.history.borrow_mut().push(value);
        Ok(json!({"results": [{"ok": true}]}))
    }

    fn undo(&self, steps: usize) -> Result<Value> {
        let mut history = self.history.borrow_mut();
        if steps > history.len() {
            bail!("nothing to undo");
        }
        let len = history.len() - steps;
        history.truncate(len);
        Ok(json!({"undone": vec!["set FX parameter"; steps]}))
    }
}

fn search(target: f64) -> Search {
    Search {
        param: json!({"track": 0, "item": 0, "fx": 0, "param": 0}),
        metric: "rms_dbfs".into(),
        target,
        tolerance: 0.5,
        min: 0.0,
        max: 1.0,
        max_steps: 10,
    }
}

#[test]
fn finds_the_value_and_leaves_one_undo_step() {
    let fake = Fake::default();
    let result = run(&fake, &search(-13.0)).unwrap();
    assert_eq!(result["reached"], true, "{result}");
    assert!((result["measured"].as_f64().unwrap() + 13.0).abs() <= 0.5);
    assert_eq!(fake.history.borrow().len(), 1);
    assert_eq!(result["value"].as_f64().unwrap(), fake.value());
}

#[test]
fn a_target_out_of_reach_changes_nothing_after_two_trials() {
    let fake = Fake::default();
    let result = run(&fake, &search(6.0)).unwrap();
    assert_eq!(result["reached"], false);
    assert_eq!(result["trials"].as_array().unwrap().len(), 2);
    assert!(fake.history.borrow().is_empty());
    // The nearest value tried is named.
    assert_eq!(result["value"], 1.0);
}

#[test]
fn the_step_limit_stops_the_search() {
    let fake = Fake::default();
    let mut search = search(-13.0);
    (search.tolerance, search.max_steps) = (0.001, 4);
    let result = run(&fake, &search).unwrap();
    assert_eq!(result["reached"], false);
    assert_eq!(result["trials"].as_array().unwrap().len(), 4);
    assert!(fake.history.borrow().is_empty());
}

#[test]
fn a_failed_call_undoes_the_trials_before_it() {
    let fake = Fake {
        reject_above: Some(0.9),
        ..Fake::default()
    };
    let error = run(&fake, &search(-13.0)).unwrap_err().to_string();
    assert!(error.contains("rejected"), "{error}");
    assert!(fake.history.borrow().is_empty());
}

#[test]
fn bad_bounds_are_refused_before_anything_changes() {
    let fake = Fake::default();
    for (min, max, max_steps, tolerance) in [
        (0.5, 0.5, 8, 0.5),
        (-0.1, 1.0, 8, 0.5),
        (0.0, 1.0, 1, 0.5),
        (0.0, 1.0, 21, 0.5),
        (0.0, 1.0, 8, 0.0),
    ] {
        let mut search = search(-13.0);
        (search.min, search.max, search.max_steps, search.tolerance) =
            (min, max, max_steps, tolerance);
        assert!(run(&fake, &search).is_err());
    }
    assert!(fake.history.borrow().is_empty());
}
