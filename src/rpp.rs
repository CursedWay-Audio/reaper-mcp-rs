//! Reads a REAPER project file (`.rpp`) without REAPER (#161): tracks with folders, fader, pan,
//! mute, solo, FX and sends, item counts, the master FX, tempo and length, in the shape of
//! `project_snapshot` where the file holds the same facts.
//!
//! A project file is a tree of chunks: `<TAG args` opens one, a line `>` closes it, every other
//! line is `KEY values`. Values may be quoted with `"`, `'` or `` ` ``.

use serde_json::{json, Value};

/// One chunk: its header tokens, and its lines and child chunks in file order.
#[derive(Debug, Default)]
struct Chunk {
    header: Vec<String>,
    entries: Vec<Entry>,
}

#[derive(Debug)]
enum Entry {
    Line(Vec<String>),
    Chunk(Chunk),
}

impl Chunk {
    fn tag(&self) -> &str {
        self.header.first().map_or("", String::as_str)
    }

    fn children<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = &'a Chunk> + 'a {
        self.entries.iter().filter_map(move |entry| match entry {
            Entry::Chunk(chunk) if chunk.tag() == tag => Some(chunk),
            _ => None,
        })
    }

    fn lines<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a [String]> + 'a {
        self.entries.iter().filter_map(move |entry| match entry {
            Entry::Line(tokens) if tokens.first().map(String::as_str) == Some(key) => {
                Some(&tokens[1..])
            }
            _ => None,
        })
    }

    fn line(&self, key: &str) -> Option<&[String]> {
        self.entries.iter().find_map(|entry| match entry {
            Entry::Line(tokens) if tokens.first().map(String::as_str) == Some(key) => {
                Some(&tokens[1..])
            }
            _ => None,
        })
    }
}

/// Splits a line into tokens; a token quoted with `"`, `'` or `` ` `` keeps its spaces.
pub(crate) fn tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = line.trim().chars().peekable();
    while let Some(&first) = chars.peek() {
        if first.is_whitespace() {
            chars.next();
            continue;
        }
        let mut token = String::new();
        if matches!(first, '"' | '\'' | '`') {
            chars.next();
            // REAPER does not escape: a name holding the quote is written with another quote
            // character, so a token ends at the next one and a backslash is plain text.
            for c in chars.by_ref() {
                if c == first {
                    break;
                }
                token.push(c);
            }
        } else {
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                token.push(c);
                chars.next();
            }
        }
        out.push(token);
    }
    out
}

fn parse(text: &str) -> Result<Chunk, String> {
    let mut stack: Vec<Chunk> = Vec::new();
    let mut root = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if line == ">" {
            let chunk = stack.pop().ok_or("a > closes no chunk")?;
            match stack.last_mut() {
                Some(parent) => parent.entries.push(Entry::Chunk(chunk)),
                None if root.is_none() => root = Some(chunk),
                None => return Err("text after the end of the project".into()),
            }
        } else if let Some(open) = line.strip_prefix('<') {
            if root.is_some() {
                return Err("text after the end of the project".into());
            }
            stack.push(Chunk {
                header: tokens(open),
                entries: Vec::new(),
            });
        } else if let Some(chunk) = stack.last_mut() {
            chunk.entries.push(Entry::Line(tokens(line)));
        } else {
            return Err("the file does not start with <REAPER_PROJECT".into());
        }
    }
    if let Some(open) = stack.last() {
        return Err(format!("unclosed <{} chunk", open.tag()));
    }
    let root = root.ok_or("the file holds no chunk")?;
    if root.tag() != "REAPER_PROJECT" {
        return Err(format!(
            "the file starts with <{}, not <REAPER_PROJECT",
            root.tag()
        ));
    }
    Ok(root)
}

/// The files of a source chunk and of the sources inside it (a section wraps another source).
fn source_files(source: &Chunk, files: &mut Vec<String>) {
    if let Some(file) = source.line("FILE").and_then(|values| values.first()) {
        if !file.is_empty() && !files.contains(file) {
            files.push(file.clone());
        }
    }
    for inner in source.children("SOURCE") {
        source_files(inner, files);
    }
}

/// For every item of every track, the files its takes use, each once, as the project stores them.
pub(crate) fn item_files(text: &str) -> Result<Vec<Vec<String>>, String> {
    let project = parse(text)?;
    Ok(project
        .children("TRACK")
        .flat_map(|track| track.children("ITEM"))
        .map(|item| {
            let mut files = Vec::new();
            for source in item.children("SOURCE") {
                source_files(source, &mut files);
            }
            files
        })
        .collect())
}

fn number(values: Option<&[String]>, index: usize) -> Option<f64> {
    values?.get(index)?.parse().ok()
}

fn int(values: Option<&[String]>, index: usize) -> Option<i64> {
    values?.get(index)?.parse().ok()
}

/// A linear gain as dB with two decimals; null for silence (-inf).
fn gain_db(gain: f64) -> Value {
    if gain > 0.0 {
        json!((20.0 * gain.log10() * 100.0).round() / 100.0)
    } else {
        Value::Null
    }
}

