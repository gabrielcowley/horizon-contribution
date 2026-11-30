//! One 1.21.1 data file's value in 26.3's shape, by kind: recipes, loot tables, advancements,
//! predicates, and the ids and asset paths vanilla renamed. Each function upgrades in place and
//! leaves a value already in 26.3's shape as it is.
//!
//! Modpack porting's carry step (`horizon-port-pack`) and a mod's `[[jar]]` layer naming its
//! game version ([`crate::layer`]) both use these.
use serde_json::{Value, json};

/// A 1.21.1 ingredient (`{"item": id}`, `{"tag": t}` or a list of those) as
/// 26.3's (`"id"`, `"#t"`, `["id", ...]`); one already in 26.3's form as it
/// is. A list of one is that one, so a list holding only a tag is the tag.
/// `None` for what has no 26.3 form (custom ingredient types, a tag in a
/// list with anything else: [`upgrade_recipe_with`] can name a tag for it).
pub fn ingredient(v: &Value) -> Option<Value> {
    match v {
        Value::String(_) => Some(v.clone()),
        Value::Object(o) if o.len() == 1 => {
            if let Some(Value::String(id)) = o.get("item") {
                Some(json!(id))
            } else if let Some(Value::String(tag)) = o.get("tag") {
                Some(json!(format!("#{tag}")))
            } else {
                None
            }
        }
        Value::Array(list) if list.len() == 1 => ingredient(&list[0]),
        Value::Array(list) => {
            let ids: Option<Vec<Value>> = list
                .iter()
                .map(|x| match x {
                    // 26.3's own list: item ids (a tag can't be in one).
                    Value::String(id) if !id.starts_with('#') => Some(x.clone()),
                    _ => x
                        .get("item")
                        .filter(|_| x.as_object().is_some_and(|o| o.len() == 1))
                        .cloned(),
                })
                .collect();
            match ids? {
                ids if ids.len() == 1 => ids.into_iter().next(),
                ids => Some(Value::Array(ids)),
            }
        }
        _ => None,
    }
}

/// A vanilla recipe upgraded in place; `false` (unchanged) when it is not
/// a vanilla type or one of its ingredients has no 26.3 form. NeoForge's load
/// conditions (`neoforge:conditions`) are kept as written: Horizon reads them.
pub fn upgrade_recipe(recipe: &mut Value) -> bool {
    upgrade_recipe_with(recipe, &mut |_| None)
}

/// [`upgrade_recipe`], with `tag` naming an item tag for an ingredient that
/// has no 26.3 form as written: a 1.21.1 list mixing tags and items (or of
/// several tags), which 26.3 can only say as one tag. `tag` gets the list's
/// entries in 26.3's form (`"id"`, `"#t"`) and returns the tag's id, without
/// `#`, having written the tag; `None` leaves the recipe unchanged.
pub fn upgrade_recipe_with(
    recipe: &mut Value,
    tag: &mut dyn FnMut(Vec<Value>) -> Option<String>,
) -> bool {
    let kind = recipe["type"].as_str().unwrap_or("");
    if !kind.starts_with("minecraft:") {
        return false;
    }
    let mut out = recipe.clone();
    let mut upgrade = |v: &mut Value| -> bool {
        let new = ingredient(v).or_else(|| {
            let entries = v
                .as_array()?
                .iter()
                .map(|x| ingredient(x).filter(|x| x.is_string()))
                .collect::<Option<Vec<_>>>()?;
            tag(entries).map(|t| json!(format!("#{t}")))
        });
        new.map(|new| *v = new).is_some()
    };
    if let Some(key) = out.get_mut("key").and_then(Value::as_object_mut) {
        for v in key.values_mut() {
            if !upgrade(v) {
                return false;
            }
        }
    }
    if let Some(list) = out.get_mut("ingredients").and_then(Value::as_array_mut) {
        for v in list.iter_mut() {
            if !upgrade(v) {
                return false;
            }
        }
    }
    for field in ["ingredient", "base", "addition", "template"] {
        if let Some(v) = out.get_mut(field)
            && !upgrade(v)
        {
            return false;
        }
    }
    *recipe = out;
    true
}

