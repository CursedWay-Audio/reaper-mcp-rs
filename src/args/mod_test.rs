use serde_json::json;

use super::*;

fn parse<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| e.to_string())
}

#[test]
fn to_args_leaves_out_optional_fields_that_were_not_given() {
    let args = SetTrackArgs {
        track: 2,
        name: None,
        volume_db: Some(-3.0),
        pan: None,
        mute: None,
        solo: None,
        phase_inverted: None,
        master_send: None,
        fx_enabled: None,
        channels: None,
        show_in_tcp: None,
        show_in_mixer: None,
        height: None,
        tcp_layout: None,
        mcp_layout: None,
        color: None,
        record_arm: None,
        record_input: None,
        monitor: None,
        record_mode: None,
        automation_mode: None,
    };
    assert_eq!(to_args(&args), json!({"track": 2, "volume_db": -3.0}));
}

#[test]
fn record_input_passes_midi_devices_by_index_or_name_to_the_bridge() {
    for (device, expected) in [
        (json!(3), json!(3)),
        (json!("all"), json!("all")),
        (json!("vkb"), json!("vkb")),
    ] {
        let args: SetTrackArgs = parse(json!({
            "track": 0, "record_input": {"kind": "midi", "device": device, "channel": 10}
        }))
        .unwrap();
        assert_eq!(
            to_args(&args)["record_input"],
            json!({"kind": "midi", "device": expected, "channel": 10})
        );
    }
    assert!(parse::<SetTrackArgs>(json!({"track": 0, "monitor": "loud"})).is_err());
    let args: SetTrackArgs = parse(json!({"track": 0, "record_mode": "midi_overdub"})).unwrap();
    assert_eq!(to_args(&args)["record_mode"], "midi_overdub");
}

#[test]
fn midi_events_pass_their_kind_and_values_to_the_bridge_unchanged() {
    let event = json!({"kind": "pitch_bend", "time_seconds": 0.5, "channel": 0, "value": -8192});
    let args: AddMidiEventsArgs = parse(json!({"track": 0, "item": 0, "events": [event]})).unwrap();
    assert_eq!(to_args(&args)["events"][0], event);
    let cc = json!({"kind": "cc", "time_seconds": 0.0, "controller": 1, "value": 64, "shape": "fast_start"});
    let args: AddMidiEventsArgs = parse(json!({"track": 0, "item": 0, "events": [cc]})).unwrap();
    assert_eq!(to_args(&args)["events"][0], cc);
    assert!(parse::<AddMidiEventsArgs>(
        json!({"track": 0, "item": 0, "events": [{"kind": "noise", "time_seconds": 0}]})
    )
    .is_err());
}

#[test]
fn fx_tools_pass_item_only_when_a_take_is_meant() {
    let track: SetFxParamArgs =
        parse(json!({"track": 1, "fx": 0, "param": "Gain", "value": 0.5})).unwrap();
    assert!(to_args(&track).get("item").is_none());
    let take: SetFxParamArgs =
        parse(json!({"track": 1, "item": 2, "fx": 0, "param": "Gain", "value": 0.5})).unwrap();
    assert_eq!(to_args(&take)["item"], 2);
    let chain: FxChainRef = parse(json!({"track": 0, "item": 0})).unwrap();
    assert_eq!(to_args(&chain), json!({"track": 0, "item": 0}));
}

#[test]
fn a_track_index_accepts_minus_one_for_the_master() {
    let args: TrackRef = parse(json!({"track": -1})).unwrap();
    assert_eq!(args.track, -1);
}

#[test]
fn a_track_index_must_be_an_integer() {
    assert!(parse::<TrackRef>(json!({"track": 1.5})).is_err());
    assert!(parse::<TrackRef>(json!({"track": "1"})).is_err());
}

#[test]
fn a_required_field_cannot_be_missing() {
    let error = parse::<TrackNameArgs>(json!({})).unwrap_err();
    assert!(error.contains("missing field `name`"), "{error}");
}

#[test]
fn a_zero_based_index_cannot_be_negative() {
    assert!(parse::<RenameTrackArgs>(json!({"index": -1, "name": "x"})).is_err());
    assert!(parse::<MoveTrackArgs>(json!({"index": 0, "before_index": -1})).is_err());
    assert!(parse::<RemoveSendArgs>(json!({"source": 0, "send_index": -1})).is_err());
}

