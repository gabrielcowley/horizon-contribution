//! Recipe categories a mod gives whatever recipe viewer is installed, and lookups a mod asks of
//! it (`recipe_viewer_categories`, `recipe_lookup`, `RecipesClientHost::recipe_viewer_categories`
//! and `show_recipes`). The game draws none of it: a viewer mod does.
use crate::{FluidStack, ItemStack, Text};
use std::collections::HashSet;
use std::sync::Arc;

/// One recipe category a mod gives every installed recipe viewer (`recipe_viewer_categories`):
/// its recipes as slots, without positions or pictures, so each viewer lays it out its own way.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct RecipeViewerCategory {
    /// A namespaced id (`mymod:crushing`), unique among every mod's categories.
    pub id: String,
    /// The category's name, a translation key where it has one.
    pub title: Text,
    /// A second line under the name, if any.
    pub subtitle: Option<Text>,
    /// The icon: one stack, or two drawn one over the other (the first behind).
    pub icon: Vec<ItemStack>,
    /// The blocks and items that make these recipes (a machine), shown beside the category and
    /// found by a lookup of their uses; components are kept (a renamed stack).
    pub catalysts: Vec<ItemStack>,
    /// The recipes, in the order to show them.
    pub recipes: Vec<RecipeViewerRecipe>,
}

impl RecipeViewerCategory {
    /// A category with this id, title and icon, and no subtitle, catalysts or recipes: set those
    /// fields after.
    pub fn new(id: impl Into<String>, title: Text, icon: ItemStack) -> Self {
        Self {
            id: id.into(),
            title,
            subtitle: None,
            icon: vec![icon],
            catalysts: Vec::new(),
            recipes: Vec::new(),
        }
    }

    /// Whether the category is within the bounds every viewer can rely on
    /// ([`RecipeViewerRefusal`]). The game refuses a category over them whole, never cut.
    pub fn check(&self) -> Result<(), RecipeViewerRefusal> {
        if !is_namespaced(&self.id) {
            return Err(RecipeViewerRefusal::NotNamespaced);
        }
        if self.icon.is_empty() || self.icon.len() > 2 {
            return Err(RecipeViewerRefusal::Icon {
                stacks: count(self.icon.len()),
            });
        }
        for (index, recipe) in self.recipes.iter().enumerate() {
            recipe
                .check()
                .map_err(|problem| RecipeViewerRefusal::Recipe {
                    recipe: count(index),
                    problem,
                })?;
        }
        Ok(())
    }
}

/// One recipe of a [`RecipeViewerCategory`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct RecipeViewerRecipe {
    /// The recipe's id, where it is a recipe in force, for a viewer's "+" through
    /// `transfer_recipe_id`; None for one made for showing only.
    pub recipe_id: Option<String>,
    /// For a shaped recipe, its grid's width and height, 1 to 9 each: the first
    /// `width * height` inputs fill it row by row, and the rest are shown beside it.
    pub grid: Option<(u32, u32)>,
    /// The inputs, at most [`RECIPE_VIEWER_MAX_INPUTS`] counting the steps' own.
    pub inputs: Vec<RecipeViewerInput>,
    /// The outputs, at most [`RECIPE_VIEWER_MAX_OUTPUTS`].
    pub outputs: Vec<RecipeViewerOutput>,
    /// Lines shown with the recipe (a heat level, a time), each with its colour.
    pub notes: Vec<RecipeViewerNote>,
    /// For a recipe made in several steps (sequenced assembly), the steps in order, at most
    /// [`RECIPE_VIEWER_MAX_STEPS`]. A viewer that ignores them still shows the inputs and outputs whole.
    pub steps: Vec<RecipeViewerStep>,
    /// How many times the steps run in a row: 1 for once.
    pub repeat: u32,
}

impl RecipeViewerRecipe {
    /// A recipe with these inputs and outputs, shapeless, with no id, notes or steps: set those
    /// fields after.
    pub fn new(inputs: Vec<RecipeViewerInput>, outputs: Vec<RecipeViewerOutput>) -> Self {
        Self {
            recipe_id: None,
            grid: None,
            inputs,
            outputs,
            notes: Vec::new(),
            steps: Vec::new(),
            repeat: 1,
        }
    }