/// Block and item ids vanilla renamed after 1.21.1, as its datafixers
/// rename them in worlds (DataVersion 4541: the chain became the iron chain
/// when copper chains came in). A data file naming the old id fails to load
/// in 26.3: a recipe, a loot entry, a processor's block match.
const RENAMED_IDS: [(&str, &str); 1] = [("minecraft:chain", "minecraft:iron_chain")];

/// A 1.21.1 block or item id under its 26.3 name ([`RENAMED_IDS`]); other ids
/// as they are.
pub fn renamed_id(id: &str) -> &str {
    RENAMED_IDS
        .iter()
        .find(|(old, _)| *old == id)
        .map_or(id, |(_, new)| new)
}

/// Every string of a data file that is a renamed id ([`RENAMED_IDS`]) set to
/// the new one, in place; whether any was.
pub fn renamed_ids(v: &mut Value) -> bool {
    match v {
        Value::String(s) => match RENAMED_IDS.iter().find(|(old, _)| s == old) {
            Some((_, new)) => {
                *s = (*new).to_owned();
                true
            }
            None => false,
        },
        Value::Array(a) => a.iter_mut().fold(false, |c, x| renamed_ids(x) | c),
        Value::Object(o) => o.values_mut().fold(false, |c, x| renamed_ids(x) | c),
        _ => false,
    }
}

/// Every string of a model or block state file that is a renamed id's block or
/// item model or texture (`minecraft:block/chain`, `item/chain`) set to the
/// new one's, in place; whether any was. 26.3 has only `iron_chain`'s.
pub fn renamed_assets(v: &mut Value) -> bool {
    match v {
        Value::String(s) => {
            let path = s.strip_prefix("minecraft:").unwrap_or(s);
            let renamed = RENAMED_IDS.iter().find_map(|(old, new)| {
                let (old, new) = (
                    old.strip_prefix("minecraft:")?,
                    new.strip_prefix("minecraft:")?,
                );
                ["block/", "item/"].iter().find_map(|kind| {
                    (path.strip_prefix(kind)? == old).then(|| format!("minecraft:{kind}{new}"))
                })
            });
            renamed.map(|new| *s = new).is_some()
        }
        Value::Array(a) => a.iter_mut().fold(false, |c, x| renamed_assets(x) | c),
        Value::Object(o) => {
            // 1.21.1's `template_farmland` (`dirt`, `top`) is 26.3's indented cube, its dirt the side and bottom.
            let farmland = o.get("parent").and_then(Value::as_str).is_some_and(|p| {
                p.strip_prefix("minecraft:").unwrap_or(p) == "block/template_farmland"
            });
            if farmland {
                o.insert(
                    "parent".into(),
                    json!("minecraft:block/template_cube_bottom_top_indented"),
                );
                if let Some(t) = o.get_mut("textures").and_then(Value::as_object_mut)
                    && let Some(dirt) = t.get("dirt").cloned()
                {
                    t.entry("side").or_insert(dirt.clone());
                    t.entry("bottom").or_insert(dirt);
                }
            }
            // A block state variant: 1.21.1's Gson read `"true"` and `"90"`, 26.3's codec does not.
            let mut typed = false;
            if o.contains_key("model") {
                for (key, v) in o.iter_mut() {
                    let new = match (key.as_str(), v.as_str()) {
                        ("uvlock", Some(s)) => s.parse::<bool>().ok().map(Value::from),
                        ("x" | "y" | "weight", Some(s)) => s.parse::<i64>().ok().map(Value::from),
                        _ => None,
                    };
                    typed |= new.map(|new| *v = new).is_some();
                }
            }
            o.values_mut()
                .fold(farmland | typed, |c, x| renamed_assets(x) | c)
        }
        _ => false,
    }
}

/// The fields of 1.21.1's triggers that hold a context-aware predicate (a
/// list of loot conditions, or an entity predicate), `victims` a list of them.
const CONTEXT_FIELDS: [&str; 12] = [
    "player",
    "entity",
    "source",
    "lightning",
    "bystander",
    "zombie",
    "villager",
    "parent",
    "partner",
    "child",
    "projectile",
    "cause",
];

