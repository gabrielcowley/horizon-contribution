use super::*;

impl GameLevel<'_> {
    /// A fluid spreading sideways from `from` is about to be let through to
    /// `to`, the next block in `direction` (`FlowingFluid.canPassThrough`).
    /// Set `cancel` and that step is refused, as if a wall stood between:
    /// the fluid doesn't flow there, and the spread's search for a slope
    /// doesn't look past it. Asked only where vanilla would let the fluid
    /// pass. A fluid's fall (`direction` down) isn't asked. `fluid` names the
    /// spreading fluid by its source (`minecraft:water`, `minecraft:lava` or
    /// a mod's fluid id). The level reads blocks. Asked for every step a
    /// spread looks at, its slope search included, up to some hundreds per
    /// fluid tick: answer fast. Server-side.
    #[inline(always)]
    pub(in crate::game) fn native_fluid_can_pass_through(
        &self,
        dimension: LevelDimension,
        from: BlockPos,
        to: BlockPos,
        direction: Direction,
        fluid: &'static str,
        cancel: &mut bool,
    ) {
        self.fire_fluid_can_pass_through(dimension, from, to, direction, fluid, cancel);
    }
}
