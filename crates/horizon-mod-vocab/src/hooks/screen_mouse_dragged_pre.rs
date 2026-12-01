//! The `screen_mouse_dragged_pre` hook: declarations the mod API generator reads (see `hooks/mod.rs`).
// catalog-order: 0127

pub trait Hooks {
    /// Before a held-button movement reaches screen drag handlers. Synthetic
    /// pointer movement only reaches this hook on an active book or sign editor.
    /// `screen.mouse` is the current GUI position; `delta` is its GUI-space movement.
    /// Cancel keeps the new cursor position but skips all screen drag handlers.
    ///
    /// The host is shared, so the hook cannot send a payload now or close a
    /// screen: `event.queue(action)` queues a [`ScreenInputAction`] for that.
    /// As soon as this hook returns, before the screen handles the input (or
    /// the input stops, when cancelled) and before the next input event, the
    /// game calls the `screen_input_action` of the mod the action names with
    /// `&mut dyn ClientHost` and `ScreenInputMoment::MouseDragged`, in the order the
    /// actions were queued. Diverges from upstream: NeoForge's handler acts
    /// in place.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "canceled",
        neoforge = "ScreenEvent.MouseDragged.Pre",
        cancellable = true
    )]
    fn screen_mouse_dragged_pre();
}
