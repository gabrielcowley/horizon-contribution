//! The `fluid_can_pass_through` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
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
    #[hook(
        side = "server",
        contract = "cancel",
        out = "cancel",
        neoforge = "none (vanilla FlowingFluid.canPassThrough; NeoForge adds no event for it)",
        target = "horizon_client::game::native_hooks::fluid_can_pass_through::GameLevel<'_>::native_fluid_can_pass_through"
    )]
    fn fluid_can_pass_through();
}
