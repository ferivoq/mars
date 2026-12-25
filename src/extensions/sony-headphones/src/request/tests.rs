use super::*;
use crate::noise::NcKind;

use super::Generation::V1;
use super::Generation::V2;

fn slot(wire: u8) -> Slot {
    Slot::from_wire(wire).expect("a general setting's slot")
}

fn noise_v1(on: bool, value: u8, voice: bool, level: u8) -> Change {
    Change::Noise(Noise::V1 {
        on,
        kind: NcKind::DualSingle,
        value,
        voice,
        level,
    })
}

fn eq_values(steps: &[u8]) -> Change {
    Change::EqValues(EqValues::of(steps).expect("ten values at most"))
}

fn switch(generation: Generation, wire: u8, on: bool) -> Change {
    Change::Switch {
        generation,
        slot: slot(wire),
        on,
    }
}

fn askers(query: Query) -> Vec<Generation> {
    match query {
        Query::ProtocolInfo | Query::ModelName | Query::Firmware | Query::Functions(Table::One) => {
            vec![V1, V2]
        }
        Query::SwitchName(slot) | Query::Switch(slot) if slot.wire() != 0xd4 => vec![V1, V2],
        Query::Battery(Gauge::V1(_)) | Query::AutoPowerOffOffer => vec![V1],
        Query::Codec(generation)
        | Query::Noise(generation)
        | Query::EqOffer(generation)
        | Query::Eq(generation)
        | Query::Upscaling(generation)
        | Query::AutoPowerOff(generation)
        | Query::VoiceGuidance(generation) => vec![generation],
        Query::Functions(Table::Two)
        | Query::Battery(Gauge::V2 { .. })
        | Query::SwitchName(_)
        | Query::Switch(_)
        | Query::VoiceGuidanceVolume
        | Query::SpeakToChat
        | Query::SpeakToChatTuning
        | Query::PauseWhenTakenOff => vec![V2],
    }
}

fn setter(change: Change) -> Generation {
    match change {
        Change::Noise(Noise::V1 { .. }) => V1,
        Change::EqPreset(generation, _)
        | Change::Upscaling(generation, _)
        | Change::AutoPowerOff(generation, _)
        | Change::VoiceGuidance(generation, _)
        | Change::Switch { generation, .. } => generation,
        Change::Noise(Noise::V2 { .. })
        | Change::EqValues(_)
        | Change::VoiceGuidanceVolume(_)
        | Change::SpeakToChat(_)
        | Change::SpeakToChatTuning { .. }
        | Change::PauseWhenTakenOff(_) => V2,
    }
}

fn framed(generation: Generation, seq: u8, command: Command) -> Result<Vec<u8>, NeverSent> {
    let request = Request::Command {
        seq,
        generation,
        command,
    };
    request.frame()
}

fn set_frame(seq: u8, change: Change) -> Vec<u8> {
    framed(setter(change), seq, Command::Set(change)).expect("a command that is sent")
}

fn ask_frame(seq: u8, query: Query) -> Vec<u8> {
    framed(askers(query)[0], seq, Command::Ask(query)).expect("a question that is sent")
}

