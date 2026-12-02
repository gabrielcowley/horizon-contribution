use super::*;
use mod_api::prelude::RecipesClientHost;
use mod_api::{
    ItemStack, PanelStyle, PublishedRecipeCategory, RecipeLookup, RecipeTransferCheck, RecipeView,
    RecipeViewerCategories, RecipeViewerCategory, RecipeViewerInput, RecipeViewerNote,
    RecipeViewerOutput, RecipeViewerRecipe, RecipeViewerRefusal, RecipeViewerRole,
    RecipeViewerStack, RecipeViewerStep, RefusedRecipeCategory, Stack, Text,
};
use std::cell::RefCell;

thread_local! {
    /// The list the game holds, and the lookups and changes the guest asked for.
    static LIST: RefCell<RecipeViewerCategories> = RefCell::default();
    static ASKED: RefCell<Vec<(RecipeViewerStack, RecipeLookup)>> = const { RefCell::new(Vec::new()) };
}

struct Client;
impl mod_api::Host for Client {}
mod_api::impl_host_areas!(Client);
impl mod_api::ClientHost for Client {}
mod_api::impl_client_host_areas!(Client, except(recipes));
// A boundary fixture: only the recipe viewer calls are answered.
impl RecipesClientHost for Client {
    fn panel_items(&mut self, _: &str, _: Vec<Stack>) {
        unreachable!()
    }
    fn panel_style(&mut self, _: &str, _: PanelStyle) {
        unreachable!()
    }
    fn place_recipe(&mut self, _: i32, _: bool) -> Result<(), String> {
        unreachable!()
    }
    fn transfer_recipe(&mut self, _: i32) {
        unreachable!()
    }
    fn transfer_recipe_id(&mut self, _: &str, _: bool) {
        unreachable!()
    }
    fn transfer_recipe_check(&mut self, _: i32) -> Option<RecipeTransferCheck> {
        unreachable!()
    }
    fn recipe_book_ids(&mut self, _: &str) -> Arc<[i32]> {
        unreachable!()
    }
    fn panel_recipes(&mut self, _: &str, _: &str, _: Vec<Stack>, _: u32, _: Vec<RecipeView>) {
        unreachable!()
    }
    fn recipe_viewer_categories(&mut self) -> RecipeViewerCategories {
        LIST.with_borrow(Clone::clone)
    }
    fn recipe_viewer_categories_version(&self) -> u64 {
        LIST.with_borrow(|list| list.version)
    }
    fn recipe_viewer_categories_changed(&mut self) {
        LIST.with_borrow_mut(|list| list.version += 1);
    }
    fn show_recipes(&mut self, target: RecipeViewerStack, lookup: RecipeLookup) {
        ASKED.with_borrow_mut(|asked| asked.push((target, lookup)));
    }
    fn recipe_viewer_installed(&self) -> bool {
        true
    }
}

/// A category with every field set: the shape a wasm viewer must read field for field.
fn every_field() -> RecipeViewerCategory {
    let stone = |count| ItemStack::new(REGISTERED_ITEM.get().unwrap(), count).unwrap();
    let mut held = RecipeViewerInput::new(vec![RecipeViewerStack::Item(stone(1))]);
    (held.role, held.tag) = (RecipeViewerRole::Kept, Some("#c:stones".into()));
    held.notes = vec![Text::translate("mymod.not_consumed", Vec::new())];
    let mut junk = RecipeViewerOutput::new(vec![RecipeViewerStack::Item(stone(2))]);
    (junk.chance, junk.count, junk.unknown) = (0.25, Some((1, 3)), true);
    let mut recipe = RecipeViewerRecipe::new(
        vec![held, RecipeViewerInput::new(Vec::new())],
        vec![
            RecipeViewerOutput::new(vec![RecipeViewerStack::Item(stone(4))]),
            junk,
        ],
    );
    recipe.recipe_id = Some("mymod:pressing/stone".into());
    recipe.grid = Some((2, 1));
    recipe.notes = vec![RecipeViewerNote {
        text: Text::literal("Heated"),
        colour: 0xE88300,
    }];
    recipe.steps = vec![RecipeViewerStep::new(
        Text::literal("Pressing"),
        stone(1),
        vec![RecipeViewerInput::new(vec![RecipeViewerStack::Item(
            stone(1),
        )])],
    )];
    recipe.repeat = 5;
    let mut category =
        RecipeViewerCategory::new("mymod:pressing", Text::literal("Pressing"), stone(1));
    category.subtitle = Some(Text::literal("Mechanical press"));
    category.icon.push(stone(2));
    category.catalysts = vec![stone(1)];
    category.recipes = vec![recipe];
    category
}

#[test]
fn recipe_viewer_categories_and_lookups_cross_the_host_call() {
    install_counter();
    let _phase = mod_api::__private::PhaseOwner::scope(mod_api::__private::ModPhase::World);
    let mut client = Client;
    let mut frame = boundary::Frame::default();
    frame.set_client_host_mut(&mut client);
    let mut cx = boundary::Cx::default();
    cx.frames.push(frame);
    let cx = std::cell::RefCell::new(cx);
    guest::set_transport(Some(Rc::new(move |id, bytes| {
        let mut out = Writer::new();
        // SAFETY: the client and its frame outlive this synchronous transport.
        unsafe { boundary::serve(id, &mut *cx.borrow_mut(), bytes, &mut out) }.unwrap();
        out.into_bytes()
    })));
    let list = RecipeViewerCategories {
        version: 3,
        categories: vec![PublishedRecipeCategory {
            mod_id: "mymod".into(),
            category: every_field(),
        }]
        .into(),
        refused: vec![RefusedRecipeCategory {
            mod_id: "addon".into(),
            id: "mymod:pressing".into(),
            reason: RecipeViewerRefusal::Duplicate {
                kept: "mymod".into(),
            },
        }]
        .into(),
    };
    LIST.set(list.clone());
    assert_eq!(guest::Guest.recipe_viewer_categories(), list);
    assert_eq!(guest::Guest.recipe_viewer_categories_version(), 3);
    guest::Guest.recipe_viewer_categories_changed();
    assert_eq!(guest::Guest.recipe_viewer_categories_version(), 4);
    assert!(guest::Guest.recipe_viewer_installed());

    let target =
        RecipeViewerStack::Item(ItemStack::new(REGISTERED_ITEM.get().unwrap(), 1).unwrap());
    guest::Guest.show_recipes(target.clone(), RecipeLookup::Key("key.keyboard.u".into()));
    assert_eq!(
        ASKED.take(),
        vec![(target, RecipeLookup::Key("key.keyboard.u".into()))]
    );
    guest::set_transport(None);
}
