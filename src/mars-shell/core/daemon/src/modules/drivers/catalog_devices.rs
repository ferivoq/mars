use std::cmp::Ordering;

use mars_driver_catalog::Device as CatalogDevice;
use mars_driver_catalog::Driver;
use mars_driver_catalog::Stock;

use super::attached::Attached;
use super::card::{Card, CardAction, Doing};
use super::catalog::{Entry, EntryKind};
use super::choice::{Action, Choice, PackageChange, Restart, Source};
use super::devices::{Device, Kind};
use super::facts::Facts;
use crate::util::fingerprint_readers::ReaderKind;

const BUILTIN: &str = "builtin";
const STANDARD_LABEL: &str = "Standard driver";
const BUILT_IN_LABEL: &str = "Built-in driver";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    Missing,
    Installed,
    Retired,
    StockInAnUpdate,
}

struct Offer<'facts> {
    entry: &'facts Entry,
    attached: &'facts Attached,
    standing: Standing,
}

impl<'facts> Offer<'facts> {
    fn of(facts: &'facts Facts, attached: &'facts Attached) -> Option<Offer<'facts>> {
        let entry = facts.catalog.entry_for(&attached.id)?;
        Some(Offer {
            standing: standing(facts, attached, &entry.driver)?,
            entry,
            attached,
        })
    }

    fn installed(&self) -> bool {
        matches!(self.standing, Standing::Installed | Standing::Retired)
    }

    fn retired(&self) -> bool {
        self.standing == Standing::Retired
    }

    fn label(&self) -> String {
        format!("{} driver", self.entry.driver.name)
    }

    fn install(&self, facts: &Facts) -> PackageChange {
        PackageChange::Install(missing(facts, &self.entry.driver.packages))
    }

    fn removal(&self, facts: &Facts) -> PackageChange {
        let stock = missing(facts, &self.entry.driver.replaces);
        if stock.is_empty() {
            let ours = self
                .entry
                .driver
                .packages
                .iter()
                .filter(|name| facts.installed.has(name))
                .cloned()
                .collect();
            return PackageChange::Remove(ours);
        }
        PackageChange::Install(stock)
    }

    fn builtin_in_use(&self) -> bool {
        match &self.entry.driver.stock {
            Stock::Module { stock, .. } => self.attached.is_bound_to(stock),
            Stock::Libfprint => false,
        }
    }

    fn offered_in_use(&self) -> bool {
        match &self.entry.driver.stock {
            Stock::Module { offered, .. } => self.attached.is_bound_to(offered),
            Stock::Libfprint => self.installed(),
        }
    }

    fn restart(&self, facts: &Facts) -> Restart {
        let Stock::Module { offered, .. } = &self.entry.driver.stock else {
            return Restart::None;
        };
        let newest_install = self
            .entry
            .driver
            .packages
            .iter()
            .filter_map(|name| facts.installed.package(name))
            .map(|package| package.installed_at)
            .max()
            .filter(|_| self.installed());
        Restart::of_module(
            newest_install,
            facts.machine.booted_at,
            self.attached.is_bound_to(offered),
        )
    }
}

#[must_use]
pub(super) fn devices(facts: &Facts) -> Vec<Device> {
    facts
        .attached
        .iter()
        .filter_map(|attached| Offer::of(facts, attached))
        .map(|offer| device(facts, &offer))
        .collect()
}

fn device(facts: &Facts, offer: &Offer<'_>) -> Device {
    let driver = &offer.entry.driver;
    Device {
        id: offer.attached.device_id.clone(),
        kind: group(offer.entry.kind),
        name: driver.name.clone(),
        module: module(offer),
        runs_the_desktop: false,
        lacks_firmware: false,
        waits_for_restart: false,
        card: Some(card(facts, offer)),
        choices: if offer.standing == Standing::StockInAnUpdate {
            Vec::new()
        } else {
            vec![builtin(facts, offer), offered(facts, offer)]
        },
    }
}

fn module(offer: &Offer<'_>) -> Option<String> {
    let driver = &offer.entry.driver;
    if offer.installed() && matches!(driver.stock, Stock::Libfprint) {
        return driver.packages.first().cloned();
    }
    match (&driver.stock, &offer.attached.id) {
        (Stock::Module { stock, offered }, CatalogDevice::Usb(_)) => [offered, stock]
            .into_iter()
            .find(|name| offer.attached.is_bound_to(name))
            .cloned(),
        _ => offer.attached.drivers.first().cloned(),
    }
}

