//! Analysis of an item or a track without rendering.

use rmcp::{handler::server::wrapper::Parameters, model::CallToolResult, tool, tool_router};

use super::{run_blocking, ReaperMcp};
use crate::{
    args::*,
    drum_notes, measure_change, reaper_audio,
    sections::SectionBy,
    transients::{DEFAULT_MIN_GAP_SECONDS, DEFAULT_SENSITIVITY},
    tune_param,
};

const PEAK_WINDOWS: usize = 20;
const DEFAULT_THRESHOLD_DBFS: f64 = -50.0;
const DEFAULT_MIN_SILENCE_SECONDS: f64 = 0.25;
const DEFAULT_FADE_SECONDS: f64 = 0.01;
const DEFAULT_NOTE_SECONDS: f64 = 0.05;

#[tool_router(router = analysis_router, vis = "pub(crate)")]
impl ReaperMcp {
    #[tool(
        description = "Analyse an item's active take without rendering (offline media whose file exists is brought online first, see brought_online), read through REAPER's audio accessor (with take FX, take volume and pitch, item volume and fades, not track FX): integrated and maximum short-term loudness, loudness range, sample peak, true peak, crest factor, stereo width, spectrum in third-octave and coarse mixing bands, and a peak overview in project time that shows where the item is loud or silent. Seconds count from the item start. Set by to regions or markers to get one row per song section inside the item, in project time, each with delta_previous (its numbers minus those of the section before, bands included)."
    )]
    async fn analyze_item(&self, Parameters(args): Parameters<AnalyzeItemArgs>) -> CallToolResult {
        let bridge = self.bridge.clone();
        let windows = args.peak_windows.unwrap_or(PEAK_WINDOWS);
        run_blocking(move || match args.by {
            Some(by) => reaper_audio::analyze_item_sections(&bridge, to_args(&args), windows, by),
            None => reaper_audio::analyze(&bridge, to_args(&args), windows),
        })
        .await
    }

    #[tool(
        description = "Analyse a track's items without rendering (offline media whose file exists is brought online first, see brought_online), read through REAPER's audio accessor in project time (the items as the track plays them, before track FX, sends and the fader; render for the processed sound): integrated and maximum short-term loudness, loudness range, sample peak, true peak, crest factor, stereo width, spectrum in third-octave and coarse mixing bands, and a peak overview that shows where the track is loud or silent. Set by to regions (every named region) or markers (every marker starts a section ending at the next) to get one row per song section with absolute bounds and delta_previous (its numbers minus those of the section before, bands included); the rows are in regions or sections. A section that cannot be read carries an error instead of its metrics."
    )]
    async fn analyze_track(
        &self,
        Parameters(args): Parameters<AnalyzeTrackArgs>,
    ) -> CallToolResult {
        let bridge = self.bridge.clone();
        let windows = args.peak_windows.unwrap_or(PEAK_WINDOWS);
        let by = args
            .by
            .or_else(|| (args.by_regions == Some(true)).then_some(SectionBy::Regions));
        run_blocking(move || reaper_audio::analyze_track(&bridge, to_args(&args), windows, by))
            .await
    }

    #[tool(
        description = "List the silent stretches of an item's active take (read only; REAPER's audio accessor, with take FX, take volume and pitch). A stretch is silent while its peak over all channels stays below threshold_dbfs (default -50) for at least min_seconds (default 0.25); pad_seconds of sound is kept on each side so a cut along a span never clips an attack or a tail. Returns the spans in project seconds with their durations; nothing is split or deleted."
    )]
    async fn find_silence(&self, Parameters(args): Parameters<FindSilenceArgs>) -> CallToolResult {
        let bridge = self.bridge.clone();
        let (threshold, min, pad) = (
            args.threshold_dbfs.unwrap_or(DEFAULT_THRESHOLD_DBFS),
            args.min_seconds.unwrap_or(DEFAULT_MIN_SILENCE_SECONDS),
            args.pad_seconds.unwrap_or(0.0),
        );
        run_blocking(move || {
            reaper_audio::find_silence(&bridge, to_args(&args), threshold, min, pad)
        })
        .await
    }

    #[tool(
        description = "Cut the silent stretches out of an item and delete them (finds them like find_silence: peak below threshold_dbfs, default -50, for at least min_seconds, default 0.25; pad_seconds of sound is kept on each side). The item is split at the silence and the pieces next to each cut get fade_seconds fades (default 0.01) that lie inside the silence, so sound is never faded; a silence at the item's start or end is cut flush, a silence shorter than twice the fade or covering the whole item is left alone. The pieces are not moved: gaps remain where the silence was. dry_run (default true) only reports the cuts, in project seconds, and what they would remove; set dry_run false to apply them (one undo step)."
    )]
    async fn strip_silence(
        &self,
        Parameters(args): Parameters<StripSilenceArgs>,
    ) -> CallToolResult {
        let bridge = self.bridge.clone();
        let find = (
            args.threshold_dbfs.unwrap_or(DEFAULT_THRESHOLD_DBFS),
            args.min_seconds.unwrap_or(DEFAULT_MIN_SILENCE_SECONDS),
            args.pad_seconds.unwrap_or(0.0),
        );
        let fade = args.fade_seconds.unwrap_or(DEFAULT_FADE_SECONDS);
        let dry_run = args.dry_run.unwrap_or(true);
        run_blocking(move || {
            reaper_audio::strip_silence(&bridge, to_args(&args), find, fade, dry_run)
        })
        .await
    }

    #[tool(
        description = "Find where sound attacks in an item's active take (read through REAPER's audio accessor, with take FX, take volume and pitch) and optionally split the item there. A transient is a 5 ms window whose peak over all channels rises clearly above the previous window: sensitivity runs 0 to 1 (default 0.5) and higher catches softer attacks (at 0.5 a rise of about 14 dB, at 0 a rise of 24 dB, at 1 a rise of 3 dB). min_gap_seconds (default 0.05) ignores a rise closer than that to the previous position, so one ringing hit gives one split. A hit already sounding at the item start is not a split. Returns the split positions in project seconds; dry_run (default true) only reports them, set dry_run false to split the item at every position in one undo step."
    )]
    async fn split_at_transients(
        &self,
        Parameters(args): Parameters<SplitAtTransientsArgs>,
    ) -> CallToolResult {
        let bridge = self.bridge.clone();
        let sensitivity = args.sensitivity.unwrap_or(DEFAULT_SENSITIVITY);
        let min_gap = args.min_gap_seconds.unwrap_or(DEFAULT_MIN_GAP_SECONDS);
        let dry_run = args.dry_run.unwrap_or(true);
        run_blocking(move || {
            reaper_audio::split_at_transients(
                &bridge,
                to_args(&args),
                sensitivity,
                min_gap,
                dry_run,
            )
        })
        .await
    }

    #[tool(
        description = "Write the attacks of an item of one drum (a close-miked kick, snare or tom, or an exported trigger track) as MIDI notes of one pitch on another track, in one new MIDI item over the same time span and in one undo step. Attacks are found as by split_at_transients (sensitivity, min_gap_seconds), a hit at the item start included; each note starts at its attack's project time (found to within 5 ms) and is not quantized (quantize_midi does that). The velocity follows the peak within peak_seconds (default 0.03) after the attack: 1 at quiet_dbfs (default -36) or below, 127 at loud_dbfs (default 0) or above, linear in dB between. An attack peaking under threshold_dbfs (default -60) is left out. Bleed from other drums gives false notes: raise the threshold; this is not for a full mix, chords or melody. dry_run (default true) only reports the count, times, peaks and velocities."
    )]
    async fn transients_to_midi(
        &self,
        Parameters(args): Parameters<TransientsToMidiArgs>,
    ) -> CallToolResult {
        let bridge = self.bridge.clone();
        let defaults = drum_notes::Settings::default();
        let notes = reaper_audio::DrumNotes {
            to_track: args.to_track,
            pitch: args.pitch,
            channel: args.channel.unwrap_or(0),
            note_seconds: args.note_seconds.unwrap_or(DEFAULT_NOTE_SECONDS),
            settings: drum_notes::Settings {
                sensitivity: args.sensitivity.unwrap_or(defaults.sensitivity),
                min_gap_seconds: args.min_gap_seconds.unwrap_or(defaults.min_gap_seconds),
                threshold_dbfs: args.threshold_dbfs.unwrap_or(defaults.threshold_dbfs),
                peak_seconds: args.peak_seconds.unwrap_or(defaults.peak_seconds),
                quiet_dbfs: args.quiet_dbfs.unwrap_or(defaults.quiet_dbfs),
                loud_dbfs: args.loud_dbfs.unwrap_or(defaults.loud_dbfs),
            },
        };
        let dry_run = args.dry_run.unwrap_or(true);
        run_blocking(move || {
            reaper_audio::transients_to_midi(&bridge, to_args(&args), &notes, dry_run)
        })
        .await
    }

    #[tool(
        description = "Measure, change, measure again, and undo the change unless it worked: runs the calls (as batch does) between two analyses of a track, or of one item when item is given (as analyze_track or analyze_item: items before track FX and the fader, so it sees edits to items, takes and take FX, not track FX or the fader). Returns before, after, their delta and the batch result. With require {metric, min and/or max} (a number of the analysis, such as integrated_lufs or peak_dbfs) the change is kept only when the second measurement is within the range; otherwise it is undone (kept false, and the undone steps are named). A call that fails undoes the calls before it and reports the error. Each call that works counts as one undo step, so put edits only in calls."
    )]
    async fn measure_change(
        &self,
        Parameters(args): Parameters<MeasureChangeArgs>,
    ) -> CallToolResult {
        let bridge = self.bridge.clone();
        run_blocking(move || {
            let calls: Vec<_> = args.calls.iter().map(to_args).collect();
            let mut target = serde_json::json!({"track": args.track});
            if let Some(item) = args.item {
                target["item"] = item.into();
            }
            if let Some(start) = args.start_seconds {
                target["start_seconds"] = start.into();
            }
            if let Some(end) = args.end_seconds {
                target["end_seconds"] = end.into();
            }
            let require = args.require.map(|r| measure_change::Require {
                metric: r.metric,
                min: r.min,
                max: r.max,
            });
            let port = reaper_audio::Measured {
                bridge: &bridge,
                target,
            };
            measure_change::run(&port, &calls, require.as_ref())
        })
        .await
    }

    #[tool(
        description = "Search one take FX parameter for a measured target: sets it, measures the track (as analyze_track, between start_seconds and end_seconds when given: take FX count, track FX and the fader do not) and repeats, first at min and max and then halving the range, at most max_steps values. Assumes the metric moves one way with the parameter. When a value comes within tolerance of target it is left set, as one undo step (reached true); otherwise nothing is changed (reached false) and the closest value and every trial are reported, so a target out of range shows after two trials."
    )]
    async fn tune_param(&self, Parameters(args): Parameters<TuneParamArgs>) -> CallToolResult {
        let bridge = self.bridge.clone();
        run_blocking(move || {
            let mut target = serde_json::json!({"track": args.track});
            if let Some(start) = args.start_seconds {
                target["start_seconds"] = start.into();
            }
            if let Some(end) = args.end_seconds {
                target["end_seconds"] = end.into();
            }
            let mut param = serde_json::json!({"track": args.track, "item": args.item});
            param["fx"] = args.fx.into();
            param["param"] = serde_json::to_value(&args.param)?;
            let port = reaper_audio::Measured {
                bridge: &bridge,
                target,
            };
            tune_param::run(
                &port,
                &tune_param::Search {
                    param,
                    metric: args.metric,
                    target: args.target,
                    tolerance: args.tolerance.unwrap_or(0.5),
                    min: args.min.unwrap_or(0.0),
                    max: args.max.unwrap_or(1.0),
                    max_steps: args.max_steps.unwrap_or(10),
                },
            )
        })
        .await
    }
}
