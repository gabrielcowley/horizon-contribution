//! The `block_update_action` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A [`BlockUpdateAction`] queued for a block state this part is attached to, called back with the server write host as soon as the level write that queued it returns to the game, before anything else runs: before a player's break, a mod's write or a block tick that made the write moves on, and before the next scheduled block tick. `pre_remove_side_effects`, `on_block_state_change` (server side) and `neighbor_changed` queue them with `event.queue(action)`; vanilla runs the writes they stand for inside the write (`BlockEntity.setRemoved`, `onRemove`, `neighborChanged`), here they wait for the write's neighbour and shape updates to finish. `event.moment` says which hook queued it, `event.action` is the part's own value (`BlockUpdateAction::decode`), `event.state` is the state the queuing part was asked for (for a removal, the state the block entity stood in) and `event.pos` its position; the block there now may differ, so read it from the host. `event.removed` is the removed block entity's last data for a `pre_remove_side_effects` action, `None` for the others. Actions run in the order the write queued them, each to completion; the writes an action makes run their own hooks, and the actions those queue run before the action's write returns, as a nested vanilla write does. Every part attached to the state hears every action queued for it: ignore one you cannot decode. Only an authoritative server's level queues actions: one queued on a client's level is dropped. A part that panics is contained and logged: the parts after it don't hear that action, the writes made so far stay, and the next action runs (a wasm trap stops its mod's group).
    #[hook(
        side = "server",
        contract = "listen",
        scope = "block",
        key = "state",
        neoforge = "none (the deferred half of vanilla BlockEntity.setRemoved, Block.onRemove and Block.neighborChanged, which write with full level access inside the write)"
    )]
    fn block_update_action(
        dimension: LevelDimension,
        moment: BlockUpdateMoment,
        state: BlockState,
        pos: BlockPos,
        action: &BlockUpdateAction,
        removed: Option<&ModBlockEntity>,
    );
}
