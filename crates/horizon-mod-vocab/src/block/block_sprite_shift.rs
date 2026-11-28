//! Sprite shifts of block faces chosen from the blocks around them, as a client mod registers them
//! in `register_block_sprite_shifts`: connected textures, where a casing's faces join the casings
//! beside it by each drawing a tile of a larger sheet.
//!
//! A registration names blocks, the sprites of their models it may shift, and a chooser. Each time
//! a section meshes, every baked quad of one of those blocks whose sprite is one of those is asked
//! about: the chooser answers nothing, and the quad draws as baked, or a target sprite and a
//! rectangle of it, and the quad's UVs move from its own sprite to that rectangle. Its corners,
//! light, ambient occlusion, face shading, tint and render pass stay what they were. The chooser
//! is held by the game and asked on the meshing workers: like a block tint source, it gets no
//! `Host` and keeps no mutable state, since two workers can mesh neighbouring sections at once.
use crate::wire::{Reader, Wire, WireError, Writer};
use crate::{BlockAndTintGetter, BlockMetadata, BlockState, Direction};
use std::sync::Arc;

/// A mod's chooser of sprite shifts, as the Original's connected-texture models pick a tile from
/// the neighbours (NeoForge's model data, cut to that). Implemented once, held by the game, asked
/// on the meshing workers, so it keeps no mutable state.
pub trait BlockSpriteShift: Send + Sync + 'static {
    /// The shift of a quad of the block `state` at `pos`, facing `face`, drawn with the block
    /// atlas sprite `sprite` (one of those its registration names, as it named it): `None` draws
    /// the quad as baked. Asked once per such quad each time its section meshes.
    ///
    /// `level` reads the section's chunk and its eight neighbours. A section meshes again when a
    /// block within one block of one of its own changes (vanilla's `setBlocksDirty`), so a chooser
    /// that reads only the 26 blocks around `pos` is always up to date; one that reads further
    /// may be stale until its section meshes for another reason.
    fn shift(
        &self,
        state: &BlockState,
        metadata: &dyn BlockMetadata,
        level: &dyn BlockAndTintGetter,
        pos: [i32; 3],
        face: Direction,
        sprite: &str,
    ) -> Option<SpriteShift>;
}
crate::wire::wire_handlers::handler!(dyn BlockSpriteShift, "BlockSpriteShift");

/// Where a shifted quad's UVs move: the rectangle `rect` of the block atlas sprite `sprite`. A
/// corner of the quad at `(u, v)` of its own sprite (0 to 1) draws `(u0 + u × (u1 − u0), v0 + v ×
/// (v1 − v0))` of the target, so a quad that covers its whole sprite covers the whole rectangle.
#[derive(Clone, Debug, PartialEq, horizon_mod_api_macros::Wire)]
// exhaustive: mods build shifts with struct literals
pub struct SpriteShift {
    /// The target, a block atlas sprite (`create:block/andesite_casing_connected`); one with no
    /// namespace is `minecraft:`'s.
    pub sprite: String,
    /// `[u0, v0, u1, v1]` within the target, each 0 to 1.
    pub rect: [f32; 4],
}

impl SpriteShift {
    /// Tile `index` of a sheet of `columns` × `rows` equal tiles, counted left to right from the
    /// top row: the Original's `CTSpriteShiftEntry.getTargetU` and `getTargetV`.
    pub fn tile(sprite: impl Into<String>, columns: u32, rows: u32, index: u32) -> Self {
        let (columns, rows) = (columns.max(1), rows.max(1));
        let (column, row) = (index % columns, (index / columns) % rows);
        let (w, h) = (1.0 / columns as f32, 1.0 / rows as f32);
        let (u0, v0) = (column as f32 * w, row as f32 * h);
        Self {
            sprite: sprite.into(),
            rect: [u0, v0, u0 + w, v0 + h],
        }
    }
}

