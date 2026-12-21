use super::*;

fn chord(name: &str) -> Chord {
    parse_chord(name).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn pitches(name: &str, octave: i32) -> Vec<u8> {
    voicing(&chord(name), octave).unwrap()
}

fn params() -> Params {
    // 120 BPM: 0.5 s per beat, a 4-beat chord lasts 2 s.
    Params::new(120.0)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

#[test]
fn every_quality_has_its_intervals() {
    let cases: &[(&str, &[u8])] = &[
        ("C", &[0, 4, 7]),
        ("Cmaj", &[0, 4, 7]),
        ("CM", &[0, 4, 7]),
        ("Cm", &[0, 3, 7]),
        ("Cmin", &[0, 3, 7]),
        ("C-", &[0, 3, 7]),
        ("C7", &[0, 4, 7, 10]),
        ("Cmaj7", &[0, 4, 7, 11]),
        ("CM7", &[0, 4, 7, 11]),
        ("Cm7", &[0, 3, 7, 10]),
        ("Cdim", &[0, 3, 6]),
        ("Cdim7", &[0, 3, 6, 9]),
        ("Caug", &[0, 4, 8]),
        ("C+", &[0, 4, 8]),
        ("Csus2", &[0, 2, 7]),
        ("Csus4", &[0, 5, 7]),
        ("C6", &[0, 4, 7, 9]),
        ("Cm6", &[0, 3, 7, 9]),
        ("C9", &[0, 4, 7, 10, 14]),
        ("Cadd9", &[0, 4, 7, 14]),
        ("C5", &[0, 7]),
    ];
    for (name, intervals) in cases {
        let expected: Vec<u8> = intervals.iter().map(|i| 48 + i).collect();
        assert_eq!(pitches(name, 3), expected, "{name}");
    }
}

#[test]
fn roots_with_sharps_and_flats() {
    let roots = [
        ("C", 0),
        ("C#", 1),
        ("Db", 1),
        ("D", 2),
        ("D#", 3),
        ("Eb", 3),
        ("E", 4),
        ("F", 5),
        ("F#", 6),
        ("Gb", 6),
        ("G", 7),
        ("G#", 8),
        ("Ab", 8),
        ("A", 9),
        ("A#", 10),
        ("Bb", 10),
        ("B", 11),
    ];
    for (name, pc) in roots {
        assert_eq!(chord(name).root, pc, "{name}");
    }
    // "Bb" is B flat, not a B chord with a "b" quality; "Bm" stays B minor.
    assert_eq!(pitches("Bbm", 3), vec![58, 61, 65]);
    assert_eq!(pitches("Bm", 3), vec![59, 62, 66]);
}

#[test]
fn octave_sets_the_root_pitch() {
    assert_eq!(pitches("C", -1), vec![0, 4, 7]);
    assert_eq!(pitches("C", 4), vec![60, 64, 67]);
    assert_eq!(pitches("A", 3), vec![57, 61, 64]);
}

#[test]
fn slash_bass_goes_below_the_chord() {
    assert_eq!(pitches("F/C", 3), vec![48, 53, 57, 60]);
    // A bass that is the root still sits an octave below it.
    assert_eq!(pitches("C/C", 3), vec![36, 48, 52, 55]);
    // A bass above the root pitch class wraps down: G under C is the G below.
    assert_eq!(pitches("C/G", 3), vec![43, 48, 52, 55]);
    assert_eq!(pitches("Am7/Eb", 3), vec![51, 57, 60, 64, 67]);
    assert_eq!(chord("D/F#").bass, Some(6));
    assert_eq!(chord("D").bass, None);
}

#[test]
fn bad_chord_names_are_errors_that_name_the_chord() {
    for name in [
        "", "H", "Cxyz", "C/", "C/H", "C/E/G", "c", "Cmaj9", "#C", "C#b5", " ",
    ] {
        let error = parse_chord(name).unwrap_err();
        assert!(error.contains(&format!("{name:?}")), "{name:?}: {error}");
    }
}

#[test]
fn surrounding_whitespace_is_ignored() {
    assert_eq!(chord("  Am7 "), chord("Am7"));
}

#[test]
fn pitches_outside_midi_range_are_errors() {
    assert!(voicing(&chord("G9"), 9).unwrap_err().contains("127"));
    assert!(voicing(&chord("C/D"), -1).unwrap_err().contains("0"));
    assert!(voicing(&chord("C"), 10).is_err());
    assert!(voicing(&chord("C"), -2).is_err());
    assert!(voicing(&chord("C"), 8).is_ok());
}

#[test]
fn block_chords_fill_their_slot_and_follow_each_other() {
    let chords = [chord("C"), chord("G")];
    let notes = plan_notes(&chords, &params()).unwrap();
    assert_eq!(notes.len(), 6);
    for (i, note) in notes.iter().enumerate() {
        let slot = (i / 3) as f64 * 2.0;
        near(note.start_seconds, slot);
        near(note.end_seconds, slot + 2.0);
        assert_eq!(note.velocity, 90);
    }
    assert_eq!(notes[0].pitch, 48);
    assert_eq!(notes[3].pitch, 55);
}

#[test]
fn start_offset_tempo_and_velocity_apply() {
    let p = Params {
        start_seconds: 10.0,
        velocity: 64,
        ..Params::new(60.0)
    };
    let notes = plan_notes(&[chord("C")], &p).unwrap();
    near(notes[0].start_seconds, 10.0);
    near(notes[0].end_seconds, 14.0);
    assert_eq!(notes[0].velocity, 64);
}

#[test]
fn odd_meters_and_chord_lengths() {
    let seven = Params {
        beats_per_bar: 7,
        ..params()
    };
    let notes = plan_notes(&[chord("C"), chord("F")], &seven).unwrap();
    near(notes[0].end_seconds, 3.5);
    near(notes[3].start_seconds, 3.5);
    near(notes[3].end_seconds, 7.0);

    let split = Params {
        beats_per_bar: 5,
        beats_per_chord: Some(3.0),
        ..params()
    };
    let notes = plan_notes(&[chord("C"), chord("F"), chord("G")], &split).unwrap();
    near(notes[3].start_seconds, 1.5);
    near(notes[6].start_seconds, 3.0);
    near(notes[6].end_seconds, 4.5);
    assert_eq!(span_seconds(3, &split).unwrap(), (0.0, 4.5));
}

#[test]
fn span_covers_every_chord_from_the_start() {
    let p = Params {
        start_seconds: 1.0,
        ..params()
    };
    let (start, end) = span_seconds(4, &p).unwrap();
    near(start, 1.0);
    near(end, 9.0);
}

#[test]
fn strum_offsets_each_successive_note() {
    let p = Params {
        style: Style::Strum,
        strum_ms: 50.0,
        ..params()
    };
    let notes = plan_notes(&[chord("C"), chord("G")], &p).unwrap();
    for (k, note) in notes[..3].iter().enumerate() {
        near(note.start_seconds, k as f64 * 0.05);
        near(note.end_seconds, 2.0);
    }
    near(notes[3].start_seconds, 2.0);
    near(notes[5].start_seconds, 2.1);
    near(notes[5].end_seconds, 4.0);
}

#[test]
fn strum_longer_than_the_chord_is_an_error() {
    let p = Params {
        style: Style::Strum,
        strum_ms: 1000.0,
        ..params()
    };
    assert!(plan_notes(&[chord("C")], &p)
        .unwrap_err()
        .contains("strum_ms"));
}

#[test]
fn arpeggio_cycles_up_through_the_voicing() {
    let p = Params {
        style: Style::Arpeggio,
        arpeggio_step_beats: 1.0,
        ..params()
    };
    let notes = plan_notes(&[chord("C")], &p).unwrap();
    let got: Vec<u8> = notes.iter().map(|n| n.pitch).collect();
    assert_eq!(got, vec![48, 52, 55, 48]);
    for (i, note) in notes.iter().enumerate() {
        near(note.start_seconds, i as f64 * 0.5);
        near(note.end_seconds, i as f64 * 0.5 + 0.5);
    }
}

#[test]
fn arpeggio_stops_and_truncates_at_the_slot_end() {
    // Steps of 1.5 beats in a 4-beat chord: starts at 0, 1.5, 3.0 beats; the last note is cut at 4.
    let p = Params {
        style: Style::Arpeggio,
        arpeggio_step_beats: 1.5,
        ..params()
    };
    let notes = plan_notes(&[chord("C"), chord("G")], &p).unwrap();
    assert_eq!(notes.len(), 6);
    near(notes[2].start_seconds, 1.5);
    near(notes[2].end_seconds, 2.0);
    // The next chord starts clean at its own slot.
    near(notes[3].start_seconds, 2.0);
    assert_eq!(notes[3].pitch, 55);
    assert!(notes.iter().all(|n| n.end_seconds <= 4.0 + 1e-9));
}

#[test]
fn bad_parameters_are_errors() {
    let bad = [
        Params::new(0.0),
        Params::new(-120.0),
        Params::new(f64::NAN),
        Params {
            beats_per_bar: 0,
            ..params()
        },
        Params {
            beats_per_chord: Some(0.0),
            ..params()
        },
        Params {
            beats_per_chord: Some(-1.0),
            ..params()
        },
        Params {
            start_seconds: -1.0,
            ..params()
        },
        Params {
            velocity: 0,
            ..params()
        },
        Params {
            velocity: 128,
            ..params()
        },
        Params {
            octave: 11,
            ..params()
        },
        Params {
            style: Style::Arpeggio,
            arpeggio_step_beats: 0.0,
            ..params()
        },
        Params {
            style: Style::Strum,
            strum_ms: -1.0,
            ..params()
        },
    ];
    for p in &bad {
        assert!(plan_notes(&[chord("C")], p).is_err(), "{p:?}");
    }
    assert!(plan_notes(&[], &params()).unwrap_err().contains("chord"));
}

#[test]
fn a_pitch_out_of_range_fails_the_whole_plan() {
    let p = Params {
        octave: 9,
        ..params()
    };
    assert!(plan_notes(&[chord("C"), chord("G9")], &p).is_err());
}
