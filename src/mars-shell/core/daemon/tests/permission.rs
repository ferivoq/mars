#![expect(
    clippy::unwrap_used,
    reason = "a test stops at the first value it didn't expect, at the line that met it"
)]
#![expect(
    clippy::used_underscore_binding,
    reason = "zbus's interface macro passes on the fake's arguments it ignores"
)]

pub mod common;

use std::collections::HashMap;
use std::future;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

use common::Bus;
use common::BusKind;
use mars_core_kit::util::bus_call::CallError;
use mars_core_kit::util::permission;
use zbus::Connection;
use zbus::connection::Builder;
use zbus::zvariant::OwnedValue;

const ACTION: &str = "org.freedesktop.timedate1.set-time";
const SOON: Duration = Duration::from_millis(100);
const AMPLE: Duration = Duration::from_secs(10);
const MAY_ASK_PASSWORD: u32 = 1;

type Subject = (String, HashMap<String, OwnedValue>);
type Verdict = (bool, bool, HashMap<String, String>);
type Heard = Arc<Mutex<Vec<String>>>;

#[derive(Clone, Copy)]
enum Person {
    Agrees,
    ClosesThePrompt,
    IsAway,
}

struct Authority {
    person: Person,
    heard: Heard,
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
impl Authority {
    #[expect(
        clippy::too_many_arguments,
        reason = "polkit's method takes these five"
    )]
    async fn check_authorization(
        &self,
        subject: Subject,
        action: String,
        _details: HashMap<String, String>,
        flags: u32,
        _cancellation_id: String,
    ) -> Verdict {
        let (kind, details) = subject;
        let name = <&str>::try_from(&details["name"]).unwrap();
        let asked = format!("{kind} {name} {action} {}", flags == MAY_ASK_PASSWORD);
        self.heard.lock().unwrap().push(asked);
        match self.person {
            Person::Agrees => (true, false, HashMap::new()),
            Person::ClosesThePrompt => (false, false, HashMap::new()),
            Person::IsAway => future::pending().await,
        }
    }

    fn cancel_check_authorization(&self, cancellation_id: &str) {
        let cancelled = format!("cancelled {cancellation_id}");
        self.heard.lock().unwrap().push(cancelled);
    }
}

struct Asked {
    core: Connection,
    answer: Result<(), CallError>,
    heard: Vec<String>,
}

async fn asked(person: Person, within: Duration) -> Asked {
    let bus = Bus::start(BusKind::System);
    let heard = Heard::default();
    let authority = Authority {
        person,
        heard: Arc::clone(&heard),
    };
    let _polkit = Builder::address(bus.address.as_str())
        .unwrap()
        .serve_at("/org/freedesktop/PolicyKit1/Authority", authority)
        .unwrap()
        .name("org.freedesktop.PolicyKit1")
        .unwrap()
        .build()
        .await
        .unwrap();
    let core = Builder::address(bus.address.as_str())
        .unwrap()
        .build()
        .await
        .unwrap();
    let answer = permission::granted(&core, ACTION, within).await;
    let heard = heard.lock().unwrap().clone();
    Asked {
        core,
        answer,
        heard,
    }
}

#[tokio::test]
async fn core_asks_once_for_itself_and_lets_polkit_ask_for_a_password() {
    let asked = asked(Person::Agrees, AMPLE).await;
    asked.answer.unwrap();
    let own_name = asked.core.unique_name().unwrap();
    assert_eq!(
        asked.heard,
        [format!("system-bus-name {own_name} {ACTION} true")]
    );
}

#[tokio::test]
async fn a_closed_prompt_is_a_refusal() {
    let asked = asked(Person::ClosesThePrompt, AMPLE).await;
    assert!(asked.answer.unwrap_err().is_denied());
}

#[tokio::test]
async fn a_prompt_nobody_answers_is_taken_away() {
    let asked = asked(Person::IsAway, SOON).await;
    assert!(matches!(asked.answer, Err(CallError::PasswordNotEntered)));
    assert_eq!(asked.heard.last().unwrap(), &format!("cancelled {ACTION}"));
}