#[test]
fn a_zero_based_index_accepts_zero() {
    let args: MoveTrackArgs = parse(json!({"index": 0, "before_index": 0})).unwrap();
    assert_eq!((args.index, args.before_index), (0, 0));
}

#[test]
fn a_folder_depth_is_a_signed_integer() {
    let args: SetTrackFolderDepthArgs = parse(json!({"index": 1, "depth": -2})).unwrap();
    assert_eq!(args.depth, -2);
    assert!(parse::<SetTrackFolderDepthArgs>(json!({"index": 1, "depth": 0.5})).is_err());
}

#[test]
fn a_bool_field_rejects_a_string() {
    assert!(parse::<SetFxEnabledArgs>(json!({"track": 0, "fx": 0, "enabled": "true"})).is_err());
    assert!(parse::<SetFxEnabledArgs>(json!({"track": 0, "fx": 0, "enabled": true})).is_ok());
    assert!(parse::<SetFxEnabledArgs>(json!({"track": 0, "fx": 0, "offline": true})).is_ok());
    let input: FxChainRef = parse(json!({"track": 0, "input": true})).unwrap();
    assert_eq!(input.input, Some(true));
}

#[test]
fn a_parameter_can_be_named_by_index_or_by_text() {
    let by_index: ParamRef = parse(json!(3)).unwrap();
    assert!(matches!(by_index, ParamRef::Index(3)));
    let by_name: ParamRef = parse(json!("Threshold")).unwrap();
    assert!(matches!(by_name, ParamRef::Name(name) if name == "Threshold"));
}

#[test]
fn a_parameter_reference_rejects_negative_and_fractional_numbers() {
    assert!(parse::<ParamRef>(json!(-1)).is_err());
    assert!(parse::<ParamRef>(json!(1.5)).is_err());
    assert!(parse::<ParamRef>(json!(true)).is_err());
}

#[test]
fn a_parameter_target_is_read_from_the_same_object_as_the_parameter() {
    let args: SetFxParamArgs =
        parse(json!({"track": 0, "fx": 1, "param": "Ratio", "display_value": 4.0})).unwrap();
    assert_eq!(args.fx, 1);
    assert_eq!(args.target.display_value, Some(4.0));
    assert!(args.target.value.is_none() && args.target.display_text.is_none());
}

#[test]
fn a_parameter_target_survives_a_round_trip_to_bridge_arguments() {
    let args: SetFxParamArgs =
        parse(json!({"track": 0, "fx": 1, "param": 2, "display_text": "Mono"})).unwrap();
    assert_eq!(
        to_args(&args),
        json!({"track": 0, "fx": 1, "param": 2, "display_text": "Mono"})
    );
}

#[test]
fn set_fx_params_needs_a_list_of_entries() {
    assert!(parse::<SetFxParamsArgs>(json!({"track": 0, "fx": 0, "params": "x"})).is_err());
    let args: SetFxParamsArgs = parse(
        json!({"track": 0, "fx": 0, "params": [{"param": 0, "value": 0.5}, {"param": "Mix", "value": 1.0}]}),
    )
    .unwrap();
    assert_eq!(args.params.len(), 2);
}

#[test]
fn an_audio_device_action_must_be_one_of_the_known_names() {
    assert!(parse::<AudioDeviceArgs>(json!({"action": "Status"})).is_err());
    assert!(parse::<AudioDeviceArgs>(json!({})).is_err());
}

#[test]
fn an_action_id_is_a_number_or_a_name() {
    let numeric: RunActionArgs = parse(json!({"command_id": 40029})).unwrap();
    assert!(matches!(numeric.command_id, ActionId::Numeric(40029)));
    let named: RunActionArgs = parse(json!({"command_id": "_SWS_ABOUT"})).unwrap();
    assert!(matches!(named.command_id, ActionId::Named(name) if name == "_SWS_ABOUT"));
    assert!(parse::<RunActionArgs>(json!({"command_id": -5})).is_err());
}

