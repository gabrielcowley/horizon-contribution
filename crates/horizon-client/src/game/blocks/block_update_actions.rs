//! Block update actions: what `pre_remove_side_effects`, `on_block_state_change` and
//! `neighbor_changed` queue from inside a level write, called back with the server write host
//! as soon as that write returns to the game.
//!
//! A level write runs in [`Game::with_level`], which lends the game's fields to a [`GameLevel`]
//! until it returns, so no hook inside it can be handed the game as a server host. The hooks
//! queue [`QueuedBlockUpdate`]s on the level instead; `with_level` takes them once its write
//! returns and runs them here, before anything else runs. That is where vanilla's own in-write
//! effects that need the game are applied too (`process_level_events`).
use super::{Game, GameLevel};
use horizon_core::position::BlockPos;
use horizon_world::registry::BlockStateId;
use std::cell::Cell;

/// An action a block update hook queued, with what its callback is told.
pub(in crate::game) struct QueuedBlockUpdate {
    moment: mod_api::BlockUpdateMoment,
    /// The state whose block's parts hear the action: the one the queuing part was asked for.
    state: BlockStateId,
    pos: BlockPos,
    action: mod_api::BlockUpdateAction,
    /// A removal's block entity, as `pre_remove_side_effects` saw it.
    removed: Option<mod_api::ModBlockEntity>,
}

/// How deep actions may nest (an action's write queueing actions that write in turn) before
/// the deeper ones are dropped: a part that answers its own write with another loops forever.
const MAX_DEPTH: u32 = 64;

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

impl GameLevel<'_> {
    /// Queue what a part asked for in `actions`, to be called back once this level's write
    /// returns. Only an authoritative server queues: a client's actions are dropped, as is an
    /// action over [`mod_api::BlockUpdateAction::MAX_BYTES`].
    pub(in crate::game) fn queue_block_updates(
        &self,
        moment: mod_api::BlockUpdateMoment,
        state: BlockStateId,
        pos: BlockPos,
        actions: Vec<mod_api::BlockUpdateAction>,
        removed: Option<&mod_api::ModBlockEntity>,
    ) {
        if actions.is_empty() {
            return;
        }
        if !self.native_authoritative {
            log::warn!(
                "{} block update action(s) queued at {pos:?} on a level that isn't an authoritative server's were dropped",
                actions.len()
            );
            return;
        }
        let mut queue = self.update_actions.borrow_mut();
        for action in actions {
            if !action.is_valid() {
                log::warn!(
                    "a block update action at {pos:?} of {} bytes was refused: the most is {}",
                    action.0.len(),
                    mod_api::BlockUpdateAction::MAX_BYTES
                );
                continue;
            }
            queue.push(QueuedBlockUpdate {
                moment,
                state,
                pos,
                action,
                removed: removed.cloned(),
            });
        }
    }
}

impl Game<'_> {
    /// Call back the actions a level write queued, in order, with the game as the server write
    /// host. Each one's writes run their own hooks, and the actions those queue run before it
    /// returns. A part that panics is contained and logged; the next action still runs.
    pub(in crate::game) fn run_block_updates(&mut self, queued: Vec<QueuedBlockUpdate>) {
        let depth = DEPTH.with(Cell::get);
        if depth >= MAX_DEPTH {
            log::error!(
                "{} block update action(s) dropped: actions nested {MAX_DEPTH} deep, each write queueing more",
                queued.len()
            );
            return;
        }
        DEPTH.with(|d| d.set(depth + 1));
        let dimension = self.dim.level();
        for queued in queued {
            let pos = queued.pos;
            // `contain`, not a bare `catch_unwind`: the panic hook runs before any catch, and
            // only a panic inside `contain` is logged instead of ending the server.
            if let Err(panic) = horizon_client::crash::contain(|| {
                self.native_block_update_action(crate::game::native_hooks::BlockUpdateActionCall {
                    dimension,
                    moment: queued.moment,
                    state: queued.state,
                    pos,
                    action: &queued.action,
                    removed: queued.removed.as_ref(),
                });
            }) {
                log::error!("a block update action at {pos:?} panicked: {panic}");
            }
        }
        DEPTH.with(|d| d.set(depth));
    }
}
