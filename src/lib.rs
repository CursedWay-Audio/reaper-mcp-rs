//! MCP server for REAPER. The server talks to a Lua bridge inside REAPER through files in an IPC
//! directory; see `bridge`.

mod args;
pub mod audio;
pub mod bridge;
pub mod chords;
pub mod drum_notes;
pub mod drum_pattern;
pub mod eq;
pub mod measure_change;
mod paging;
pub mod policy;
pub mod profile;
pub mod project_media;
pub mod reaper_audio;
pub mod reaper_chords;
mod reaper_host;
pub mod reaper_tab;
pub mod render_check;
pub mod rpp;
pub mod sections;
pub mod self_test;
pub mod server;
pub mod silence;
pub mod stems;
pub mod tab;
pub mod track_templates;
pub mod transients;
pub mod tune_param;

#[cfg(test)]
mod drum_pattern_test;