fn queries() -> Vec<(Query, Table, Vec<u8>)> {
    let one = |query, payload: &[u8]| (query, Table::One, payload.to_vec());
    let two = |query, payload: &[u8]| (query, Table::Two, payload.to_vec());
    let pair = Cells::Pair;
    vec![
        one(Query::ProtocolInfo, &[0x00, 0x00]),
        one(Query::ModelName, &[0x04, 0x01]),
        one(Query::Firmware, &[0x04, 0x02]),
        one(Query::Functions(Table::One), &[0x06, 0x00]),
        two(Query::Functions(Table::Two), &[0x06, 0x00]),
        one(Query::Battery(Gauge::V1(Cells::Single)), &[0x10, 0x00]),
        one(Query::Battery(Gauge::V1(pair)), &[0x10, 0x01]),
        one(Query::Battery(Gauge::V1(Cells::Case)), &[0x10, 0x02]),
        one(Query::Codec(V1), &[0x18, 0x00]),
        one(Query::Codec(V2), &[0x12, 0x02]),
        one(Query::Noise(V1), &[0x66, 0x02]),
        one(Query::Noise(V2), &[0x66, 0x17]),
        one(Query::EqOffer(V1), &[0x50, 0x01, 0x01]),
        one(Query::EqOffer(V2), &[0x50, 0x00, 0x01]),
        one(Query::Eq(V1), &[0x56, 0x01]),
        one(Query::Eq(V2), &[0x56, 0x00]),
        one(Query::Upscaling(V1), &[0xe6, 0x02]),
        one(Query::Upscaling(V2), &[0xe6, 0x01]),
        one(Query::AutoPowerOffOffer, &[0xf0, 0x04]),
        one(Query::AutoPowerOff(V1), &[0xf6, 0x04]),
        one(Query::AutoPowerOff(V2), &[0x26, 0x05]),
        one(Query::SwitchName(slot(0xd1)), &[0xd0, 0xd1, 0x01]),
        one(Query::SwitchName(slot(0xd4)), &[0xd0, 0xd4, 0x01]),
        one(Query::Switch(slot(0xd2)), &[0xd6, 0xd2]),
        one(Query::Switch(slot(0xd3)), &[0xd6, 0xd3]),
        two(Query::VoiceGuidance(V1), &[0x46, 0x01, 0x01]),
        two(Query::VoiceGuidance(V2), &[0x46, 0x01]),
        two(Query::VoiceGuidanceVolume, &[0x46, 0x20]),
        one(Query::SpeakToChat, &[0xf6, 0x0c]),
        one(Query::SpeakToChatTuning, &[0xfa, 0x0c]),
        one(Query::PauseWhenTakenOff, &[0xf6, 0x01]),
    ]
}

fn v2_battery_queries() -> Vec<(Query, Table, Vec<u8>)> {
    let wires = [
        (Cells::Single, false, 0x00),
        (Cells::Pair, false, 0x01),
        (Cells::Case, false, 0x02),
        (Cells::Single, true, 0x08),
        (Cells::Pair, true, 0x09),
        (Cells::Case, true, 0x0a),
    ];
    let asked = wires.into_iter().map(|(cells, with_threshold, wire)| {
        let gauge = Gauge::V2 {
            cells,
            with_threshold,
        };
        (Query::Battery(gauge), Table::One, vec![0x22, wire])
    });
    asked.collect()
}

fn noise_changes() -> Vec<(Change, Table, Vec<u8>)> {
    let one = |change, payload: &[u8]| (change, Table::One, payload.to_vec());
    let v2 = |on, ambient, voice, level| {
        Change::Noise(Noise::V2 {
            on,
            ambient,
            voice,
            level,
        })
    };
    vec![
        one(
            noise_v1(true, 2, false, 0),
            &[0x68, 0x02, 0x11, 2, 2, 1, 0, 0],
        ),
        one(
            noise_v1(true, 0, true, 10),
            &[0x68, 0x02, 0x11, 2, 0, 1, 1, 10],
        ),
        one(
            noise_v1(true, 1, false, 0),
            &[0x68, 0x02, 0x11, 2, 1, 1, 0, 0],
        ),
        one(
            noise_v1(false, 0, false, 0),
            &[0x68, 0x02, 0x00, 2, 0, 1, 0, 0],
        ),
        one(v2(true, false, false, 20), &[0x68, 0x17, 0x01, 1, 0, 0, 20]),
        one(v2(true, true, true, 12), &[0x68, 0x17, 0x01, 1, 1, 1, 12]),
        one(v2(false, true, false, 20), &[0x68, 0x17, 0x01, 0, 1, 0, 20]),
    ]
}

fn sound_changes() -> Vec<(Change, Table, Vec<u8>)> {
    let one = |change, payload: &[u8]| (change, Table::One, payload.to_vec());
    let six = [0x14, 0x0b, 0x0a, 0x0d, 0x09, 0x0c];
    vec![
        one(Change::EqPreset(V1, 0x16), &[0x58, 0x01, 0x16, 0x00]),
        one(Change::EqPreset(V2, 0x16), &[0x58, 0x00, 0x16, 0x00]),
        one(
            eq_values(&six),
            &[0x58, 0x00, 0xa0, 6, 0x14, 0x0b, 0x0a, 0x0d, 0x09, 0x0c],
        ),
        one(
            eq_values(&[6; 10]),
            &[0x58, 0x00, 0xa0, 10, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6],
        ),
        one(Change::Upscaling(V1, true), &[0xe8, 0x02, 0x00, 0x01]),
        one(Change::Upscaling(V1, false), &[0xe8, 0x02, 0x00, 0x00]),
        one(Change::Upscaling(V2, true), &[0xe8, 0x01, 0x01]),
        one(Change::Upscaling(V2, false), &[0xe8, 0x01, 0x00]),
    ]
}

