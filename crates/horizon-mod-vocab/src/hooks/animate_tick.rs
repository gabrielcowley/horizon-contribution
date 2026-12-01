//! The `animate_tick` hook: declarations the mod API generator reads (see `hooks/mod.rs`).
pub trait Hooks {
    /// A block's client animate tick (`Block.animateTick(state, level, pos, random)`): the
    /// block's ambient particles and sounds, a torch's flame, a furnace's crackle, smoke from a
    /// chimney. Called where `ClientLevel.animateTick` calls it: each client tick, 667 times
    /// around the camera's block, `doAnimateTick` picks a block within 16 blocks and another
    /// within 32 (each axis the difference of two draws below the radius), and a picked block
    /// whose state this part is on is told, once per pick. So a block is told as often as a
    /// vanilla block in its place would be: often near the player, rarely far off, never in a
    /// column not loaded. `random` is the stream the picks are drawn from: draw from it as
    /// vanilla's `animateTick` draws from its `RandomSource`, and the next picks follow on from
    /// your draws. Add particles with `ClientHost::add_particle` and play sounds with
    /// `play_local_sound`. Never called on a server, nor for a block a resource pack's
    /// Polytone `disable_particles` silences; a state no part hooks costs the picks nothing.
    #[notes = r##"### Animate ticks: flames, smoke and drips

`animate_tick` is vanilla's `Block.animateTick`, the client-only tick that gives a block its ambient particles and
sounds. Each client tick, `ClientLevel.animateTick` makes 667 rounds around the camera's block, and each round
`doAnimateTick` picks two blocks, one within 16 blocks and one within 32: each coordinate is the camera's plus one
draw below the radius minus another, so picks crowd near the player and thin out with distance. A picked block
whose state has a part with `animate_tick` is told, as many times as it is picked; a block in a column that isn't
loaded is never picked. A mod block is therefore picked as often as a vanilla block in the same spot, and its
`animateTick` port keeps vanilla's rates as written (`if random.nextInt(5) == 0`).

`event.random` is the stream the picks are drawn from, the one vanilla's `animateTick` is given: draw from it in
vanilla's order (`event.random.next_int_bound(5)`, with `RandomSource` in scope), and the next picks continue from where the mod left it. Add
particles with `ClientHost::add_particle` and play sounds with `ClientHost::play_local_sound`, at the position the
event names.

```rust,ignore
/// `minecraft:smoke`, from `Registrar::particle_key` in `register`.
static SMOKE: OnceLock<ParticleKey> = OnceLock::new();

#[mod_api::horizon_part]
impl BlockPart for Chimney {
    fn animate_tick(&self, host: &mut dyn ClientHost, event: &mut AnimateTickEvent<'_>) {
        if event.random.next_int_bound(4) != Ok(0) {
            return;
        }
        let Some(&smoke) = SMOKE.get() else { return };
        let at = [event.pos.x as f64 + 0.5, event.pos.y as f64 + 1.0, event.pos.z as f64 + 0.5];
        host.add_particle(&ParticleOptions::simple(smoke), at, [0.0; 3]);
    }
}
```

The part is attached to a mod block as any part is, or to vanilla blocks with `block_part_tag`; vanilla's own
`animateTick` for a vanilla block still runs beside it. It never runs on a server, and a resource pack's Polytone
`disable_particles` on the block silences it as it silences vanilla's. A state no part hooks is skipped with one
table lookup per pick, and with no part hooking any block nothing is looked up at all. Horizon tells the hooked
picks of a tick in their pick order once the tick's picks are made, so a mod's draws move the next tick's picks,
not the same tick's: vanilla's stream is unseeded (`RandomSource.create()` each tick), so no player can tell."##]
    #[hook(
        side = "client",
        contract = "listen",
        scope = "block",
        key = "state",
        neoforge = "none (vanilla Block.animateTick, called from ClientLevel.doAnimateTick; NeoForge adds no event)"
    )]
    fn animate_tick(state: BlockState, pos: BlockPos, random: &mut LegacyRandom);
}
