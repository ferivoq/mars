use std::path::PathBuf;

use serde_json::{Value, json};

use super::choices::{Choices, Setting};
use super::destinations::{Destination, Kind};
use super::device::{Look, State, Supply};
use super::ipp::Group;
use super::options_file;
use super::picture;
use super::requests;
use crate::mailbox::CmdError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Usb,
    Network,
    Added,
}

impl Way {
    fn name(self) -> &'static str {
        match self {
            Way::Usb => "usb",
            Way::Network => "network",
            Way::Added => "added",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Printer {
    pub(super) queue: String,
    label: String,
    way: Way,
    state: State,
    look: Look,
    supplies: Vec<Supply>,
    picture: Option<PathBuf>,
    pub(super) choices: Choices,
}

impl Printer {
    pub(super) fn unread(destination: &Destination) -> Printer {
        Printer {
            queue: destination.queue.clone(),
            label: destination.queue.replace('_', " "),
            way: match destination.kind {
                Kind::Added => Way::Added,
                Kind::Found => Way::Network,
            },
            state: State::Unread,
            look: Look::Plain,
            supplies: Vec::new(),
            picture: None,
            choices: Choices::default(),
        }
    }

    pub(super) fn is(&self, destination: &Destination) -> bool {
        self.queue == destination.queue && self.was_added() == (destination.kind == Kind::Added)
    }

    pub(super) async fn read(mut self) -> Printer {
        if self.ask().await.is_err() {
            self.state = State::NotAnswering;
        }
        self
    }

    async fn ask(&mut self) -> Result<(), CmdError> {
        let listed = options_file::options_of(&self.queue).await?;
        self.choices = Choices::of(&listed);
        let queue_uri = format!("ipp://localhost/printers/{}", self.queue);
        let queue = requests::printer_attributes(&queue_uri).await?;
        if let Some(label) = queue.text("printer-info").filter(|label| !label.is_empty()) {
            self.label = label.to_string();
        }
        let address = queue.text("device-uri").unwrap_or_default();
        if self.way == Way::Network && is_on_this_machine(address) {
            self.way = Way::Usb;
        }
        if answers_ipp(address) {
            let device = requests::printer_attributes(address).await?;
            self.note(&device).await;
            self.state = self.state.max(State::of_queue(&queue));
        } else {
            self.note(&queue).await;
        }
        Ok(())
    }

    async fn note(&mut self, attributes: &Group) {
        self.state = State::of(attributes);
        self.look = Look::of(attributes);
        self.supplies = Supply::all(attributes);
        self.picture = picture::of(&attributes.texts("printer-icons")).await;
    }

    pub(super) fn argument(&self, setting: Setting, value: &str) -> Option<String> {
        self.choices.of_setting(setting)?.argument(value)
    }

    pub(super) fn was_added(&self) -> bool {
        self.way == Way::Added
    }

    pub(super) fn told(&self) -> Value {
        let choice = |setting| {
            self.choices
                .of_setting(setting)
                .map(super::choices::Choice::told)
        };
        let supplies: Vec<Value> = self.supplies.iter().map(Supply::told).collect();
        json!({
            "id": self.queue,
            "name": self.label,
            "way": self.way.name(),
            "status": self.state.words(self.look.supply()),
            "attention": self.state.stops_printing(),
            "look": self.look.name(),
            "supply": self.look.supply(),
            "supplies": supplies,
            "picture": self.picture,
            "paper": choice(Setting::Paper),
            "sides": choice(Setting::Sides),
            "colour": choice(Setting::Colour),
        })
    }
}

fn answers_ipp(address: &str) -> bool {
    let is_ipp = address.starts_with("ipp://") || address.starts_with("ipps://");
    is_ipp && !address.contains("._tcp.")
}

fn is_on_this_machine(address: &str) -> bool {
    address
        .split_once("://")
        .is_some_and(|(_, rest)| rest.starts_with("localhost") || rest.starts_with("127.0.0.1"))
}
