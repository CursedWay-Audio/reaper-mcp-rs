//! ASCII tab and chord charts to notes (#156). Pure functions.
//!
//! Time follows the columns: a bar lasts `numerator` beats of `denominator`, and a note starts at
//! its column's share of the bar's width. One leading dash on every line of a bar is padding.

use crate::chords;

/// The most notes a part may produce.
const MAX_NOTES: usize = 20_000;
const MAX_FRET: u32 = 36;
/// The pitch bend range a synth uses unless told otherwise.
const BEND_RANGE: u8 = 2;
/// Characters that stand for a way of playing and add no note.
const TECHNIQUES: &str = "-hp/\\s~v.=*()<>^t ";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bend {
    pub semitones: u8,
    pub release: bool,
}

/// One note, in quarter notes from the start of the part. `string` counts from 1 at the top line
/// (0 for a chord chart).
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub start: f64,
    pub end: f64,
    pub pitch: u8,
    pub string: u8,
    pub fret: u8,
    pub bend: Option<Bend>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub notes: Vec<Note>,
    pub bars: usize,
    pub quarter_notes: f64,
    pub muted: usize,
    pub ignored_lines: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Options {
    /// Open-string note names from the lowest, for example `E2`.
    pub tuning: Option<Vec<String>>,
    pub capo: u8,
    pub numerator: u32,
    pub denominator: u32,
    /// Root octave of chart chords.
    pub octave: i32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            tuning: None,
            capo: 0,
            numerator: 4,
            denominator: 4,
            octave: 3,
        }
    }
}

/// One bar before repeats are played out; note times count from the start of the bar.
#[derive(Debug, Clone, Default)]
struct Bar {
    notes: Vec<Note>,
    starts_repeat: bool,
    /// The number of times the repeated stretch that ends here is played.
    ends_repeat: Option<u32>,
}

/// The `xN` after the last bar line, if the line ends with one.
fn times(suffix: &str) -> Option<u32> {
    let digits = suffix.trim().strip_prefix(['x', 'X'])?;
    digits.trim().parse().ok().filter(|n| (2..=16).contains(n))
}

/// The bar lines' content and the text after the last bar line.
fn split_line(line: &str) -> Option<(&str, &str, &str)> {
    let first = line.find('|')?;
    let last = line.rfind('|')?;
    let body = if last > first {
        &line[first + 1..last]
    } else {
        &line[first + 1..]
    };
    let suffix = if last > first { &line[last + 1..] } else { "" };
    Some((line[..first].trim(), body, suffix))
}

fn is_tab_line(line: &str) -> bool {
    split_line(line).is_some_and(|(label, body, suffix)| {
        label.len() <= 3
            && (suffix.trim().is_empty() || times(suffix).is_some())
            && body.contains('-')
            && body
                .chars()
                .all(|c| c.is_ascii_digit() || "bprx:|".contains(c) || TECHNIQUES.contains(c))
    })
}

/// Reads a number at `i`, returning it and the position after it.
fn number(chars: &[char], mut i: usize) -> (Option<u32>, usize) {
    let mut value = None;
    while let Some(digit) = chars.get(i).and_then(|c| c.to_digit(10)) {
        value = Some(value.unwrap_or(0u32).saturating_mul(10) + digit);
        i += 1;
    }
    (value, i)
}

fn fret(value: u32) -> Result<u8, String> {
    u8::try_from(value)
        .ok()
        .filter(|f| u32::from(*f) <= MAX_FRET)
        .ok_or_else(|| {
            format!("fret {value} is above {MAX_FRET}; separate neighbouring frets with -")
        })
}

/// The notes of one string in one bar, placed by column; `length` is the bar in quarter notes.
fn string_notes(
    content: &[char],
    string: u8,
    length: f64,
    muted: &mut usize,
) -> Result<Vec<Note>, String> {
    let mut notes = Vec::new();
    let mut i = 0;
    while i < content.len() {
        let column = i;
        let (value, next) = number(content, i);
        let Some(value) = value else {
            match content[i] {
                'x' => *muted += 1,
                c if TECHNIQUES.contains(c) => {}
                c => return Err(format!("{c:?} is not tab notation here")),
            }
            i += 1;
            continue;
        };
        let fret = fret(value)?;
        i = next;
        let mut bend = None;
        if content.get(i) == Some(&'b') {
            let (target, next) = number(content, i + 1);
            i = next;
            let semitones = match target {
                Some(target) => target.saturating_sub(value),
                None => u32::from(BEND_RANGE),
            };
            let semitones = u8::try_from(semitones)
                .ok()
                .filter(|s| (1..=BEND_RANGE).contains(s))
                .ok_or_else(|| {
                    format!("a bend from fret {value} must go up 1 or {BEND_RANGE} semitones")
                })?;
            let release = content.get(i) == Some(&'r');
            if release {
                i = number(content, i + 1).1;
            }
            bend = Some(Bend { semitones, release });
        }
        notes.push(Note {
            start: length * column as f64 / content.len() as f64,
            end: length,
            pitch: 0,
            string,
            fret,
            bend,
        });
    }
    for i in 1..notes.len() {
        notes[i - 1].end = notes[i].start;
    }
    Ok(notes)
}

