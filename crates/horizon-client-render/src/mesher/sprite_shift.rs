//! Block sprite shifts native mods register (`register_block_sprite_shifts`): connected textures.
//! Resolved per state when the mesh tables build, so a block no registration names meshes as
//! before; for one it names, each baked quad drawn with one of the registration's sprites asks the
//! mod's chooser, on the meshing worker, which rectangle of which sprite it shows. Only the
//! quad's UVs and sprite change.
use super::{MeshTables, Tints, mod_tint::Region};
use horizon_assets::model::Direction as D;
use horizon_core::geometry::Direction;
use mod_api::{BlockSpriteShift, BlockSpriteShiftEntry, SpriteShift};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// One registration as the mesher keeps it, shared by the states of its blocks and by every
/// table build: whether its chooser panicked (then it is asked no more) or gave an answer the
/// mesher refused (logged once).
pub(super) struct Registration {
    sprites: Vec<String>,
    shift: Arc<dyn BlockSpriteShift>,
    failed: AtomicBool,
    refused: AtomicBool,
}

impl Registration {
    pub(super) fn new(entry: &BlockSpriteShiftEntry) -> Self {
        Self {
            sprites: entry.sprites.clone(),
            shift: entry.shift.clone(),
            failed: AtomicBool::new(false),
            refused: AtomicBool::new(false),
        }
    }
    /// Whether its chooser panicked, so that it is asked no more.
    #[cfg(test)]
    pub(super) fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }
}

/// The registrations, by block id: set once at start, read by every table build.
static REGISTERED: OnceLock<BTreeMap<String, Arc<Registration>>> = OnceLock::new();

/// Sets the native mods' block sprite shifts, once, before the resources first load; each later
/// [`MeshTables::new`] applies them. False when already set.
pub fn register_block_sprite_shifts(entries: BTreeMap<String, Arc<BlockSpriteShiftEntry>>) -> bool {
    // Blocks sharing one registration share its failure too.
    let mut kept: Vec<(*const BlockSpriteShiftEntry, Arc<Registration>)> = Vec::new();
    let by_block = entries
        .into_iter()
        .map(|(block, entry)| {
            let key = Arc::as_ptr(&entry);
            let registration = match kept.iter().find(|(k, _)| *k == key) {
                Some((_, r)) => r.clone(),
                None => {
                    let r = Arc::new(Registration::new(&entry));
                    kept.push((key, r.clone()));
                    r
                }
            };
            (block, registration)
        })
        .collect();
    REGISTERED.set(by_block).is_ok()
}

/// What [`register_block_sprite_shifts`] set; none before.
pub(super) fn registered() -> Option<&'static BTreeMap<String, Arc<Registration>>> {
    REGISTERED.get()
}

/// Whether any block sprite shift is registered, so the game prepares the block values its
/// `level` reads.
pub fn has_block_sprite_shifts() -> bool {
    REGISTERED.get().is_some_and(|r| !r.is_empty())
}

/// The sprites registrations may shift from: each keeps an array layer of its own
/// (`Sprites::keep_apart`), so a quad is asked about only when it is drawn with that sprite.
pub fn shifted_sprites() -> Vec<String> {
    REGISTERED
        .get()
        .into_iter()
        .flat_map(|r| r.values())
        .flat_map(|r| r.sprites.iter().cloned())
        .collect()
}

/// One registration resolved for this load: its sprites as layers.
pub(super) struct Slot {
    pub(super) registration: Arc<Registration>,
    /// `(layer, sprite)` of each of its sprites the atlas has.
    layers: Vec<(u16, Arc<str>)>,
}

/// The states mods shift the sprites of: a slot per registration, and each state's slot plus one
/// (0 for none). Empty when nothing is registered.
#[derive(Default)]
pub(super) struct SpriteShifts {
    by_state: Vec<u16>,
    pub(super) slots: Vec<Slot>,
}