/// A 1.21.1 advancement in 26.3's shape, in place: an `enter_block`
/// criterion names its block as `blocks`, which 26.3 reads as a block list.
/// 26.3 skips the old `block` field, so the criterion matched any block the
/// player entered (Regions Unexplored's "Downer" on the first dive). Every
/// context-aware predicate is one loot condition ([`context_predicate`]):
/// 26.3 refuses the old forms, and with them the whole advancement load.
/// Renamed ids are 26.3's, as in loot tables ([`renamed_ids`]).
pub fn upgrade_advancement(v: &mut Value) -> bool {
    let before = v.clone();
    renamed_ids(v);
    let criteria = v.get_mut("criteria").and_then(Value::as_object_mut);
    for c in criteria.into_iter().flat_map(|o| o.values_mut()) {
        let trigger = c.get("trigger").and_then(Value::as_str);
        let enter_block = matches!(trigger, Some("minecraft:enter_block" | "enter_block"));
        let Some(conditions) = c.get_mut("conditions").and_then(Value::as_object_mut) else {
            continue;
        };
        if enter_block
            && !conditions.contains_key("blocks")
            && let Some(block) = conditions.remove("block")
        {
            conditions.insert("blocks".into(), block);
        }
        for (key, field) in conditions.iter_mut() {
            if key == "victims"
                && let Value::Array(victims) = field
            {
                victims.iter_mut().for_each(context_predicate);
            } else if CONTEXT_FIELDS.contains(&key.as_str()) || condition_list(field) {
                context_predicate(field);
            }
        }
    }
    *v != before
}

/// A list of 1.21.1 loot conditions (each keyed by `condition`), as a
/// trigger's own fields hold them (`location` of `placed_block`).
fn condition_list(v: &Value) -> bool {
    v.as_array()
        .is_some_and(|l| !l.is_empty() && l.iter().all(|c| c.get("condition").is_some()))
}

/// A 1.21.1 context-aware predicate as 26.3 reads it, one loot condition.
/// 1.21.1 took a list of conditions, all of which must hold
/// ([`upgrade_predicate`]), or an entity predicate on the entity itself,
/// which is the entity's `minecraft:entity_properties` condition. A 1.21.1
/// condition is keyed by `condition`, so an object without it, and without
/// a condition's `predicate` or `terms`, is such an entity predicate.
fn context_predicate(p: &mut Value) {
    match p {
        Value::Array(_) => upgrade_predicate(p),
        Value::Object(o) if o.contains_key("condition") => upgrade_condition(p),
        Value::Object(o)
            if !["predicate", "term", "terms"]
                .iter()
                .any(|k| o.contains_key(*k))
                && !o
                    .get("type")
                    .and_then(Value::as_str)
                    .is_some_and(loot_condition) =>
        {
            let mut entity = std::mem::take(p);
            upgrade_entity_predicate(&mut entity);
            *p = json!({"type": "minecraft:entity_properties", "entity": "this",
                "predicate": entity});
        }
        _ => {}
    }
}

/// 26.3's loot condition types, and those 1.21.1 had that 26.3 renamed: a bare object with
/// one of these as its `type` is already a condition, not an entity predicate whose `type`
/// is an entity type (`{"type": "minecraft:wolf"}`).
const LOOT_CONDITIONS: [&str; 23] = [
    "all_of",
    "any_of",
    "damage_source_properties",
    "enchantment_active_check",
    "entity_properties",
    "entity_scores",
    "environment_attribute_check",
    "float_value_check",
    "int_value_check",
    "inverted",
    "killed_by_player",
    "location_check",
    "match_block",
    "match_tool",
    "random_chance",
    "random_chance_with_enchanted_bonus",
    "survives_explosion",
    "table_bonus",
    "time_check",
    "weather_check",
    "block_state_property",
    "value_check",
    "reference",
];

/// Whether `kind` is a vanilla loot condition type ([`LOOT_CONDITIONS`]).
fn loot_condition(kind: &str) -> bool {
    LOOT_CONDITIONS.contains(&kind.strip_prefix("minecraft:").unwrap_or(kind))
}