/// The bars of one system of string lines, and how many strings it has.
fn system_bars(lines: &[&str], length: f64, muted: &mut usize) -> Result<Vec<Bar>, String> {
    let split: Vec<(&str, &str, &str)> = lines.iter().filter_map(|l| split_line(l)).collect();
    let bodies: Vec<Vec<char>> = split.iter().map(|(_, b, _)| b.chars().collect()).collect();
    let width = bodies[0].len();
    let cuts =
        |body: &[char]| -> Vec<usize> { (0..body.len()).filter(|i| body[*i] == '|').collect() };
    if bodies
        .iter()
        .any(|b| b.len() != width || cuts(b) != cuts(&bodies[0]))
    {
        return Err(format!(
            "the bar lines of this system do not line up: {:?}",
            lines[0]
        ));
    }
    let mut bars: Vec<Bar> = Vec::new();
    let mut from = 0;
    for to in cuts(&bodies[0]).into_iter().chain([width]) {
        let mut parts: Vec<&[char]> = bodies.iter().map(|b| &b[from..to]).collect();
        from = to + 1;
        if parts[0].is_empty() {
            continue;
        }
        let mut bar = Bar::default();
        let dots = |c: Option<&char>| matches!(c, Some(':' | '*'));
        if parts.iter().any(|p| dots(p.first())) {
            bar.starts_repeat = true;
            parts.iter_mut().for_each(|p| *p = &p[1..]);
        }
        if parts.iter().any(|p| dots(p.last())) {
            bar.ends_repeat = Some(2);
            parts.iter_mut().for_each(|p| *p = &p[..p.len() - 1]);
        }
        if parts[0].len() > 1 && parts.iter().all(|p| p[0] == '-') {
            parts.iter_mut().for_each(|p| *p = &p[1..]);
        }
        if parts[0].is_empty() {
            continue;
        }
        for (string, content) in parts.iter().enumerate() {
            let string = u8::try_from(string + 1).map_err(|_| "too many string lines")?;
            bar.notes
                .extend(string_notes(content, string, length, muted)?);
        }
        bars.push(bar);
    }
    if let Some(count) = split.iter().find_map(|(_, _, s)| times(s)) {
        let whole_system = bars.iter().all(|b| b.ends_repeat.is_none());
        if let Some(first) = bars.first_mut().filter(|_| whole_system) {
            first.starts_repeat = true;
        }
        if let Some(last) = bars.last_mut() {
            last.ends_repeat = Some(count);
        }
    }
    Ok(bars)
}

/// The bars of one chart line: chords share their bar equally.
fn chart_bars(
    line: &str,
    length: f64,
    options: &Options,
    previous: &mut Vec<Note>,
) -> Result<Vec<Bar>, String> {
    let line = line.trim();
    let count = line.rfind('|').and_then(|i| times(&line[i + 1..]));
    let line = match count {
        Some(_) => &line[..=line.rfind('|').unwrap_or(0)],
        None => line,
    };
    let mut bars: Vec<Bar> = Vec::new();
    for segment in line.split('|') {
        let mut segment = segment.trim();
        let mut bar = Bar::default();
        if let Some(rest) = segment.strip_prefix(':') {
            (bar.starts_repeat, segment) = (true, rest.trim());
        }
        if let Some(rest) = segment.strip_suffix(':') {
            (bar.ends_repeat, segment) = (Some(2), rest.trim());
        }
        if segment.is_empty() {
            continue;
        }
        if segment == "%" {
            bar.notes = previous.clone();
        } else {
            let tokens: Vec<&str> = segment.split_whitespace().collect();
            let share = length / tokens.len() as f64;
            for (i, token) in tokens.iter().enumerate() {
                let (start, end) = (i as f64 * share, (i + 1) as f64 * share);
                if *token == "/" {
                    bar.notes
                        .iter_mut()
                        .filter(|n| (n.end - start).abs() < 1e-9)
                        .for_each(|n| n.end = end);
                } else if !token.eq_ignore_ascii_case("N.C.") {
                    let chord = chords::parse_chord(token)?;
                    for pitch in chords::voicing(&chord, options.octave)? {
                        bar.notes.push(Note {
                            start,
                            end,
                            pitch,
                            string: 0,
                            fret: 0,
                            bend: None,
                        });
                    }
                }
            }
        }
        previous.clone_from(&bar.notes);
        bars.push(bar);
    }
    if let (Some(count), Some(last)) = (count, bars.last_mut()) {
        last.ends_repeat = Some(count);
    }
    Ok(bars)
}

