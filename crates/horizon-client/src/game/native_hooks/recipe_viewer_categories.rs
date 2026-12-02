use super::*;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// Ask the mods for their recipe categories for an installed recipe viewer, each named
    /// with the mod that gave it. Asked lazily by `recipe_viewer_categories` when the list
    /// changed since it was last read.
    pub(in crate::game) fn native_recipe_viewer_categories(
        &mut self,
        categories: &mut Vec<mod_api::Answered<mod_api::RecipeViewerCategory>>,
    ) {
        self.fire_recipe_viewer_categories(categories);
    }
}