/// A 1.21.1 loot table in 26.3's shape, in place: `conditions` lists become
/// one `condition` (`all_of` for several), `functions` become `modifier`,
/// and conditions and functions name their kind in `type`. A tool match on
/// silk touch alone, or on shears alone, becomes 26.3's
/// `minecraft:tool/can_silk_touch` or `minecraft:tool/can_shear`. Number
/// providers written as a bare `{min, max}` get their `type`
/// ([`type_number`]).
pub fn upgrade_loot(v: &mut Value) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(upgrade_loot),
        Value::Object(o) => {
            // 1.21.1 built in the empty table (`BuiltInLootTables.EMPTY`); 26.3
            // binds a nested table's name to a loaded table and has no
            // `minecraft:empty`, so the whole loot table load stops on it.
            if o.get("type").and_then(Value::as_str) == Some("minecraft:loot_table")
                && o.get("value").and_then(Value::as_str) == Some("minecraft:empty")
            {
                o.remove("value");
                o.insert("type".to_owned(), json!("minecraft:empty"));
            }
            if let Some(Value::Array(pools)) = o.get_mut("pools") {
                for pool in pools {
                    for key in ["rolls", "bonus_rolls"] {
                        if let Some(n) = pool.get_mut(key) {
                            type_number(n);
                        }
                    }
                }
            }
            if let Some(Value::Array(mut list)) = o.remove("conditions") {
                list.iter_mut().for_each(upgrade_condition);
                let one = match <[Value; 1]>::try_from(list) {
                    Ok([c]) => c,
                    Err(list) => json!({"type": "minecraft:all_of", "terms": list}),
                };
                o.insert("condition".to_owned(), one);
            }
            if let Some(Value::Array(mut list)) = o.remove("functions") {
                for f in &mut list {
                    rename_kind(f, "function");
                    type_function_numbers(f);
                    upgrade_loot(f);
                }
                o.insert("modifier".to_owned(), Value::Array(list));
            }
            for (k, x) in o.iter_mut() {
                if k != "condition" && k != "modifier" {
                    upgrade_loot(x);
                }
            }
        }
        _ => {}
    }
}

/// A number provider in 26.3's shape, in place. 1.21.1 read a `{min, max}`
/// with no `type` as a uniform one (NumberProviders.CODEC's fallback to
/// UniformGenerator); 26.3 dispatches on `type` alone and refuses the table.
/// Bounds nested in a uniform or binomial one get theirs too.
fn type_number(v: &mut Value) {
    let Some(o) = v.as_object_mut() else {
        return;
    };
    if !o.contains_key("type") && o.contains_key("min") && o.contains_key("max") {
        o.insert("type".to_owned(), json!("minecraft:uniform"));
    }
    let kind = o.get("type").and_then(Value::as_str).unwrap_or_default();
    let bounds: &[&str] = match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        "uniform" => &["min", "max"],
        "binomial" => &["n", "p"],
        _ => &[],
    };
    for key in bounds {
        if let Some(b) = o.get_mut(*key) {
            type_number(b);
        }
    }
}

/// The number providers of one loot function ([`type_number`]): the fields
/// its 1.21.1 codec reads with NumberProviders.CODEC. Range bounds such as
/// `limit_count`'s are providers too, the range itself is not.
fn type_function_numbers(f: &mut Value) {
    let kind = f["type"].as_str().unwrap_or_default().to_owned();
    let Some(f) = f.as_object_mut() else {
        return;
    };
    let mut each = |list: &str, key: &str| {
        for x in f
            .get_mut(list)
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if let Some(n) = x.get_mut(key) {
                type_number(n);
            }
        }
    };
    match kind.strip_prefix("minecraft:").unwrap_or(&kind) {
        "set_stew_effect" => each("effects", "duration"),
        "set_attributes" => each("modifiers", "amount"),
        "set_enchantments" => {
            for level in f
                .get_mut("enchantments")
                .and_then(Value::as_object_mut)
                .into_iter()
                .flatten()
            {
                type_number(level.1);
            }
        }
        "limit_count" => {
            if let Some(limit) = f.get_mut("limit") {
                for key in ["min", "max"] {
                    if let Some(n) = limit.get_mut(key) {
                        type_number(n);
                    }
                }
            }
        }
        k => {
            let key = match k {
                "set_count" | "enchanted_count_increase" => "count",
                "set_damage" => "damage",
                "enchant_with_levels" => "levels",
                "set_ominous_bottle_amplifier" => "amplifier",
                _ => return,
            };
            if let Some(n) = f.get_mut(key) {
                type_number(n);
            }
        }
    }
}

/// `{"<key>": kind, ...}` as `{"type": kind, ...}`.
fn rename_kind(v: &mut Value, key: &str) {
    if let Some(o) = v.as_object_mut()
        && !o.contains_key("type")
        && let Some(kind) = o.remove(key)
    {
        o.insert("type".to_owned(), kind);
    }
}

