use super::*;

#[test]
fn parses_names_case_insensitively_and_empty_means_full() {
    assert_eq!(Profile::parse(""), Ok(Profile::Full));
    assert_eq!(Profile::parse(" Mixing "), Ok(Profile::Mixing));
    assert_eq!(Profile::parse("MIDI"), Ok(Profile::Midi));
    assert_eq!(Profile::parse("render"), Ok(Profile::Render));
    assert_eq!(Profile::parse("analysis"), Ok(Profile::Analysis));
    assert_eq!(Profile::parse("full"), Ok(Profile::Full));
    let error = Profile::parse("everything").unwrap_err();
    assert!(
        error.contains("everything") && error.contains("mixing"),
        "{error}"
    );
}

#[test]
fn full_offers_every_tool_and_the_others_a_subset() {
    assert!(Profile::Full.includes("anything_at_all"));
    assert!(!Profile::Mixing.includes("render_project"));
    assert!(Profile::Mixing.includes("set_fx_param"));
    assert!(Profile::Render.includes("render_project"));
    assert!(!Profile::Midi.includes("set_send"));
}

#[test]
fn every_restricted_profile_keeps_the_base_tools() {
    for profile in [
        Profile::Mixing,
        Profile::Midi,
        Profile::Render,
        Profile::Analysis,
    ] {
        for tool in BASE_TOOLS {
            assert!(profile.includes(tool), "{profile:?} lacks {tool}");
        }
    }
}

#[test]
fn disabled_list_is_split_on_commas_and_trimmed() {
    assert_eq!(
        parse_disabled(" run_action, ,render_project,,set_fx_param "),
        vec!["run_action", "render_project", "set_fx_param"]
    );
    assert!(parse_disabled("").is_empty());
}
