use super::*;
use crate::captures::bytes;

const QUESTIONS: [(Question, &str); 15] = [
    (Question::Version, "00 01 01 00"),
    (Question::Product, "00 03 01 00"),
    (Question::Notifications, "09 02 02 05 01 00 05 02 37"),
    (Question::Battery, "02 02 01 00"),
    (Question::Firmware, "00 05 01 00"),
    (Question::Mode, "1f 03 01 00"),
    (Question::Modes, "1f 01 05 00"),
    (Question::Cnc, "01 05 01 00"),
    (Question::Anr, "01 06 01 00"),
    (Question::Eq, "01 07 01 00"),
    (Question::Multipoint, "01 0a 01 00"),
    (Question::SelfVoice, "01 0b 01 00"),
    (Question::AutoOff, "01 04 01 00"),
    (Question::Shortcut, "01 09 01 00"),
    (Question::Prompts, "01 03 01 00"),
];

fn sets() -> [(Request, &'static str); 12] {
    let (band, on) = (Band::Treble, true);
    [
        (Request::SwitchMode(2), "1f 03 05 02 02 00"),
        (Request::Cnc { step: 4, on }, "01 05 02 02 04 01"),
        (Request::Cnc { step: 4, on: false }, "01 05 02 02 04 00"),
        (Request::Anr(3), "01 06 02 01 03"),
        (Request::Eq { band, value: 1 }, "01 07 02 02 01 02"),
        (
            Request::Eq {
                band: Band::Mid,
                value: -2,
            },
            "01 07 02 02 fe 01",
        ),
        (Request::Multipoint(false), "01 0a 02 01 00"),
        (Request::SelfVoice(3), "01 0b 02 02 01 03"),
        (Request::AutoOff(180), "01 04 02 01 b4"),
        (
            Request::Shortcut {
                button: 0x80,
                event: 5,
                action: 7,
            },
            "01 09 02 03 80 05 07",
        ),
        (Request::Prompts { on, language: 5 }, "01 03 02 01 25"),
        (
            Request::Prompts {
                on: false,
                language: 1,
            },
            "01 03 02 01 01",
        ),
    ]
}

#[test]
fn every_question_is_written_with_the_bytes_the_sources_show() {
    for (question, hex) in QUESTIONS {
        assert_eq!(
            Request::Ask(question).frame(),
            Ok(bytes(hex)),
            "{question:?}"
        );
    }
}

#[test]
fn every_set_is_written_with_the_bytes_the_sources_show() {
    for (request, hex) in sets() {
        assert_eq!(request.frame(), Ok(bytes(hex)), "{request:?}");
    }
}

#[test]
fn every_frame_built_here_passes_the_never_send_check() {
    let questions = QUESTIONS
        .into_iter()
        .map(|(question, _)| Request::Ask(question));
    let sets = sets().into_iter().map(|(request, _)| request);
    for request in questions.chain(sets) {
        let frame = request.frame().expect("a frame that may be sent");
        assert!(!allowed::frame_never_sent(&frame), "{request:?}");
    }
}

#[test]
fn a_question_is_answered_by_a_status_or_an_error_at_its_address() {
    let at = |address: Address, operator: Operator| Frame {
        address,
        operator,
        payload: Vec::new(),
    };
    let battery = Question::Battery;
    assert!(battery.answered_by(&at(Address::BATTERY, Operator::Status)));
    assert!(battery.answered_by(&at(Address::BATTERY, Operator::Error)));
    assert!(!battery.answered_by(&at(Address::BATTERY, Operator::Processing)));
    assert!(!battery.answered_by(&at(Address::FIRMWARE, Operator::Status)));
}

#[test]
fn the_mode_table_is_answered_by_its_result_not_by_the_frames_before_it() {
    let frames = crate::captures::frames_in(crate::captures::QC45_MODE_TABLE);
    let (last, before) = frames.split_last().expect("some frames");
    for frame in before {
        assert!(!Question::Modes.answered_by(frame), "{frame:?}");
    }
    assert!(Question::Modes.answered_by(last));
}
