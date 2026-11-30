//! A mod's `[[jar]]` layer made for an older game version, upgraded to 26.3's data as a whole:
//! each data file by its folder ([`crate::tables`]), the vanilla tag files 26.3 renamed or
//! removed moved or left out, and the item tags an upgraded recipe needs written.
//!
//! The game runs [`upgrade`] over the files a jar's `take` keeps when its `[[jar]]` names its
//! `game`, and caches the result by the jar's SHA-512, [`VERSION`] and the `take`.
use crate::tables;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The upgrader's version. Raise it whenever [`upgrade`] can give another result for the same
/// files, so every cached layer is upgraded again.
pub const VERSION: u32 = 1;

/// The game versions a `[[jar]]` may name, whose data [`upgrade`] brings to 26.3's.
pub const GAMES: [&str; 1] = ["1.21.1"];

/// Whether [`upgrade`] reads the jar file at `path`: every JSON file under `data/`.
pub fn reads(path: &str) -> bool {
    path.starts_with("data/") && path.ends_with(".json")
}

/// The upgraded layer, as changes to the files it was given.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Layer {
    /// New contents by path: the files the upgrade changed and those it added.
    pub files: BTreeMap<String, Vec<u8>>,
    /// The given files the layer no longer holds: moved (their content is in `files` under
    /// another path) or left out.
    pub gone: BTreeSet<String>,
    /// Of `gone`, the files left out, and why.
    pub left_out: BTreeMap<String, String>,
}

/// What a data file is, from its folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Recipe,
    LootTable,
    Advancement,
    Predicate,
    Tag,
    PaintingVariant,
    Other,
}

/// A data file's kind and id (`<namespace>:<path>` without `.json`), from its path.
fn kind(path: &str) -> (Kind, String) {
    let rest = path.strip_prefix("data/").unwrap_or(path);
    let (namespace, rest) = rest.split_once('/').unwrap_or(("", rest));
    let rest = rest.strip_suffix(".json").unwrap_or(rest);
    let folders = [
        ("recipe/", Kind::Recipe),
        ("loot_table/", Kind::LootTable),
        ("advancement/", Kind::Advancement),
        ("predicate/", Kind::Predicate),
        ("tags/", Kind::Tag),
        ("painting_variant/", Kind::PaintingVariant),
    ];
    for (folder, kind) in folders {
        if let Some(name) = rest.strip_prefix(folder) {
            return (kind, format!("{namespace}:{name}"));
        }
    }
    (Kind::Other, format!("{namespace}:{rest}"))
}

/// Vanilla tag files 1.21.1 had that 26.3 does not: an addition to the old tag moves into the
/// new one's file (merged with any the jar has), or, with no new one, is left out.
const TAG_FILES: [(&str, Option<&str>, &str); 4] = [
    (
        "data/minecraft/tags/block/tall_flowers.json",
        Some("data/minecraft/tags/block/flowers.json"),
        "removed in 1.21.4: the tall flowers are in #minecraft:flowers",
    ),
    (
        "data/minecraft/tags/item/tall_flowers.json",
        Some("data/minecraft/tags/item/flowers.json"),
        "removed in 1.21.4: the tall flowers are in #minecraft:flowers",
    ),
    (
        "data/minecraft/tags/block/convertable_to_mud.json",
        Some("data/minecraft/tags/block/convertible_to_mud.json"),
        "spelt convertible_to_mud in 26.3",
    ),
    (
        "data/minecraft/tags/item/trim_templates.json",
        None,
        "removed in 1.21.4, and nothing reads it",
    ),
];

/// JSON as the game reads it: a leading UTF-8 byte order mark is skipped.
fn parse(bytes: &[u8]) -> Result<Value, String> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    serde_json::from_slice(bytes).map_err(|e| e.to_string())
}

fn bytes(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap_or_default()
}

