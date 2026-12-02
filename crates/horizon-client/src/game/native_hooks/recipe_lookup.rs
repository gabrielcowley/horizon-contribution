use super::*;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// A lookup a mod queued with `show_recipes`, told at the start of the next frame until a
    /// recipe viewer sets `handled`.
    pub(in crate::game) fn native_recipe_lookup(
        &mut self,
        target: &mod_api::RecipeViewerStack,
        lookup: &mod_api::RecipeLookup,
        handled: &mut bool,
    ) {
        self.fire_recipe_lookup(target, lookup, handled);
    }
}
