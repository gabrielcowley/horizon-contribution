use super::native_recipe_viewer::RecipeViewer;

/// A kept list stays until a bump; after it the next read asks again, under the new version.
#[test]
fn a_bump_drops_the_kept_list_and_the_next_one_has_the_new_version() {
    let mut viewer = RecipeViewer::default();
    assert!(viewer.kept().is_none());
    assert_eq!(viewer.keep(Vec::new()).version, 0);
    assert_eq!(viewer.kept().map(|kept| kept.version), Some(0));

    viewer.bump();
    assert!(viewer.kept().is_none());
    assert_eq!(viewer.keep(Vec::new()).version, 1);
}
