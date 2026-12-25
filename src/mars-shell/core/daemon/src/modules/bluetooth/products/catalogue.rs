use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::Context;
use serde::Deserialize;

use super::advert::{ProductKey, Scheme};
use super::colours::{Art, ColourIndex, ColourLine, Colours, product_and_colour};
use super::model_number::{ModelNumber, Registry};

const NAME_SCHEME: &str = "name";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Category {
    Earbuds,
    Headphones,
    Neckband,
    OpenEar,
    Speaker,
    Watch,
    Band,
    Tracker,
    Controller,
    Keyboard,
    Mouse,
    HearingAids,
    Headset,
    Audio,
    Soundbar,
    Speakerphone,
    Car,
    Ring,
    Trackpad,
    Stylus,
    Phone,
    Tablet,
    Computer,
    Display,
    Printer,
    Camera,
    #[serde(other)]
    Other,
}

impl Category {
    #[must_use]
    pub(crate) fn kind(self) -> &'static str {
        match self {
            Category::Earbuds => "Earbuds",
            Category::Headphones => "Headphones",
            Category::Neckband => "Neckband",
            Category::OpenEar => "Open-Ear Headphones",
            Category::Speaker => "Speaker",
            Category::Watch => "Watch",
            Category::Band => "Fitness Band",
            Category::Tracker => "Tracker",
            Category::Controller => "Game Controller",
            Category::Keyboard => "Keyboard",
            Category::Mouse => "Mouse",
            Category::HearingAids => "Hearing Aids",
            Category::Headset => "Headset",
            Category::Audio => "Audio Device",
            Category::Soundbar => "Soundbar",
            Category::Speakerphone => "Speakerphone",
            Category::Car => "Car",
            Category::Ring => "Smart Ring",
            Category::Trackpad => "Trackpad",
            Category::Stylus => "Stylus",
            Category::Phone => "Phone",
            Category::Tablet => "Tablet",
            Category::Computer => "Computer",
            Category::Display => "Display",
            Category::Printer => "Printer",
            Category::Camera => "Camera",
            Category::Other => "Bluetooth Device",
        }
    }

    #[must_use]
    pub(crate) fn shape(self) -> &'static str {
        match self {
            Category::Earbuds => "earbuds",
            Category::Headphones => "headphones",
            Category::Neckband => "neckband",
            Category::OpenEar => "open-ear",
            Category::Speaker => "speaker",
            Category::Watch => "watch",
            Category::Band => "band",
            Category::Tracker => "tracker",
            Category::Controller => "controller",
            Category::Keyboard => "keyboard",
            Category::Mouse => "mouse",
            Category::HearingAids => "hearing-aids",
            Category::Headset => "headset",
            Category::Audio => "audio",
            Category::Soundbar => "soundbar",
            Category::Speakerphone => "speakerphone",
            Category::Car => "car",
            Category::Ring => "ring",
            Category::Trackpad => "trackpad",
            Category::Stylus => "stylus",
            Category::Phone => "phone",
            Category::Tablet => "tablet",
            Category::Computer => "computer",
            Category::Display => "display",
            Category::Printer => "printer",
            Category::Camera => "camera",
            Category::Other => "other",
        }
    }

    #[must_use]
    pub(crate) fn bluez_icon(self) -> Option<&'static str> {
        match self {
            Category::Earbuds | Category::Headphones | Category::Neckband | Category::OpenEar => {
                Some("audio-headphones")
            }
            Category::HearingAids | Category::Headset | Category::Audio => Some("audio-headset"),
            Category::Speaker | Category::Soundbar | Category::Speakerphone | Category::Car => {
                Some("audio-card")
            }
            Category::Controller => Some("input-gaming"),
            Category::Keyboard => Some("input-keyboard"),
            Category::Mouse | Category::Trackpad => Some("input-mouse"),
            Category::Stylus => Some("input-tablet"),
            Category::Phone => Some("phone"),
            Category::Tablet | Category::Computer => Some("computer"),
            Category::Display => Some("video-display"),
            Category::Printer => Some("printer"),
            Category::Camera => Some("camera-photo"),
            Category::Watch
            | Category::Band
            | Category::Ring
            | Category::Tracker
            | Category::Other => None,
        }
    }

    #[must_use]
    pub(crate) fn fits_icon(self, device_icon: Option<&str>) -> bool {
        let family = |icon: &str| icon.split('-').next().unwrap_or(icon).to_string();
        match (self.bluez_icon(), device_icon) {
            (Some(ours), Some(theirs)) => family(ours) == family(theirs),
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ProductIndex(usize);

impl ProductIndex {
    pub(super) fn at(line: usize) -> ProductIndex {
        ProductIndex(line)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnPictures {
    None,
    Still,
    StillAndIntro,
}

impl OwnPictures {
    fn listed_as(count: u8) -> OwnPictures {
        match count {
            0 => OwnPictures::None,
            1 => OwnPictures::Still,
            _ => OwnPictures::StillAndIntro,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Product {
    pub id: String,
    pub brand: String,
    pub name: String,
    pub category: Category,
    pub extension: Option<String>,
    pub own_pictures: OwnPictures,
}

impl Product {
    #[must_use]
    pub(crate) fn full_name(&self) -> String {
        if names_brand(&self.name, &self.brand) {
            self.name.clone()
        } else {
            format!("{} {}", self.brand, self.name)
        }
    }
}

#[must_use]
pub(crate) fn names_brand(name: &str, brand: &str) -> bool {
    let first_word = brand.split_whitespace().next().unwrap_or(brand);
    name.to_lowercase().starts_with(&first_word.to_lowercase())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ServiceIndex(usize);

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Service {
    pub uuid: String,
    pub brand: String,
    pub extension: String,
    pub categories: Vec<Category>,
}

impl Service {
    #[must_use]
    pub(crate) fn category_of(&self, device_icon: Option<&str>) -> Option<Category> {
        let mut fitting = self
            .categories
            .iter()
            .copied()
            .filter(|category| category.fits_icon(device_icon));
        let first = fitting.next()?;
        fitting.next().is_none().then_some(first)
    }
}

#[derive(Default)]
pub(crate) struct Catalogue {
    products: Vec<Product>,
    services: Vec<Service>,
    by_key: HashMap<ProductKey, ProductIndex>,
    by_model_number: HashMap<ModelNumber, ProductIndex>,
    by_id: HashMap<String, ProductIndex>,
    names: Vec<(String, Vec<ProductIndex>)>,
    colours: Colours,
}

#[derive(Deserialize)]
struct IndexFile {
    brands: Vec<String>,
    categories: Vec<Category>,
    extensions: Vec<String>,
    products: Vec<ProductLine>,
    #[serde(default)]
    services: Vec<ServiceLine>,
    #[serde(default)]
    colours: Vec<ColourLine>,
    keys: HashMap<String, HashMap<String, OneOrMore>>,
}

#[derive(Deserialize)]
struct ProductLine(String, usize, String, usize, u8, usize, u8);

#[derive(Deserialize)]
struct ServiceLine(String, usize, usize, Vec<usize>);

#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMore {
    One(usize),
    More(Vec<usize>),
}

impl OneOrMore {
    fn indices(&self) -> Vec<ProductIndex> {
        match self {
            OneOrMore::One(index) => vec![ProductIndex(*index)],
            OneOrMore::More(indices) => indices.iter().copied().map(ProductIndex).collect(),
        }
    }
}

impl Catalogue {
    pub(crate) fn read(file: &Path) -> anyhow::Result<Catalogue> {
        let text = fs::read(file).with_context(|| format!("reading {}", file.display()))?;
        Catalogue::parse(&text).with_context(|| format!("reading {}", file.display()))
    }

    pub(crate) fn parse(text: &[u8]) -> anyhow::Result<Catalogue> {
        let index: IndexFile = serde_json::from_slice(text)?;
        let products = index
            .products
            .iter()
            .map(|line| product_of(line, &index))
            .collect::<anyhow::Result<Vec<Product>>>()?;
        if let Some(bad) = products.iter().find(|product| !is_plain_id(&product.id)) {
            anyhow::bail!(
                "product id {:?} isn't lower-case letters, digits and dashes",
                bad.id
            );
        }
        let by_id = products
            .iter()
            .enumerate()
            .map(|(at, product)| (product.id.clone(), ProductIndex(at)))
            .collect();
        let services = index
            .services
            .iter()
            .map(|line| service_of(line, &index))
            .collect::<anyhow::Result<Vec<Service>>>()?;
        let colours = Colours::listed_as(&index.colours, &products)?;
        let by_key = advert_keys(&index.keys);
        let by_model_number = model_numbers(&index.keys);
        let names = name_keys(&products, index.keys.get(NAME_SCHEME));
        Ok(Catalogue {
            products,
            services,
            by_key,
            by_model_number,
            by_id,
            names,
            colours,
        })
    }

    #[cfg(test)]
    pub(crate) fn products(&self) -> &[Product] {
        &self.products
    }

    #[must_use]
    pub(crate) fn product(&self, at: ProductIndex) -> &Product {
        &self.products[at.0]
    }

    #[must_use]
    pub(crate) fn art(&self, product: ProductIndex, colour: Option<ColourIndex>) -> Art<'_> {
        Art {
            product: self.product(product),
            colour: colour.map(|at| self.colours.name(at)),
        }
    }

    #[must_use]
    pub(crate) fn colour_by_key(
        &self,
        product: ProductIndex,
        key: ProductKey,
    ) -> Option<ColourIndex> {
        self.colours.by_key(product, key)
    }

    #[must_use]
    pub(crate) fn by_art_folder(
        &self,
        folder: &str,
    ) -> Option<(ProductIndex, Option<ColourIndex>)> {
        let (id, colour) = product_and_colour(folder);
        let product = self.by_id(id)?;
        let colour = colour.and_then(|name| self.colours.named(product, name));
        Some((product, colour))
    }

    #[must_use]
    pub(crate) fn service(&self, at: ServiceIndex) -> &Service {
        &self.services[at.0]
    }

    #[must_use]
    pub(crate) fn service_among(&self, uuids: &[String]) -> Option<ServiceIndex> {
        self.services
            .iter()
            .enumerate()
            .filter(|(_, service)| uuids.iter().any(|uuid| uuid.starts_with(&service.uuid)))
            .max_by_key(|(_, service)| service.uuid.len())
            .map(|(at, _)| ServiceIndex(at))
    }

    #[must_use]
    pub(crate) fn by_key(&self, key: ProductKey) -> Option<ProductIndex> {
        self.by_key.get(&key).copied()
    }

    #[must_use]
    pub(crate) fn by_model_number(&self, number: ModelNumber) -> Option<ProductIndex> {
        self.by_model_number.get(&number).copied()
    }

    #[must_use]
    pub(crate) fn by_id(&self, id: &str) -> Option<ProductIndex> {
        self.by_id.get(id).copied()
    }

    pub(crate) fn name_keys(&self) -> impl Iterator<Item = (&str, &[ProductIndex])> {
        self.names
            .iter()
            .map(|(name, products)| (name.as_str(), products.as_slice()))
    }
}

fn product_of(line: &ProductLine, index: &IndexFile) -> anyhow::Result<Product> {
    let ProductLine(id, brand, name, category, _tier, extension, own_pictures) = line;
    let brand = index
        .brands
        .get(*brand)
        .with_context(|| format!("{id} names brand {brand}, which isn't listed"))?;
    let category = *index
        .categories
        .get(*category)
        .with_context(|| format!("{id} names category {category}, which isn't listed"))?;
    let extension = match extension.checked_sub(1) {
        Some(at) => Some(
            index
                .extensions
                .get(at)
                .with_context(|| format!("{id} names extension {at}, which isn't listed"))?
                .clone(),
        ),
        None => None,
    };
    Ok(Product {
        id: id.clone(),
        brand: brand.clone(),
        name: name.clone(),
        category,
        extension,
        own_pictures: OwnPictures::listed_as(*own_pictures),
    })
}

fn service_of(line: &ServiceLine, index: &IndexFile) -> anyhow::Result<Service> {
    let ServiceLine(uuid, brand, extension, categories) = line;
    let uuid = uuid.to_ascii_lowercase();
    if !is_uuid_start(&uuid) {
        anyhow::bail!("service {uuid:?} isn't a UUID or the start of one");
    }
    let brand = index
        .brands
        .get(*brand)
        .with_context(|| format!("service {uuid} names brand {brand}, which isn't listed"))?;
    let extension = index.extensions.get(*extension).with_context(|| {
        format!("service {uuid} names extension {extension}, which isn't listed")
    })?;
    let categories =
        categories
            .iter()
            .map(|&at| {
                index.categories.get(at).copied().with_context(|| {
                    format!("service {uuid} names category {at}, which isn't listed")
                })
            })
            .collect::<anyhow::Result<Vec<Category>>>()?;
    Ok(Service {
        uuid,
        brand: brand.clone(),
        extension: extension.clone(),
        categories,
    })
}

fn is_uuid_start(text: &str) -> bool {
    const WHOLE: &str = "00000000-0000-0000-0000-000000000000";
    let shaped = text.chars().zip(WHOLE.chars()).all(|(got, shape)| {
        if shape == '-' {
            got == '-'
        } else {
            got.is_ascii_hexdigit()
        }
    });
    let started = text
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_hexdigit());
    started && text.len() <= WHOLE.len() && shaped
}

fn advert_keys(
    listed: &HashMap<String, HashMap<String, OneOrMore>>,
) -> HashMap<ProductKey, ProductIndex> {
    let mut by_key = HashMap::new();
    for scheme in Scheme::ALL {
        let Some(keys) = listed.get(scheme.index_name()) else {
            continue;
        };
        for (text, products) in keys {
            if let (Some(key), OneOrMore::One(at)) = (scheme.key_listed_as(text), products) {
                by_key.insert(key, ProductIndex(*at));
            }
        }
    }
    by_key
}

fn model_numbers(
    listed: &HashMap<String, HashMap<String, OneOrMore>>,
) -> HashMap<ModelNumber, ProductIndex> {
    let mut by_number = HashMap::new();
    for registry in Registry::ALL {
        for (text, products) in listed.get(registry.index_name()).into_iter().flatten() {
            if let (Some(number), OneOrMore::One(at)) =
                (ModelNumber::listed_as(registry, text), products)
            {
                by_number.insert(number, ProductIndex(*at));
            }
        }
    }
    by_number
}

fn name_keys(
    products: &[Product],
    listed: Option<&HashMap<String, OneOrMore>>,
) -> Vec<(String, Vec<ProductIndex>)> {
    let mut names: HashMap<String, Vec<ProductIndex>> = HashMap::new();
    for (at, product) in products.iter().enumerate() {
        for name in [product.name.clone(), product.full_name()] {
            let owners = names.entry(super::names::normalised(&name)).or_default();
            if !owners.contains(&ProductIndex(at)) {
                owners.push(ProductIndex(at));
            }
        }
    }
    for (name, owners) in listed.into_iter().flatten() {
        let entry = names.entry(super::names::normalised(name)).or_default();
        for owner in owners.indices() {
            if !entry.contains(&owner) {
                entry.push(owner);
            }
        }
    }
    let mut names: Vec<(String, Vec<ProductIndex>)> = names.into_iter().collect();
    names.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    names
}

pub(super) fn is_plain_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