    fn check(&self) -> Result<(), RecipeViewerProblem> {
        if let Some((width, height)) = self.grid
            && (!(1..=RECIPE_VIEWER_MAX_GRID).contains(&width)
                || !(1..=RECIPE_VIEWER_MAX_GRID).contains(&height))
        {
            return Err(RecipeViewerProblem::Grid { width, height });
        }
        let inputs = || {
            self.inputs
                .iter()
                .chain(self.steps.iter().flat_map(|step| &step.inputs))
        };
        let limit = |what, found: usize, most: u32| {
            if found > most as usize {
                Err(RecipeViewerProblem::TooMany {
                    what,
                    found: count(found),
                    most,
                })
            } else {
                Ok(())
            }
        };
        limit(
            RecipeViewerPart::Inputs,
            inputs().count(),
            RECIPE_VIEWER_MAX_INPUTS,
        )?;
        limit(
            RecipeViewerPart::Outputs,
            self.outputs.len(),
            RECIPE_VIEWER_MAX_OUTPUTS,
        )?;
        limit(
            RecipeViewerPart::Steps,
            self.steps.len(),
            RECIPE_VIEWER_MAX_STEPS,
        )?;
        let fluid = |alternatives: &[RecipeViewerStack]| {
            alternatives
                .iter()
                .any(|stack| matches!(stack, RecipeViewerStack::Fluid(_)))
        };
        let fluid_inputs = inputs().filter(|slot| fluid(&slot.alternatives)).count();
        limit(
            RecipeViewerPart::FluidInputs,
            fluid_inputs,
            RECIPE_VIEWER_MAX_FLUIDS,
        )?;
        let fluid_outputs = self
            .outputs
            .iter()
            .filter(|slot| fluid(&slot.alternatives))
            .count();
        limit(
            RecipeViewerPart::FluidOutputs,
            fluid_outputs,
            RECIPE_VIEWER_MAX_FLUIDS,
        )?;
        let alternatives = inputs()
            .map(|slot| slot.alternatives.len())
            .chain(self.outputs.iter().map(|slot| slot.alternatives.len()))
            .max()
            .unwrap_or(0);
        limit(
            RecipeViewerPart::Alternatives,
            alternatives,
            RECIPE_VIEWER_MAX_ALTERNATIVES,
        )?;
        if let Some(chance) = self
            .outputs
            .iter()
            .map(|output| output.chance)
            .find(|chance| !(0.0..=1.0).contains(chance))
        {
            return Err(RecipeViewerProblem::Chance(chance));
        }
        Ok(())
    }
}

/// What fills a slot: an item stack, its count and components kept, or a fluid stack, its
/// amount in millibuckets and its components (a potion's) kept.
#[derive(Clone, Debug, PartialEq)]
// exhaustive: a slot holds items or fluids, matched without a wildcard
#[derive(horizon_mod_api_macros::Wire)]
pub enum RecipeViewerStack {
    /// An item stack.
    Item(ItemStack),
    /// A fluid stack.
    Fluid(FluidStack),
}

/// How a viewer treats an input slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
// exhaustive: a closed set viewers draw, matched without a wildcard
#[derive(horizon_mod_api_macros::Wire)]
pub enum RecipeViewerRole {
    /// Used up by the recipe.
    #[default]
    Consumed,
    /// Needed but kept (a held tool): shown marked as not used up.
    Kept,
    /// Shown, and found by a lookup of its uses, but not part of the input (a blaze cake).
    Catalyst,
    /// Only shown (a blaze burner under a basin).
    Display,
    /// Not drawn, but found by a lookup of its uses (the inputs a later loop of the steps uses).
    Hidden,
}

/// An input slot of a recipe or step.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct RecipeViewerInput {
    /// What the slot accepts, cycled through by the viewer; at most [`RECIPE_VIEWER_MAX_ALTERNATIVES`]. A slot
    /// with none is drawn empty.
    pub alternatives: Vec<RecipeViewerStack>,
    /// The tag the alternatives come from (`#c:ingots/iron`), for the tooltip.
    pub tag: Option<String>,
    /// Tooltip lines.
    pub notes: Vec<Text>,
    /// How the slot is treated.
    pub role: RecipeViewerRole,
}