#[test]
fn a_sample_rate_cannot_be_fractional_or_negative() {
    assert!(parse::<SetProjectSampleRateArgs>(json!({"sample_rate": 44100.5})).is_err());
    assert!(parse::<SetProjectSampleRateArgs>(json!({"sample_rate": -1})).is_err());
    assert_eq!(
        parse::<SetProjectSampleRateArgs>(json!({"sample_rate": 48000}))
            .unwrap()
            .sample_rate,
        48000
    );
}

#[test]
fn a_marker_needs_a_name_and_a_position() {
    assert!(parse::<NewMarker>(json!({"position_seconds": 1.0})).is_err());
    assert!(parse::<NewMarker>(json!({"name": "A"})).is_err());
    let marker: NewMarker = parse(json!({"name": "A", "position_seconds": 1.0})).unwrap();
    assert!(marker.end_seconds.is_none() && marker.color.is_none());
}

#[test]
fn a_tempo_marker_needs_quarter_notes_and_bpm() {
    assert!(parse::<TempoMarker>(json!({"quarter_notes": 0.0})).is_err());
    let marker: TempoMarker = parse(json!({"quarter_notes": 0, "bpm": 120})).unwrap();
    assert_eq!(marker.bpm, 120.0);
    assert!(marker.numerator.is_none());
}

#[test]
fn a_batch_call_may_leave_out_its_arguments() {
    let args: BatchArgs = parse(json!({"calls": [{"tool": "list_tracks"}]})).unwrap();
    assert!(args.calls[0].args.is_none());
    assert!(args.continue_on_error.is_none());
}

#[test]
fn a_batch_call_needs_a_tool_name() {
    assert!(parse::<BatchArgs>(json!({"calls": [{"args": {}}]})).is_err());
}

#[test]
fn render_stems_takes_track_numbers_that_are_not_negative() {
    assert!(parse::<RenderStemsArgs>(json!({"directory": "/x", "tracks": [0, 1]})).is_ok());
    assert!(parse::<RenderStemsArgs>(json!({"directory": "/x", "tracks": [-1]})).is_err());
}

#[test]
fn render_project_needs_a_directory_and_a_name() {
    assert!(parse::<RenderProjectArgs>(json!({"directory": "/x"})).is_err());
    assert!(parse::<RenderProjectArgs>(json!({"name": "mix"})).is_err());
    assert!(parse::<RenderProjectArgs>(json!({"directory": "/x", "name": "mix"})).is_ok());
}

#[test]
fn compare_audio_needs_both_files() {
    assert!(parse::<CompareAudioArgs>(json!({"a": "/a.wav"})).is_err());
    assert!(parse::<CompareAudioArgs>(json!({"a": "/a.wav", "b": "/b.wav"})).is_ok());
}

#[test]
fn normalize_items_requires_a_numeric_target() {
    assert!(parse::<NormalizeItemsArgs>(json!({})).is_err());
    assert!(parse::<NormalizeItemsArgs>(json!({"target_db": "-1"})).is_err());
    assert!(parse::<NormalizeItemsArgs>(json!({"target_db": -1})).is_ok());
}

#[test]
fn a_midi_note_velocity_and_channel_are_optional() {
    let note: MidiNote =
        parse(json!({"start_seconds": 0.0, "end_seconds": 1.0, "pitch": 60})).unwrap();
    assert!(note.velocity.is_none() && note.channel.is_none());
    assert!(parse::<MidiNote>(json!({"start_seconds": 0.0, "end_seconds": 1.0})).is_err());
}

#[test]
fn a_multiout_output_source_channel_cannot_be_negative() {
    assert!(parse::<MultioutOutput>(json!({"name": "Kick", "source_channel": -2})).is_err());
    assert!(parse::<MultioutOutput>(json!({"name": "Kick", "source_channel": 32})).is_ok());
}

#[test]
fn unknown_fields_are_ignored() {
    assert!(parse::<TrackRef>(json!({"track": 0, "extra": true})).is_ok());
}

#[test]
fn every_args_schema_is_a_json_object_schema() {
    let schema = schemars::schema_for!(SetSendArgs);
    assert_eq!(schema.as_value()["type"], "object");
    assert!(schema.as_value()["required"]
        .as_array()
        .unwrap()
        .contains(&json!("send_index")));
}
