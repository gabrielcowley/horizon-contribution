# Give your recipe categories to a recipe viewer

A machine's recipes (a crusher's, a mixer's) are a mod's own recipe type, and a recipe viewer
can't know how to show them. Give them as categories through the `recipe_viewer_categories`
hook and whatever viewer is installed shows them, laid out its own way. The game draws nothing:
with no viewer installed, nothing shows.

## Publishing

On the client, push each category into the event:

```rust
fn recipe_viewer_categories(&self, _: &mut dyn ClientHost, event: &mut RecipeViewerCategoriesEvent<'_>) {
    let mut crushing = RecipeViewerCategory::new(
        "mymod:crushing",
        Text::translate("mymod.recipe.crushing", Vec::new()),
        ItemStack::of(self.crusher),
    );
    crushing.catalysts = vec![ItemStack::of(self.crusher)];
    let mut gravel = RecipeViewerOutput::new(vec![RecipeViewerStack::Item(ItemStack::of(self.gravel))]);
    gravel.chance = 0.25;
    crushing.recipes.push(RecipeViewerRecipe::new(
        vec![RecipeViewerInput::new(vec![RecipeViewerStack::Item(ItemStack::of(self.stone))])],
        vec![gravel],
    ));
    event.categories.push(crushing);
}
```

A category has a namespaced `id`, a `title` and an optional `subtitle` (translatable `Text`), an
`icon` of one stack or two drawn one over the other, `catalysts` (the machines that make its
recipes, components kept) and its `recipes`. Each recipe has:

- `inputs`: slots, each cycling through `alternatives` (items, or fluids with their amount in
  millibuckets), with an optional `tag` and tooltip `notes`, and a `role`: `Consumed` (the
  default), `Kept` (a held tool that isn't used up), `Catalyst` (shown and found by a uses
  lookup), `Display` (only shown) or `Hidden` (not drawn, but found by a uses lookup);
- `outputs`: slots with a `chance` from 0 to 1, an optional `count` range, `notes`, and
  `unknown` to draw "?" over the slot;
- `grid`: a shaped recipe's width and height, up to 9 by 9, filled row by row from the inputs;
- `notes`: coloured lines (a heat level, a time);
- `steps` and `repeat`: a recipe made in several steps, each with a `title`, a `station` stack and
  inputs of its own, run `repeat` times;
- `recipe_id`: the recipe's id where it is one in force, for a viewer's "+"
  (`transfer_recipe_id`).

The game asks lazily: the first time a viewer reads the list after it changed. It changes when a
mod calls `recipe_viewer_categories_changed()` (a config that turns a category on arrived), when
the server's recipes arrive (`recipes_received`) and after a resource reload. Titles and notes stay
translatable, so a change of language needs no new list.

A category over the bounds is refused whole, never cut, and logged: 81 inputs counting the steps'
own, 32 outputs, 16 fluid slots on each side, 16 steps, 64 alternatives a slot, and a grid of at
most 9 each way. `RecipeViewerCategory::check` says whether one is within them. An id another
category already has is refused too; the first one given, in dispatch order, is kept.

## Reading, for a viewer

`host.recipe_viewer_categories()` returns every mod's categories in dispatch order, each with the
mod that gave it, the categories refused and why, and the version they are of. The list is shared:
poll `recipe_viewer_categories_version()` each frame your viewer is open, and read the list again
only when it moved.

## Lookups

Any client mod can ask the installed viewer to show a stack's recipes:
`host.show_recipes(target, RecipeLookup::Recipes)`, `RecipeLookup::Uses`, or
`RecipeLookup::Key("key.keyboard.r")` to pass on a key the player pressed over the stack. The target
is an item or a fluid. The call is queued, and at the start of the next frame the `recipe_lookup`
hook goes to mods in dispatch order until one answers by returning `Flow::Cancel`. With no viewer,
nothing happens.

A mod that listens to `recipe_lookup` is a recipe viewer: `host.recipe_viewer_installed()` is true
while one is turned on. A mod with pages of its own for players with no viewer (in the item panel,
`panel_recipes`) shows them only while it is false.
