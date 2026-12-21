use std::cmp::Ordering;
use std::time::Duration;
use std::time::Instant;

use mars_pacman::vercmp;
use mars_store_catalog::Catalog;
use mars_store_catalog::CatalogError;
use serde_json::Value;
use serde_json::json;
use thiserror::Error;

use super::pinned;
use super::rpc;
use super::vaur;
use super::vaur::Filter;
use crate::pacman::PackageDbs;

const CHECK_WITHIN: Duration = Duration::from_mins(1);

#[derive(Debug, Error)]
pub(crate) enum CheckError {
    #[error("Couldn't read the app catalog. {0}")]
    Catalog(#[from] CatalogError),
    #[error("Couldn't check the AUR. {0}")]
    Rpc(#[from] rpc::RpcError),
    #[error(transparent)]
    Vaur(#[from] vaur::VerificationError),
    #[error("The AUR update check timed out. Try again later.")]
    Timeout,
    #[error("The AUR returned incomplete package details. Try again later.")]
    Incomplete,
}

pub(crate) fn newer(dbs: &PackageDbs, name: &str, version: &str) -> bool {
    dbs.aur_target(name).is_some_and(|installed| {
        vercmp(version, installed.version) == Ordering::Greater && !dbs.holds_back(name, version)
    })
}

pub(crate) fn check(
    catalog: &Catalog,
    dbs: &PackageDbs,
    filter: Filter,
) -> Result<Value, CheckError> {
    let mut names = Vec::new();
    for package in dbs.all_installed() {
        let name = package.name;
        if pinned::is_package_name(name)
            && dbs.aur_target(name).is_some()
            && catalog.find_aur(name)?.is_some()
        {
            names.push(name);
        }
    }
    let deadline = Instant::now() + CHECK_WITHIN;
    let mut updates = Vec::new();
    let mut hidden = 0;
    let mut missing = 0;
    for batch in names.chunks(rpc::MOST_NAMES_PER_INFO) {
        if Instant::now() >= deadline {
            return Err(CheckError::Timeout);
        }
        let mut records = rpc::info(batch)?;
        records.sort_by(|a, b| a.name.cmp(&b.name));
        if records.windows(2).any(|pair| pair[0].name == pair[1].name)
            || records
                .iter()
                .any(|entry| entry.version.is_empty() || !pinned::is_package_name(&entry.base))
        {
            return Err(CheckError::Incomplete);
        }
        missing += batch.len() - records.len();
        records.retain(|entry| newer(dbs, &entry.name, &entry.version));
        let reviews = if filter == Filter::Vaur && !records.is_empty() {
            let needed = records
                .iter()
                .map(|record| record.name.as_str())
                .collect::<Vec<_>>();
            Some(vaur::reviews_for(&needed)?)
        } else {
            None
        };
        for entry in records {
            if reviews
                .as_ref()
                .is_some_and(|reviews| !reviews.matches(&entry.name, &entry.base, &entry.version))
            {
                hidden += 1;
                continue;
            }
            let installed = dbs
                .installed(&entry.name)
                .expect("only installed packages were requested");
            updates.push(json!({
                "package": entry.name,
                "from": installed.version,
                "to": entry.version,
                "vaur_match": reviews.is_some(),
            }));
        }
    }
    Ok(json!({ "checked": names.len(), "updates": updates, "hidden": hidden, "missing": missing }))
}
