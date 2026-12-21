//! ASCII tab and chord charts written as MIDI items (#156).

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::{run_blocking, ReaperMcp};
use crate::{args::*, reaper_tab, tab};

#[tool_router(router = tab_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Write a part from ASCII tab or a chord chart as a new MIDI item. Tab: systems of 4-7 string lines such as e|-0---3-|, highest string on top; a bar lasts one time signature (default the project's) and a note starts at its column's share of the bar, after one leading dash of padding; |: :| and xN repeat; 7b9 bends (up to 2 semitones, r releases) become pitch bends with one channel per string; x is skipped; each note gets a text event 's<string> f<fret>'. tuning lists the open strings from the lowest (default standard guitar, bass for 4-5 lines), capo raises them. Chart: lines like | C | Am F | % | N.C. |, chords sharing their bar, / holding the one before. The tempo is constant: bpm, default the project tempo. Everything is parsed before anything is written; lines that are neither are listed in ignored_lines."
    )]
    async fn import_tab(&self, Parameters(args): Parameters<ImportTabArgs>) -> CallToolResult {
        let bridge = self.bridge.clone();
        run_blocking(move || {
            let defaults = tab::Options::default();
            let (mut numerator, mut denominator) = (args.numerator, args.denominator);
            if numerator.is_none() || denominator.is_none() {
                let info = bridge.call(
                    "get_project_info",
                    serde_json::json!({}),
                    crate::bridge::LONG_TIMEOUT,
                )?;
                let project = |key: &str| info["time_signature"][key].as_u64().map(|v| v as u32);
                numerator = numerator.or_else(|| project("numerator"));
                denominator = denominator.or_else(|| project("denominator"));
            }
            let options = tab::Options {
                tuning: args.tuning,
                capo: args.capo.unwrap_or(0),
                numerator: numerator.unwrap_or(defaults.numerator),
                denominator: denominator.unwrap_or(defaults.denominator),
                octave: args.octave.unwrap_or(defaults.octave),
            };
            reaper_tab::import_tab(
                &bridge,
                &reaper_tab::Request {
                    track: args.track,
                    text: args.text,
                    bpm: args.bpm,
                    start_seconds: args.start_seconds.unwrap_or(0.0),
                    velocity: args.velocity.unwrap_or(90),
                    options,
                },
            )
        })
        .await
    }
}
