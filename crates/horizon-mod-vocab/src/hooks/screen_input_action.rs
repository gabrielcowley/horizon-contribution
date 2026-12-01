//! The `screen_input_action` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A [`ScreenInputAction`] this mod queued from a screen input hook, called back with the
    /// client write host as soon as that hook returned: before the screen handled the input (or
    /// the input stopped, when the hook cancelled it), and before the next input event, frame or
    /// tick. Here a mod does what vanilla's `Screen.mouseReleased`, `keyPressed` and their
    /// siblings do in place: send a payload (`send_payload_to_server`), close its own screen
    /// (`mod_screen_close`) or any screen (`close_screen`). A payload sent here leaves in this
    /// input event's frame, before the next tick; a screen closed here is gone before the next
    /// frame draws.
    ///
    /// `event.moment` says which hook queued it, and `event.action` is the mod's own value
    /// (`ScreenInputAction::decode`). `screen_mouse_button_pressed_pre`,
    /// `screen_mouse_button_released_pre`, `screen_mouse_dragged_pre`,
    /// `screen_mouse_scrolled_pre`, `screen_key_pressed_pre` and `screen_key_released_pre`
    /// queue them with `event.queue(action)`. Only mod `event.mod_id` (the action's own
    /// `mod_id`) hears it: a mod is called back with its own actions, never another's, and an
    /// action naming no installed mod is heard by none. Actions run in the order they were
    /// queued, across every mod that queued one on that input; an action over
    /// `ScreenInputAction::MAX_BYTES` is dropped with a warning. The window's client only.
    /// A mod that panics is contained and logged, and the next action runs.
    #[hook(
        side = "client",
        contract = "listen",
        owner = "mod_id",
        neoforge = "none (the in-place half of ScreenEvent.MouseButtonReleased.Pre, KeyPressed.Pre and their siblings, whose handlers send packets and close screens with full client access)"
    )]
    fn screen_input_action();
}
