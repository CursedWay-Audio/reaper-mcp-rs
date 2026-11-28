//! Parsing, replacing and appending FX chains in REAPER track chunks and template files.

use std::path::PathBuf;

use reaper_mcp_rs::track_templates::{
    append_track_fx_chain, read_template_fx_chain, replace_track_fx_chain,
};

struct TempFile(PathBuf);

impl TempFile {
    fn new(contents: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "reaper-mcp-{}.RTrackTemplate",
            uuid::Uuid::new_v4()
        ));
        std::fs::write(&path, contents).unwrap();
        Self(path)
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

const CHAIN: &str = "<FXCHAIN\n  <VST \"VST: One\"\n  >\n  FXID {AAAAAAAA-0000-4000-8000-000000000000}\n  <VST \"VST: Two\"\n  >\n  FXID {BBBBBBBB-0000-4000-8000-000000000000}\n>\n";

fn chain_of(template: &str, name: &str) -> Result<Option<String>, String> {
    let file = TempFile::new(template);
    read_template_fx_chain(&file.0, name)
}

// read_template_fx_chain -------------------------------------------------------------------------

#[test]
fn reading_a_missing_template_names_the_path() {
    let path = std::env::temp_dir().join("reaper-mcp-no-such-template.RTrackTemplate");
    let error = read_template_fx_chain(&path, "X").unwrap_err();
    assert!(error.starts_with("cannot read template"), "{error}");
    assert!(error.contains("reaper-mcp-no-such-template"), "{error}");
}

#[test]
fn a_track_without_an_fx_chain_gives_none() {
    let result = chain_of("<TRACK\n  NAME \"Plain\"\n>\n", "Plain").unwrap();
    assert!(result.is_none());
}

#[test]
fn an_unknown_track_name_is_an_error() {
    let error = chain_of("<TRACK\n  NAME \"A\"\n>\n", "B").unwrap_err();
    assert_eq!(error, "track 'B' was not found in the template");
}

#[test]
fn two_tracks_with_the_same_name_are_ambiguous() {
    let error = chain_of("<TRACK\n  NAME \"A\"\n>\n<TRACK\n  NAME \"A\"\n>\n", "A").unwrap_err();
    assert_eq!(error, "track name 'A' is ambiguous in the template");
}

#[test]
fn a_name_can_be_quoted_with_escaped_quotes() {
    let template = "<TRACK\n  NAME \"Say \\\"hi\\\"\"\n  <FXCHAIN\n  >\n>\n";
    assert!(chain_of(template, "Say \"hi\"").unwrap().is_some());
}

#[test]
fn an_unquoted_name_is_matched_whole() {
    let template = "<TRACK\n  NAME Lead Guitar\n  <FXCHAIN\n  >\n>\n";
    assert!(chain_of(template, "Lead Guitar").unwrap().is_some());
}

#[test]
fn a_track_without_a_name_field_is_an_error() {
    let error = chain_of("<TRACK\n  VOLPAN 1 0 1\n>\n", "A").unwrap_err();
    assert_eq!(error, "track has no direct NAME field");
}

#[test]
fn a_name_field_with_an_unterminated_quote_is_an_error() {
    let error = chain_of("<TRACK\n  NAME \"broken\n>\n", "broken").unwrap_err();
    assert_eq!(error, "track has a malformed NAME field");
}

#[test]
fn a_name_inside_a_nested_block_does_not_name_the_track() {
    let template = "<TRACK\n  NAME \"Real\"\n  <ITEM\n    NAME \"Item name\"\n  >\n>\n";
    assert!(chain_of(template, "Item name").is_err());
    assert!(chain_of(template, "Real").unwrap().is_none());
}

#[test]
fn an_unclosed_chunk_is_reported() {
    let error = chain_of("<TRACK\n  NAME \"A\"\n", "A").unwrap_err();
    assert_eq!(error, "unclosed TRACK chunk");
}

#[test]
fn a_stray_closing_delimiter_is_reported() {
    let error = chain_of("<TRACK\n  NAME \"A\"\n>\n>\n", "A").unwrap_err();
    assert_eq!(error, "unexpected closing chunk delimiter");
}

#[test]
fn a_track_with_two_fx_chains_is_rejected() {
    let template = "<TRACK\n  NAME \"A\"\n  <FXCHAIN\n  >\n  <FXCHAIN\n  >\n>\n";
    let error = chain_of(template, "A").unwrap_err();
    assert_eq!(error, "source track has multiple <FXCHAIN> chunks");
}