/// The layer of `files` (path to bytes, the jar's files that [`reads`] names and its `take`
/// keeps) made for `game`, upgraded to 26.3's. `game` is one of [`GAMES`]; for any other, the
/// layer is left as it is.
pub fn upgrade(game: &str, files: &BTreeMap<String, Vec<u8>>) -> Layer {
    let mut layer = Layer::default();
    if !GAMES.contains(&game) {
        return layer;
    }
    let mut parsed: BTreeMap<&str, Value> = BTreeMap::new();
    for (path, raw) in files.iter().filter(|(p, _)| reads(p)) {
        match parse(raw) {
            Ok(v) => {
                parsed.insert(path, v);
            }
            // A mod's own formats are its reader's business; vanilla's would fail to load.
            Err(e) if kind(path).0 != Kind::Other => {
                layer
                    .left_out
                    .insert(path.clone(), format!("not JSON: {e}"));
            }
            Err(_) => {}
        }
    }
    // 1.21.1 tied a trim template to its pattern through the pattern's `template_item`.
    let patterns: BTreeMap<String, String> = parsed
        .iter()
        .filter_map(|(path, v)| {
            let rest = path.strip_prefix("data/")?.strip_suffix(".json")?;
            let (namespace, rest) = rest.split_once('/')?;
            let name = rest.strip_prefix("trim_pattern/")?;
            Some((
                v["template_item"].as_str()?.to_owned(),
                format!("{namespace}:{name}"),
            ))
        })
        .collect();
    let mut out: BTreeMap<String, Value> = BTreeMap::new();
    for (path, original) in &parsed {
        let mut v = original.clone();
        tables::renamed_tags(&mut v);
        tables::upgrade_components(&mut v);
        let (kind, id) = kind(path);
        match kind {
            Kind::Recipe => {
                tables::renamed_ids(&mut v);
                tables::upgrade_smithing_trim(&mut v, &|template| patterns.get(template).cloned());
                // A list 26.3 can only say as a tag becomes one of the recipe's own.
                let mut tags = Vec::new();
                let (namespace, name) = id.split_once(':').unwrap_or_default();
                let upgraded = tables::upgrade_recipe_with(&mut v, &mut |entries| {
                    let n = tags.len();
                    tags.push((
                        format!("data/{namespace}/tags/item/upgraded_recipes/{name}/{n}.json"),
                        json!({"replace": false, "values": entries}),
                    ));
                    Some(format!("{namespace}:upgraded_recipes/{name}/{n}"))
                });
                if upgraded {
                    out.extend(tags);
                }
                let vanilla = v["type"]
                    .as_str()
                    .is_some_and(|t| t.starts_with("minecraft:"));
                if vanilla && !upgraded {
                    layer.left_out.insert(
                        (*path).to_owned(),
                        "an ingredient has no 26.3 form".to_owned(),
                    );
                    continue;
                }
            }
            Kind::LootTable => {
                tables::upgrade_loot(&mut v);
                tables::renamed_ids(&mut v);
            }
            Kind::Advancement => {
                tables::upgrade_advancement(&mut v);
            }
            Kind::Predicate => {
                tables::upgrade_predicate(&mut v);
                tables::renamed_ids(&mut v);
            }
            Kind::Tag => {
                tables::renamed_ids(&mut v);
            }
            Kind::PaintingVariant => {
                tables::upgrade_painting_variant(&mut v, &id);
            }
            Kind::Other => {}
        }
        if v != *original {
            out.insert((*path).to_owned(), v);
        }
    }
    for (old, new, why) in TAG_FILES {
        let Some(addition) = out.remove(old).or_else(|| parsed.get(old).cloned()) else {
            continue;
        };
        layer.gone.insert(old.to_owned());
        let Some(new) = new else {
            layer.left_out.insert(old.to_owned(), why.to_owned());
            continue;
        };
        let mut target = out
            .remove(new)
            .or_else(|| parsed.get(new).cloned())
            .unwrap_or_else(|| json!({"replace": false, "values": []}));
        if let (Some(values), Some(added)) = (
            target.get_mut("values").and_then(Value::as_array_mut),
            addition["values"].as_array(),
        ) {
            for entry in added {
                if !values.contains(entry) {
                    values.push(entry.clone());
                }
            }
        }
        out.insert(new.to_owned(), target);
    }
    for path in layer.left_out.keys() {
        layer.gone.insert(path.clone());
        out.remove(path);
    }
    layer.files = out.iter().map(|(p, v)| (p.clone(), bytes(v))).collect();
    layer
}

#[cfg(test)]
mod tests;
