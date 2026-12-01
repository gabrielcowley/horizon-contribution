use super::*;
use mod_api::{ScreenInputAction, ScreenInputMoment};

impl Game<'_> {
    /// A screen input action mod `mod_id` queued from a screen input hook, called back with the
    /// client write host as soon as that hook returned (`run_screen_input_actions`).
    pub(in crate::game) fn native_screen_input_action(
        &mut self,
        mod_id: &str,
        moment: ScreenInputMoment,
        action: &ScreenInputAction,
    ) {
        self.fire_screen_input_action(mod_id, moment, action);
    }

    /// Call back the actions a screen input hook queued, in order, each on the mod it names with
    /// the window's game as the client write host. Runs as soon as the hook returns, before the
    /// screen handles the input. An action over [`ScreenInputAction::MAX_BYTES`] is dropped
    /// with a warning; a mod that panics is contained and logged, and the next action runs.
    pub(in crate::game) fn run_screen_input_actions(
        &mut self,
        moment: ScreenInputMoment,
        actions: Vec<ScreenInputAction>,
    ) {
        for action in actions {
            if !action.is_valid() {
                log::warn!(
                    "a screen input action of mod {} of {} bytes was refused: the most is {}",
                    action.mod_id,
                    action.bytes.len(),
                    ScreenInputAction::MAX_BYTES
                );
                continue;
            }
            // `contain`, not a bare `catch_unwind`: the panic hook runs before any catch, and
            // only a panic inside `contain` is logged instead of ending the game.
            if let Err(panic) = horizon_client::crash::contain(|| {
                self.native_screen_input_action(&action.mod_id, moment, &action);
            }) {
                log::error!(
                    "a screen input action of mod {} panicked: {panic}",
                    action.mod_id
                );
            }
        }
    }
}
