#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockUpdateMoment {
    PreRemove,
    StateChange,
    NeighborChanged,
}