/// A 1.21.1 predicate file (`data/<ns>/predicate/`) in 26.3's shape: its
/// condition as in a loot table ([`upgrade_condition`]), and a list of
/// conditions, which 1.21.1 read as all of them, one `minecraft:all_of`.
pub fn upgrade_predicate(v: &mut Value) {
    if let Value::Array(list) = v {
        let mut list = std::mem::take(list);
        list.iter_mut().for_each(upgrade_condition);
        *v = match <[Value; 1]>::try_from(list) {
            Ok([c]) => c,
            Err(list) => json!({"type": "minecraft:all_of", "terms": list}),
        };
    } else {
        upgrade_condition(v);
    }
}

/// One 1.21.1 loot condition in 26.3's shape. Its kind is namespaced, as
/// vanilla reads a bare `entity_properties`. 26.3 has no
/// `minecraft:reference`: a condition naming a predicate file is that file's
/// id.
fn upgrade_condition(c: &mut Value) {
    rename_kind(c, "condition");
    if let Some(Value::String(kind)) = c.get_mut("type")
        && !kind.contains(':')
    {
        *kind = format!("minecraft:{kind}");
    }
    if c["type"] == "minecraft:reference"
        && let Some(name) = c.get("name").filter(|n| n.is_string())
    {
        *c = name.clone();
        return;
    }
    if let Some(term) = c.get_mut("term") {
        upgrade_condition(term);
    }
    if let Some(Value::Array(terms)) = c.get_mut("terms") {
        terms.iter_mut().for_each(upgrade_condition);
    }
    if c["type"] == "minecraft:match_tool"
        && let Some(named) = named_tool_condition(&c["predicate"])
    {
        *c = json!(named);
    }
    match c["type"].as_str() {
        Some("minecraft:entity_properties") => {
            if let Some(p) = c.get_mut("predicate") {
                upgrade_entity_predicate(p);
            }
        }
        Some("minecraft:damage_source_properties") => {
            for key in ["direct_entity", "source_entity"] {
                if let Some(p) = c["predicate"].get_mut(key) {
                    upgrade_entity_predicate(p);
                }
            }
        }
        _ => {}
    }
}

/// The fields of a 1.21 entity predicate that are, in 26.3, sub-predicates
/// keyed by their registry name (`minecraft:<field>`), as 26.3's own data
/// writes them (`"minecraft:flags": {"is_on_fire": true}`).
const ENTITY_FIELDS: [&str; 15] = [
    "distance",
    "movement",
    "location",
    "stepping_on",
    "movement_affected_by",
    "effects",
    "nbt",
    "flags",
    "equipment",
    "periodic_tick",
    "team",
    "slots",
    "components",
    "predicates",
    "type_specific",
];

/// Entity predicates nested in an entity predicate (1.21 field names).
const ENTITY_NESTED: [&str; 3] = ["vehicle", "passenger", "targeted_entity"];

/// Kinds of 1.21's `type_specific` whose `variant` 26.3 matches as a component
/// (`"minecraft:components": {"minecraft:cat/variant": ...}`).
const VARIANT_KINDS: [&str; 14] = [
    "axolotl",
    "cat",
    "chicken",
    "cow",
    "fox",
    "frog",
    "horse",
    "llama",
    "mooshroom",
    "painting",
    "parrot",
    "pig",
    "rabbit",
    "wolf",
];

