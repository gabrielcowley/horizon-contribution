//! The `recipe_viewer_categories` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Give your recipe categories to whatever recipe viewer is installed: push each one into
    /// `categories`, its recipes as slots (items and fluids with their amounts, chances, slot
    /// roles, notes and steps) for the viewer to lay out. Asked lazily on the client, the first
    /// time a viewer reads the list (`recipe_viewer_categories`) after it changed: after
    /// `recipe_viewer_categories_changed`, when the server's recipes arrive (`recipes_received`),
    /// and after a resource reload. The game names your mod on each category, refuses one over
    /// the bounds (`RecipeViewerCategory::check`) or with an id given before it whole, and logs
    /// why. Nothing is drawn unless a viewer mod draws it.
    #[hook(
        side = "client",
        contract = "collect",
        out = "categories",
        answered_by = "mod",
        neoforge = "none (JEI's IModPlugin.registerCategories and registerRecipes, REI's and EMI's plugins)"
    )]
    fn recipe_viewer_categories();
}
