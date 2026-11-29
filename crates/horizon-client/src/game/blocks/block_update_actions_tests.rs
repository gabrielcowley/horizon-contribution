//! Block update actions called back once the level write that queued them returns.
use super::Game;
use crate::game::native_entity_refs::tests::{run_fresh_cases, with_game_at};
use horizon_client::chunk::Chunk;
use mod_api::*;
use std::sync::{Arc, Mutex};

const KEEPER: &str = "block_update:keeper";

/// What one action saw when it was called back.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    moment: BlockUpdateMoment,
    value: u8,
    /// Whether the block above the action's position was stone when it ran.
    stone_above: bool,
    /// The block at the action's position when it ran.
    here: Option<String>,
    /// A removal's block entity's `Count`, as it was last.
    removed_count: Option<i32>,
}

/// On glass: `neighbor_changed` queues two actions, 1 then 2; action 1 puts stone above the
/// glass. On the keeper block: its block entity's `pre_remove_side_effects` queues action 3.
#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<Seen>>>);

#[mod_api::horizon_part]
impl BlockPart for Recorder {
    fn neighbor_changed(&self, _: &mut dyn LevelTicksHost, event: &mut NeighborChangedEvent) {
        for value in [1u8, 2] {
            event.queue(BlockUpdateAction::new(&value).unwrap());
        }
    }
    fn block_update_action(&self, host: &mut dyn ServerHost, event: &mut BlockUpdateActionEvent) {
        let value = event.action.decode::<u8>().unwrap();
        let level = host.level(event.dimension.key().id()).unwrap();
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let above = [pos[0], pos[1] + 1, pos[2]];
        let name = |host: &mut dyn ServerHost, at: [i32; 3]| {
            level
                .block_state(host, at)
                .and_then(|state| host.block_state_string(state))
        };
        let stone_above = name(host, above).is_some_and(|s| s == "minecraft:stone");
        let here = name(host, pos);
        let removed_count = event
            .removed
            .and_then(|entity| match entity.nbt.get(&"Count".into()) {
                Some(Tag::Int(count)) => Some(*count),
                _ => None,
            });
        self.0.lock().unwrap().push(Seen {
            moment: event.moment,
            value,
            stone_above,
            here,
            removed_count,
        });
        if value == 1 {
            let stone = host.block_state_id("minecraft:stone").unwrap();
            let _ = level.set_block(host, above, stone, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        }
    }
}

/// The keeper's block entity part: a part type is attached to a block once, so it is its own.
#[derive(Clone)]
struct RecorderEntity;

#[mod_api::horizon_part]
impl BlockPart for RecorderEntity {}

#[mod_api::horizon_part]
impl BlockEntityPart for RecorderEntity {
    fn block_entity(&self, _: LevelSide<'_>, _: &mut BlockEntityEvent<'_>) -> Option<Compound> {
        Some(Compound::from([("Count".into(), Tag::Int(7))]))
    }
    fn pre_remove_side_effects(
        &self,
        _: &mut dyn LevelRandomHost,
        event: &mut PreRemoveSideEffectsEvent<'_>,
    ) {
        event.queue(BlockUpdateAction::new(&3u8).unwrap());
    }
}

#[mod_api::__subscriptions]
impl Hooks for Recorder {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        for block in ["minecraft:glass", KEEPER] {
            let block_key = r.block_key(block);
            r.block_part(block_key, self.clone());
        }
        let kind = r.block_entity_type("keeper").blocks(&[KEEPER]).build();
        r.block_entity_part(&kind, RecorderEntity).unwrap();
    }

    fn blocks(&self, _: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        event
            .blocks
            .push(mod_api::Block::new(KEEPER, "minecraft:white_banner"));
    }
}

/// A server game with the recorder installed, and a loaded chunk around the origin.
fn with_recorder(name: &str, test: impl FnOnce(&mut Game<'_>, LevelRef, Recorder)) {
    if run_fresh_cases(name, "HORIZON_BLOCK_UPDATE_ACTIONS_CHILD", &["game"]) {
        return;
    }
    let recorder = Recorder::default();
    let mods: Mods = vec![ModEntry::new("block_update", Box::new(recorder.clone()))].into();
    mod_platform::__private::install(mods.clone());
    crate::game::api_values::install_parts(&mods).unwrap();
    let base = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let root = crate::game::mods::content_root(&base, &Default::default())
        .unwrap()
        .prepared()
        .to_path_buf();
    with_game_at(root, |game| {
        game.options.dedicated = Some(Vec::new());
        for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            game.world.chunks.insert((x, z), Arc::new(Chunk::empty(x, z)));
        }
        let level = game.level("minecraft:overworld").unwrap();
        test(game, level, recorder);
    });
}