/// A 1.21 entity predicate in 26.3's shape, in place: `type` is
/// `minecraft:entity_type`, every other field `minecraft:<field>`, `vehicle`,
/// `passenger` and `targeted_entity` recursively; `type_specific {"type": k,
/// ...}` is `minecraft:type_specific/<k>` (`slime` is `cube_mob`), a variant
/// kind's `variant` and a sheep's `color` go to `minecraft:components`. The
/// game's loot code reads only these keys, so an old-shaped predicate never
/// matched. A predicate already in 26.3's shape stays as it is.
pub fn upgrade_entity_predicate(p: &mut Value) {
    let Some(o) = p.as_object_mut() else {
        return;
    };
    let key = |f: &str| format!("minecraft:{f}");
    if let Some(t) = o.remove("type") {
        o.insert(key("entity_type"), t);
    }
    for f in ENTITY_NESTED {
        if let Some(mut inner) = o.remove(f) {
            upgrade_entity_predicate(&mut inner);
            o.insert(key(f), inner);
        }
    }
    for f in ENTITY_FIELDS {
        if let Some(v) = o.remove(f) {
            o.insert(key(f), v);
        }
    }
    let Some(Value::Object(mut ts)) = o.remove("minecraft:type_specific") else {
        return;
    };
    let kind = ts.remove("type");
    let kind = kind.as_ref().and_then(Value::as_str).unwrap_or("any");
    let kind = match kind.trim_start_matches("minecraft:") {
        "slime" => "cube_mob",
        k => k,
    };
    let component = match kind {
        k if VARIANT_KINDS.contains(&k) => {
            ts.remove("variant").map(|v| (format!("{k}/variant"), v))
        }
        "sheep" => ts.remove("color").map(|v| ("sheep/color".to_owned(), v)),
        _ => None,
    };
    if let Some((name, v)) = component {
        let components = o.entry(key("components")).or_insert_with(|| json!({}));
        if let Some(c) = components.as_object_mut() {
            c.insert(key(&name), v);
        }
    }
    // A player's `looking_at`, a lightning bolt's `entity_struck`.
    for f in ["looking_at", "entity_struck"] {
        if let Some(v) = ts.get_mut(f) {
            upgrade_entity_predicate(v);
        }
    }
    // A variant kind with nothing else to match is the component alone.
    if !ts.is_empty() || !(kind == "any" || VARIANT_KINDS.contains(&kind)) {
        o.insert(key(&format!("type_specific/{kind}")), Value::Object(ts));
    }
}

/// 26.3's named tool conditions for the 1.21.1 predicates they replace.
fn named_tool_condition(predicate: &Value) -> Option<&'static str> {
    let keys: Vec<&str> = predicate.as_object()?.keys().map(String::as_str).collect();
    match keys.as_slice() {
        ["predicates"] => {
            let list = predicate["predicates"]["minecraft:enchantments"].as_array()?;
            let [e] = list.as_slice() else {
                return None;
            };
            let silk = e["enchantments"] == "minecraft:silk_touch"
                && e["levels"]["min"].as_u64().unwrap_or(1) <= 1
                && e["levels"].get("max").is_none()
                && predicate["predicates"].as_object()?.len() == 1;
            silk.then_some("minecraft:tool/can_silk_touch")
        }
        ["items"] => {
            let items = &predicate["items"];
            let shears = items == "minecraft:shears" || *items == json!(["minecraft:shears"]);
            shears.then_some("minecraft:tool/can_shear")
        }
        _ => None,
    }
}

/// Item components in 1.21.1's shape, under every `components` object of a
/// data file (an item stack's, an advancement icon's, a loot function's), in
/// 26.3's, in place; whether any changed:
///
/// - `minecraft:custom_model_data` as a number is 1.21.4's object, the number
///   its one float;
/// - `minecraft:food`'s `using_converts_to` is 1.21.2's
///   `minecraft:use_remainder`, and its `eat_seconds` and `effects` are
///   `minecraft:consumable`'s `consume_seconds` and `on_consume_effects`.
pub fn upgrade_components(v: &mut Value) -> bool {
    match v {
        Value::Array(a) => a.iter_mut().fold(false, |c, x| upgrade_components(x) | c),
        Value::Object(o) => {
            let mut changed = false;
            if let Some(Value::Object(components)) = o.get_mut("components") {
                changed |= item_components(components);
            }
            o.values_mut()
                .fold(changed, |c, x| upgrade_components(x) | c)
        }
        _ => false,
    }
}

