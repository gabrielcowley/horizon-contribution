use super::*;

/// The layer of `files` (path, JSON) made for 1.21.1.
fn layer(files: &[(&str, Value)]) -> Layer {
    let files = files
        .iter()
        .map(|(p, v)| ((*p).to_owned(), serde_json::to_vec(v).unwrap()))
        .collect();
    upgrade("1.21.1", &files)
}

/// The upgraded file at `path`.
fn file(layer: &Layer, path: &str) -> Value {
    serde_json::from_slice(&layer.files[path])
        .unwrap_or_else(|_| panic!("{path} is not in the layer"))
}

#[test]
fn another_game_leaves_the_layer_as_it_is() {
    let files = [(
        "data/m/recipe/a.json".to_owned(),
        br#"{"type":"minecraft:smelting","ingredient":{"item":"m:x"}}"#.to_vec(),
    )]
    .into_iter()
    .collect();
    assert_eq!(upgrade("26.3", &files), Layer::default());
}

#[test]
fn a_recipe_keeps_its_neoforge_conditions_and_gets_26_3_ingredients() {
    let conditions = json!([{"type": "neoforge:mod_loaded", "modid": "other"}]);
    let l = layer(&[(
        "data/m/recipe/other/pie.json",
        json!({"type": "minecraft:crafting_shaped", "pattern": ["#"], "neoforge:conditions": conditions,
            "key": {"#": {"item": "minecraft:chain"}}, "result": {"id": "other:pie"}}),
    )]);
    let pie = file(&l, "data/m/recipe/other/pie.json");
    assert_eq!(pie["neoforge:conditions"], conditions);
    assert_eq!(pie["key"]["#"], "minecraft:iron_chain");
}

#[test]
fn a_list_of_one_tag_is_the_tag_and_a_mixed_list_becomes_a_tag_of_the_recipe() {
    let l = layer(&[
        (
            "data/m/recipe/nugget.json",
            json!({"type": "minecraft:smelting", "ingredient": [{"tag": "m:plates"}], "result": {"id": "m:n"}}),
        ),
        (
            "data/m/recipe/battery.json",
            json!({"type": "minecraft:crafting_shaped", "pattern": ["R"], "result": {"id": "m:b"},
                "key": {"R": [{"tag": "c:dusts/redstone"}, {"item": "m:gem"}]}}),
        ),
    ]);
    assert_eq!(
        file(&l, "data/m/recipe/nugget.json")["ingredient"],
        "#m:plates"
    );
    assert_eq!(
        file(&l, "data/m/recipe/battery.json")["key"]["R"],
        "#m:upgraded_recipes/battery/0"
    );
    assert_eq!(
        file(&l, "data/m/tags/item/upgraded_recipes/battery/0.json")["values"],
        json!(["#c:dusts/redstone", "m:gem"])
    );
}

#[test]
fn a_vanilla_recipe_with_no_26_3_form_is_left_out_and_a_modded_one_kept() {
    let l = layer(&[
        (
            "data/m/recipe/odd.json",
            json!({"type": "minecraft:smelting", "ingredient": {"type": "m:custom"}, "result": {"id": "m:n"}}),
        ),
        (
            "data/m/recipe/own.json",
            json!({"type": "m:pot", "ingredient": {"type": "m:custom"}}),
        ),
        ("data/m/recipe/broken.json", json!(null)),
    ]);
    assert!(l.left_out["data/m/recipe/odd.json"].contains("no 26.3 form"));
    assert!(l.gone.contains("data/m/recipe/odd.json"));
    assert!(!l.files.contains_key("data/m/recipe/own.json"));
    assert!(!l.left_out.contains_key("data/m/recipe/own.json"));
    let unparsed = upgrade(
        "1.21.1",
        &[("data/m/loot_table/x.json".to_owned(), b"{".to_vec())]
            .into_iter()
            .collect(),
    );
    assert!(unparsed.left_out["data/m/loot_table/x.json"].starts_with("not JSON"));
}

