use std::cell::RefCell;

use serde_json::json;

use super::*;

/// A fake REAPER: the loudness it measures follows `levels`, one per measurement; the batch it
/// is given reports `batch`; every undo is recorded.
struct Fake {
    levels: RefCell<Vec<f64>>,
    batch: Value,
    undone: RefCell<Vec<usize>>,
}

impl Fake {
    fn new(levels: &[f64], batch: Value) -> Self {
        Self {
            levels: RefCell::new(levels.iter().rev().copied().collect()),
            batch,
            undone: RefCell::new(Vec::new()),
        }
    }
}

impl Port for Fake {
    fn measure(&self) -> Result<Value> {
        let lufs = self.levels.borrow_mut().pop().context("no more levels")?;
        Ok(json!({"integrated_lufs": lufs, "peak_dbfs": -3.0, "source": "track"}))
    }
    fn apply(&self, _calls: &[Value]) -> Result<Value> {
        Ok(self.batch.clone())
    }
    fn undo(&self, steps: usize) -> Result<Value> {
        self.undone.borrow_mut().push(steps);
        Ok(json!({"undone": vec!["MCP: set track"; steps]}))
    }
}

fn two_ok() -> Value {
    json!({"results": [{"ok": true}, {"ok": true}], "completed": 2, "total": 2})
}

fn require(min: Option<f64>, max: Option<f64>) -> Require {
    Require {
        metric: "integrated_lufs".into(),
        min,
        max,
    }
}

#[test]
fn the_delta_is_after_minus_before_for_the_numbers_both_sides_have() {
    let before =
        json!({"integrated_lufs": -20.0, "peak_dbfs": -6.0, "source": "track", "only_before": 1});
    let after = json!({"integrated_lufs": -14.5, "peak_dbfs": -6.0, "source": "track"});
    let delta = delta(&before, &after);
    assert_eq!(delta["integrated_lufs"], 5.5);
    assert_eq!(delta["peak_dbfs"], 0.0);
    assert!(delta.get("source").is_none() && delta.get("only_before").is_none());
}

#[test]
fn a_range_needs_a_bound_and_a_metric_the_analysis_has() {
    let measured = json!({"integrated_lufs": -14.0, "source": "track"});
    assert!(check(&measured, &require(None, None)).is_err());
    assert!(check(&measured, &require(Some(-1.0), Some(-2.0))).is_err());
    let unknown = Require {
        metric: "warmth".into(),
        min: Some(1.0),
        max: None,
    };
    assert!(check(&measured, &unknown).is_err());
    let text = Require {
        metric: "source".into(),
        min: Some(1.0),
        max: None,
    };
    assert!(check(&measured, &text).is_err());
}

#[test]
fn a_value_inside_the_range_meets_it_and_the_bounds_count() {
    let measured = json!({"integrated_lufs": -14.0});
    assert!(check(&measured, &require(Some(-15.0), Some(-13.0))).unwrap());
    assert!(check(&measured, &require(Some(-14.0), Some(-14.0))).unwrap());
    assert!(!check(&measured, &require(Some(-13.0), None)).unwrap());
    assert!(!check(&measured, &require(None, Some(-15.0))).unwrap());
}

#[test]
fn a_change_that_meets_the_requirement_is_kept() {
    let fake = Fake::new(&[-20.0, -14.0], two_ok());
    let result = run(
        &fake,
        &[json!({}), json!({})],
        Some(&require(Some(-15.0), Some(-13.0))),
    )
    .unwrap();
    assert_eq!(result["met"], true);
    assert_eq!(result["kept"], true);
    assert_eq!(result["delta"]["integrated_lufs"], 6.0);
    assert!(fake.undone.borrow().is_empty());
}

#[test]
fn a_change_that_misses_the_requirement_is_undone_step_by_step() {
    let fake = Fake::new(&[-20.0, -18.0], two_ok());
    let result = run(
        &fake,
        &[json!({}), json!({})],
        Some(&require(Some(-15.0), None)),
    )
    .unwrap();
    assert_eq!(result["met"], false);
    assert_eq!(result["kept"], false);
    assert_eq!(result["after"]["integrated_lufs"], -18.0);
    assert_eq!(*fake.undone.borrow(), vec![2]);
    assert_eq!(result["undone"].as_array().unwrap().len(), 2);
}

