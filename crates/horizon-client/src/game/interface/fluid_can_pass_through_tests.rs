//! `fluid_can_pass_through` reaches mods from the server's fluid spread.
use horizon_core::{geometry::Direction, position::BlockPos};
use mod_api::{Flow, FluidCanPassThroughEvent, Hooks, LevelHost, Registrar};
use std::sync::Mutex;

static HEARD: Mutex<Vec<(BlockPos, BlockPos, Direction, String)>> = Mutex::new(Vec::new());

/// Refuses water spreading east from x 5 and logs what it is asked.
struct Weir;
#[mod_api::__subscriptions]
impl Hooks for Weir {
    fn register(&self, _: &mut dyn Registrar, _: &mod_api::RegistrationContext) {}
    fn fluid_can_pass_through(
        &self,
        _: &dyn LevelHost,
        event: &mut FluidCanPassThroughEvent,
    ) -> Flow {
        HEARD.lock().unwrap().push((
            event.from,
            event.to,
            event.direction,
            event.fluid.to_string(),
        ));
        if event.from.x == 5 && event.direction == Direction::East {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_stops_water_spreading_east() {
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("weir", Box::new(Weir))].into();
    mod_platform::testing::with_mods(mods, || {
        super::native_guest_turn_tests::with_guests(|game| {
            game.options.dedicated = Some(Vec::new());
            game.world.chunks.insert(
                (0, 0),
                std::sync::Arc::new(horizon_client::chunk::Chunk::empty(0, 0)),
            );
            let registry = &game.pack.assets.registry;
            let stone = registry.default_state("minecraft:stone").unwrap();
            let air = registry.default_state("minecraft:air").unwrap();
            let source = registry.default_state("minecraft:water").unwrap();
            for x in 0..16 {
                for z in 0..16 {
                    game.world.set(x, 63, z, stone).unwrap();
                }
            }
            game.world.set(5, 64, 5, source).unwrap();
            game.with_level(|behaviours, level, ticks| {
                behaviours.scheduled_fluid_tick(level, ticks, BlockPos::new(5, 64, 5));
            });
            assert_eq!(game.world.block(6, 64, 5), air, "east is refused");
            for (x, z) in [(4, 5), (5, 4), (5, 6)] {
                assert_ne!(game.world.block(x, 64, z), air, "spread to {x} {z}");
            }
            let heard = HEARD.lock().unwrap();
            let asked = (
                BlockPos::new(5, 64, 5),
                BlockPos::new(6, 64, 5),
                Direction::East,
                "minecraft:water".to_string(),
            );
            assert!(heard.contains(&asked), "{asked:?} in {heard:?}");
            assert!(heard.iter().all(|(_, _, d, _)| *d != Direction::Down));
        });
    });
}
