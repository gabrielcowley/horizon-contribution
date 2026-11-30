//! A mod block entity's saved fields read as a clone and written in place: nothing is loaded,
//! sent or noticed until the mod asks with `set_changed` and `block_entity_sync`.
use super::native_live_holder_tests::{mod_holder, with_mod_parts};
use horizon_client::containers::BlockEntity;
use horizon_core::nbt::{Compound, Tag};
use mod_api::{BlockEntityDataError, HostTransaction, ServerHost};

const POS: (i32, i32, i32) = (1, 64, 1);

fn fields(speed: i32) -> Compound {
    let mut fields = Compound::new();
    fields.insert("Speed".into(), Tag::Int(speed));
    fields
}

/// The holder's revision: which entity it is, and how many changes it has had.
fn revision(game: &super::Game<'_>) -> (u64, u64) {
    let BlockEntity::Mod(entity) = game.world.block_entities.get(&POS).unwrap() else {
        panic!("mod holder missing")
    };
    (entity.revision().identity(), entity.revision().changes())
}

#[test]
#[ignore = "daily"]
fn a_field_write_is_seen_by_the_next_read_and_save_and_sends_nothing_until_asked() {
    const NAME: &str = "game::block_entity_field_write_tests::a_field_write_is_seen_by_the_next_read_and_save_and_sends_nothing_until_asked";
    with_mod_parts(NAME, |root| {
        super::native_entity_refs::tests::with_game_at(root, |game| {
            let entity = mod_holder(game);
            let state = game.world.block(POS.0, POS.1, POS.2);
            game.world.block_log = Some(Vec::new());
            game.world.modified.clear();
            let before = revision(game);

            let mut written = fields(16);
            written.insert("id".into(), Tag::String("other:machine".into()));
            written.insert("x".into(), Tag::Int(99));
            assert_eq!(entity.set_saved_fields(game, written), Ok(true));
            assert_eq!(
                entity.saved_fields(game),
                Ok(fields(16)),
                "id and x are not fields"
            );
            assert_ne!(revision(game), before);
            assert_eq!(
                revision(game).0,
                before.0,
                "written in place, not loaded as a new entity"
            );
            let saved = horizon_client::save::block_entity_encode::encode(
                POS,
                game.world.block_entities.get(&POS).unwrap(),
                "minecraft:stone",
            );
            assert_eq!(saved.get("Speed"), Some(&Tag::Int(16)));
            assert_eq!(
                saved.get("id"),
                Some(&Tag::String("live_bench:ticker".into()))
            );

            assert_eq!(game.world.block_log, Some(vec![]), "no sync");
            assert!(game.world.modified.is_empty(), "no setChanged");
            assert_eq!(game.world.block(POS.0, POS.1, POS.2), state);

            let after = revision(game);
            assert_eq!(entity.set_saved_fields(game, fields(16)), Ok(false));
            assert_eq!(revision(game), after, "equal fields keep the revision");

            assert_eq!(entity.set_changed(game), Ok(true));
            assert!(game.world.modified.contains(&(0, 0)));
            assert_eq!(
                game.world.block_log,
                Some(vec![]),
                "setChanged sends nothing"
            );
            (game as &mut dyn ServerHost).block_entity_sync([POS.0, POS.1, POS.2]);
            assert_eq!(game.world.block_log, Some(vec![POS]));
        });
    });
}

#[test]
#[ignore = "daily"]
fn an_aborted_transaction_puts_the_fields_back() {
    const NAME: &str =
        "game::block_entity_field_write_tests::an_aborted_transaction_puts_the_fields_back";
    with_mod_parts(NAME, |root| {
        super::native_entity_refs::tests::with_game_at(root, |game| {
            let entity = mod_holder(game);
            assert_eq!(entity.set_saved_fields(game, fields(8)), Ok(true));
            let aborted: Result<(), ()> = (game as &mut dyn ServerHost).transaction(|host, _| {
                assert_eq!(entity.set_saved_fields(host, fields(32)), Ok(true));
                host.transaction(|host, _| {
                    assert_eq!(entity.set_saved_fields(host, fields(64)), Ok(true));
                    assert_eq!(entity.saved_fields(host), Ok(fields(64)));
                    Ok(())
                })?;
                Err(())
            });
            assert_eq!(aborted, Err(()));
            assert!(game.transactions.is_empty());
            assert_eq!(entity.saved_fields(game), Ok(fields(8)));
            let kept: Result<(), ()> = (game as &mut dyn ServerHost).transaction(|host, _| {
                assert_eq!(entity.set_saved_fields(host, fields(4)), Ok(true));
                Ok(())
            });
            assert_eq!(kept, Ok(()));
            assert_eq!(entity.saved_fields(game), Ok(fields(4)));
        });
    });
}

#[test]
#[ignore = "daily"]
fn a_vanilla_block_entity_or_a_stale_handle_is_refused() {
    const NAME: &str =
        "game::block_entity_field_write_tests::a_vanilla_block_entity_or_a_stale_handle_is_refused";
    with_mod_parts(NAME, |root| {
        super::native_entity_refs::tests::with_game_at(root, |game| {
            let entity = mod_holder(game);
            let level = game.level("minecraft:overworld").unwrap();
            let chest = game
                .pack
                .assets
                .registry
                .default_state("minecraft:chest")
                .unwrap();
            game.world.set(2, 64, 1, chest).unwrap();
            game.world
                .block_entities
                .insert((2, 64, 1), BlockEntity::Chest(vec![None; 27]));
            let vanilla = game.block_entity(level, [2, 64, 1]).unwrap();
            let before = vanilla.data(game);
            assert_eq!(
                vanilla.set_saved_fields(game, fields(1)),
                Err(BlockEntityDataError::Unavailable)
            );
            assert_eq!(
                vanilla.saved_fields(game),
                Err(BlockEntityDataError::Unavailable)
            );
            assert_eq!(vanilla.data(game), before);

            game.world.block_entities.remove(&POS);
            assert_eq!(
                entity.set_saved_fields(game, fields(1)),
                Err(BlockEntityDataError::Stale)
            );
            assert_eq!(entity.saved_fields(game), Err(BlockEntityDataError::Stale));
            let holder = horizon_client::containers::ModBlockEntity::new(
                "live_bench:ticker".into(),
                Default::default(),
            );
            game.world
                .block_entities
                .insert(POS, BlockEntity::Mod(Box::new(holder)));
            assert_eq!(
                entity.set_saved_fields(game, fields(1)),
                Err(BlockEntityDataError::Stale),
                "a handle to the removed entity doesn't reach its replacement"
            );
        });
    });
}
