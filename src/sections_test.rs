use serde_json::json;

use super::*;

fn markers() -> serde_json::Value {
    json!([
        {"is_region": false, "name": "Chorus", "position": 4.0, "number": 2},
        {"is_region": false, "name": "Verse", "position": 0.0, "number": 1},
        {"is_region": false, "name": "", "position": 8.0, "number": 3},
        {"is_region": true, "name": "Part", "position": 0.0, "region_end": 4.0, "number": 1},
        {"is_region": true, "name": "  ", "position": 4.0, "region_end": 5.0, "number": 2},
        {"is_region": true, "name": "Bad", "position": 5.0, "region_end": 5.0, "number": 3}
    ])
}

fn section(name: &str, start: f64, end: Option<f64>) -> Section {
    Section {
        name: name.into(),
        start,
        end,
    }
}

#[test]
fn markers_start_sections_that_end_at_the_next_one() {
    assert_eq!(
        sections(&markers(), SectionBy::Markers),
        vec![
            section("Verse", 0.0, Some(4.0)),
            section("Chorus", 4.0, Some(8.0)),
            section("marker 3", 8.0, None),
        ]
    );
}

#[test]
fn regions_keep_only_named_ones_with_valid_bounds() {
    assert_eq!(
        sections(&markers(), SectionBy::Regions),
        vec![section("Part", 0.0, Some(4.0))]
    );
}

#[test]
fn clip_keeps_the_part_inside_the_range() {
    let all = sections(&markers(), SectionBy::Markers);
    assert_eq!(
        clip(all, Some(2.0), Some(6.0)),
        vec![
            section("Verse", 2.0, Some(4.0)),
            section("Chorus", 4.0, Some(6.0))
        ]
    );
}

#[test]
fn every_row_but_the_first_gets_the_difference_to_the_one_before() {
    let mut rows = vec![
        json!({"integrated_lufs": -20.0, "bands": [{"name": "low", "db": -30.0}]}),
        json!({"integrated_lufs": -14.0, "bands": [{"name": "low", "db": -24.0}]}),
        json!({"error": "nothing to read"}),
        json!({"integrated_lufs": -15.0, "bands": []}),
    ];
    add_deltas(&mut rows);
    assert!(rows[0].get("delta_previous").is_none());
    assert_eq!(rows[1]["delta_previous"]["integrated_lufs"], 6.0);
    assert_eq!(rows[1]["delta_previous"]["bands"]["low"], 6.0);
    assert!(rows[2].get("delta_previous").is_none());
    assert!(rows[3].get("delta_previous").is_none());
}