impl RecipeViewerInput {
    /// A consumed slot accepting any of `alternatives`, with no tag or notes.
    pub fn new(alternatives: Vec<RecipeViewerStack>) -> Self {
        Self {
            alternatives,
            tag: None,
            notes: Vec::new(),
            role: RecipeViewerRole::Consumed,
        }
    }
}

/// An output slot of a recipe.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct RecipeViewerOutput {
    /// What the slot gives, cycled through by the viewer; at most [`RECIPE_VIEWER_MAX_ALTERNATIVES`].
    pub alternatives: Vec<RecipeViewerStack>,
    /// The chance it is given, 0 to 1; 1 for every time. Viewers format it themselves.
    pub chance: f32,
    /// How many are given, from the first to the second inclusive, where it varies; None for
    /// the stack's own count.
    pub count: Option<(u32, u32)>,
    /// Tooltip lines.
    pub notes: Vec<Text>,
    /// Draw "?" over the slot: an unknown result (junk of a sequenced assembly).
    pub unknown: bool,
}

impl RecipeViewerOutput {
    /// A slot given every time, cycling through `alternatives`, with no count range or notes.
    pub fn new(alternatives: Vec<RecipeViewerStack>) -> Self {
        Self {
            alternatives,
            chance: 1.0,
            count: None,
            notes: Vec::new(),
            unknown: false,
        }
    }
}

/// A line shown with a recipe.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct RecipeViewerNote {
    /// The line.
    pub text: Text,
    /// Its colour, `0xRRGGBB`.
    pub colour: u32,
}

impl RecipeViewerNote {
    /// The line `text` in colour `0xRRGGBB`.
    pub fn new(text: Text, colour: u32) -> Self {
        Self { text, colour }
    }
}

/// One step of a recipe made in several steps (sequenced assembly).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct RecipeViewerStep {
    /// The step's name ("Deploying").
    pub title: Text,
    /// The block or item that does the step, drawn as its picture.
    pub station: ItemStack,
    /// The step's own inputs (the deployed item, the spouted fluid).
    pub inputs: Vec<RecipeViewerInput>,
}

impl RecipeViewerStep {
    /// A step named `title`, done by `station`, with these inputs.
    pub fn new(title: Text, station: ItemStack, inputs: Vec<RecipeViewerInput>) -> Self {
        Self {
            title,
            station,
            inputs,
        }
    }
}

/// The most inputs a recipe may have, its steps' own counted.
pub const RECIPE_VIEWER_MAX_INPUTS: u32 = 81;
/// The most outputs a recipe may have.
pub const RECIPE_VIEWER_MAX_OUTPUTS: u32 = 32;
/// The most input slots holding a fluid a recipe may have, and the most such output slots.
pub const RECIPE_VIEWER_MAX_FLUIDS: u32 = 16;
/// The most steps a recipe may have.
pub const RECIPE_VIEWER_MAX_STEPS: u32 = 16;
/// The most alternatives a slot may cycle through.
pub const RECIPE_VIEWER_MAX_ALTERNATIVES: u32 = 64;
/// The widest and tallest a recipe's grid may be.
pub const RECIPE_VIEWER_MAX_GRID: u32 = 9;

/// Why the game refused a [`RecipeViewerCategory`] whole.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum RecipeViewerRefusal {
    /// Its id has no namespace (`mymod:`) or an empty part.
    NotNamespaced,
    /// An earlier category, of this mod or the one named, has the same id.
    Duplicate {
        /// The mod whose category was kept.
        kept: String,
    },
    /// Its icon is not one or two stacks.
    Icon {
        /// How many stacks it has.
        stacks: u32,
    },
    /// A recipe of it is over the bounds.
    Recipe {
        /// The recipe's index in the category.
        recipe: u32,
        /// What is wrong with it.
        problem: RecipeViewerProblem,
    },
}

/// What is wrong with a recipe the game refused ([`RecipeViewerRefusal::Recipe`]).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum RecipeViewerProblem {
    /// It has more of a part than the bounds allow.
    TooMany {
        /// The part.
        what: RecipeViewerPart,
        /// How many it has (for alternatives, the most of any slot).
        found: u32,
        /// The most allowed.
        most: u32,
    },
    /// Its grid is not 1 to [`RECIPE_VIEWER_MAX_GRID`] each way.
    Grid {
        /// The grid's width.
        width: u32,
        /// The grid's height.
        height: u32,
    },
    /// An output's chance is not 0 to 1.
    Chance(f32),
}

