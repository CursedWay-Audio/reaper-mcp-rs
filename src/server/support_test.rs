use anyhow::anyhow;
use rmcp::model::CallToolResult;
use serde_json::{json, Value};

use super::*;

fn as_json(result: &CallToolResult) -> Value {
    serde_json::to_value(result).unwrap()
}

fn text(result: &CallToolResult) -> String {
    as_json(result)["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn tool_result_of_a_value_is_pretty_printed_json_text() {
    let result = tool_result(Ok(json!({"a": 1})));
    assert_eq!(text(&result), "{\n  \"a\": 1\n}");
}

#[test]
fn tool_result_of_a_value_is_not_an_error() {
    let result = tool_result(Ok(json!([1, 2])));
    assert_ne!(as_json(&result)["isError"], json!(true));
}

#[test]
fn tool_result_of_an_error_carries_the_message_and_is_flagged() {
    let result = tool_result(Err(anyhow!("track index is out of range")));
    assert_eq!(as_json(&result)["isError"], json!(true));
    assert_eq!(text(&result), "track index is out of range");
}

#[test]
fn tool_result_of_a_string_value_keeps_it_quoted_json() {
    assert_eq!(text(&tool_result(Ok(json!("hi")))), "\"hi\"");
}

#[test]
fn round_json_rounds_to_the_requested_number_of_places() {
    assert_eq!(round_json(json!(1.23456), 2), json!(1.23));
    assert_eq!(round_json(json!(1.23456), 0), json!(1.0));
    assert_eq!(round_json(json!(1.5), 0), json!(2.0));
}

#[test]
fn round_json_rounds_halves_away_from_zero() {
    assert_eq!(round_json(json!(-2.5), 0), json!(-3.0));
}

#[test]
fn round_json_leaves_integers_exactly_as_they_are() {
    let big = json!(9_007_199_254_740_993_i64);
    assert_eq!(round_json(big.clone(), 1), big);
    assert_eq!(round_json(json!(u64::MAX), 1), json!(u64::MAX));
    assert_eq!(round_json(json!(-7), 1), json!(-7));
}

#[test]
fn round_json_leaves_text_booleans_and_null_alone() {
    assert_eq!(round_json(json!("1.2345"), 1), json!("1.2345"));
    assert_eq!(round_json(json!(true), 1), json!(true));
    assert_eq!(round_json(Value::Null, 1), Value::Null);
}

#[test]
fn round_json_reaches_numbers_inside_nested_objects_and_arrays() {
    let value = json!({"a": {"b": [1.26, {"c": 2.04}]}});
    assert_eq!(round_json(value, 1), json!({"a": {"b": [1.3, {"c": 2.0}]}}));
}

#[test]
fn round_json_keeps_object_keys_and_array_order() {
    let value = json!({"z": [1.11111, 2.22222, 3.33333]});
    assert_eq!(round_json(value, 2), json!({"z": [1.11, 2.22, 3.33]}));
}

#[test]
fn round_json_keeps_a_float_that_is_already_short() {
    assert_eq!(round_json(json!(0.5), 3), json!(0.5));
}

#[tokio::test]
async fn run_blocking_returns_the_job_value_rounded_to_one_place() {
    let result = run_blocking(|| Ok(json!({"lufs": -14.0678}))).await;
    assert_eq!(text(&result), "{\n  \"lufs\": -14.1\n}");
}

#[tokio::test]
async fn run_blocking_turns_a_job_error_into_an_error_result() {
    let result = run_blocking(|| -> Result<Value> { Err(anyhow!("cannot open x.wav")) }).await;
    assert_eq!(as_json(&result)["isError"], json!(true));
    assert_eq!(text(&result), "cannot open x.wav");
}

#[tokio::test]
async fn run_blocking_reports_a_panicking_job_as_a_stopped_worker() {
    let result = run_blocking(|| -> Result<Value> { panic!("boom") }).await;
    assert_eq!(as_json(&result)["isError"], json!(true));
    assert_eq!(text(&result), "analysis worker stopped unexpectedly");
}
