//! The `recipe_lookup` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A mod asked the installed recipe viewer to show `lookup` for `target`
    /// (`RecipesClientHost::show_recipes`): the recipes that make it, its uses, or what a key
    /// does over it. Told at the start of the frame after the call, in dispatch order, until a
    /// viewer answers: show it and set `handled` (return `Flow::Cancel`), and no later mod is
    /// told. A mod that listens counts as a recipe viewer (`recipe_viewer_installed`), so listen
    /// only if you are one. With no viewer, nothing happens.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "handled",
        neoforge = "none (JEI's IRecipesGui.show, REI's ViewSearchBuilder, EMI's EmiApi.displayRecipes)"
    )]
    fn recipe_lookup();
}
