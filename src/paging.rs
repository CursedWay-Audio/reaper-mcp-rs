//! Default page sizes of the list tools (#237): what the server asks the bridge for when a client
//! gives no `limit`, chosen so that a full page fits the result size MCP clients accept. Each one can
//! be set with an environment variable.

use serde_json::{json, Value};

/// Tool, variable and default page size.
const SIZES: &[(&str, &str, u32)] = &[
    ("list_tracks", "REAPER_MCP_TRACKS_PAGE_SIZE", 50),
    ("list_fx_params", "REAPER_MCP_FX_PARAMS_PAGE_SIZE", 200),
    ("list_items", "REAPER_MCP_ITEMS_PAGE_SIZE", 50),
    ("project_snapshot", "REAPER_MCP_SNAPSHOT_PAGE_SIZE", 50),
];

pub(crate) struct PageSizes(Vec<(&'static str, u32)>);

impl PageSizes {
    pub(crate) fn from_env() -> Self {
        Self::new(|name| std::env::var(name).ok())
    }

    /// Reads the variables with `lookup`; unset, zero or not a number keeps the default.
    fn new(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let size = |variable, default| {
            lookup(variable)
                .and_then(|value| value.trim().parse().ok())
                .filter(|size| *size > 0)
                .unwrap_or(default)
        };
        Self(
            SIZES
                .iter()
                .map(|&(tool, variable, default)| (tool, size(variable, default)))
                .collect(),
        )
    }

    /// Adds the default `limit` to the arguments of a paged tool that has none.
    pub(crate) fn fill(&self, tool: &str, args: &mut Value) {
        let Some(&(_, size)) = self.0.iter().find(|(name, _)| *name == tool) else {
            return;
        };
        if args.is_null() {
            *args = json!({});
        }
        if let Some(args) = args.as_object_mut() {
            args.entry("limit").or_insert(json!(size));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_limit_gets_the_default_or_the_variable() {
        let sizes = PageSizes::new(|name| match name {
            "REAPER_MCP_TRACKS_PAGE_SIZE" => Some("7".into()),
            _ => Some("0".into()),
        });
        let mut args = Value::Null;
        sizes.fill("list_tracks", &mut args);
        assert_eq!(args, json!({"limit": 7}));
        let mut args = json!({"track": 0});
        sizes.fill("list_fx_params", &mut args);
        assert_eq!(args, json!({"track": 0, "limit": 200}));
    }

    #[test]
    fn a_given_limit_and_other_tools_stay_as_they_are() {
        let sizes = PageSizes::new(|_| None);
        let mut args = json!({"limit": 3});
        sizes.fill("list_tracks", &mut args);
        assert_eq!(args, json!({"limit": 3}));
        let mut args = Value::Null;
        sizes.fill("list_markers", &mut args);
        assert_eq!(args, Value::Null);
        for tool in ["list_items", "project_snapshot"] {
            let mut args = Value::Null;
            sizes.fill(tool, &mut args);
            assert_eq!(args, json!({"limit": 50}), "{tool}");
        }
    }
}