#[test]
fn a_smithing_trim_names_the_pattern_whose_template_item_is_its_template() {
    let l = layer(&[
        (
            "data/m/recipe/trim.json",
            json!({"type": "minecraft:smithing_trim", "template": {"item": "m:gear_template"},
                "base": {"tag": "minecraft:trimmable_armor"}, "addition": {"tag": "minecraft:trim_materials"}}),
        ),
        (
            "data/m/trim_pattern/gear.json",
            json!({"asset_id": "m:gear", "template_item": "m:gear_template"}),
        ),
        (
            "data/m/recipe/coast.json",
            json!({"type": "minecraft:smithing_trim", "template": "minecraft:coast_armor_trim_smithing_template",
                "base": "#minecraft:trimmable_armor", "addition": "#minecraft:trim_materials"}),
        ),
    ]);
    let trim = file(&l, "data/m/recipe/trim.json");
    assert_eq!(trim["pattern"], "m:gear");
    assert_eq!(trim["template"], "m:gear_template");
    assert_eq!(
        file(&l, "data/m/recipe/coast.json")["pattern"],
        "minecraft:coast"
    );
}

#[test]
fn item_components_take_their_26_3_shape_in_any_data_file() {
    let l = layer(&[
        (
            "data/m/advancement/root.json",
            json!({"display": {"icon": {"id": "m:cable", "components": {"minecraft:custom_model_data": 1}}}}),
        ),
        (
            "data/m/recipe/pot/tea.json",
            json!({"type": "m:pot", "result": {"id": "m:tea", "components": {"minecraft:food": {
                "nutrition": 0, "saturation": 0, "eat_seconds": 0.8,
                "using_converts_to": {"id": "m:cup"},
                "effects": [{"effect": {"id": "minecraft:speed", "duration": 20}, "probability": 0.5}]}}}}),
        ),
    ]);
    let icon = file(&l, "data/m/advancement/root.json");
    assert_eq!(
        icon["display"]["icon"]["components"]["minecraft:custom_model_data"],
        json!({"floats": [1.0]})
    );
    let tea = &file(&l, "data/m/recipe/pot/tea.json")["result"]["components"];
    assert_eq!(
        tea["minecraft:food"],
        json!({"nutrition": 0, "saturation": 0})
    );
    assert_eq!(tea["minecraft:use_remainder"], json!({"id": "m:cup"}));
    assert_eq!(tea["minecraft:consumable"]["consume_seconds"], 0.8);
    assert_eq!(
        tea["minecraft:consumable"]["on_consume_effects"],
        json!([{"type": "minecraft:apply_effects", "probability": 0.5,
            "effects": [{"id": "minecraft:speed", "duration": 20}]}])
    );
}

#[test]
fn a_painting_variant_gains_the_title_and_author_1_21_1_showed() {
    let l = layer(&[
        (
            "data/m/painting_variant/altar.json",
            json!({"asset_id": "m:altar", "width": 4, "height": 2}),
        ),
        (
            "data/m/painting_variant/own.json",
            json!({"asset_id": "m:own", "width": 1, "height": 1, "title": "Own", "author": "Me"}),
        ),
    ]);
    let altar = file(&l, "data/m/painting_variant/altar.json");
    assert_eq!(
        altar["title"],
        json!({"translate": "painting.m.altar.title", "color": "yellow"})
    );
    assert_eq!(
        altar["author"],
        json!({"translate": "painting.m.altar.author", "color": "gray"})
    );
    assert!(!l.files.contains_key("data/m/painting_variant/own.json"));
}