fn item_components(c: &mut serde_json::Map<String, Value>) -> bool {
    let mut changed = false;
    if let Some(n) = c.get("minecraft:custom_model_data").and_then(Value::as_f64) {
        c.insert("minecraft:custom_model_data".into(), json!({"floats": [n]}));
        changed = true;
    }
    let Some(Value::Object(food)) = c.get_mut("minecraft:food") else {
        return changed;
    };
    let remainder = food.remove("using_converts_to");
    let seconds = food.remove("eat_seconds");
    let effects = food.remove("effects");
    if let Some(remainder) = remainder {
        c.entry("minecraft:use_remainder").or_insert(remainder);
        changed = true;
    }
    if seconds.is_some() || effects.is_some() {
        let consumable = c.entry("minecraft:consumable").or_insert_with(|| json!({}));
        if let Some(consumable) = consumable.as_object_mut() {
            if let Some(seconds) = seconds {
                consumable.entry("consume_seconds").or_insert(seconds);
            }
            // 1.21.1: [{effect, probability}]; 1.21.2: one apply_effects per entry.
            let applied: Vec<Value> = effects
                .as_ref()
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|e| {
                    json!({"type": "minecraft:apply_effects", "effects": [e["effect"].clone()],
                        "probability": e.get("probability").cloned().unwrap_or(json!(1.0))})
                })
                .collect();
            if !applied.is_empty() {
                consumable
                    .entry("on_consume_effects")
                    .or_insert(Value::Array(applied));
            }
        }
        changed = true;
    }
    changed
}

/// Vanilla tags 1.21.1 had that 26.3 names otherwise, as a data file names
/// them (`#minecraft:<path>`): the old name and 26.3's.
const RENAMED_TAGS: [(&str, &str); 2] = [
    // Removed in 1.21.4: the tall flowers are in #minecraft:flowers.
    ("#minecraft:tall_flowers", "#minecraft:flowers"),
    // 1.21.1's spelling.
    (
        "#minecraft:convertable_to_mud",
        "#minecraft:convertible_to_mud",
    ),
];

/// Every string of a data file naming a renamed vanilla tag ([`RENAMED_TAGS`])
/// set to 26.3's name, in place; whether any was. Data formats of mods
/// (a mod's own `tag` fields) are covered alike, since the string is the tag.
pub fn renamed_tags(v: &mut Value) -> bool {
    match v {
        Value::String(s) => match RENAMED_TAGS.iter().find(|(old, _)| s == old) {
            Some((_, new)) => {
                *s = (*new).to_owned();
                true
            }
            None => false,
        },
        Value::Array(a) => a.iter_mut().fold(false, |c, x| renamed_tags(x) | c),
        Value::Object(o) => o.values_mut().fold(false, |c, x| renamed_tags(x) | c),
        _ => false,
    }
}

/// A 1.21.1 painting variant (`id`, its file's id) in 26.3's shape, in place;
/// whether it changed. 1.21.1 showed a painting's title and author from the
/// language keys `painting.<namespace>.<path>.title` and `.author`, yellow
/// and grey; 26.3 reads them from the file, so the file gains them.
pub fn upgrade_painting_variant(v: &mut Value, id: &str) -> bool {
    let Some(o) = v.as_object_mut() else {
        return false;
    };
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    let mut changed = false;
    for (field, color) in [("title", "yellow"), ("author", "gray")] {
        if !o.contains_key(field) {
            let key = format!("painting.{namespace}.{path}.{field}");
            o.insert(field.into(), json!({"translate": key, "color": color}));
            changed = true;
        }
    }
    changed
}

/// A 1.21.1 `minecraft:smithing_trim` recipe in 26.3's shape, in place;
/// whether it changed. 1.21.1 tied the template to its pattern through the
/// pattern's `template_item`; 26.3's recipe names its `pattern`. `pattern_of`
/// gives the pattern whose `template_item` is an item id; vanilla's templates
/// are `minecraft:<pattern>_armor_trim_smithing_template`.
pub fn upgrade_smithing_trim(
    recipe: &mut Value,
    pattern_of: &dyn Fn(&str) -> Option<String>,
) -> bool {
    if recipe["type"] != "minecraft:smithing_trim" || recipe.get("pattern").is_some() {
        return false;
    }
    let template = match &recipe["template"] {
        Value::String(id) if !id.starts_with('#') => id.clone(),
        Value::Object(o) => match o.get("item") {
            Some(Value::String(id)) => id.clone(),
            _ => return false,
        },
        _ => return false,
    };
    let vanilla = template
        .strip_prefix("minecraft:")
        .and_then(|t| t.strip_suffix("_armor_trim_smithing_template"))
        .map(|p| format!("minecraft:{p}"));
    match pattern_of(&template).or(vanilla) {
        Some(pattern) => {
            recipe["pattern"] = json!(pattern);
            true
        }
        None => false,
    }
}
