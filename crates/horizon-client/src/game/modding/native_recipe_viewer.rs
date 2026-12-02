//! Mods' recipe categories for an installed recipe viewer, and the lookups mods ask of it
//! (`recipe_viewer_categories`, `recipe_lookup`). The game keeps the list and the queue; a
//! viewer mod draws.
use super::*;
use mod_api::{
    Answered, RecipeLookup, RecipeViewerCategories, RecipeViewerCategory, RecipeViewerStack,
};

/// The most lookups kept for the next frame; more in one frame are dropped.
const MAX_QUEUED_LOOKUPS: usize = 64;

/// The categories' version, the list kept for it, and the lookups waiting for the next frame.
#[derive(Default)]
pub(super) struct RecipeViewer {
    version: u64,
    kept: Option<RecipeViewerCategories>,
    lookups: Vec<(RecipeViewerStack, RecipeLookup)>,
}

impl RecipeViewer {
    /// A new version: the mods are asked again on the next read.
    pub(super) fn bump(&mut self) {
        self.version += 1;
        self.kept = None;
    }
    /// The list kept for this version, if the mods were asked since the last bump.
    pub(super) fn kept(&self) -> Option<RecipeViewerCategories> {
        self.kept.clone()
    }
    /// Keeps what the mods gave for this version, checked, and returns it.
    pub(super) fn keep(
        &mut self,
        given: Vec<Answered<RecipeViewerCategory>>,
    ) -> RecipeViewerCategories {
        let given = given.into_iter().map(|given| (given.mod_id, given.answer));
        let list = RecipeViewerCategories::collect(self.version, given);
        self.kept = Some(list.clone());
        list
    }
    /// The lookups queued since the last call.
    fn take_lookups(&mut self) -> Vec<(RecipeViewerStack, RecipeLookup)> {
        std::mem::take(&mut self.lookups)
    }
    /// Queues a lookup for the next frame.
    fn queue(&mut self, target: RecipeViewerStack, lookup: RecipeLookup) {
        if self.lookups.len() < MAX_QUEUED_LOOKUPS {
            self.lookups.push((target, lookup));
        } else {
            log::warn!("show_recipes: more than {MAX_QUEUED_LOOKUPS} lookups in a frame; dropped");
        }
    }
}

impl Game<'_> {
    /// `recipe_viewer_categories`: the list kept for this version, asked of the mods first if
    /// there is none.
    pub(in crate::game) fn recipe_viewer_categories(&mut self) -> RecipeViewerCategories {
        if self.outside_world() {
            return RecipeViewerCategories::default();
        }
        if let Some(kept) = self.recipe_viewer.kept() {
            return kept;
        }
        let mut given = Vec::new();
        self.native_recipe_viewer_categories(&mut given);
        let list = self.recipe_viewer.keep(given);
        for refused in list.refused.iter() {
            log::warn!(
                "recipe viewer category {} of mod {} refused: {:?}",
                refused.id,
                refused.mod_id,
                refused.reason
            );
        }
        list
    }
    /// `recipe_viewer_categories_version`.
    pub(in crate::game) fn recipe_viewer_categories_version(&self) -> u64 {
        self.recipe_viewer.version
    }
    /// `recipe_viewer_categories_changed`.
    pub(in crate::game) fn recipe_viewer_categories_changed(&mut self) {
        self.recipe_viewer.bump();
    }
    /// `show_recipes`: told to the viewers at the start of the next frame.
    pub(in crate::game) fn show_recipes(
        &mut self,
        target: RecipeViewerStack,
        lookup: RecipeLookup,
    ) {
        if self.outside_world() {
            return;
        }
        self.recipe_viewer.queue(target, lookup);
    }
    /// `recipe_viewer_installed`: a turned-on mod listens to `recipe_lookup`.
    pub(in crate::game) fn recipe_viewer_installed(&self) -> bool {
        mod_api::__private::enabled_listened(mod_api::HookId::RecipeLookup)
    }
    /// The lookups queued since the last frame, each told to the mods until a viewer answers.
    /// Once a frame.
    pub(super) fn recipe_lookups_now(&mut self) {
        for (target, lookup) in self.recipe_viewer.take_lookups() {
            let mut handled = false;
            self.native_recipe_lookup(&target, &lookup, &mut handled);
        }
    }
}