/// A part of a recipe the bounds limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum RecipeViewerPart {
    /// Inputs, the steps' own counted ([`RECIPE_VIEWER_MAX_INPUTS`]).
    Inputs,
    /// Outputs ([`RECIPE_VIEWER_MAX_OUTPUTS`]).
    Outputs,
    /// Input slots holding a fluid ([`RECIPE_VIEWER_MAX_FLUIDS`]).
    FluidInputs,
    /// Output slots holding a fluid ([`RECIPE_VIEWER_MAX_FLUIDS`]).
    FluidOutputs,
    /// Steps ([`RECIPE_VIEWER_MAX_STEPS`]).
    Steps,
    /// Alternatives in one slot ([`RECIPE_VIEWER_MAX_ALTERNATIVES`]).
    Alternatives,
}

/// A category as a viewer reads it, with the mod that gave it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct PublishedRecipeCategory {
    /// The `[mod] id` of the mod that gave it.
    pub mod_id: String,
    /// The category.
    pub category: RecipeViewerCategory,
}

/// A category the game refused, and why.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct RefusedRecipeCategory {
    /// The `[mod] id` of the mod that gave it.
    pub mod_id: String,
    /// The category's id as given.
    pub id: String,
    /// Why it was refused.
    pub reason: RecipeViewerRefusal,
}

/// Every mod's recipe categories, as `RecipesClientHost::recipe_viewer_categories` returns
/// them: shared, and the same list until `version` changes.
#[derive(Clone, Debug, Default, PartialEq)]
// exhaustive: the game builds it with a literal; mods only read it
#[derive(horizon_mod_api_macros::Wire)]
pub struct RecipeViewerCategories {
    /// The version the list is of (`recipe_viewer_categories_version`).
    pub version: u64,
    /// The categories, in dispatch order, each mod's in the order it gave them.
    pub categories: Arc<[PublishedRecipeCategory]>,
    /// The categories the game refused, in the same order, with the reason. Each is also
    /// logged.
    pub refused: Arc<[RefusedRecipeCategory]>,
}

impl RecipeViewerCategories {
    /// The list `version` of what the mods gave (`recipe_viewer_categories`), each category with
    /// the mod that gave it: each category
    /// checked, a duplicate id refused in favour of the first, refusals kept beside the list.
    // hidden: the game builds the read from its dispatch; mods only read it
    #[doc(hidden)]
    pub fn collect<'a>(
        version: u64,
        given: impl IntoIterator<Item = (&'a str, RecipeViewerCategory)>,
    ) -> Self {
        let mut categories = Vec::new();
        let mut refused = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for (mod_id, answer) in given {
            let checked = answer.check().and_then(|()| {
                if seen.contains(&answer.id) {
                    let kept = categories
                        .iter()
                        .find(|kept: &&PublishedRecipeCategory| kept.category.id == answer.id)
                        .map_or_else(String::new, |kept| kept.mod_id.clone());
                    Err(RecipeViewerRefusal::Duplicate { kept })
                } else {
                    Ok(())
                }
            });
            match checked {
                Ok(()) => {
                    seen.insert(answer.id.clone());
                    categories.push(PublishedRecipeCategory {
                        mod_id: mod_id.to_owned(),
                        category: answer,
                    });
                }
                Err(reason) => refused.push(RefusedRecipeCategory {
                    mod_id: mod_id.to_owned(),
                    id: answer.id,
                    reason,
                }),
            }
        }
        Self {
            version,
            categories: categories.into(),
            refused: refused.into(),
        }
    }
}

/// What a lookup asks a recipe viewer to show (`show_recipes`, `recipe_lookup`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum RecipeLookup {
    /// The recipes that make the target.
    Recipes,
    /// The recipes that use the target.
    Uses,
    /// What the viewer does for this key over the target, by the key's name
    /// (`key.keyboard.r`), so a mod's screen can pass on a key the player pressed.
    Key(String),
}

fn is_namespaced(id: &str) -> bool {
    id.split_once(':')
        .is_some_and(|(namespace, path)| !namespace.is_empty() && !path.is_empty())
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
#[path = "recipe_viewer_tests.rs"]
mod tests;
