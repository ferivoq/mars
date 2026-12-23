use std::cmp::Ordering;
use std::collections::HashMap;

use super::advert::{Advert, ProductKey, Scheme};
use super::catalogue::{Catalogue, ProductIndex, ServiceIndex};
use super::names::NameMatches;
use super::remembered::Remembered;
use super::samsung::PairTag;
use crate::modules::bluetooth::view::{AddressKind, Dev};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Advert(Scheme),
    Twin,
    Remembered,
    ModelNumber,
    Name,
}

impl Source {
    #[must_use]
    pub(crate) fn worth_remembering(self) -> bool {
        match self {
            Source::Advert(_) | Source::Twin => true,
            Source::Remembered | Source::ModelNumber | Source::Name => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Recognised {
    pub product: ProductIndex,
    pub source: Source,
}

const MOST_TWINS_KEPT: usize = 64;

#[derive(Default)]
pub(crate) struct Twins(HashMap<String, ProductIndex>);

impl Twins {
    fn keep(&mut self, path: &str, product: ProductIndex) {
        if self.0.len() >= MOST_TWINS_KEPT && !self.0.contains_key(path) {
            self.0.clear();
        }
        self.0.insert(path.to_string(), product);
    }

    fn product_of(&self, path: &str) -> Option<ProductIndex> {
        self.0.get(path).copied()
    }
}

pub(crate) struct Recogniser<'r> {
    pub catalogue: &'r Catalogue,
    pub remembered: &'r Remembered,
    pub names: &'r mut NameMatches,
    pub twins: &'r mut Twins,
}

impl Recogniser<'_> {
    pub(crate) fn recognise(&mut self, devices: &mut [Dev]) {
        for device in devices.iter_mut() {
            device.advert = self
                .known_advert(device)
                .or_else(|| device.heard.first().copied());
            device.product = self.own_product(device);
            device.service = self.own_service(device);
        }
        self.link_twins(devices);
        link_buds(devices);
        for device in devices.iter_mut() {
            let Some(recognised) = device.product else {
                continue;
            };
            if !device.named() {
                device
                    .name
                    .clone_from(&self.catalogue.product(recognised.product).name);
            }
        }
    }

    fn known_advert(&self, device: &Dev) -> Option<Advert> {
        device
            .heard
            .iter()
            .copied()
            .find(|advert| self.catalogue.by_key(advert.key).is_some())
    }

    fn own_product(&mut self, device: &Dev) -> Option<Recognised> {
        let found = |product, source| Some(Recognised { product, source });
        if let Some(advert) = device.advert
            && let Some(product) = self.catalogue.by_key(advert.key)
        {
            return found(product, Source::Advert(advert.key.scheme));
        }
        if let Some(product) = self
            .remembered
            .product_id(&device.address)
            .and_then(|id| self.catalogue.by_id(id))
        {
            return found(product, Source::Remembered);
        }
        if let Some(product) = self
            .twins
            .product_of(&device.path)
            .filter(|_| device.paired)
        {
            return found(product, Source::Twin);
        }
        if let Some(product) = device
            .model_number
            .and_then(|number| self.catalogue.by_model_number(number))
        {
            return found(product, Source::ModelNumber);
        }
        if !device.named() {
            return None;
        }
        let product = self.names.product_named(self.catalogue, &device.name)?;
        self.fits(product, device).then_some(())?;
        found(product, Source::Name)
    }

    fn own_service(&self, device: &Dev) -> Option<ServiceIndex> {
        if !device.paired {
            return None;
        }
        self.catalogue.service_among(&device.services)
    }

    fn fits(&self, product: ProductIndex, device: &Dev) -> bool {
        self.catalogue
            .product(product)
            .category
            .fits_icon(device.icon.as_deref())
    }

    fn link_twins(&mut self, devices: &mut [Dev]) {
        for (advert, product) in unpaired_adverts(devices) {
            if devices[advert].seeks_twin()
                && let Some(twin) = self.twin_of(devices, advert, product)
            {
                devices[twin].product = Some(Recognised {
                    product,
                    source: Source::Twin,
                });
                devices[twin].twin_of = Some(devices[advert].path.clone());
                devices[advert].pairs_through = Some(devices[twin].path.clone());
                self.twins.keep(&devices[twin].path, product);
                devices[advert].hidden = true;
                continue;
            }
            let twin_taken = devices
                .iter()
                .any(|device| device.twin_of.is_some() && device.is(product));
            devices[advert].hidden |= twin_taken || owned(devices, product);
        }
    }

    fn twin_of(&self, devices: &[Dev], advert: usize, product: ProductIndex) -> Option<usize> {
        let advertiser = &devices[advert];
        devices
            .iter()
            .enumerate()
            .filter(|(at, device)| *at != advert && !device.paired && device.named())
            .filter(|(_, device)| device.twin_of.is_none())
            .filter(|(_, device)| {
                device.address_kind == AddressKind::Public && self.fits(product, device)
            })
            .filter(|(_, device)| {
                device.is(product) || (advertiser.named() && device.name == advertiser.name)
            })
            .max_by(|(_, a), (_, b)| a.signal().total_cmp(&b.signal()))
            .map(|(at, _)| at)
    }
}

#[must_use]
pub(crate) fn owned(devices: &[Dev], product: ProductIndex) -> bool {
    devices
        .iter()
        .any(|device| device.paired && device.is(product))
}

fn unpaired_adverts(devices: &[Dev]) -> Vec<(usize, ProductIndex)> {
    let mut adverts: Vec<(usize, ProductIndex)> = devices
        .iter()
        .enumerate()
        .filter(|(_, device)| !device.paired)
        .filter_map(|(at, device)| match device.product {
            Some(Recognised {
                product,
                source: Source::Advert(_),
            }) => Some((at, product)),
            _ => None,
        })
        .collect();
    adverts.sort_by(|(a, _), (b, _)| devices[*b].signal().total_cmp(&devices[*a].signal()));
    adverts
}

fn link_buds(devices: &mut [Dev]) {
    let mut pairs: HashMap<(ProductKey, PairTag), Vec<usize>> = HashMap::new();
    for (at, device) in devices.iter().enumerate() {
        if let Some(advert) = device.advert
            && let Some(tag) = advert.pair
            && !device.paired
        {
            pairs.entry((advert.key, tag)).or_default().push(at);
        }
    }
    for ((_, tag), buds) in pairs {
        let kept = buds
            .iter()
            .copied()
            .max_by(|a, b| nearer_its_pair(tag, &devices[*a], &devices[*b]));
        let Some(kept) = kept else {
            continue;
        };
        for other in buds {
            if other != kept {
                devices[other].hidden = true;
                devices[other].pairs_through = Some(devices[kept].path.clone());
            }
        }
    }
}

fn nearer_its_pair(tag: PairTag, bud: &Dev, other: &Dev) -> Ordering {
    tag.ends(&bud.address)
        .cmp(&tag.ends(&other.address))
        .then(bud.in_pairing_mode().cmp(&other.in_pairing_mode()))
        .then(bud.signal().total_cmp(&other.signal()))
}
