use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::Value;
use tokio::task::JoinSet;
use tokio::time::Instant;

use super::products::{
    self, Catalogue, Category, NameMatches, Pictures, Recogniser, Remembered, Service, Twins,
    Wanted,
};
use super::view::{DEVICE, Dev, Read, Shown};
use crate::util::objmgr::Objects;
use crate::util::py;

pub(super) struct Dressing {
    catalogue: &'static Catalogue,
    remembered: Remembered,
    remembered_file: PathBuf,
    names: NameMatches,
    twins: Twins,
    pictures: Pictures,
    saving: JoinSet<()>,
}

impl Dressing {
    pub(super) async fn shipped() -> anyhow::Result<Dressing> {
        let catalogue = products::shipped_catalogue().await;
        let remembered_file = products::remembered_file();
        let file = remembered_file.clone();
        let (remembered, pictures) = tokio::task::spawn_blocking(move || {
            (Remembered::read(&file), Pictures::shipped_with_mars())
        })
        .await?;
        Ok(Dressing {
            catalogue,
            remembered,
            remembered_file,
            names: NameMatches::default(),
            twins: Twins::default(),
            pictures,
            saving: JoinSet::new(),
        })
    }

    pub(super) async fn pictures_changed(&mut self) -> Option<()> {
        self.pictures.changed().await
    }

    pub(super) fn looked_at(&mut self) {
        self.pictures.all_seen_again();
    }

    pub(super) fn dress(&mut self, read: &mut Read, objs: Option<&Objects>, panel_shown: bool) {
        Recogniser {
            catalogue: self.catalogue,
            remembered: &self.remembered,
            names: &mut self.names,
            twins: &mut self.twins,
        }
        .recognise(&mut read.devices);
        for device in &mut read.devices {
            if let Some(recognised) = device.product
                && (device.paired || (panel_shown && device.listed_when_found()))
            {
                let art = self.catalogue.art(recognised.product, recognised.colour);
                let wanted = if device.paired {
                    Wanted::StillAndIntro
                } else {
                    Wanted::Still
                };
                self.pictures.want(art, wanted, Instant::now());
            }
            device.shown = Some(shown(self.catalogue, &self.pictures, device));
        }
        self.remember_paired(&read.devices, objs);
    }

    fn remember_paired(&mut self, devices: &[Dev], objs: Option<&Objects>) {
        let Some(objs) = objs else {
            return;
        };
        let mut changed = self.remembered.keep_only(&paired_addresses(objs));
        for device in devices.iter().filter(|device| device.paired) {
            let Some(recognised) = device
                .product
                .filter(|known| known.source.worth_remembering())
            else {
                continue;
            };
            let art = self.catalogue.art(recognised.product, recognised.colour);
            changed |= self.remembered.remember(&device.address, &art.folder());
        }
        if changed {
            self.save();
        }
    }

    fn save(&mut self) {
        while self.saving.try_join_next().is_some() {}
        let remembered = self.remembered.clone();
        let file = self.remembered_file.clone();
        self.saving.spawn_blocking(move || {
            if let Err(error) = remembered.write(&file) {
                log::warn!("bluetooth: saving {}: {error}", file.display());
            }
        });
    }
}

#[must_use]
pub(super) fn shown(catalogue: &Catalogue, pictures: &Pictures, device: &Dev) -> Shown {
    let service = device.service.map(|at| catalogue.service(at));
    let Some(recognised) = device.product else {
        return shown_by_kind(service, pictures, device);
    };
    let product = catalogue.product(recognised.product);
    let art = catalogue.art(recognised.product, recognised.colour);
    let same_brand = service.filter(|service| {
        service.brand == product.brand && service.categories.contains(&product.category)
    });
    let extension = product
        .extension
        .clone()
        .or_else(|| same_brand.map(|service| service.extension.clone()));
    Shown {
        id: Some(product.id.clone()),
        brand: product.brand.clone(),
        full_name: product.full_name(),
        kind: Some(product.category.kind()),
        icon: product.category.bluez_icon(),
        picture: pictures.path_for(art).display().to_string(),
        intro: pictures
            .intro_for(art)
            .filter(|_| device.paired)
            .map(|intro| intro.display().to_string()),
        extension,
    }
}

fn shown_by_kind(service: Option<&Service>, pictures: &Pictures, device: &Dev) -> Shown {
    let name = device.named().then_some(device.name.as_str());
    let category = service
        .and_then(|service| service.category_of(device.icon.as_deref()))
        .or_else(|| products::likely(name, device.announced));
    Shown {
        id: None,
        brand: service
            .map(|service| service.brand.clone())
            .unwrap_or_default(),
        full_name: device.name.clone(),
        kind: category.map(Category::kind),
        icon: category.and_then(Category::bluez_icon),
        picture: pictures
            .generic(category.unwrap_or(Category::Other))
            .display()
            .to_string(),
        intro: None,
        extension: service.map(|service| service.extension.clone()),
    }
}

fn paired_addresses(objs: &Objects) -> BTreeSet<&str> {
    objs.values()
        .filter_map(|ifaces| ifaces.get(DEVICE))
        .filter(|device| {
            py::truthy_opt(device.get("Paired")) || py::truthy_opt(device.get("Bonded"))
        })
        .filter_map(|device| device.get("Address").and_then(Value::as_str))
        .collect()
}
