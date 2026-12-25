use serde_json::json;
use tokio::time::Instant;
use tokio::time::advance;

use super::*;
use crate::earphones::sets::ACK_WITHIN;

fn fsns(numbered: &[Numbered]) -> Vec<u8> {
    numbered.iter().map(|numbered| numbered.fsn).collect()
}

#[test]
fn the_fsn_counts_up_with_every_frame_and_starts_at_one_on_every_link() {
    let mut earphones = Earphones::of_product("nothing-ear");
    let first = send_owed(&mut earphones);
    assert_eq!(fsns(&first), [1, 2]);
    assert_eq!(
        Earphones::framed(first[0]),
        Ok(bytes(captures::ASK_DEVICE_INFO))
    );
    assert_ne!(
        Earphones::framed(first[1]),
        Ok(bytes(captures::ASK_BATTERY))
    );
    hear(&mut earphones, captures::EAR3_BATTERY_ALL);
    hear(&mut earphones, captures::NOISE_HIGH);
    assert_eq!(fsns(&send_owed(&mut earphones)), [3, 4, 5]);
    let off = Numbered {
        fsn: 6,
        request: Request::Set(Setting::Noise(NoiseMode::Off)),
    };
    assert_eq!(
        take(&mut earphones, "noise", &json!("off")),
        Ok(Taken::Write(off))
    );
    earphones.sent(off);
    assert_eq!(fsns(&earphones.to_ask()), [7]);
    earphones.forget_the_link();
    earphones.set_link(Link::Trying { retries_made: 0 });
    assert_eq!(fsns(&earphones.to_ask()), [1, 2]);
}

#[test]
fn a_set_made_while_another_awaits_its_ack_is_held_and_goes_out_when_the_ack_comes() {
    let mut earphones = ready("nothing-cmf-buds-2-plus");
    let first = write(&mut earphones, "low_latency", &json!(true));
    for (word, value) in [
        ("in_ear", json!(false)),
        ("eq", json!("rock")),
        ("in_ear", json!(true)),
    ] {
        assert_eq!(take(&mut earphones, word, &value), Ok(Taken::Held));
    }
    assert_eq!(owed(&earphones), [Request::Ask(Query::LowLatency)]);
    send_owed(&mut earphones);
    hear(&mut earphones, captures::LATENCY_ON);
    hear_built(&mut earphones, 0x7040, first.fsn + 1, &[]);
    hear_built(&mut earphones, 0x700f, first.fsn, &[]);
    hear_built(&mut earphones, 0xf040, first.fsn, &[]);
    assert!(earphones.to_ask().is_empty());
    hear_built(&mut earphones, 0x7040, first.fsn, &[]);
    let rock = Request::Set(Setting::Preset(Preset::Rock));
    assert_eq!(owed(&earphones), [rock]);
    let second = send_owed(&mut earphones);
    assert_eq!(owed(&earphones), [Request::Ask(Query::Preset)]);
    hear_built(&mut earphones, 0x701d, second[0].fsn, &[]);
    let in_ear = Request::Set(Setting::InEar(true));
    assert_eq!(owed(&earphones), [in_ear, Request::Ask(Query::Preset)]);
    let third = send_owed(&mut earphones);
    assert_eq!(owed(&earphones), [Request::Ask(Query::InEar)]);
    hear_built(&mut earphones, 0x7004, third[0].fsn, &[]);
    assert_eq!(owed(&earphones), [Request::Ask(Query::InEar)]);
    assert_eq!(earphones.wake_at(), None);
}

#[test]
fn an_ack_with_a_result_code_still_ends_the_wait() {
    let mut earphones = ready("nothing-cmf-buds-2");
    let noise = write(&mut earphones, "noise", &json!("off"));
    assert_eq!(
        take(&mut earphones, "low_latency", &json!(true)),
        Ok(Taken::Held)
    );
    let ack = frame::encoded(0x700f, noise.fsn, &[]);
    let mut ack = frame::the_one_frame_in(&ack).expect("a whole frame");
    ack.control |= 0x0003;
    earphones.received(&ack);
    let latency = Request::Set(Setting::LowLatency(true));
    assert_eq!(owed(&earphones).first(), Some(&latency));
}

#[tokio::test(start_paused = true)]
async fn a_set_whose_ack_never_comes_is_given_up_in_time_and_the_next_goes_out() {
    let mut earphones = ready("nothing-cmf-buds-2");
    let written = Instant::now();
    write(&mut earphones, "noise", &json!("off"));
    send_owed(&mut earphones);
    assert_eq!(
        take(&mut earphones, "low_latency", &json!(true)),
        Ok(Taken::Held)
    );
    assert_eq!(earphones.wake_at(), Some(written + ACK_WITHIN));
    advance(ACK_WITHIN / 2).await;
    earphones.woke(Instant::now());
    assert!(earphones.to_ask().is_empty());
    assert_eq!(earphones.wake_at(), Some(written + ACK_WITHIN));
    advance(ACK_WITHIN / 2).await;
    earphones.woke(Instant::now());
    assert_eq!(owed(&earphones), [Request::Set(Setting::LowLatency(true))]);
    let written_again = Instant::now();
    send_owed(&mut earphones);
    assert_eq!(earphones.wake_at(), Some(written_again + ACK_WITHIN));
    advance(ACK_WITHIN).await;
    earphones.woke(Instant::now());
    assert_eq!(earphones.wake_at(), None);
    assert_eq!(earphones.link(), Link::Ready);
    assert_eq!(owed(&earphones), [Request::Ask(Query::LowLatency)]);
}

#[test]
fn a_write_that_took_nothing_and_a_lost_link_drop_the_sets_held() {
    for lost in [false, true] {
        let mut earphones = ready("nothing-cmf-buds-2");
        let noise = write(&mut earphones, "noise", &json!("off"));
        assert_eq!(
            take(&mut earphones, "low_latency", &json!(true)),
            Ok(Taken::Held)
        );
        if lost {
            earphones.link_lost(Instant::now());
            earphones.set_link(Link::Ready);
        } else {
            earphones.ask_no_more();
        }
        hear_built(&mut earphones, 0x700f, noise.fsn, &[]);
        let asks_alone = owed(&earphones)
            .iter()
            .all(|request| matches!(request, Request::Ask(_)));
        assert!(asks_alone, "{lost}");
    }
}

#[test]
fn a_bass_level_set_behind_a_bass_switch_keeps_the_switch_being_set() {
    let mut earphones = ready("nothing-cmf-buds-2a");
    let step = |index| BassStep::of_index(index).expect("a step");
    let off = write(&mut earphones, "bass", &json!(false));
    let switched = Setting::Bass {
        on: false,
        step: step(2),
    };
    assert_eq!(off.request, Request::Set(switched));
    assert_eq!(
        take(&mut earphones, "bass_level", &json!(4)),
        Ok(Taken::Held)
    );
    assert_eq!(take(&mut earphones, "bass", &json!(true)), Ok(Taken::Held));
    hear_built(&mut earphones, 0x7051, off.fsn, &[]);
    let deeper = Setting::Bass {
        on: false,
        step: step(4),
    };
    assert_eq!(owed(&earphones).first(), Some(&Request::Set(deeper)));
    let level = send_owed(&mut earphones);
    hear_built(&mut earphones, 0x7051, level[0].fsn, &[]);
    let on = Setting::Bass {
        on: true,
        step: step(4),
    };
    assert_eq!(owed(&earphones).first(), Some(&Request::Set(on)));
}
