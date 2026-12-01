//! Screen input actions: what a screen's input hooks queue, called back with the client write
//! host as soon as the hook returns.
//!
//! `screen_mouse_button_pressed_pre`, `screen_mouse_button_released_pre`,
//! `screen_mouse_dragged_pre`, `screen_mouse_scrolled_pre`, `screen_key_pressed_pre` and
//! `screen_key_released_pre` answer with a shared `&dyn ClientHost`, which cannot send a payload
//! now or close a screen. Each [`ScreenInputAction`] they queue names the mod it is for and
//! carries that mod's own typed value, encoded with [`Wire`]. As soon as the hook returns, before
//! the screen handles the input and before the next input event, frame or tick, the game calls
//! that mod's `screen_input_action` with `&mut dyn ClientHost`, in the order they were queued:
//! where vanilla's `Screen.mouseReleased` or `keyPressed` sends a packet or calls `onClose`.
use crate::wire::{Reader, Wire, WireError, Writer};

/// The hook a [`ScreenInputAction`] was queued from.
// exhaustive: the six screen input hooks that queue actions; a new one is a new contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, horizon_mod_api_macros::Wire)]
pub enum ScreenInputMoment {
    /// `screen_mouse_button_pressed_pre` (vanilla's `Screen.mouseClicked`).
    MouseButtonPressed,
    /// `screen_mouse_button_released_pre` (vanilla's `Screen.mouseReleased`).
    MouseButtonReleased,
    /// `screen_mouse_dragged_pre` (vanilla's `Screen.mouseDragged`).
    MouseDragged,
    /// `screen_mouse_scrolled_pre` (vanilla's `Screen.mouseScrolled`).
    MouseScrolled,
    /// `screen_key_pressed_pre` (vanilla's `Screen.keyPressed`).
    KeyPressed,
    /// `screen_key_released_pre` (vanilla's `Screen.keyReleased`).
    KeyReleased,
}

/// A mod's own action, queued from a screen input hook and called back on that mod's
/// `screen_input_action` with the client write host as soon as the hook returns.
///
/// `mod_id` is the queuing mod's `[mod] id`: only that mod hears the action. `bytes` is its typed
/// value, encoded with [`Wire`]: build one with [`ScreenInputAction::new`] and read it back with
/// [`ScreenInputAction::decode`].
// exhaustive: the two public fields are the routing and opaque-byte constructor contract.
#[derive(Clone, Debug, Default, PartialEq, Eq, horizon_mod_api_macros::Wire)]
pub struct ScreenInputAction {
    /// The `[mod] id` of the mod whose `screen_input_action` hears it.
    pub mod_id: String,
    /// The mod's value, encoded with [`Wire`].
    pub bytes: Vec<u8>,
}

impl ScreenInputAction {
    /// The most bytes one action may carry; the game drops a longer one, with a warning, as a
    /// mod's other invalid output is refused.
    pub const MAX_BYTES: usize = 4096;

    /// An action for mod `mod_id` carrying `value`, encoded with [`Wire`], or the error the
    /// encoder recorded.
    pub fn new<T: Wire>(mod_id: &str, value: &T) -> Result<Self, WireError> {
        let mut writer = Writer::new();
        value.put(&mut writer);
        match writer.error() {
            Some(error) => Err(error),
            None => Ok(Self {
                mod_id: mod_id.to_owned(),
                bytes: writer.into_bytes(),
            }),
        }
    }

    /// The typed value this action carries, or the error that says why it is not a `T`.
    /// The whole action must be read: trailing bytes are an error.
    pub fn decode<T: Wire>(&self) -> Result<T, WireError> {
        Reader::decode(&self.bytes)
    }

    /// Whether the game accepts this action: at most [`Self::MAX_BYTES`] bytes.
    pub fn is_valid(&self) -> bool {
        self.bytes.len() <= Self::MAX_BYTES
    }
}

impl crate::ScreenMouseButtonPressedPreEvent<'_> {
    /// Queue a screen input action: the `screen_input_action` of the mod it names is called
    /// with it, and the client write host, as soon as this hook returns, before the screen
    /// handles the press.
    pub fn queue(&mut self, action: ScreenInputAction) {
        self.actions.push(action);
    }
}

impl crate::ScreenMouseButtonReleasedPreEvent<'_> {
    /// Queue a screen input action: the `screen_input_action` of the mod it names is called
    /// with it, and the client write host, as soon as this hook returns, before the screen
    /// handles the release.
    pub fn queue(&mut self, action: ScreenInputAction) {
        self.actions.push(action);
    }
}

impl crate::ScreenMouseDraggedPreEvent<'_> {
    /// Queue a screen input action: the `screen_input_action` of the mod it names is called
    /// with it, and the client write host, as soon as this hook returns, before the screen
    /// handles the drag.
    pub fn queue(&mut self, action: ScreenInputAction) {
        self.actions.push(action);
    }
}

impl crate::ScreenMouseScrolledPreEvent<'_> {
    /// Queue a screen input action: the `screen_input_action` of the mod it names is called
    /// with it, and the client write host, as soon as this hook returns, before the screen
    /// handles the wheel turn.
    pub fn queue(&mut self, action: ScreenInputAction) {
        self.actions.push(action);
    }
}

impl crate::ScreenKeyPressedPreEvent<'_> {
    /// Queue a screen input action: the `screen_input_action` of the mod it names is called
    /// with it, and the client write host, as soon as this hook returns, before the screen
    /// handles the key press.
    pub fn queue(&mut self, action: ScreenInputAction) {
        self.actions.push(action);
    }
}

impl crate::ScreenKeyReleasedPreEvent<'_> {
    /// Queue a screen input action: the `screen_input_action` of the mod it names is called
    /// with it, and the client write host, as soon as this hook returns, before the screen
    /// handles the key release.
    pub fn queue(&mut self, action: ScreenInputAction) {
        self.actions.push(action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_reads_back_the_value_it_was_built_from() {
        let action = ScreenInputAction::new("board", &(7i32, String::from("save"))).unwrap();
        assert_eq!(action.mod_id, "board");
        assert_eq!(
            action.decode::<(i32, String)>().unwrap(),
            (7, "save".to_owned())
        );
    }

    #[test]
    fn an_action_over_the_limit_is_refused() {
        let action = |len| ScreenInputAction {
            mod_id: "board".into(),
            bytes: vec![0; len],
        };
        assert!(!action(ScreenInputAction::MAX_BYTES + 1).is_valid());
        assert!(action(ScreenInputAction::MAX_BYTES).is_valid());
    }
}