fn card(facts: &Facts, offer: &Offer<'_>) -> Card {
    let own = offer.entry.driver.id.as_str();
    let part = match offer.entry.kind {
        EntryKind::Fingerprint => "reader",
        EntryKind::Camera => "camera",
    };
    let remove = |label: &str| CardAction::change(own, label);
    match (offer.standing, offer.restart(facts)) {
        (Standing::StockInAnUpdate, _) => Card::new(
            format!("The next system update adds support for this {part}."),
            vec![CardAction::plain(Doing::OpenStore, "Open the Store").primary()],
        ),
        (Standing::Missing, Restart::ToFinish) => Card::new(
            "The driver is removed. Restart to finish.",
            vec![CardAction::restart()],
        ),
        (Standing::Missing, _) => Card::new(
            missing_words(offer),
            vec![CardAction::change(own, "Install").primary()],
        ),
        (Standing::Installed | Standing::Retired, Restart::ToUse) => Card::new(
            format!("The driver is installed. Restart to use the {part}."),
            vec![remove("Remove"), CardAction::restart()],
        ),
        (Standing::Retired, _) => Card::new(
            format!(
                "Mars supports this {part} by itself now, so it no longer needs its own driver."
            ),
            vec![CardAction::change(BUILTIN, "Switch to the standard driver").primary()],
        ),
        (Standing::Installed, _) => Card::new(
            "The driver is installed.",
            match offer.entry.kind {
                EntryKind::Fingerprint => vec![
                    remove("Remove the driver"),
                    CardAction::plain(Doing::AddFingerprint, "Add a fingerprint").primary(),
                ],
                EntryKind::Camera => vec![remove("Remove the driver")],
            },
        ),
    }
}

fn missing_words(offer: &Offer<'_>) -> &'static str {
    match offer.entry.driver.stock {
        Stock::Libfprint => "Needs a driver before you can use it. No restart needed.",
        Stock::Module { .. } => "Needs a driver before you can use it.",
    }
}

fn builtin(facts: &Facts, offer: &Offer<'_>) -> Choice {
    let label = match offer.entry.kind {
        EntryKind::Fingerprint => STANDARD_LABEL,
        EntryKind::Camera => BUILT_IN_LABEL,
    };
    let installed = offer
        .entry
        .driver
        .replaces
        .iter()
        .all(|name| facts.installed.has(name));
    Choice {
        id: BUILTIN.into(),
        label: label.into(),
        in_use: offer.builtin_in_use(),
        installed,
        source: if offer.retired() {
            Source::PartOfMarsAgain
        } else {
            Source::PartOfMars
        },
        restart: Restart::None,
        action: offer.installed().then_some(Action::Use),
        unavailable: None,
        title: if offer.installed() {
            offer.label()
        } else {
            label.to_string()
        },
        change: offer.installed().then(|| offer.removal(facts)),
    }
}

fn offered(facts: &Facts, offer: &Offer<'_>) -> Choice {
    let label = offer.label();
    let installed = offer.installed();
    Choice {
        id: offer.entry.driver.id.clone(),
        in_use: offer.offered_in_use(),
        installed,
        source: if offer.retired() {
            Source::Offered
        } else {
            Source::Recommended
        },
        restart: offer.restart(facts),
        action: Some(if installed {
            Action::Remove
        } else {
            Action::Install
        }),
        unavailable: None,
        change: Some(if installed {
            offer.removal(facts)
        } else {
            offer.install(facts)
        }),
        title: label.clone(),
        label,
    }
}

fn standing(facts: &Facts, attached: &Attached, driver: &Driver) -> Option<Standing> {
    let stock = driver.stock_package();
    let stock_in_repo = stock_reached(driver, stock.and_then(|name| facts.repo.version(name)));
    let installed = driver.packages.iter().all(|name| facts.installed.has(name));
    if installed {
        return Some(if stock_in_repo {
            Standing::Retired
        } else {
            Standing::Installed
        });
    }
    if stock_covers(facts, attached, &driver.stock) {
        return None;
    }
    if stock_in_repo {
        let stock_here = stock
            .and_then(|name| facts.installed.package(name))
            .map(|package| package.version.as_str());
        return (!stock_reached(driver, stock_here)).then_some(Standing::StockInAnUpdate);
    }
    missing(facts, &driver.packages)
        .iter()
        .all(|name| facts.repo.has(name))
        .then_some(Standing::Missing)
}

fn stock_covers(facts: &Facts, attached: &Attached, stock: &Stock) -> bool {
    match (stock, &attached.id) {
        (Stock::Libfprint, CatalogDevice::Usb(usb)) => {
            facts.known_readers.kind_of(*usb) == ReaderKind::Supported
        }
        (Stock::Libfprint, CatalogDevice::Pci(_) | CatalogDevice::Acpi(_)) => false,
        (Stock::Module { stock, .. }, _) => attached.is_bound_to(stock),
    }
}

fn stock_reached(driver: &Driver, stock_version: Option<&str>) -> bool {
    let (Some(from), Some(version)) = (driver.stock_from.as_deref(), stock_version) else {
        return false;
    };
    mars_pacman::vercmp(version, from) != Ordering::Less
}

fn missing(facts: &Facts, names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|name| !facts.installed.has(name))
        .cloned()
        .collect()
}

fn group(kind: EntryKind) -> Kind {
    match kind {
        EntryKind::Fingerprint => Kind::Fingerprint,
        EntryKind::Camera => Kind::Camera,
    }
}
