//! Block update actions: what a block's removal and neighbour-change hooks queue, called back
//! with the server write host once the level write that queued them returns.
//!
//! `pre_remove_side_effects`, `on_block_state_change` (on the server) and `neighbor_changed`
//! answer from inside a level write, where the level is lent out and the hooks may only read.
//! Each [`BlockUpdateAction`] they queue is the part's own typed value, encoded with [`Wire`].
//! As soon as that write returns to the game, before anything else runs, the game calls the
//! part's `block_update_action` with the server write host, in the order the write queued
//! them: a kinetic block's removal reaches the blocks it drove before the write that broke it
//! returns, and a clutch switches before the next block tick.
use crate::wire::{Reader, Wire, WireError, Writer};

/// The hook a [`BlockUpdateAction`] was queued from.
// exhaustive: the three block update hooks that queue actions; a new one is a new contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, horizon_mod_api_macros::Wire)]
pub enum BlockUpdateMoment {
    /// `pre_remove_side_effects`: a block entity was being removed (vanilla's
    /// `BlockEntity.preRemoveSideEffects`, then `setRemoved`).
    PreRemove,
    /// `on_block_state_change` on the server: a write changed the block (vanilla's
    /// `onRemove` and `onPlace` side of the change).
    StateChange,
    /// `neighbor_changed`: a neighbour told the block it changed (`Block.neighborChanged`).
    NeighborChanged,
}

/// A part's own action, queued from a block update hook and called back with the server
/// write host once the level write that queued it returns.
///
/// The bytes are the part's typed value, encoded with [`Wire`]: build one with
/// [`BlockUpdateAction::new`] and read it back with [`BlockUpdateAction::decode`]. Every part
/// attached to the block state the action was queued for that implements
/// `block_update_action` hears it, so a part ignores one it cannot decode.
// exhaustive: the single public field is the opaque-byte constructor contract.
#[derive(Clone, Debug, Default, PartialEq, Eq, horizon_mod_api_macros::Wire)]
pub struct BlockUpdateAction(pub Vec<u8>);

impl BlockUpdateAction {
    /// The most bytes one action may carry; the game refuses a longer one when it is
    /// queued, as a part's other invalid output is refused.
    pub const MAX_BYTES: usize = 4096;

    /// An action carrying `value`, encoded with [`Wire`], or the error the encoder recorded.
    pub fn new<T: Wire>(value: &T) -> Result<Self, WireError> {
        let mut writer = Writer::new();
        value.put(&mut writer);
        match writer.error() {
            Some(error) => Err(error),
            None => Ok(Self(writer.into_bytes())),
        }
    }

    /// The typed value this action carries, or the error that says why it is not a `T`.
    /// The whole action must be read: trailing bytes are an error.
    pub fn decode<T: Wire>(&self) -> Result<T, WireError> {
        Reader::decode(&self.0)
    }

    /// Whether the game accepts this action: at most [`Self::MAX_BYTES`] bytes.
    pub fn is_valid(&self) -> bool {
        self.0.len() <= Self::MAX_BYTES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_reads_back_the_value_it_was_built_from() {
        let action = BlockUpdateAction::new(&(3u8, String::from("clutch"))).unwrap();
        assert_eq!(
            action.decode::<(u8, String)>().unwrap(),
            (3, "clutch".to_owned())
        );
    }

    #[test]
    fn an_action_over_the_limit_is_refused() {
        assert!(!BlockUpdateAction(vec![0; BlockUpdateAction::MAX_BYTES + 1]).is_valid());
        assert!(BlockUpdateAction(vec![0; BlockUpdateAction::MAX_BYTES]).is_valid());
    }
}
