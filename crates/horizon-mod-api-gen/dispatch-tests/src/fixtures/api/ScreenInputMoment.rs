#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenInputMoment {
    MouseButtonPressed,
    MouseButtonReleased,
    MouseDragged,
    MouseScrolled,
    KeyPressed,
    KeyReleased,
}