#[test]
fn without_a_requirement_the_change_is_kept_and_measured() {
    let fake = Fake::new(&[-20.0, -19.0], two_ok());
    let result = run(&fake, &[json!({})], None).unwrap();
    assert_eq!(result["kept"], true);
    assert!(result["met"].is_null());
    assert!(fake.undone.borrow().is_empty());
}

#[test]
fn a_failed_call_rolls_back_the_calls_that_worked_and_reports_the_error() {
    let batch = json!({"results": [{"ok": true}, {"ok": false, "error": "no such track"}],
        "completed": 2, "total": 3});
    let fake = Fake::new(&[-20.0], batch);
    let error = run(&fake, &[json!({}), json!({}), json!({})], None).unwrap_err();
    assert!(error.to_string().contains("no such track"), "{error}");
    assert!(error.to_string().contains("undone"), "{error}");
    assert_eq!(*fake.undone.borrow(), vec![1]);
}

#[test]
fn a_metric_the_analysis_lacks_is_refused_before_anything_changes() {
    let fake = Fake::new(&[-20.0], two_ok());
    let bad = Require {
        metric: "warmth".into(),
        min: Some(1.0),
        max: None,
    };
    assert!(run(&fake, &[json!({})], Some(&bad)).is_err());
    assert!(fake.undone.borrow().is_empty());
    assert_eq!(
        fake.levels.borrow().len(),
        0,
        "only the before read happened"
    );
}

#[test]
fn a_metric_that_cannot_be_read_after_the_change_undoes_it() {
    struct Mute(RefCell<usize>, Fake);
    impl Port for Mute {
        fn measure(&self) -> Result<Value> {
            let first = *self.0.borrow() == 0;
            *self.0.borrow_mut() += 1;
            // Silence has no loudness: the analysis reports null.
            Ok(if first {
                self.1.measure()?
            } else {
                json!({"integrated_lufs": null})
            })
        }
        fn apply(&self, calls: &[Value]) -> Result<Value> {
            self.1.apply(calls)
        }
        fn undo(&self, steps: usize) -> Result<Value> {
            self.1.undo(steps)
        }
    }
    let port = Mute(RefCell::new(0), Fake::new(&[-20.0], two_ok()));
    let error = run(
        &port,
        &[json!({}), json!({})],
        Some(&require(Some(-30.0), None)),
    )
    .unwrap_err();
    assert!(error.to_string().contains("undone"), "{error}");
    assert_eq!(*port.1.undone.borrow(), vec![2]);
}

#[test]
fn no_calls_is_refused_before_anything_is_measured() {
    let fake = Fake::new(&[-20.0], two_ok());
    assert!(run(&fake, &[], None).is_err());
    assert_eq!(fake.levels.borrow().len(), 1);
}

#[test]
fn the_delta_leaves_out_where_and_how_long_the_audio_read_was() {
    let before =
        json!({"integrated_lufs": -20.0, "start_seconds": 0.0, "end_seconds": 2.0, "seconds": 2.0});
    let after =
        json!({"integrated_lufs": -18.0, "start_seconds": 1.0, "end_seconds": 3.0, "seconds": 2.0});
    let delta = delta(&before, &after);
    assert_eq!(delta.as_object().unwrap().len(), 1, "{delta}");
}

#[test]
fn an_undo_that_runs_out_of_history_is_reported() {
    struct Short(Fake);
    impl Port for Short {
        fn measure(&self) -> Result<Value> {
            self.0.measure()
        }
        fn apply(&self, calls: &[Value]) -> Result<Value> {
            self.0.apply(calls)
        }
        fn undo(&self, _steps: usize) -> Result<Value> {
            Ok(json!({"undone": ["MCP: set track"]}))
        }
    }
    let port = Short(Fake::new(&[-20.0, -18.0], two_ok()));
    let error = run(
        &port,
        &[json!({}), json!({})],
        Some(&require(Some(-15.0), None)),
    )
    .unwrap_err();
    assert!(error.to_string().contains("1 of 2"), "{error}");
}
