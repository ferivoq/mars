use std::collections::HashMap;

use anyhow::Context;
use serde::Deserialize;

use super::advert::{ProductKey, Scheme};
use super::catalogue::{Product, ProductIndex, is_plain_id};

const SCHEME_AND_KEY: char = ':';
const FOLDER_SEPARATOR: char = '/';

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ColourIndex(usize);

#[derive(Debug, PartialEq, Eq)]
struct Colour {
    product: ProductIndex,
    name: String,
}

#[derive(Deserialize)]
pub(super) struct ColourLine(usize, String, Vec<String>);

#[derive(Default)]
pub(super) struct Colours {
    listed: Vec<Colour>,
    by_key: HashMap<ProductKey, ColourIndex>,
}

impl Colours {
    pub(super) fn listed_as(lines: &[ColourLine], products: &[Product]) -> anyhow::Result<Colours> {
        let mut colours = Colours::default();
        for (at, ColourLine(product, name, keys)) in lines.iter().enumerate() {
            let id = &products
                .get(*product)
                .with_context(|| {
                    format!("colour {name:?} is of product {product}, which isn't listed")
                })?
                .id;
            if !is_plain_id(name) {
                anyhow::bail!("{id}: colour {name:?} isn't lower-case letters, digits and dashes");
            }
            colours.listed.push(Colour {
                product: ProductIndex::at(*product),
                name: name.clone(),
            });
            let keys = keys.iter().filter_map(|key| product_key(key));
            colours
                .by_key
                .extend(keys.map(|key| (key, ColourIndex(at))));
        }
        Ok(colours)
    }

    pub(super) fn by_key(&self, product: ProductIndex, key: ProductKey) -> Option<ColourIndex> {
        let colour = *self.by_key.get(&key)?;
        (self.listed[colour.0].product == product).then_some(colour)
    }

    pub(super) fn named(&self, product: ProductIndex, name: &str) -> Option<ColourIndex> {
        self.listed
            .iter()
            .position(|colour| colour.product == product && colour.name == name)
            .map(ColourIndex)
    }

    pub(super) fn name(&self, at: ColourIndex) -> &str {
        &self.listed[at.0].name
    }
}

fn product_key(text: &str) -> Option<ProductKey> {
    let (scheme, key) = text.split_once(SCHEME_AND_KEY)?;
    Scheme::ALL
        .into_iter()
        .find(|known| known.index_name() == scheme)?
        .key_listed_as(key)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Art<'c> {
    pub(super) product: &'c Product,
    pub(super) colour: Option<&'c str>,
}

impl Art<'_> {
    #[must_use]
    pub(crate) fn folder(&self) -> String {
        match self.colour {
            Some(colour) => format!("{}{FOLDER_SEPARATOR}{colour}", self.product.id),
            None => self.product.id.clone(),
        }
    }
}

#[must_use]
pub(super) fn product_and_colour(folder: &str) -> (&str, Option<&str>) {
    match folder.split_once(FOLDER_SEPARATOR) {
        Some((product, colour)) => (product, Some(colour)),
        None => (folder, None),
    }
}
