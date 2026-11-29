use super::*;

impl Game<'_> {
    /// A block update action queued for `state` at `pos` by `pre_remove_side_effects`,
    /// `on_block_state_change` or `neighbor_changed`, called back with the server write host
    /// as soon as the level write that queued it returns (`blocks/block_update_actions.rs`).
    pub(in crate::game) fn native_block_update_action(
        &mut self,
        call: super::fire::BlockUpdateActionCall<'_>,
    ) {
        self.fire_block_update_action(call);
    }
}
