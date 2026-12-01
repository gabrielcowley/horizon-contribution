//! The `screen_key_pressed_pre` hook: declarations the mod API generator reads (see `hooks/mod.rs`).
// catalog-order: 0108

pub trait Hooks {
    /// A key went down over the open screen (`ScreenEvent.KeyPressed.Pre`,
    /// vanilla's `Screen.keyPressed`): `screen` is the screen it is, `key`
    /// vanilla's name for the key (`key.keyboard.e`) — a key with no name
    /// fires nothing — `repeat` whether it is
    /// the keyboard's auto-repeat of a held press (Horizon's extra; NeoForge
    /// folds repeats into the event), and `modifiers` GLFW's bits (shift 1,
    /// control 2, alt 4, super 8). Set `canceled` and the press goes no
    /// further: no focus move, no Escape-close, no inventory or hotbar key, no
    /// typing by the key itself.
    ///
    /// It fires for the window's presses and their repeats, and for the
    /// control socket's `key` (a release fires nothing), after the window's
    /// own shortcuts have run — the fullscreen and screenshot keys, the debug
    /// keys and the narrator — and while a screen of the game's or the title's
    /// is open (Options and the pack list opened from the title screen count,
    /// with no player and no `menu`; the title's own). It does
    /// not fire on the connect and loading screens or on server dialogs or
    /// prompts. The active book or sign editor receives it. A cancelled
    /// press's release still runs, and its characters
    /// are GLFW's separate char callback and still come; see
    /// `screen_char_typed_pre`.
    ///
    /// The host is shared, so the hook cannot send a payload now or close a
    /// screen: `event.queue(action)` queues a [`ScreenInputAction`] for that.
    /// As soon as this hook returns, before the screen handles the input (or
    /// the input stops, when cancelled) and before the next input event, the
    /// game calls the `screen_input_action` of the mod the action names with
    /// `&mut dyn ClientHost` and `ScreenInputMoment::KeyPressed`, in the order the
    /// actions were queued. Diverges from upstream: NeoForge's handler acts
    /// in place.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "canceled",
        neoforge = "ScreenEvent.KeyPressed.Pre",
        cancellable = true
    )]
    fn screen_key_pressed_pre();
}