#[test]
fn removed_vanilla_tags_move_and_are_renamed_in_every_data_file() {
    let l = layer(&[
        (
            "data/minecraft/tags/item/tall_flowers.json",
            json!({"replace": false, "values": ["#m:tall"]}),
        ),
        (
            "data/minecraft/tags/item/flowers.json",
            json!({"replace": false, "values": ["m:rose"]}),
        ),
        (
            "data/minecraft/tags/block/tall_flowers.json",
            json!({"replace": false, "values": ["#m:tall"]}),
        ),
        (
            "data/minecraft/tags/block/convertable_to_mud.json",
            json!({"values": ["m:soil"]}),
        ),
        (
            "data/minecraft/tags/item/trim_templates.json",
            json!({"values": ["m:gear_template"]}),
        ),
        (
            "data/m/materials/vanilla.json",
            json!([{"tag": "#minecraft:tall_flowers"}]),
        ),
        (
            "data/m/presets/ruins.json",
            json!({"blocks": ["#minecraft:convertable_to_mud"]}),
        ),
    ]);
    assert_eq!(
        file(&l, "data/minecraft/tags/item/flowers.json")["values"],
        json!(["m:rose", "#m:tall"])
    );
    assert_eq!(
        file(&l, "data/minecraft/tags/block/flowers.json")["values"],
        json!(["#m:tall"])
    );
    assert_eq!(
        file(&l, "data/minecraft/tags/block/convertible_to_mud.json")["values"],
        json!(["m:soil"])
    );
    for old in [
        "data/minecraft/tags/item/tall_flowers.json",
        "data/minecraft/tags/block/tall_flowers.json",
        "data/minecraft/tags/block/convertable_to_mud.json",
        "data/minecraft/tags/item/trim_templates.json",
    ] {
        assert!(l.gone.contains(old) && !l.files.contains_key(old), "{old}");
    }
    assert_eq!(
        l.left_out.keys().collect::<Vec<_>>(),
        ["data/minecraft/tags/item/trim_templates.json"]
    );
    assert_eq!(
        file(&l, "data/m/materials/vanilla.json"),
        json!([{"tag": "#minecraft:flowers"}])
    );
    assert_eq!(
        file(&l, "data/m/presets/ruins.json")["blocks"],
        json!(["#minecraft:convertible_to_mud"])
    );
}

#[test]
fn loot_tables_advancements_predicates_and_tags_take_26_3_shape() {
    let l = layer(&[
        (
            "data/m/loot_table/blocks/x.json",
            json!({"pools": [{"rolls": 1, "entries": [{"type": "minecraft:item", "name": "minecraft:chain"}],
                "conditions": [{"condition": "minecraft:survives_explosion"}]}]}),
        ),
        (
            "data/m/advancement/enter.json",
            json!({"criteria": {"in": {"trigger": "minecraft:enter_block", "conditions": {"block": "m:goo"}}}}),
        ),
        (
            "data/m/predicate/both.json",
            json!([{"condition": "minecraft:random_chance", "chance": 0.5}, {"condition": "killed_by_player"}]),
        ),
        (
            "data/m/tags/item/chains.json",
            json!({"values": ["minecraft:chain"]}),
        ),
        ("data/m/species/x.json", json!({"name": "minecraft:chain"})),
    ]);
    let pool = &file(&l, "data/m/loot_table/blocks/x.json")["pools"][0];
    assert_eq!(
        pool["condition"],
        json!({"type": "minecraft:survives_explosion"})
    );
    assert_eq!(pool["entries"][0]["name"], "minecraft:iron_chain");
    let enter = file(&l, "data/m/advancement/enter.json");
    assert_eq!(enter["criteria"]["in"]["conditions"]["blocks"], "m:goo");
    assert_eq!(
        file(&l, "data/m/predicate/both.json")["type"],
        "minecraft:all_of"
    );
    assert_eq!(
        file(&l, "data/m/tags/item/chains.json")["values"],
        json!(["minecraft:iron_chain"])
    );
    // A mod's own format keeps its ids: its reader decides.
    assert!(!l.files.contains_key("data/m/species/x.json"));
}