#[test]
fn a_chain_file_can_only_be_read_as_the_master() {
    let error = chain_of(CHAIN, "Drums").unwrap_err();
    assert_eq!(error, "an .RfxChain file uses source_track 'MASTER'");
}

#[test]
fn a_chain_file_with_two_top_level_chains_is_rejected() {
    let error = chain_of(&format!("{CHAIN}{CHAIN}"), "MASTER").unwrap_err();
    assert_eq!(
        error,
        "master FX template must contain one top-level FX chain"
    );
}

#[test]
fn a_master_chunk_list_is_read_as_a_chain_file() {
    let template = "<MASTERFXLIST\n  <VST \"VST: Limiter\"\n  >\n>\n";
    let chain = chain_of(template, "MASTER").unwrap().unwrap();
    assert!(chain.starts_with("<MASTERFXLIST"));
    assert!(chain.contains("VST: Limiter"));
}

#[test]
fn every_read_gives_the_fx_new_ids() {
    let template = format!("<TRACK\n  NAME \"A\"\n{CHAIN}>\n");
    let first = chain_of(&template, "A").unwrap().unwrap();
    let second = chain_of(&template, "A").unwrap().unwrap();
    assert!(!first.contains("AAAAAAAA-0000"));
    assert_ne!(first, second);
    assert_eq!(first.matches("FXID {").count(), 2);
}

#[test]
fn reading_keeps_crlf_line_endings_on_fxid_lines() {
    let template = "<TRACK\r\n  NAME \"A\"\r\n  <FXCHAIN\r\n    <VST \"VST: One\"\r\n    >\r\n    FXID {AAAAAAAA-0000-4000-8000-000000000000}\r\n  >\r\n>\r\n";
    let chain = chain_of(template, "A").unwrap().unwrap();
    for line in chain.split_inclusive('\n') {
        assert!(line.ends_with("\r\n"), "{line:?}");
    }
}

#[test]
fn reading_strips_editor_window_state_and_closes_the_editor() {
    let template = "<TRACK\n  NAME \"A\"\n  <FXCHAIN\n    SHOW 3\n    WNDRECT 1 2 3 4\n    <VST \"VST: One\"\n    >\n  >\n>\n";
    let chain = chain_of(template, "A").unwrap().unwrap();
    assert!(!chain.contains("SHOW 3"));
    assert!(!chain.contains("WNDRECT"));
    assert!(chain.contains("SHOW -1"));
}

// replace_track_fx_chain -------------------------------------------------------------------------

#[test]
fn replace_swaps_a_track_chain_for_the_source_chain() {
    let destination = "<TRACK\n  NAME \"D\"\n  <FXCHAIN\n    <VST \"VST: Old\"\n    >\n  >\n>\n";
    let result = replace_track_fx_chain(destination, Some(CHAIN)).unwrap();
    assert!(!result.contains("VST: Old"));
    assert!(result.contains("VST: One") && result.contains("VST: Two"));
    assert_eq!(result.matches("<FXCHAIN").count(), 1);
}

#[test]
fn replace_puts_a_new_chain_before_the_first_item() {
    let destination = "<TRACK\n  NAME \"D\"\n  <ITEM\n    POSITION 0\n  >\n>\n";
    let result = replace_track_fx_chain(destination, Some(CHAIN)).unwrap();
    assert!(result.find("<FXCHAIN").unwrap() < result.find("<ITEM").unwrap());
}

#[test]
fn replace_relabels_a_master_list_when_applied_to_a_normal_track() {
    let source = "<MASTERFXLIST\n  <VST \"VST: M\"\n  >\n>\n";
    let result = replace_track_fx_chain("<TRACK\n  NAME \"D\"\n>\n", Some(source)).unwrap();
    assert!(result.contains("<FXCHAIN"));
    assert!(!result.contains("MASTERFXLIST"));
}

#[test]
fn replace_relabels_a_track_chain_when_applied_to_the_master() {
    let result = replace_track_fx_chain("<MASTERTRACK\n  VOLPAN 1 0 1\n>\n", Some(CHAIN)).unwrap();
    assert!(result.contains("<MASTERFXLIST"));
    assert!(!result.contains("<FXCHAIN"));
}