/// The FX of a chain chunk (`FXCHAIN`, `MASTERFXLIST`): each FX chunk follows its `BYPASS` line.
fn fx_list(chain: Option<&Chunk>) -> Vec<Value> {
    let mut fx = Vec::new();
    let mut bypassed = false;
    for entry in chain.map_or(&[][..], |chain| chain.entries.as_slice()) {
        match entry {
            Entry::Line(tokens) if tokens.first().map(String::as_str) == Some("BYPASS") => {
                bypassed = tokens.get(1).map(String::as_str) == Some("1");
            }
            Entry::Chunk(chunk) => {
                let name = match chunk.tag() {
                    "JS" => format!("JS: {}", chunk.header.get(1).cloned().unwrap_or_default()),
                    "VST" | "AU" | "CLAP" | "DX" | "LV2" => {
                        chunk.header.get(1).cloned().unwrap_or_default()
                    }
                    "CONTAINER" => "Container".to_string(),
                    _ => continue,
                };
                fx.push(json!({"name": name, "enabled": !bypassed}));
                bypassed = false;
            }
            Entry::Line(_) => {}
        }
    }
    fx
}

/// The project summary, or why the text is not a project file.
pub fn summarize(text: &str) -> Result<Value, String> {
    let project = parse(text)?;
    let tempo = project.line("TEMPO");
    let track_chunks: Vec<&Chunk> = project.children("TRACK").collect();
    let names: Vec<String> = track_chunks
        .iter()
        .map(|track| {
            track
                .line("NAME")
                .and_then(|v| v.first().cloned())
                .unwrap_or_default()
        })
        .collect();

    // Sends are stored as receives (AUXRECV) on the destination track; list them on the source.
    let mut sends: Vec<Vec<Value>> = vec![Vec::new(); track_chunks.len()];
    for (dest, track) in track_chunks.iter().enumerate() {
        // Older files write a receive as a line, newer ones as an `<AUXRECV ...>` chunk.
        let receives = track
            .lines("AUXRECV")
            .chain(track.children("AUXRECV").map(|chunk| &chunk.header[1..]));
        for recv in receives {
            let Some(source) = int(Some(recv), 0).and_then(|s| usize::try_from(s).ok()) else {
                continue;
            };
            if let Some(list) = sends.get_mut(source) {
                list.push(json!({
                    "to": names[dest], "to_index": dest,
                    "volume_db": gain_db(number(Some(recv), 2).unwrap_or(1.0)),
                    "mute": int(Some(recv), 4) == Some(1),
                    "mode": int(Some(recv), 1).unwrap_or(0),
                    "source_channel": int(Some(recv), 7).unwrap_or(0),
                    "dest_channel": int(Some(recv), 8).unwrap_or(0),
                }));
            }
        }
    }

    let mut tracks = Vec::new();
    let mut folders: Vec<usize> = Vec::new();
    let mut length: f64 = 0.0;
    for (index, track) in track_chunks.iter().enumerate() {
        let volpan = track.line("VOLPAN");
        let mutesolo = track.line("MUTESOLO");
        let isbus = track.line("ISBUS");
        let depth = match int(isbus, 0) {
            Some(1) => 1,
            Some(2) => int(isbus, 1).unwrap_or(-1),
            _ => 0,
        };
        let items: Vec<&Chunk> = track.children("ITEM").collect();
        for item in &items {
            let end = number(item.line("POSITION"), 0).unwrap_or(0.0)
                + number(item.line("LENGTH"), 0).unwrap_or(0.0);
            length = length.max(end);
        }
        tracks.push(json!({
            "index": index,
            "name": names[index],
            "folder_depth": depth,
            "parent": folders.last(),
            "volume_db": gain_db(number(volpan, 0).unwrap_or(1.0)),
            "pan": number(volpan, 1).unwrap_or(0.0),
            "mute": int(mutesolo, 0).is_some_and(|m| m != 0),
            "solo": int(mutesolo, 1).is_some_and(|s| s != 0),
            "phase_inverted": int(track.line("IPHASE"), 0).is_some_and(|p| p != 0),
            "master_send": int(track.line("MAINSEND"), 0) != Some(0),
            "items": items.len(),
            "fx": fx_list(track.children("FXCHAIN").next()),
            "sends": sends[index],
        }));
        if depth > 0 {
            folders.push(index);
        } else {
            for _ in 0..depth.unsigned_abs() {
                folders.pop();
            }
        }
    }

    Ok(json!({
        "tempo_bpm": number(tempo, 0),
        "time_signature": [int(tempo, 1), int(tempo, 2)],
        "sample_rate": int(project.line("SAMPLERATE"), 0),
        "length_seconds": (length * 1000.0).round() / 1000.0,
        "track_count": tracks.len(),
        "tracks": tracks,
        "master_fx": fx_list(project.children("MASTERFXLIST").next()),
    }))
}

#[cfg(test)]
#[path = "rpp_test.rs"]
mod tests;
