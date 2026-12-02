use super::*;
use crate::{FluidKey, ItemKey};

fn item(slot: u32) -> RecipeViewerStack {
    RecipeViewerStack::Item(ItemStack::of(ItemKey(slot)))
}
fn fluid(amount: u32) -> RecipeViewerStack {
    RecipeViewerStack::Fluid(FluidStack::new(FluidKey(0), amount))
}
fn slots(n: usize, stack: fn() -> RecipeViewerStack) -> Vec<RecipeViewerInput> {
    (0..n)
        .map(|_| RecipeViewerInput::new(vec![stack()]))
        .collect()
}
fn outputs(n: usize, stack: fn() -> RecipeViewerStack) -> Vec<RecipeViewerOutput> {
    (0..n)
        .map(|_| RecipeViewerOutput::new(vec![stack()]))
        .collect()
}
fn category(id: &str, recipe: RecipeViewerRecipe) -> RecipeViewerCategory {
    let mut category = RecipeViewerCategory::new(
        id,
        Text::translate("mymod.recipe.crushing", Vec::new()),
        ItemStack::of(ItemKey(1)),
    );
    category.recipes.push(recipe);
    category
}

/// Every field a category has, at its bounds, passes: what a sequenced assembly with fluids,
/// a kept tool, a hidden loop input, junk and a 9 by 9 grid needs.
#[test]
fn a_category_using_every_field_at_its_bounds_is_accepted() {
    let mut recipe = RecipeViewerRecipe::new(
        slots(80, || item(2)),
        outputs(RECIPE_VIEWER_MAX_OUTPUTS as usize, || item(3)),
    );
    recipe.recipe_id = Some("mymod:crushing/stone".into());
    recipe.grid = Some((9, 9));
    recipe.inputs[0].alternatives = (0..64).map(item).collect();
    recipe.inputs[0].tag = Some("#c:stones".into());
    recipe.inputs[0].notes = vec![Text::literal("tooltip")];
    recipe.inputs[1].role = RecipeViewerRole::Kept;
    recipe.inputs[2].role = RecipeViewerRole::Catalyst;
    recipe.inputs[3].role = RecipeViewerRole::Display;
    recipe.inputs[4].role = RecipeViewerRole::Hidden;
    for slot in &mut recipe.inputs[5..20] {
        slot.alternatives = vec![fluid(250)];
    }
    for slot in &mut recipe.outputs[..16] {
        slot.alternatives = vec![fluid(1000)];
    }
    recipe.outputs[16].chance = 0.0;
    recipe.outputs[17].count = Some((1, 3));
    recipe.outputs[18].unknown = true;
    recipe.notes = vec![RecipeViewerNote {
        text: Text::translate("mymod.recipe.heated", Vec::new()),
        colour: 0xE88300,
    }];
    recipe.steps = (0..RECIPE_VIEWER_MAX_STEPS)
        .map(|_| {
            RecipeViewerStep::new(
                Text::literal("Deploying"),
                ItemStack::of(ItemKey(4)),
                Vec::new(),
            )
        })
        .collect();
    recipe.steps[0].inputs = vec![RecipeViewerInput::new(vec![fluid(100)])];
    recipe.repeat = 5;
    let mut category = category("mymod:crushing", recipe);
    category.subtitle = Some(Text::literal("subtitle"));
    category.icon.push(ItemStack::of(ItemKey(5)));
    category.catalysts = vec![ItemStack::of(ItemKey(6)), ItemStack::of(ItemKey(7))];
    assert_eq!(category.check(), Ok(()));
}