impl SpriteShifts {
    /// The registrations of `registered` resolved for states of `registry` and the sprites of
    /// `sprite_layers`. A block or sprite none has is logged and skipped.
    pub(super) fn new(
        registered: &BTreeMap<String, Arc<Registration>>,
        registry: &horizon_world::registry::BlockRegistry,
        sprite_layers: &BTreeMap<String, u32>,
        states: usize,
    ) -> Self {
        let mut shifts = Self::default();
        if registered.is_empty() {
            return shifts;
        }
        shifts.by_state = vec![0; states];
        let mut found = std::collections::BTreeSet::new();
        let mut slot_of: Vec<(*const Registration, u16)> = Vec::new();
        for (id, slot) in shifts.by_state.iter_mut().enumerate() {
            let Some(state) = registry.state(horizon_world::registry::BlockStateId(id as u32))
            else {
                continue;
            };
            let Some(registration) = registered.get(&state.name) else {
                continue;
            };
            found.insert(state.name.as_str());
            let key = Arc::as_ptr(registration);
            let index = match slot_of.iter().find(|(k, _)| *k == key) {
                Some(&(_, index)) => index,
                None => {
                    let layers = registration
                        .sprites
                        .iter()
                        .filter_map(|sprite| match sprite_layers.get(sprite) {
                            Some(&layer) => Some((layer as u16, Arc::from(sprite.as_str()))),
                            None => {
                                log::warn!(
                                    "Horizon: a block sprite shift names sprite {sprite}, which the block atlas lacks"
                                );
                                None
                            }
                        })
                        .collect();
                    shifts.slots.push(Slot {
                        registration: registration.clone(),
                        layers,
                    });
                    let index = shifts.slots.len() as u16;
                    slot_of.push((key, index));
                    index
                }
            };
            *slot = index;
        }
        for block in registered.keys().filter(|b| !found.contains(b.as_str())) {
            log::warn!("Horizon: a block sprite shift names {block}, which no block is");
        }
        shifts
    }

    /// The slot of state `id` and the sprite its quad drawn with `layer` is, when that quad is
    /// one to ask about.
    pub(super) fn asked(&self, id: u32, layer: u32) -> Option<(&Slot, &str)> {
        let slot = *self.by_state.get(id as usize)?;
        let slot = self.slots.get(usize::from(slot).checked_sub(1)?)?;
        if slot.registration.failed.load(Ordering::Relaxed) {
            return None;
        }
        let (_, sprite) = slot.layers.iter().find(|(l, _)| u32::from(*l) == layer)?;
        Some((slot, sprite))
    }
}

/// The model direction as the API's.
pub(super) fn direction(face: D) -> Direction {
    match face {
        D::Down => Direction::Down,
        D::Up => Direction::Up,
        D::North => Direction::North,
        D::South => Direction::South,
        D::West => Direction::West,
        D::East => Direction::East,
    }
}

/// Asks `slot`'s chooser about the quad of the block of state `id` at world `pos`, facing `face`,
/// drawn with `sprite`: the target's layer and the quad's UVs moved into its rectangle, or `None`
/// to draw it as baked. A panic switches the chooser off; an answer the atlas or the range refuses
/// is logged once and drawn as baked.
#[allow(clippy::too_many_arguments)]
pub(super) fn ask(
    tables: &MeshTables,
    sprite_layers: &BTreeMap<String, u32>,
    (slot, sprite): (&Slot, &str),
    tints: &mut Tints,
    nether: bool,
    (id, pos, face): (u32, [i32; 3], D),
    uv: &[[f32; 2]; 4],
) -> Option<(u16, [[f32; 2]; 4])> {
    let registration = &slot.registration;
    let values = tables.mod_tints.values();
    let state = &values.states[id as usize];
    let answer = {
        let region = Region {
            tables,
            tints: RefCell::new(tints),
            nether,
        };
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            registration.shift.shift(
                state,
                values.metadata,
                &region,
                pos,
                direction(face),
                sprite,
            )
        }))
    };
    let shift = match answer {
        Ok(shift) => shift?,
        Err(_) => {
            if !registration.failed.swap(true, Ordering::Relaxed) {
                log::warn!(
                    "Horizon: a block sprite shift panicked; its quads draw as baked from now on"
                );
            }
            return None;
        }
    };
    match resolve(sprite_layers, &shift, uv) {
        Ok(moved) => Some(moved),
        Err(why) => {
            if !registration.refused.swap(true, Ordering::Relaxed) {
                log::warn!("Horizon: a block sprite shift at {pos:?} was refused: {why}");
            }
            None
        }
    }
}

/// `shift`'s target layer and `uv` moved into its rectangle, or why it is refused.
pub(super) fn resolve(
    sprite_layers: &BTreeMap<String, u32>,
    shift: &SpriteShift,
    uv: &[[f32; 2]; 4],
) -> Result<(u16, [[f32; 2]; 4]), String> {
    let [u0, v0, u1, v1] = shift.rect;
    if !shift
        .rect
        .iter()
        .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
    {
        return Err(format!("a rectangle outside 0 to 1: {:?}", shift.rect));
    }
    let named = if shift.sprite.contains(':') {
        sprite_layers.get(&shift.sprite)
    } else {
        sprite_layers.get(&format!("minecraft:{}", shift.sprite))
    };
    let Some(&layer) = named else {
        // Bound only the diagnostic; a character boundary keeps any name safe to report.
        let end = shift.sprite.floor_char_boundary(256);
        let suffix = if end < shift.sprite.len() { "…" } else { "" };
        return Err(format!(
            "sprite {}{suffix}, which the block atlas lacks",
            &shift.sprite[..end]
        ));
    };
    let moved = uv.map(|[u, v]| [u0 + u * (u1 - u0), v0 + v * (v1 - v0)]);
    Ok((layer as u16, moved))
}