fn state(game: &Game<'_>, block: &str) -> horizon_world::registry::BlockStateId {
    game.pack.assets.registry.default_state(block).unwrap()
}

/// A neighbour's write tells the glass; its two actions run once that write returns, in the
/// order queued. Action 1's write tells the glass again, and the two actions that queues run
/// inside action 1, before its write returns; action 2 then sees the stone action 1 wrote.
/// The stone is there when the neighbour's write returns, for whatever runs next.
#[test]
#[ignore = "daily"]
fn actions_run_in_order_once_the_write_returns_and_nest_inside_their_own_writes() {
    with_recorder(
        "game::block_update_actions_tests::actions_run_in_order_once_the_write_returns_and_nest_inside_their_own_writes",
        |game, level, recorder| {
            let glass = [0, 64, 0];
            game.world.set(0, 64, 0, state(game, "minecraft:glass")).unwrap();
            let dirt = state(game, "minecraft:dirt");
            assert_eq!(
                game.level_set_block(level, [1, 64, 0], dirt, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS),
                Ok(true)
            );
            assert_eq!(
                game.world.block(0, 65, 0),
                state(game, "minecraft:stone"),
                "action 1's write is in the world when the neighbour's write returns"
            );
            let seen = |value, stone_above| Seen {
                moment: BlockUpdateMoment::NeighborChanged,
                value,
                stone_above,
                here: Some("minecraft:glass".into()),
                removed_count: None,
            };
            assert_eq!(
                *recorder.0.lock().unwrap(),
                [seen(1, false), seen(1, true), seen(2, true), seen(2, true)],
                "{glass:?}: 1, then the pair its own write queued, then 2"
            );
        },
    );
}

/// Breaking the keeper: its block entity's action runs before the break returns, with the
/// block entity's last data, and finds the block already gone.
#[test]
#[ignore = "daily"]
fn a_removals_action_sees_the_last_data_and_the_new_state() {
    with_recorder(
        "game::block_update_actions_tests::a_removals_action_sees_the_last_data_and_the_new_state",
        |game, level, recorder| {
            let pos = [0, 64, 0];
            let keeper = state(game, KEEPER);
            assert_eq!(
                game.level_set_block(level, pos, keeper, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS),
                Ok(true)
            );
            assert!(game.block_entity(level, pos).is_some(), "the keeper has its block entity");
            recorder.0.lock().unwrap().clear();
            let air = state(game, "minecraft:air");
            assert_eq!(
                game.level_set_block(level, pos, air, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS),
                Ok(true)
            );
            assert_eq!(
                *recorder.0.lock().unwrap(),
                [Seen {
                    moment: BlockUpdateMoment::PreRemove,
                    value: 3,
                    stone_above: false,
                    here: Some("minecraft:air".into()),
                    removed_count: Some(7),
                }]
            );
        },
    );
}

/// An action queued on a level that isn't an authoritative server's is dropped: a client's
/// `on_block_state_change` hears its own writes, but writes nothing back.
#[test]
#[ignore = "daily"]
fn an_action_queued_on_a_client_is_dropped() {
    with_recorder(
        "game::block_update_actions_tests::an_action_queued_on_a_client_is_dropped",
        |game, _, recorder| {
            let glass = state(game, "minecraft:glass");
            let at = horizon_core::position::BlockPos::new(0, 64, 0);
            let queue = |game: &mut Game<'_>| {
                game.with_level(|_, level, _| {
                    level.queue_block_updates(
                        BlockUpdateMoment::StateChange,
                        glass,
                        at,
                        vec![BlockUpdateAction::new(&2u8).unwrap()],
                        None,
                    );
                });
            };
            queue(game);
            assert_eq!(recorder.0.lock().unwrap().len(), 1, "a server runs it");
            game.options.execution_role = crate::game::execution_role::ExecutionRole::Client;
            assert!(!game.native_authoritative());
            queue(game);
            assert_eq!(recorder.0.lock().unwrap().len(), 1, "a client drops it");
        },
    );
}