/// The open-string pitches from the top line down, capo included.
fn open_strings(options: &Options, strings: usize) -> Result<Vec<u8>, String> {
    let names: Vec<String> = match &options.tuning {
        Some(tuning) => tuning.clone(),
        None => {
            let standard: &[&str] = match strings {
                4 => &["E1", "A1", "D2", "G2"],
                5 => &["B0", "E1", "A1", "D2", "G2"],
                6 => &["E2", "A2", "D3", "G3", "B3", "E4"],
                7 => &["B1", "E2", "A2", "D3", "G3", "B3", "E4"],
                _ => return Err(format!("give a tuning for a tab of {strings} strings")),
            };
            standard.iter().map(ToString::to_string).collect()
        }
    };
    if names.len() != strings {
        return Err(format!(
            "the tuning has {} strings, the tab has {strings}",
            names.len()
        ));
    }
    names
        .iter()
        .rev()
        .map(|name| {
            let bad = || format!("{name:?} is not a note with an octave, such as E2");
            let (class, octave) = chords::parse_note(name).ok_or_else(bad)?;
            let octave: i32 = octave.parse().map_err(|_| bad())?;
            u8::try_from(12 * (octave + 1) + i32::from(class) + i32::from(options.capo))
                .map_err(|_| bad())
        })
        .collect()
}

/// Plays the repeats out and places the bars one after another.
fn arrange(bars: &[Bar], length: f64) -> Result<(Vec<Note>, usize), String> {
    let mut order = Vec::new();
    let mut from = 0;
    for (i, bar) in bars.iter().enumerate() {
        if bar.starts_repeat {
            from = order.len();
        }
        order.push(i);
        if let Some(count) = bar.ends_repeat {
            let stretch = order[from..].to_vec();
            for _ in 1..count {
                order.extend_from_slice(&stretch);
            }
            from = order.len();
        }
        if order.len() > MAX_NOTES {
            return Err("the repeats make the part too long".into());
        }
    }
    let mut notes = Vec::new();
    for (position, i) in order.iter().enumerate() {
        let at = position as f64 * length;
        notes.extend(bars[*i].notes.iter().map(|n| Note {
            start: at + n.start,
            end: at + n.end,
            ..n.clone()
        }));
        if notes.len() > MAX_NOTES {
            return Err(format!("the part would have more than {MAX_NOTES} notes"));
        }
    }
    Ok((notes, order.len()))
}

/// Parses ASCII tab (systems of string lines) or a chord chart (`| C | Am F |`).
pub fn parse(text: &str, options: &Options) -> Result<Part, String> {
    if options.numerator == 0 || options.numerator > 64 || !options.denominator.is_power_of_two() {
        return Err("the time signature needs 1-64 beats of a power-of-two note".into());
    }
    let length = f64::from(options.numerator) * 4.0 / f64::from(options.denominator);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let (mut bars, mut muted, mut ignored) = (Vec::new(), 0, Vec::new());
    let (mut strings, mut charted, mut previous) = (None, false, Vec::new());
    let mut i = 0;
    while i < lines.len() {
        if is_tab_line(lines[i]) {
            let count = lines[i..].iter().take_while(|l| is_tab_line(l)).count();
            if strings.is_some_and(|s| s != count) {
                return Err("every system needs the same number of string lines".into());
            }
            strings = Some(count);
            bars.extend(system_bars(&lines[i..i + count], length, &mut muted)?);
            i += count;
            continue;
        }
        if lines[i].contains('|') {
            charted = true;
            bars.extend(chart_bars(lines[i], length, options, &mut previous)?);
        } else if !lines[i].is_empty() {
            ignored.push(lines[i].to_string());
        }
        i += 1;
    }
    if charted && strings.is_some() {
        return Err("give either tab or a chord chart, not both".into());
    }
    let (mut notes, count) = arrange(&bars, length)?;
    if notes.is_empty() {
        return Err("found no tab and no chord chart with notes".into());
    }
    if let Some(strings) = strings {
        let open = open_strings(options, strings)?;
        for note in &mut notes {
            note.pitch = open[usize::from(note.string) - 1]
                .checked_add(note.fret)
                .filter(|p| *p <= 127)
                .ok_or("a note is above the MIDI range")?;
        }
    }
    notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    Ok(Part {
        notes,
        bars: count,
        quarter_notes: count as f64 * length,
        muted,
        ignored_lines: ignored,
    })
}

#[cfg(test)]
#[path = "tab_test.rs"]
mod tests;