/// One past each bound refuses the whole category, naming the recipe and what is over.
#[test]
fn one_past_each_bound_refuses_the_category() {
    let too_many = |what, found, most| RecipeViewerProblem::TooMany { what, found, most };
    let mut with_step_input = RecipeViewerRecipe::new(slots(81, || item(2)), Vec::new());
    with_step_input.steps = vec![RecipeViewerStep::new(
        Text::literal("Pressing"),
        ItemStack::of(ItemKey(4)),
        slots(1, || item(2)),
    )];
    let mut steps = RecipeViewerRecipe::new(Vec::new(), Vec::new());
    steps.steps = (0..17)
        .map(|_| {
            RecipeViewerStep::new(Text::literal("Step"), ItemStack::of(ItemKey(4)), Vec::new())
        })
        .collect();
    let mut alternatives = RecipeViewerRecipe::new(slots(1, || item(2)), Vec::new());
    alternatives.inputs[0].alternatives = (0..65).map(item).collect();
    let mut grid = RecipeViewerRecipe::new(Vec::new(), Vec::new());
    grid.grid = Some((10, 1));
    let mut chance = RecipeViewerRecipe::new(Vec::new(), outputs(1, || item(3)));
    chance.outputs[0].chance = 1.5;
    let cases = [
        (with_step_input, too_many(RecipeViewerPart::Inputs, 82, 81)),
        (
            RecipeViewerRecipe::new(Vec::new(), outputs(33, || item(3))),
            too_many(RecipeViewerPart::Outputs, 33, 32),
        ),
        (
            RecipeViewerRecipe::new(slots(17, || fluid(1)), Vec::new()),
            too_many(RecipeViewerPart::FluidInputs, 17, 16),
        ),
        (
            RecipeViewerRecipe::new(Vec::new(), outputs(17, || fluid(1))),
            too_many(RecipeViewerPart::FluidOutputs, 17, 16),
        ),
        (steps, too_many(RecipeViewerPart::Steps, 17, 16)),
        (
            alternatives,
            too_many(RecipeViewerPart::Alternatives, 65, 64),
        ),
        (
            grid,
            RecipeViewerProblem::Grid {
                width: 10,
                height: 1,
            },
        ),
        (chance, RecipeViewerProblem::Chance(1.5)),
    ];
    for (recipe, problem) in cases {
        let mut category = category(
            "mymod:crushing",
            RecipeViewerRecipe::new(Vec::new(), Vec::new()),
        );
        category.recipes.push(recipe);
        assert_eq!(
            category.check(),
            Err(RecipeViewerRefusal::Recipe { recipe: 1, problem })
        );
    }

    let empty = || RecipeViewerRecipe::new(Vec::new(), Vec::new());
    assert_eq!(
        category("crushing", empty()).check(),
        Err(RecipeViewerRefusal::NotNamespaced)
    );
    let mut no_icon = category("mymod:crushing", empty());
    no_icon.icon.clear();
    assert_eq!(
        no_icon.check(),
        Err(RecipeViewerRefusal::Icon { stacks: 0 })
    );
    let mut three = category("mymod:crushing", empty());
    three.icon = vec![ItemStack::of(ItemKey(1)); 3];
    assert_eq!(three.check(), Err(RecipeViewerRefusal::Icon { stacks: 3 }));
}

/// The list keeps dispatch order; a second category with an id given before is refused in
/// favour of the first, naming the mod kept, and so is one over the bounds.
#[test]
fn the_first_of_two_categories_with_one_id_wins_and_refusals_are_kept_beside_the_list() {
    let empty = || RecipeViewerRecipe::new(Vec::new(), Vec::new());
    let mut over = category("viewer:big", empty());
    over.icon.clear();
    let given = vec![
        Answered {
            answer: category("create:milling", empty()),
            mod_id: "create",
        },
        Answered {
            answer: category("create:milling", empty()),
            mod_id: "addon",
        },
        Answered {
            answer: over,
            mod_id: "addon",
        },
        Answered {
            answer: category("addon:grinding", empty()),
            mod_id: "addon",
        },
    ];
    let list = RecipeViewerCategories::collect(7, given);
    assert_eq!(list.version, 7);
    let kept: Vec<_> = list
        .categories
        .iter()
        .map(|c| (c.mod_id.as_str(), c.category.id.as_str()))
        .collect();
    assert_eq!(
        kept,
        [("create", "create:milling"), ("addon", "addon:grinding")]
    );
    assert_eq!(
        list.refused.to_vec(),
        vec![
            RefusedRecipeCategory {
                mod_id: "addon".into(),
                id: "create:milling".into(),
                reason: RecipeViewerRefusal::Duplicate {
                    kept: "create".into()
                },
            },
            RefusedRecipeCategory {
                mod_id: "addon".into(),
                id: "viewer:big".into(),
                reason: RecipeViewerRefusal::Icon { stacks: 0 },
            },
        ]
    );
}
