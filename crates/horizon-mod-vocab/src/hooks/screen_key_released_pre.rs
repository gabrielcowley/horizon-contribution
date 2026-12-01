//! The `screen_key_released_pre` hook: declarations the mod API generator reads (see `hooks/mod.rs`).
// catalog-order: 0120

pub trait Hooks {
    /// Before an open screen handles a named key's release (same screen gate as key presses).
    /// Cancel bypasses screen handling; physical keys and mapped keyboard hold/toggle state release.
    ///
    /// The host is shared, so the hook cannot send a payload now or close a
    /// screen: `event.queue(action)` queues a [`ScreenInputAction`] for that.
    /// As soon as this hook returns, before the screen handles the input (or
    /// the input stops, when cancelled) and before the next input event, the
    /// game calls the `screen_input_action` of the mod the action names with
    /// `&mut dyn ClientHost` and `ScreenInputMoment::KeyReleased`, in the order the
    /// actions were queued. Diverges from upstream: NeoForge's handler acts
    /// in place.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "canceled",
        neoforge = "ScreenEvent.KeyReleased.Pre",
        cancellable = true
    )]
    fn screen_key_released_pre();
}
