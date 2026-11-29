# Writing when a block is removed or its neighbour changes

A machine whose block entity holds a share of a network has to tell the network when it is broken, and a block that reacts to redstone has to switch when its neighbour's signal changes. Vanilla does both from inside the level's write, with full access to the level: `BlockEntity.setRemoved` and `Block.onRemove` while the block is removed, `Block.neighborChanged` while the neighbours are updated. Here the hooks at those moments only read, because the game's level is lent out to the write. The writes come straight after, in a **block update action**.

1. In `pre_remove_side_effects` (a block entity is being removed), `on_block_state_change` (on the server: a write changed the block) or `neighbor_changed` (a neighbour told the block it changed), queue a `BlockUpdateAction` with `event.queue(...)`. Its bytes are your own typed value, encoded with `Wire`.
2. As soon as the level write that queued it returns to the game, before anything else runs, the game calls your part's `block_update_action` with the server write host: any loaded block entity, its data and capabilities, Part state, block writes, scheduled ticks, spawns and payloads.

```rust,ignore
#[derive(Clone, Copy, mod_api::Wire)]
enum ClutchAction {
    Switch,
}

struct Clutch;

impl mod_api::BlockPart for Clutch {
    fn neighbor_changed(&self, level: &mut dyn mod_api::LevelTicksHost, event: &mut mod_api::NeighborChangedEvent<'_>) {
        if level.has_neighbor_signal([event.pos.x, event.pos.y, event.pos.z]) != is_powered(event.state) {
            event.queue(mod_api::BlockUpdateAction::new(&ClutchAction::Switch).unwrap());
        }
    }
    fn block_update_action(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::BlockUpdateActionEvent<'_>) {
        let Ok(ClutchAction::Switch) = event.action.decode() else { return };
        // Read the block at `event.pos` again through `host`: it may have changed since.
        // Detach from the network, set `powered`, and schedule the tick that re-attaches.
        switch(host, event.dimension, event.pos);
    }
}
```

- **When.** After the write that queued it has finished: its block-entity removal, `on_place`, its neighbour and shape updates. Before that write's caller moves on: the action has run when a player's break, a mod's `set_block` or a block tick returns, and scheduled block ticks run one at a time, so the next one sees what the action wrote. Vanilla writes inside the write instead: a neighbour updated after yours in the same write still sees the world as it was before your action.
- **Which part.** Every part attached to the block state the action was queued for hears it: `event.state`, the state your part was asked for. For `pre_remove_side_effects`, that is the removed block's state, where the block entity stood, so the action goes to the block's parts. Ignore an action you cannot decode.
- **What it sees.** The world as it is now: read the block at `event.pos` through the host. For a removal it is the new block, and `event.removed` holds the removed block entity's last data. `event.moment` says which hook queued it.
- **Order.** Actions run in the order the write queued them, each to completion. The writes an action makes run their own hooks, and the actions those queue run inside it, before its write returns, as a nested vanilla write does.
- **Where.** Only an authoritative server queues actions. One queued on a client's level, as a client's own `on_block_state_change` might, is dropped with a warning, and so is an action over `BlockUpdateAction::MAX_BYTES`.
- **Failures.** A part that panics is contained and logged. The parts after it don't hear that action, the writes made so far stay, and the next action runs (a wasm trap stops its mod's group). An action whose writes keep queueing more actions is cut off 64 deep.

See the hook notes in [`block_update_action.rs`](https://github.com/horizon-rust/horizon/blob/main/crates/horizon-mod-vocab/src/hooks/block_update_action.rs).
