use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::Value;
use tokio::task::JoinSet;

use super::products::{self, Catalogue, NameMatches, Pictures, Recogniser, Remembered, Twins};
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

    pub(super) async fn next_picture(&mut self) -> Option<()> {
        self.pictures.next_fetched().await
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
            let Some(recognised) = device.product else {
                continue;
            };
            let product = self.catalogue.product(recognised.product);
            if device.paired || (panel_shown && device.listed_when_found()) {
                self.pictures.want(product);
            }
            device.shown = Some(Shown {
                id: product.id.clone(),
                brand: product.brand.clone(),
                full_name: product.full_name(),
                kind: product.category.kind(),
                icon: product.category.bluez_icon(),
                picture: self.pictures.path_for(product).display().to_string(),
                extension: product.extension.clone(),
            });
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
            let id = &self.catalogue.product(recognised.product).id;
            changed |= self.remembered.remember(&device.address, id);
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

fn paired_addresses(objs: &Objects) -> BTreeSet<&str> {
    objs.values()
        .filter_map(|ifaces| ifaces.get(DEVICE))
        .filter(|device| {
            py::truthy_opt(device.get("Paired")) || py::truthy_opt(device.get("Bonded"))
        })
        .filter_map(|device| device.get("Address").and_then(Value::as_str))
        .collect()
}