/// The registry `register_block_sprite_shifts` hands out.
pub trait BlockSpriteShifts {
    /// `register(blocks, sprites, shift)`: the quads of `blocks` drawn with one of `sprites` are
    /// asked about through `shift` each time their section meshes. Blocks are ids, a mod's
    /// (`mymod:casing`) or vanilla's; sprites are block atlas sprites (`mymod:block/casing`), and
    /// one with no namespace is `minecraft:`'s. A later registration for a block replaces the
    /// earlier one.
    fn register(
        &mut self,
        blocks: Vec<String>,
        sprites: Vec<String>,
        shift: Arc<dyn BlockSpriteShift>,
    );
}

/// One block's shift, as the game keeps it: the sprites it may shift and the chooser.
#[derive(Clone)]
// exhaustive: the game reads it; mods register through `BlockSpriteShifts`
// no wire: process-local, the registry's own output
pub struct BlockSpriteShiftEntry {
    /// The sprites quads may be shifted from, `minecraft:` added where a name had no namespace.
    pub sprites: Vec<String>,
    /// The chooser asked about each such quad.
    pub shift: Arc<dyn BlockSpriteShift>,
}

/// The game's [`BlockSpriteShifts`]: the registrations in order.
#[derive(Default)]
// exhaustive: its field is private; the game builds it
#[derive(horizon_mod_api_macros::Wire)]
pub struct BlockSpriteShiftRegistry {
    registrations: Vec<(Vec<String>, Vec<String>, Arc<dyn BlockSpriteShift>)>,
}

impl BlockSpriteShifts for BlockSpriteShiftRegistry {
    fn register(
        &mut self,
        blocks: Vec<String>,
        sprites: Vec<String>,
        shift: Arc<dyn BlockSpriteShift>,
    ) {
        self.registrations.push((blocks, sprites, shift));
    }
}

impl BlockSpriteShiftRegistry {
    /// Each block's shift, the last registration for a block winning, in block-id order.
    pub fn into_entries(self) -> std::collections::BTreeMap<String, Arc<BlockSpriteShiftEntry>> {
        let mut by_block = std::collections::BTreeMap::new();
        for (blocks, sprites, shift) in self.registrations {
            let entry = Arc::new(BlockSpriteShiftEntry {
                sprites: sprites.iter().map(|s| sprite_id(s)).collect(),
                shift,
            });
            for block in blocks {
                by_block.insert(block, entry.clone());
            }
        }
        by_block
    }
}

/// `name` with `minecraft:` added when it has no namespace, as a resource location reads it.
fn sprite_id(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Never;
    impl BlockSpriteShift for Never {
        fn shift(
            &self,
            _: &BlockState,
            _: &dyn BlockMetadata,
            _: &dyn BlockAndTintGetter,
            _: [i32; 3],
            _: Direction,
            _: &str,
        ) -> Option<SpriteShift> {
            None
        }
    }

    #[test]
    fn a_later_registration_for_a_block_replaces_the_earlier() {
        let mut registry = BlockSpriteShiftRegistry::default();
        registry.register(
            vec!["a:casing".into(), "a:window".into()],
            vec!["a:block/casing".into()],
            Arc::new(Never),
        );
        registry.register(
            vec!["a:window".into()],
            vec!["block/glass".into()],
            Arc::new(Never),
        );
        let entries = registry.into_entries();
        assert_eq!(entries["a:casing"].sprites, ["a:block/casing"]);
        assert_eq!(entries["a:window"].sprites, ["minecraft:block/glass"]);
    }

    #[test]
    fn a_tile_is_its_cell_of_the_sheet() {
        // Tile 10 of an 8 × 8 sheet: third column, second row.
        let shift = SpriteShift::tile("a:block/sheet", 8, 8, 10);
        assert_eq!(shift.rect, [0.25, 0.125, 0.375, 0.25]);
        assert_eq!(SpriteShift::tile("s", 2, 2, 3).rect, [0.5, 0.5, 1.0, 1.0]);
    }
}