#[test]
fn replace_removes_fx_envelopes_but_keeps_other_envelopes() {
    let destination = "<TRACK\n  NAME \"D\"\n  <PARMENV\n    PARM 0 1\n  >\n  <PROGRAMENV\n    PARM 1 1\n  >\n  <PANENV2\n    ACT 1\n  >\n>\n";
    let result = replace_track_fx_chain(destination, None).unwrap();
    assert!(!result.contains("PARMENV") && !result.contains("PROGRAMENV"));
    assert!(result.contains("<PANENV2"));
}

#[test]
fn replace_with_none_on_a_track_without_fx_changes_nothing() {
    let destination = "<TRACK\n  NAME \"D\"\n  VOLPAN 1 0 1\n>\n";
    assert_eq!(
        replace_track_fx_chain(destination, None).unwrap(),
        destination
    );
}

#[test]
fn replace_rejects_two_chains_in_the_destination() {
    let destination = "<TRACK\n  NAME \"D\"\n  <FXCHAIN\n  >\n  <FXCHAIN\n  >\n>\n";
    let error = replace_track_fx_chain(destination, Some(CHAIN)).unwrap_err();
    assert_eq!(error, "destination has multiple <FXCHAIN> chunks");
}

#[test]
fn replace_rejects_text_that_is_not_a_track_chunk() {
    let error = replace_track_fx_chain("<ITEM\n>\n", Some(CHAIN)).unwrap_err();
    assert_eq!(
        error,
        "state chunk must contain one <TRACK> or <MASTERTRACK> chunk"
    );
}

#[test]
fn replace_rejects_text_around_the_track_chunk() {
    let error = replace_track_fx_chain("junk\n<TRACK\n  NAME \"D\"\n>\n", None).unwrap_err();
    assert_eq!(error, "state chunk must contain exactly one track chunk");
}

// append_track_fx_chain --------------------------------------------------------------------------

#[test]
fn append_adds_the_source_fx_after_the_existing_ones() {
    let destination = "<TRACK\n  NAME \"D\"\n  <FXCHAIN\n    <VST \"VST: Old\"\n    >\n    FXID {CCCCCCCC-0000-4000-8000-000000000000}\n  >\n>\n";
    let result = append_track_fx_chain(destination, Some(CHAIN)).unwrap();
    let old = result.find("VST: Old").unwrap();
    let one = result.find("VST: One").unwrap();
    let two = result.find("VST: Two").unwrap();
    assert!(old < one && one < two);
    assert_eq!(result.matches("<FXCHAIN").count(), 1);
    assert!(result.contains("CCCCCCCC-0000"));
}

#[test]
fn append_with_no_source_returns_the_destination_unchanged() {
    let destination = "<TRACK\n  NAME \"D\"\n>\n";
    assert_eq!(
        append_track_fx_chain(destination, None).unwrap(),
        destination
    );
}

#[test]
fn append_of_an_empty_source_chain_returns_the_destination_unchanged() {
    let destination = "<TRACK\n  NAME \"D\"\n>\n";
    assert_eq!(
        append_track_fx_chain(destination, Some("<FXCHAIN\n>\n")).unwrap(),
        destination
    );
}

#[test]
fn append_to_a_track_without_a_chain_installs_the_chain() {
    let result = append_track_fx_chain("<TRACK\n  NAME \"D\"\n>\n", Some(CHAIN)).unwrap();
    assert!(result.contains("<FXCHAIN"));
    assert!(result.contains("VST: One"));
    assert!(result.trim_end().ends_with('>'));
}

#[test]
fn append_to_the_master_uses_the_master_list_tag() {
    let destination = "<MASTERTRACK\n  <MASTERFXLIST\n    <VST \"VST: Old\"\n    >\n  >\n>\n";
    let result = append_track_fx_chain(destination, Some(CHAIN)).unwrap();
    assert_eq!(result.matches("<MASTERFXLIST").count(), 1);
    assert!(!result.contains("<FXCHAIN"));
    assert!(result.contains("VST: Old") && result.contains("VST: Two"));
}

#[test]
fn append_rejects_two_chains_in_the_destination() {
    let destination = "<TRACK\n  NAME \"D\"\n  <FXCHAIN\n  >\n  <FXCHAIN\n  >\n>\n";
    let error = append_track_fx_chain(destination, Some(CHAIN)).unwrap_err();
    assert_eq!(error, "destination has multiple <FXCHAIN> chunks");
}

#[test]
fn append_rejects_an_unbalanced_destination() {
    assert!(append_track_fx_chain("<TRACK\n  NAME \"D\"\n", Some(CHAIN)).is_err());
}
