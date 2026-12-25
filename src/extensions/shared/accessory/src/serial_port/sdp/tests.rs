use super::*;

const FIRST_REQUEST: [u8; 21] = [
    0x06, 0x00, 0x00, 0x00, 0x10, 0x35, 0x03, 0x19, 0x11, 0x01, 0xff, 0xff, 0x35, 0x06, 0x09, 0x00,
    0x01, 0x09, 0x00, 0x04, 0x00,
];
const SERIAL_PORT_ON_5: [u8; 37] = [
    0x07, 0x00, 0x00, 0x00, 0x20, 0x00, 0x1d, 0x35, 0x1b, 0x35, 0x19, 0x09, 0x00, 0x01, 0x35, 0x03,
    0x19, 0x11, 0x01, 0x09, 0x00, 0x04, 0x35, 0x0c, 0x35, 0x03, 0x19, 0x01, 0x00, 0x35, 0x05, 0x19,
    0x00, 0x03, 0x08, 0x05, 0x00,
];
const LISTS_START: usize = 7;
const LISTS_END: usize = 36;
const SPLIT_AFTER: usize = 10;
const STATE: [u8; 2] = [0xab, 0xcd];
const NO_STATE: [u8; 0] = [];
const NO_RECORDS: [u8; 2] = [0x35, 0x00];
const INVALID_SYNTAX: [u8; 7] = [0x01, 0x00, 0x00, 0x00, 0x02, 0x00, 0x03];
const FILLING_BYTES: usize = 1024;

fn framed(kind: u8, transaction: u16, parameters: &[u8]) -> Vec<u8> {
    let length = u16::try_from(parameters.len()).expect("short parameters");
    let mut answer = vec![kind];
    answer.extend(transaction.to_be_bytes());
    answer.extend(length.to_be_bytes());
    answer.extend_from_slice(parameters);
    answer
}

fn found(transaction: u16, lists: &[u8], state: &[u8]) -> Vec<u8> {
    let count = u16::try_from(lists.len()).expect("short lists");
    let state_bytes = u8::try_from(state.len()).expect("a short state");
    let mut parameters = count.to_be_bytes().to_vec();
    parameters.extend_from_slice(lists);
    parameters.push(state_bytes);
    parameters.extend_from_slice(state);
    framed(ATTRIBUTES_FOUND, transaction, &parameters)
}

fn lists() -> Vec<u8> {
    SERIAL_PORT_ON_5[LISTS_START..LISTS_END].to_vec()
}

#[test]
fn the_first_request_asks_for_the_classes_and_protocols_of_serial_port_records() {
    assert_eq!(Lookup::default().request(), FIRST_REQUEST);
}

#[test]
fn a_whole_answer_gives_the_channel() {
    let mut lookup = Lookup::default();
    assert_eq!(lookup.answered(&SERIAL_PORT_ON_5), Ok(Step::Channel(5)));
    assert_eq!(found(0, &lists(), &NO_STATE), SERIAL_PORT_ON_5);
}

#[test]
fn an_answer_that_goes_on_is_asked_for_again_with_its_state_and_joined() {
    let lists = lists();
    let (start, end) = lists.split_at(SPLIT_AFTER);
    let mut lookup = Lookup::default();
    let first = found(0, start, &STATE);
    assert_eq!(lookup.answered(&first), Ok(Step::AskAgain));
    let again = lookup.request();
    assert_eq!(again[..HEADER_BYTES], [0x06, 0x00, 0x01, 0x00, 0x12]);
    assert_eq!(again[HEADER_BYTES..20], FIRST_REQUEST[HEADER_BYTES..20]);
    assert_eq!(again[20..], [0x02, 0xab, 0xcd]);
    let second = found(1, end, &NO_STATE);
    assert_eq!(lookup.answered(&second), Ok(Step::Channel(5)));
}

