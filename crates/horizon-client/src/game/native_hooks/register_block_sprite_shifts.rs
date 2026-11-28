use super::*;

impl Game<'_> {
    /// Sprite shifts chosen from the neighbours at meshing, for connected textures:
    /// `register(blocks, sprites, shift)`, and each time a section meshes, every baked quad of
    /// one of `blocks` drawn with one of `sprites` is asked about through the mod's
    /// `BlockSpriteShift`, on the meshing workers. Asked once at start on the client, before
    /// resources load.
    pub(in crate::game) fn native_register_block_sprite_shifts(
        context: &mod_api::RegistrationContext,
        shifts: &mut dyn mod_api::BlockSpriteShifts,
    ) {
        Self::fire_register_block_sprite_shifts(context, shifts);
    }
}