fn system_changes() -> Vec<(Change, Table, Vec<u8>)> {
    let one = |change, payload: &[u8]| (change, Table::One, payload.to_vec());
    let tuning = Change::SpeakToChatTuning {
        sensitivity: 1,
        timeout: 2,
    };
    vec![
        one(
            Change::AutoPowerOff(V1, 0x11),
            &[0xf8, 0x04, 0x01, 0x11, 0x00],
        ),
        one(
            Change::AutoPowerOff(V1, 0x10),
            &[0xf8, 0x04, 0x01, 0x10, 0x00],
        ),
        one(
            Change::AutoPowerOff(V1, 0x01),
            &[0xf8, 0x04, 0x01, 0x01, 0x01],
        ),
        one(Change::AutoPowerOff(V2, 0x11), &[0x28, 0x05, 0x11, 0x00]),
        one(Change::AutoPowerOff(V2, 0x10), &[0x28, 0x05, 0x10, 0x00]),
        one(switch(V1, 0xd2, true), &[0xd8, 0xd2, 0x01, 0x01]),
        one(switch(V1, 0xd2, false), &[0xd8, 0xd2, 0x01, 0x00]),
        one(switch(V2, 0xd1, true), &[0xd8, 0xd1, 0x00, 0x00]),
        one(switch(V2, 0xd1, false), &[0xd8, 0xd1, 0x00, 0x01]),
        one(Change::SpeakToChat(true), &[0xf8, 0x0c, 0x00, 0x01]),
        one(Change::SpeakToChat(false), &[0xf8, 0x0c, 0x01, 0x01]),
        one(tuning, &[0xfc, 0x0c, 0x01, 0x02]),
        one(Change::PauseWhenTakenOff(true), &[0xf8, 0x01, 0x00]),
        one(Change::PauseWhenTakenOff(false), &[0xf8, 0x01, 0x01]),
    ]
}

fn voice_changes() -> Vec<(Change, Table, Vec<u8>)> {
    let two = |change, payload: &[u8]| (change, Table::Two, payload.to_vec());
    vec![
        two(Change::VoiceGuidance(V1, true), &[0x48, 0x01, 0x01, 0x01]),
        two(Change::VoiceGuidance(V1, false), &[0x48, 0x01, 0x01, 0x00]),
        two(Change::VoiceGuidance(V2, true), &[0x48, 0x01, 0x00]),
        two(Change::VoiceGuidance(V2, false), &[0x48, 0x01, 0x01]),
        two(Change::VoiceGuidanceVolume(2), &[0x48, 0x20, 0x02, 0x00]),
        two(Change::VoiceGuidanceVolume(-2), &[0x48, 0x20, 0xfe, 0x00]),
    ]
}

fn changes() -> Vec<(Change, Table, Vec<u8>)> {
    let groups = [
        noise_changes(),
        sound_changes(),
        system_changes(),
        voice_changes(),
    ];
    groups.into_iter().flatten().collect()
}

#[test]
fn the_handshake_and_acks_are_the_captured_bytes() {
    let handshake = [0x3e, 0x0c, 0x00, 0, 0, 0, 2, 0x00, 0x00, 0x0e, 0x3c];
    assert_eq!(ask_frame(0, Query::ProtocolInfo), handshake);
    for seq in [0, 1] {
        let ack = Request::Acknowledge { seq }
            .frame()
            .expect("an ACK is sent");
        assert_eq!(ack, frame::encoded(Kind::Ack, seq, &[]));
        assert!(!forbidden::frame_never_sent(&ack));
    }
}