#[test]
fn an_answer_with_no_serial_port_record_says_so() {
    let mut lookup = Lookup::default();
    let none = found(0, &NO_RECORDS, &NO_STATE);
    assert_eq!(lookup.answered(&none), Err(Unusable::NoSerialPort));
    let mut lookup = Lookup::default();
    let empty = found(0, &[], &NO_STATE);
    assert_eq!(lookup.answered(&empty), Err(Unusable::NoSerialPort));
}

#[test]
fn an_error_from_the_accessory_is_passed_on_with_its_code() {
    let mut lookup = Lookup::default();
    let refused = lookup.answered(&INVALID_SYNTAX);
    assert_eq!(refused, Err(Unusable::Refused(3)));
    assert_eq!(Unusable::Refused(3).to_string(), "is the error 0x0003");
    let no_code = framed(ERROR, 0, &[0x00]);
    assert_eq!(lookup.answered(&no_code), Err(Unusable::Malformed));
}

#[test]
fn an_answer_to_another_question_is_not_taken() {
    let mut lookup = Lookup::default();
    let late = found(7, &lists(), &NO_STATE);
    assert_eq!(lookup.answered(&late), Err(Unusable::NotTheAnswer));
    let other = framed(0x03, 0, &[0x00, 0x00]);
    assert_eq!(lookup.answered(&other), Err(Unusable::NotTheAnswer));
}

#[test]
fn an_answer_cut_short_anywhere_is_malformed_and_never_panics() {
    for kept in 0..SERIAL_PORT_ON_5.len() {
        let mut lookup = Lookup::default();
        let cut = lookup.answered(&SERIAL_PORT_ON_5[..kept]);
        assert_eq!(cut, Err(Unusable::Malformed), "{kept} bytes kept");
    }
}

#[test]
fn an_answer_with_any_byte_changed_never_panics() {
    for at in 0..SERIAL_PORT_ON_5.len() {
        for byte in 0..=u8::MAX {
            let mut changed = SERIAL_PORT_ON_5;
            changed[at] = byte;
            let step = Lookup::default().answered(&changed);
            assert_ne!(step, Ok(Step::Channel(0)));
        }
    }
}

#[test]
fn counts_that_run_past_the_answer_are_malformed() {
    let lists_past_the_end = framed(ATTRIBUTES_FOUND, 0, &[0x00, 0x09, 0x35, 0x00, 0x00]);
    let no_state_count = framed(ATTRIBUTES_FOUND, 0, &[0x00, 0x02, 0x35, 0x00]);
    let state_past_the_end = framed(ATTRIBUTES_FOUND, 0, &[0x00, 0x00, 0x03, 0xab, 0xcd]);
    let mut state_too_long = vec![0x00, 0x02, 0x35, 0x00, 0x11];
    state_too_long.extend([0xab; 17]);
    let state_too_long = framed(ATTRIBUTES_FOUND, 0, &state_too_long);
    let mut parameters_past_the_end = found(0, &lists(), &NO_STATE);
    parameters_past_the_end[4] += 1;
    let malformed = [
        lists_past_the_end,
        no_state_count,
        state_past_the_end,
        state_too_long,
        parameters_past_the_end,
    ];
    for answer in malformed {
        let step = Lookup::default().answered(&answer);
        assert_eq!(step, Err(Unusable::Malformed), "{answer:02x?}");
    }
}

#[test]
fn an_answer_that_goes_on_without_bringing_anything_ends_the_lookup() {
    let mut lookup = Lookup::default();
    let nothing = found(0, &[], &STATE);
    assert_eq!(lookup.answered(&nothing), Err(Unusable::Stalled));
}

#[test]
fn answers_that_never_end_are_given_up_once_they_are_too_long() {
    let mut lookup = Lookup::default();
    let filling = [0; FILLING_BYTES];
    for transaction in 0..4 {
        let more = found(transaction, &filling, &STATE);
        assert_eq!(lookup.answered(&more), Ok(Step::AskAgain));
    }
    let too_much = found(4, &[0], &STATE);
    assert_eq!(lookup.answered(&too_much), Err(Unusable::TooLong));
}
