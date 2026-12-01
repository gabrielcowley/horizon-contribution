//! A block part's `animate_tick` is told for each `ClientLevel.animateTick` pick that lands on
//! a block it hooks, and for no other, and it draws from the stream the picks come from.
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::{chunk::Chunk, motion::PlayerMotion};
use horizon_core::{
    geometry::Vec3,
    random::{LegacyRandom, RandomSource},
};
use mod_api::{AnimateTickEvent, BlockPart, BlockPos, ClientHost, Hooks, ModEntry, Registrar};
use std::sync::{Arc, Mutex};

/// Each call's position and the first value its part drew.
type Told = Arc<Mutex<Vec<(BlockPos, i64)>>>;
struct Puff(Told);
#[mod_api::horizon_part]
impl BlockPart for Puff {
    fn animate_tick(&self, _: &mut dyn ClientHost, event: &mut AnimateTickEvent<'_>) {
        let drawn = event.random.next_long();
        self.0.lock().unwrap().push((event.pos, drawn));
    }
}
struct Register(Told);
#[mod_api::__subscriptions]
impl Hooks for Register {
    fn register(&self, r: &mut dyn Registrar, _: &mod_api::RegistrationContext) {
        let glass = r.block_key("minecraft:glass");
        r.block_part(glass, Puff(self.0.clone()));
    }
}

/// `ClientLevel.doAnimateTick`'s pick: each axis the centre plus one draw below the radius
/// minus another.
fn pick(random: &mut LegacyRandom, center: [i32; 3], r: i32) -> [i32; 3] {
    center.map(|c| c + random.next_int_bound(r).unwrap() - random.next_int_bound(r).unwrap())
}

#[test]
#[ignore = "daily"]
fn a_hooked_blocks_animate_tick_is_told_for_each_pick_on_it() {
    let told = Told::default();
    let mods: mod_api::Mods = vec![ModEntry::new("puff", Box::new(Register(told.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            let registry = game.pack.assets.registry;
            let glass = registry.default_state("minecraft:glass").unwrap();
            let stone = registry.default_state("minecraft:stone").unwrap();
            // A 5×5×5 checkerboard of glass, which the part hooks, and stone, which it
            // doesn't, around the camera's block.
            let center = [8, 63, 8];
            let is_glass = |[x, y, z]: [i32; 3]| {
                (6..=10).contains(&x)
                    && (61..=65).contains(&y)
                    && (6..=10).contains(&z)
                    && (x + y + z) % 2 == 0
            };
            for x in 6..=10 {
                for y in 61..=65 {
                    for z in 6..=10 {
                        let state = if is_glass([x, y, z]) { glass } else { stone };
                        game.world.set(x, y, z, state).unwrap();
                    }
                }
            }
            // Eyes 1.62 above the feet: the camera's block is the centre.
            game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 62.0, 8.5)).unwrap());
            *game.particles.random() = LegacyRandom::new(84);

            game.tick_particle_spawns();

            // The same picks, replayed: the glass ones are told in pick order, once each.
            let mut replay = LegacyRandom::new(84);
            let mut on_glass = Vec::new();
            for _ in 0..667 {
                for r in [16, 32] {
                    let p = pick(&mut replay, center, r);
                    if is_glass(p) {
                        on_glass.push(BlockPos::new(p[0], p[1], p[2]));
                    }
                }
            }
            assert!(!on_glass.is_empty(), "the seed picks some glass");
            let told = told.lock().unwrap().clone();
            assert_eq!(
                told.iter().map(|(pos, _)| *pos).collect::<Vec<_>>(),
                on_glass
            );
            // The parts draw from the picks' stream after the particles' fork, and it goes
            // on from their draws.
            replay.next_long();
            for (_, drawn) in &told {
                assert_eq!(*drawn, replay.next_long());
            }
            assert_eq!(game.particles.random().next_long(), replay.next_long());
        });
    });
}

#[test]
#[ignore = "daily"]
fn with_no_part_hooking_animate_tick_the_picks_draw_only_their_own() {
    mod_platform::testing::with_mods(Vec::new().into(), || {
        with_client_game(|game| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 62.0, 8.5)).unwrap());
            *game.particles.random() = LegacyRandom::new(84);
            game.tick_particle_spawns();
            let mut replay = LegacyRandom::new(84);
            for _ in 0..667 {
                for r in [16, 32] {
                    pick(&mut replay, [8, 63, 8], r);
                }
            }
            assert_eq!(game.particles.random().next_long(), replay.next_long());
        });
    });
}
