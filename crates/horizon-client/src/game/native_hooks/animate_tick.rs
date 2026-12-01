use super::*;
use horizon_core::{position::BlockPos, random::RandomSource};

impl Game<'_> {
    /// `Block.animateTick` of the hooked blocks one `ClientLevel.animateTick` picked
    /// (`picks`, in pick order, once per pick): each is told through its parts'
    /// `animate_tick` with the stream the picks are drawn from, which goes on from where the
    /// parts' draws leave it. While a part runs, the particles it adds draw from a stream
    /// forked off that one, so they don't repeat the part's draws.
    pub(in crate::game) fn native_animate_ticks(&mut self, picks: Vec<([i32; 3], BlockStateId)>) {
        if picks.is_empty() {
            return;
        }
        let fork = self.particles.random().next_long();
        let mut random = std::mem::replace(self.particles.random(), LegacyRandom::new(fork));
        for ([x, y, z], state) in picks {
            self.native_animate_tick(super::fire::AnimateTickCall {
                state,
                pos: BlockPos::new(x, y, z),
                random: &mut random,
            });
        }
        *self.particles.random() = random;
    }

    /// `Block.animateTick(state, level, pos, random)` for one picked block a part hooks.
    pub(in crate::game) fn native_animate_tick(&mut self, call: super::fire::AnimateTickCall<'_>) {
        self.fire_animate_tick(call);
    }
}
