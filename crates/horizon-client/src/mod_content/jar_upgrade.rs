//! A `[[jar]]` layer naming the game version it was made for (`game = "1.21.1"`), upgraded to
//! this version's data as it is composed: the files its `take` keeps go through
//! [`horizon_data_upgrade::layer::upgrade`], the same on a server and a client.
//!
//! The result is cached in `<game home>/jar-upgrades/`, beside the jar cache, one folder per jar
//! SHA-512, upgrader version and `take`, so a load after the first reads it instead of upgrading
//! again. A folder is written whole under a temporary name and renamed into place, so a game
//! reading it never sees half of one. When the folder can't be written the upgrade is used from
//! memory, and done again next load.
use horizon_assets::resource_source::{Resource, ResourceSource};
use horizon_data_upgrade::layer;
use horizon_mod_package::manifest::JarRef;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// What a cache folder records beside the upgraded files (`files/<path>`).
#[derive(Serialize, Deserialize)]
struct Record {
    /// The jar's files the upgraded layer no longer holds.
    gone: BTreeSet<String>,
    /// Of those, the ones left out, and why.
    left_out: BTreeMap<String, String>,
    /// The files the upgrade changed or added, each under `files/`.
    files: BTreeSet<String>,
}

const RECORD: &str = "layer.json";

/// The cache folder of `jar`'s upgraded layer: `jar-upgrades/` beside the jar store, named by the
/// jar's SHA-512, [`layer::VERSION`] and a hash of its `take`.
pub(crate) fn cache_folder(jar_store: &Path, jar: &JarRef) -> PathBuf {
    use sha2::{Digest, Sha256};
    let take = serde_json::to_vec(&jar.take()).unwrap_or_default();
    let take = format!("{:x}", Sha256::digest(&take));
    let game = jar.game().unwrap_or_default();
    jar_store.with_file_name("jar-upgrades").join(format!(
        "{}-{game}-v{}-{}",
        jar.sha512(),
        layer::VERSION,
        &take[..16]
    ))
}

/// The files of `source` (`jar`'s taken view) that [`layer::upgrade`] reads.
fn inputs(source: &ResourceSource) -> std::io::Result<BTreeMap<String, Vec<u8>>> {
    source
        .list("data/")
        .into_iter()
        .filter(|name| layer::reads(name))
        .map(|name| Ok((name.clone(), source.read(&name)?)))
        .collect()
}

/// Writes `upgraded` as `folder`, whole: into a temporary sibling, then renamed. Another game
/// that wrote it first wins; its folder is the same.
fn store(folder: &Path, upgraded: &layer::Layer) -> std::io::Result<()> {
    let parent = folder.parent().unwrap_or(folder);
    fs::create_dir_all(parent)?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let staging = parent.join(format!(".staging-{}-{nanos}", std::process::id()));
    let write = || -> std::io::Result<()> {
        for (name, bytes) in &upgraded.files {
            if !horizon_assets::resource_source::stays_inside(name) {
                return Err(std::io::Error::other(format!("{name}: not a plain path")));
            }
            let path = staging.join("files").join(name);
            fs::create_dir_all(path.parent().unwrap_or(&staging))?;
            fs::write(path, bytes)?;
        }
        let record = Record {
            gone: upgraded.gone.clone(),
            left_out: upgraded.left_out.clone(),
            files: upgraded.files.keys().cloned().collect(),
        };
        fs::write(staging.join(RECORD), serde_json::to_vec_pretty(&record)?)
    };
    let written = write().and_then(|()| fs::rename(&staging, folder));
    if written.is_err() {
        let _ = fs::remove_dir_all(&staging);
        if folder.join(RECORD).is_file() {
            return Ok(());
        }
    }
    written
}

/// `source`, `jar`'s taken view, with its data upgraded from `jar.game()`'s shape: from the cache
/// when it holds this jar's layer, else upgraded now and cached. Every left-out file is logged.
pub(crate) fn upgraded(
    layer_name: &str,
    source: ResourceSource,
    jar: &JarRef,
    jar_store: &Path,
) -> crate::Result<ResourceSource> {
    let Some(game) = jar.game() else {
        return Ok(source);
    };
    let folder = cache_folder(jar_store, jar);
    let cached = fs::read(folder.join(RECORD))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Record>(&bytes).ok());
    let (record, changed): (Record, BTreeMap<String, Resource>) = match cached {
        Some(record) => {
            let files = ResourceSource::directory(folder.join("files"));
            let changed = record
                .files
                .iter()
                .map(|name| (name.clone(), Resource::file(files.clone(), name.clone())))
                .collect();
            (record, changed)
        }
        None => {
            let upgraded = layer::upgrade(game, &inputs(&source)?);
            if let Err(e) = store(&folder, &upgraded) {
                log::warn!(
                    "Horizon: mod layer {layer_name}: the upgraded layer can't be cached in {}: {e}",
                    folder.display()
                );
            }
            let record = Record {
                gone: upgraded.gone,
                left_out: upgraded.left_out,
                files: upgraded.files.keys().cloned().collect(),
            };
            let changed = upgraded
                .files
                .into_iter()
                .map(|(name, bytes)| (name, Resource::bytes(bytes)))
                .collect();
            (record, changed)
        }
    };
    for (name, why) in &record.left_out {
        log::warn!(
            "Horizon: mod layer {layer_name}: left out {name}, which fails on this version: {why}"
        );
    }
    let mut files: BTreeMap<String, Resource> = source
        .list("")
        .into_iter()
        .filter(|name| !record.gone.contains(name))
        .map(|name| (name.clone(), Resource::file(source.clone(), name)))
        .collect();
    files.extend(changed);
    Ok(ResourceSource::indexed(files))
}
