use tokio::time;
use tokio::time::Instant;

use super::*;
use crate::headphones::wire::ACK_WITHIN;
use crate::headphones::wire::RESENDS_AT_MOST;

const FIRST: Request = Request::Command {
    seq: 0,
    generation: Generation::V1,
    command: Command::Ask(Query::ProtocolInfo),
};

async fn wake(headphones: &mut Headphones) {
    time::advance(ACK_WITHIN).await;
    headphones.woke(Instant::now());
}

async fn give_up(headphones: &mut Headphones) {
    for _ in 0..RESENDS_AT_MOST {
        wake(headphones).await;
        write(headphones);
    }
    wake(headphones).await;
}

#[tokio::test(start_paused = true)]
async fn a_first_question_nobody_answers_is_asked_again_then_the_link_is_tried_again() {
    let mut headphones = connecting(XM3, SERVICE_V1);
    assert_eq!(headphones.wake_at(), None);
    assert_eq!(write(&mut headphones), [FIRST]);
    for _ in 0..RESENDS_AT_MOST {
        assert_eq!(headphones.wake_at(), Some(Instant::now() + ACK_WITHIN));
        wake(&mut headphones).await;
        assert_eq!(write(&mut headphones), [FIRST]);
        assert_eq!(headphones.to_ask(), []);
    }
    let given_up_at = Instant::now() + ACK_WITHIN;
    wake(&mut headphones).await;
    assert_eq!(headphones.wake_at(), None);
    assert_eq!(headphones.to_ask(), []);
    assert_eq!(headphones.view()["link"], "connecting");
    let Link::Waiting {
        retries_made,
        retry_at,
    } = headphones.link()
    else {
        panic!("{:?}", headphones.link());
    };
    assert_eq!(retries_made, 0);
    assert!(retry_at > given_up_at);
    assert!(headphones.begin_retry_if_due(retry_at));
    assert_eq!(headphones.to_ask(), [FIRST]);
}

#[tokio::test(start_paused = true)]
async fn a_handshake_given_up_on_the_last_retry_fails_the_link() {
    let mut headphones = connecting(XM3, SERVICE_V1);
    headphones.set_link(Link::Trying { retries_made: 3 });
    write(&mut headphones);
    give_up(&mut headphones).await;
    assert_eq!(headphones.view()["link"], "failed");
    assert_eq!(headphones.wake_at(), None);
    assert_eq!(headphones.to_ask(), []);
}

#[tokio::test(start_paused = true)]
async fn the_support_functions_nobody_answers_end_the_link_and_a_lost_ack_alone_does_not() {
    let mut headphones = connecting("", SERVICE_V1);
    write(&mut headphones);
    headphones.received(&frame_in(XM3_PROTOCOL_FRAME));
    give_up(&mut headphones).await;
    assert_eq!(headphones.link(), Link::Trying { retries_made: 0 });
    let functions = Request::Command {
        seq: 0,
        generation: Generation::V1,
        command: Command::Ask(Query::Functions(Table::One)),
    };
    assert_eq!(write(&mut headphones).last(), Some(&functions));
    give_up(&mut headphones).await;
    assert!(matches!(headphones.link(), Link::Waiting { .. }));
    let mut headphones = connecting("", SERVICE_V1);
    write(&mut headphones);
    headphones.received(&frame_in(XM3_PROTOCOL_FRAME));
    acknowledge(&mut headphones);
    write(&mut headphones);
    headphones.received(&frame_in(XM3_FUNCTIONS_FRAME));
    give_up(&mut headphones).await;
    assert_eq!(headphones.link(), Link::Ready);
}

#[tokio::test(start_paused = true)]
async fn waking_before_the_time_changes_nothing() {
    let mut headphones = connecting(XM3, SERVICE_V1);
    write(&mut headphones);
    let at = headphones.wake_at();
    time::advance(ACK_WITHIN / 2).await;
    headphones.woke(Instant::now());
    assert_eq!(headphones.wake_at(), at);
    assert_eq!(headphones.to_ask(), []);
}

#[tokio::test(start_paused = true)]
async fn an_ack_ends_the_wait_also_after_the_command_was_sent_again() {
    let mut headphones = connecting(XM3, SERVICE_V1);
    write(&mut headphones);
    wake(&mut headphones).await;
    assert_eq!(write(&mut headphones), [FIRST]);
    headphones.received(&ack(1));
    assert_eq!(headphones.wake_at(), None);
    assert_eq!(headphones.wire.seq(), 1);
    headphones.received(&ack(1));
    assert_eq!(headphones.wire.seq(), 1);
    wake(&mut headphones).await;
    assert_eq!(headphones.to_ask(), []);
}

#[tokio::test(start_paused = true)]
async fn a_set_nobody_acknowledges_frees_the_slot_for_its_read_back_and_the_next_set() {
    let mut headphones = ready_xm3();
    let seq = headphones.wire.seq();
    let request = set(&mut headphones, "upscaling", &json!(false)).expect("a set it takes");
    headphones.sent(request);
    for _ in 0..RESENDS_AT_MOST {
        wake(&mut headphones).await;
        assert_eq!(write(&mut headphones), [request]);
        assert_eq!(take(&mut headphones, "noise", &json!("off")), Taken::Held);
        assert_eq!(headphones.to_ask(), []);
    }
    wake(&mut headphones).await;
    assert_eq!(headphones.wake_at(), None);
    assert_eq!(headphones.link(), Link::Ready);
    let held = write(&mut headphones);
    let off = (Table::One, vec![0x68, 0x02, 0, 2, 0, 1, 0, 0]);
    assert_eq!(held.len(), 1);
    assert_eq!(payload_of_set(held[0]), off);
    assert!(matches!(held[0], Request::Command { seq: held_seq, .. } if held_seq == seq));
    give_up(&mut headphones).await;
    let asked = |query| Request::Command {
        seq,
        generation: Generation::V1,
        command: Command::Ask(query),
    };
    assert_eq!(
        headphones.to_ask(),
        [asked(Query::Upscaling(Generation::V1))]
    );
    let free = take(&mut headphones, "noise", &json!("off"));
    assert!(matches!(free, Taken::Write(_)));
}

#[tokio::test(start_paused = true)]
async fn a_new_link_starts_with_seq_zero_and_nothing_awaited() {
    let mut headphones = ready_xm3();
    assert_eq!(headphones.wire.seq(), 1);
    let request = set(&mut headphones, "noise", &json!("off")).expect("a set it takes");
    headphones.sent(request);
    assert!(headphones.wake_at().is_some());
    headphones.forget_the_link();
    headphones.set_link(Link::Trying { retries_made: 0 });
    assert_eq!(headphones.wake_at(), None);
    assert_eq!(headphones.to_ask(), [FIRST]);
    wake(&mut headphones).await;
    assert_eq!(headphones.to_ask(), [FIRST]);
    assert_eq!(headphones.wake_at(), None);
}

#[tokio::test(start_paused = true)]
async fn nothing_wakes_once_the_link_gave_up_or_the_model_is_unsupported() {
    let mut headphones = connecting(XM3, SERVICE_V1);
    write(&mut headphones);
    headphones.ask_no_more();
    assert_eq!(headphones.wake_at(), None);
    let mut headphones = connecting(XM3, SERVICE_V1);
    write(&mut headphones);
    headphones.received(&data(Table::One, 0, XM5_PROTOCOL));
    assert_eq!(headphones.view()["link"], "unsupported");
    assert_eq!(headphones.wake_at(), None);
}