#[test]
fn the_whole_frames_a_source_shows_are_made_byte_for_byte() {
    let codec = [0x3e, 0x0c, 0x01, 0, 0, 0, 2, 0x12, 0x02, 0x23, 0x3c];
    assert_eq!(ask_frame(1, Query::Codec(V2)), codec);
    let upscaling = [0x3e, 0x0c, 0x00, 0, 0, 0, 3, 0xe8, 0x01, 0x01, 0xf9, 0x3c];
    assert_eq!(set_frame(0, Change::Upscaling(V2, true)), upscaling);
    let bass_boost = [
        0x3e, 0x0c, 0x01, 0, 0, 0, 4, 0x58, 0x00, 0x16, 0x00, 0x7f, 0x3c,
    ];
    assert_eq!(set_frame(1, Change::EqPreset(V2, 0x16)), bass_boost);
}

#[test]
fn every_question_is_framed_with_the_bytes_of_the_spec_and_is_sendable() {
    for (query, table, payload) in queries().into_iter().chain(v2_battery_queries()) {
        assert_eq!(query.payload(), (table, payload.clone()), "{query:?}");
        let bytes = ask_frame(1, query);
        assert_eq!(
            bytes,
            frame::encoded(Kind::Data(table), 1, &payload),
            "{query:?}"
        );
        assert!(!forbidden::frame_never_sent(&bytes), "{query:?}");
    }
}

#[test]
fn every_set_is_framed_with_the_bytes_of_the_spec_and_is_sendable() {
    for (change, table, payload) in changes() {
        assert_eq!(change.payload(), (table, payload.clone()), "{change:?}");
        let bytes = set_frame(0, change);
        assert_eq!(
            bytes,
            frame::encoded(Kind::Data(table), 0, &payload),
            "{change:?}"
        );
        assert!(!forbidden::frame_never_sent(&bytes), "{change:?}");
    }
}

#[test]
fn a_command_passes_the_list_of_the_generation_that_builds_it_and_not_the_other() {
    for (query, ..) in queries().into_iter().chain(v2_battery_queries()) {
        for generation in [V1, V2] {
            let passes = framed(generation, 0, Command::Ask(query)).is_ok();
            let built = askers(query).contains(&generation);
            assert_eq!(passes, built, "{query:?} on {generation:?}");
        }
    }
    for (change, ..) in changes() {
        for generation in [V1, V2] {
            let passes = framed(generation, 0, Command::Set(change)).is_ok();
            let built = setter(change) == generation;
            assert_eq!(passes, built, "{change:?} on {generation:?}");
        }
    }
}

#[test]
fn every_set_is_read_back_with_the_question_of_the_same_setting() {
    let asked = [
        (noise_v1(true, 2, false, 0), Query::Noise(V1)),
        (Change::EqPreset(V1, 0), Query::Eq(V1)),
        (Change::EqPreset(V2, 0), Query::Eq(V2)),
        (eq_values(&[10; 6]), Query::Eq(V2)),
        (Change::Upscaling(V1, true), Query::Upscaling(V1)),
        (Change::Upscaling(V2, true), Query::Upscaling(V2)),
        (Change::AutoPowerOff(V1, 0x11), Query::AutoPowerOff(V1)),
        (Change::AutoPowerOff(V2, 0x11), Query::AutoPowerOff(V2)),
        (switch(V2, 0xd3, true), Query::Switch(slot(0xd3))),
        (Change::VoiceGuidance(V2, true), Query::VoiceGuidance(V2)),
        (Change::VoiceGuidanceVolume(1), Query::VoiceGuidanceVolume),
        (Change::SpeakToChat(true), Query::SpeakToChat),
        (Change::PauseWhenTakenOff(true), Query::PauseWhenTakenOff),
    ];
    for (change, query) in asked {
        assert_eq!(change.read_back(), query, "{change:?}");
    }
    let v2 = Change::Noise(Noise::V2 {
        on: true,
        ambient: false,
        voice: false,
        level: 1,
    });
    assert_eq!(v2.read_back(), Query::Noise(V2));
    let tuning = Change::SpeakToChatTuning {
        sensitivity: 0,
        timeout: 0,
    };
    assert_eq!(tuning.read_back(), Query::SpeakToChatTuning);
}

#[test]
fn equalizer_values_hold_ten_at_most() {
    assert!(EqValues::of(&[0; 11]).is_none());
    let six = EqValues::of(&[1, 2, 3, 4, 5, 6]).expect("six values");
    assert_eq!(six.steps(), [1, 2, 3, 4, 5, 6]);
}
