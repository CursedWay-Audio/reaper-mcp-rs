//! Arguments of the MCP tools, with the JSON schemas clients see.

use rmcp::schemars;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

mod automation;
mod containers;
mod fx;
mod groups;
mod items;
mod midi;
mod outputs;
mod project;
mod render;
mod takes;
mod tracks;
mod transport;

pub(crate) use automation::*;
pub(crate) use containers::*;
pub(crate) use fx::*;
pub(crate) use groups::*;
pub(crate) use items::*;
pub(crate) use midi::*;
pub(crate) use outputs::*;
pub(crate) use project::*;
pub(crate) use render::*;
pub(crate) use takes::*;
pub(crate) use tracks::*;
pub(crate) use transport::*;

pub(crate) fn to_args<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or_else(|_| json!({}))
}

#[cfg(test)]
#[path = "mod_test.rs"]
mod tests;
