use std::sync::OnceLock;

mod advert;
#[cfg(test)]
pub(crate) mod advert_tests;
mod announced;
mod apple;
mod catalogue;
mod colours;
#[cfg(test)]
mod colours_tests;
mod fast_pair;
mod likely;
#[cfg(test)]
mod likely_tests;
mod model_number;
#[cfg(test)]
mod model_number_tests;
mod names;
mod pictures;
#[cfg(test)]
mod pictures_tests;
mod recognition;
mod remembered;
mod samsung;
#[cfg(test)]
mod service_tests;
#[cfg(test)]
pub(crate) mod tests;
mod worded;

pub(crate) use advert::{Advert, PAIRING_FRAMES, adverts_of};
pub(crate) use announced::announced;
pub(crate) use catalogue::{Catalogue, Category, ProductIndex, Service, ServiceIndex, names_brand};
pub(crate) use colours::ColourIndex;
pub(crate) use likely::likely;
pub(crate) use model_number::ModelNumber;
pub(crate) use names::NameMatches;
pub(crate) use pictures::{Pictures, Wanted};
pub(crate) use recognition::{Recognised, Recogniser, Source, Twins, owned};
pub(crate) use remembered::{Remembered, default_file as remembered_file};

const INDEX_FILE: &str = "data/devices/index.json";

static SHIPPED: OnceLock<Catalogue> = OnceLock::new();

pub(crate) async fn shipped_catalogue() -> &'static Catalogue {
    if let Some(catalogue) = SHIPPED.get() {
        return catalogue;
    }
    let read = tokio::task::spawn_blocking(|| {
        let file = mars_prefix::share().join(INDEX_FILE);
        Catalogue::read(&file).unwrap_or_else(|error| {
            log::warn!("bluetooth: no product names: {error:#}");
            Catalogue::default()
        })
    })
    .await
    .unwrap_or_default();
    SHIPPED.get_or_init(|| read)
}
