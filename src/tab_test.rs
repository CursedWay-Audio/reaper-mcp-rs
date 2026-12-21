use super::*;

fn options() -> Options {
    Options::default()
}

fn brief(part: &Part) -> Vec<(f64, f64, u8)> {
    part.notes
        .iter()
        .map(|n| (n.start, n.end, n.pitch))
        .collect()
}

#[test]
fn frets_become_pitches_and_columns_become_positions() {
    // 16 columns after the padding dash: a sixteenth-note grid.
    let tab = "e|-----------------|
B|-----------------|
G|-----------------|
D|-----------------|
A|-----3-------10--|
E|-0---------------|";
    let part = parse(tab, &options()).unwrap();
    assert_eq!(
        brief(&part),
        vec![(0.0, 4.0, 40), (1.0, 3.0, 48), (3.0, 4.0, 55)]
    );
    assert_eq!(part.quarter_notes, 4.0);
    assert_eq!((part.notes[1].string, part.notes[1].fret), (5, 3));
}

#[test]
fn an_odd_meter_sets_the_bar_length() {
    let tab = "G|-------|-------|
D|-------|-------|
A|-------|-------|
E|-0---3-|-5-----|";
    let part = parse(
        tab,
        &Options {
            numerator: 7,
            denominator: 8,
            ..options()
        },
    )
    .unwrap();
    assert_eq!(part.quarter_notes, 7.0);
    // Four strings are a bass: low E is E1.
    assert_eq!(part.notes[0].pitch, 28);
    assert!((part.notes[1].start - 3.5 * 4.0 / 6.0).abs() < 1e-9);
    assert_eq!(part.notes[2].start, 3.5);
}

#[test]
fn repeat_signs_and_counts_play_bars_again() {
    let tab = "e|:-0---:|-1---|
B|:-----:|-----|
G|-------|-----|
D|-------|-----|
A|-------|-----|
E|-------|-----|";
    let part = parse(tab, &options()).unwrap();
    let pitches: Vec<u8> = part.notes.iter().map(|n| n.pitch).collect();
    assert_eq!(pitches, vec![64, 64, 65]);
    assert_eq!(part.notes[1].start, 4.0);
    assert_eq!(part.bars, 3);

    let tab = "G|-0-| x3
D|---|
A|---|
E|---|";
    assert_eq!(parse(tab, &options()).unwrap().notes.len(), 3);
}

#[test]
fn bends_keep_the_fretted_pitch_and_say_how_far_they_go() {
    let tab = "e|-7b9-----5b------8b9r8--|
B|------------------------|
G|------------------------|
D|------------------------|
A|------------------------|
E|------------------------|";
    let part = parse(tab, &options()).unwrap();
    let bends: Vec<_> = part
        .notes
        .iter()
        .map(|n| (n.fret, n.bend.map(|b| (b.semitones, b.release))))
        .collect();
    assert_eq!(
        bends,
        vec![
            (7, Some((2, false))),
            (5, Some((2, false))),
            (8, Some((1, true)))
        ]
    );
}

#[test]
fn techniques_and_mutes_do_not_add_notes() {
    let tab = "e|-5h7p5/9~-x---|
B|--------------|
G|--------------|
D|--------------|
A|--------------|
E|--------------|";
    let part = parse(tab, &options()).unwrap();
    assert_eq!(
        part.notes.iter().map(|n| n.fret).collect::<Vec<_>>(),
        vec![5, 7, 5, 9]
    );
    assert_eq!(part.muted, 1);
}

#[test]
fn tuning_and_capo_move_the_pitches_and_other_lines_are_reported() {
    let tab = "Intro, let it ring
e|-0-|
B|---|
G|---|
D|---|
A|---|
D|-0-|";
    let part = parse(
        tab,
        &Options {
            tuning: Some(
                ["D2", "A2", "D3", "G3", "B3", "E4"]
                    .map(String::from)
                    .to_vec(),
            ),
            capo: 2,
            ..options()
        },
    )
    .unwrap();
    assert_eq!(
        part.notes.iter().map(|n| n.pitch).collect::<Vec<_>>(),
        vec![40, 66]
    );
    assert_eq!(part.ignored_lines, vec!["Intro, let it ring"]);
}

#[test]
fn a_chord_chart_shares_each_bar_among_its_chords() {
    let chart = "[Verse]
|: C | Am F | % | N.C. :|";
    let part = parse(chart, &options()).unwrap();
    assert_eq!(part.bars, 8);
    let starts: Vec<f64> = part
        .notes
        .iter()
        .filter(|n| n.pitch % 12 == 9)
        .map(|n| n.start)
        .collect();
    // A is in Am (bar 2 and its copy in bar 3) and F major, in both passes.
    assert_eq!(starts, vec![4.0, 6.0, 8.0, 10.0, 20.0, 22.0, 24.0, 26.0]);
    assert_eq!(part.quarter_notes, 32.0);
    assert!(part.notes.iter().all(|n| n.fret == 0 && n.string == 0));
}

#[test]
fn bad_input_is_refused() {
    for (text, expected) in [
        ("just words", "no tab"),
        ("e|-0-|\nB|--|", "line up"),
        ("e|-99-|\nB|----|", "fret"),
        ("| C | Hx |", "unknown chord"),
        ("e|-5b9-|\nB|-----|", "bend"),
    ] {
        let error = parse(text, &options()).unwrap_err();
        assert!(error.contains(expected), "{text}: {error}");
    }
}
