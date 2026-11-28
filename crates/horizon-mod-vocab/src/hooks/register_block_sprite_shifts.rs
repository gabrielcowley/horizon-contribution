//! The `register_block_sprite_shifts` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Sprite shifts chosen from the neighbours at meshing, for connected textures:
    /// `register(blocks, sprites, shift)`, and each time a section meshes, every baked quad of
    /// one of `blocks` drawn with one of `sprites` is asked about through the mod's
    /// `BlockSpriteShift`, on the meshing workers. Its answer moves the quad's UVs to a rectangle of
    /// another sprite; the quad keeps its corners, light, ambient occlusion, shading, tint and
    /// pass. A later registration for a block replaces the earlier one. Asked once at start on the
    /// client, before resources load; every resource load, a pack reload included, applies the
    /// registrations again.
    #[notes = r#"## Block sprite shifts

A block sprite shift draws a quad of a block's baked model from a part of another sprite, chosen from the blocks
around it each time its section meshes: connected textures, where each face of a casing draws the tile of a larger
sheet that joins the casings beside it. `Hooks::register_block_sprite_shifts` names the blocks, the sprites of
their models that may be shifted and the mod's `BlockSpriteShift`:

```rust,ignore
struct Joined;
impl BlockSpriteShift for Joined {
    fn shift(
        &self,
        state: &BlockState,
        _metadata: &dyn BlockMetadata,
        level: &dyn BlockAndTintGetter,
        [x, y, z]: [i32; 3],
        face: Direction,
        _sprite: &str,
    ) -> Option<SpriteShift> {
        // Joined on the left and right of an up face: tile 1 of a 2 × 2 sheet.
        if face != Direction::Up {
            return None;
        }
        let same = |pos| level.block_state(pos).block() == state.block();
        (same([x - 1, y, z]) && same([x + 1, y, z]))
            .then(|| SpriteShift::tile("example:block/casing_connected", 2, 2, 1))
    }
}

fn register_block_sprite_shifts(
    &self,
    _context: &RegistrationContext,
    event: &mut RegisterBlockSpriteShiftsEvent<'_>,
) {
    event.shifts.register(
        vec!["example:casing".into()],
        vec!["example:block/casing".into()],
        Arc::new(Joined),
    );
}
```

**Which quads are asked.** Every quad of a registered block's baked model whose sprite is one the registration
names, each time its section meshes: one call per quad, with the quad's facing as `face`. A quad a neighbour hides
is not drawn and not asked. Quads of other sprites, of other blocks, fluids and block entities are never asked. A
block registered twice keeps the later registration. Sprites are block atlas names (`example:block/casing`);
one with no namespace is `minecraft:`'s. A named sprite keeps an array layer of its own, never shared with an
identical texture, so a quad drawn with that texture under another name is not asked.

**What the chooser may read.** `level` reads the section's chunk and its eight neighbours, as a block tint
source's does: block and fluid states, light, shading and biome tints. A section meshes again when a block within
one block of one of its blocks changes (vanilla's `setBlocksDirty`), including across a section or chunk border, so a
chooser that reads only the 26 blocks around `pos` is never stale. It runs on the meshing workers, so it keeps no
mutable state and gets no `Host`.

**What a shift changes.** Only the UVs: a corner at `(u, v)` of the quad's own sprite draws `(u0 + u × (u1 − u0), v0
+ v × (v1 − v0))` of the target, where `rect` is `[u0, v0, u1, v1]`, each 0 to 1, so a quad covering its sprite covers
the rectangle. The quad keeps its corners, light, ambient occlusion, face shading, tint and the pass its own sprite
put it in (solid, cutout or translucent; a target with transparent texels is drawn with an alpha cutout). A shifted
quad takes no resource pack connected-texture tile. `SpriteShift::tile` gives the rectangle of one tile of a sheet.

**Failure.** `None` draws the quad as baked. An answer whose sprite the atlas lacks, or whose rectangle is out of 0
to 1 or not a number, draws it as baked too, logged once per registration. A chooser that panics (a wasm chooser
that traps) is asked no more until the game restarts, and its quads draw as baked. With no registrations nothing
is asked and meshing is as before."#]
    #[hook(side = "client", contract = "listen", context = "registration")]
    fn register_block_sprite_shifts();
}
