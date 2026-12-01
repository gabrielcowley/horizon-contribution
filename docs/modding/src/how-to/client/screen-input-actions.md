# Sending and closing from a screen's input

A mod's own screen often acts the moment the player lets go or presses a key: a value board sends the value under the cursor and closes when the mouse button is released, and a mod's menu closes when the inventory key is pressed. Vanilla does both in place, inside the input event, with full client access: `Screen.mouseReleased` and `keyPressed` send a packet and call `onClose`. Here the screen input hooks get a shared `&dyn ClientHost`, which cannot send a payload now or close a screen. The writes come straight after, in a **screen input action**.

1. In `screen_mouse_button_pressed_pre`, `screen_mouse_button_released_pre`, `screen_mouse_dragged_pre`, `screen_mouse_scrolled_pre`, `screen_key_pressed_pre` or `screen_key_released_pre`, queue a `ScreenInputAction` with `event.queue(...)`. It names your mod's `[mod] id`, and its bytes are your own typed value, encoded with `Wire`.
2. As soon as the hook returns, the game calls your mod's `screen_input_action` with `&mut dyn ClientHost`: `send_payload_to_server`, `mod_screen_close`, `close_screen` and the other client writes.

```rust,ignore
const MOD_ID: &str = "valueboard";

#[derive(Clone, Copy, mod_api::Wire)]
enum BoardAction {
    SaveAndClose { row: i32, value: i32 },
    Close,
}

impl mod_api::Hooks for Board {
    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> mod_api::Flow {
        if host.mod_screen() != Some(MOD_ID) {
            return mod_api::Flow::Continue;
        }
        let (row, value) = self.value_under(event.screen.mouse);
        event.queue(mod_api::ScreenInputAction::new(MOD_ID, &BoardAction::SaveAndClose { row, value }).unwrap());
        mod_api::Flow::Cancel
    }

    fn screen_input_action(
        &self,
        host: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenInputActionEvent<'_>,
    ) {
        match event.action.decode() {
            Ok(BoardAction::SaveAndClose { row, value }) => {
                let _ = host.send_payload_to_server(&self.channel, self.encode(row, value));
                host.mod_screen_close(MOD_ID);
            }
            Ok(BoardAction::Close) => host.mod_screen_close(MOD_ID),
            Err(_) => {}
        }
    }
}
```

- **When.** As soon as the hook that queued it returns, before the screen handles the input, and before the next input event, frame or tick. A payload sent then leaves in this input event's frame; a screen closed then is gone before the next frame draws. Vanilla acts inside its handler instead, so the other mods' input hooks after yours still see the screen as it was. A hook that cancels the input still has its actions run.
- **Which mod.** Only the mod the action names (`ScreenInputAction::mod_id`, given to `new`) hears it: name your own. An action naming no installed mod is heard by none.
- **What it sees.** The client as it is now. `event.moment` says which hook queued it; read the open screen again through the host (`mod_screen`, `current_screen`), since an earlier action may have closed it.
- **Order.** Actions run in the order they were queued, across every mod that queued one on that input, each to completion.
- **Where.** The window's client only: the screen input hooks fire nowhere else. An action over `ScreenInputAction::MAX_BYTES` is dropped with a warning.
- **Failures.** A mod that panics is contained and logged, and the next action runs.
- **Compared with `queue_payload_to_server`.** That shared-host send is staged until the next client tick. An action's `send_payload_to_server` goes out now.

See the hook notes in [`screen_input_action.rs`](https://github.com/horizon-rust/horizon/blob/main/crates/horizon-mod-vocab/src/hooks/screen_input_action.rs).
