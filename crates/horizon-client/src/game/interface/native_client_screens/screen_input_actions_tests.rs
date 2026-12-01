//! Screen input actions: what a screen input hook queues runs with the client write host as soon
//! as the hook returns, in the same input event, before any tick or frame.

use super::{
    Game, Screen,
    client_screen_tests::{logged_in, sent},
};
use crate::game::{
    event_loop::EventLoopCtl,
    input_trace::InputOrigin,
    native_entity_refs::tests::{run_fresh_cases, with_client_game},
};
use mod_api::{
    ClientHost, Flow, Hooks, IPayloadContext, IPayloadHandler, ModEntry, PayloadAccepted,
    PayloadBytes, PayloadId, PayloadSendError, Registrar, ScreenInputAction,
    ScreenInputActionEvent, ScreenInputMoment, ScreenKeyPressedPreEvent,
    ScreenMouseButtonReleasedPreEvent,
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};
use winit::{
    dpi::PhysicalSize,
    event::{DeviceId, ElementState, MouseButton, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::Window,
};

const CHANNEL: &str = "screen_send:value";

struct TestLoop;
impl EventLoopCtl for TestLoop {
    fn exit(&self) {
        panic!("screen input must not close the window");
    }

    fn set_control_flow(&self, _: ControlFlow) {}
}

/// A hidden window and its renderer: the screen input hooks fire only on a window's screen. One
/// event loop per process, so each test runs as a fresh case.
fn give_a_window(game: &mut Game<'_>) -> EventLoop<()> {
    let mut builder = EventLoop::builder();
    #[cfg(target_os = "linux")]
    {
        use winit::platform::x11::EventLoopBuilderExtX11;
        builder.with_x11().with_any_thread(true);
    }
    let event_loop = builder.build().unwrap();
    #[allow(deprecated)]
    let window = Arc::new(
        event_loop
            .create_window(
                Window::default_attributes()
                    .with_visible(false)
                    .with_inner_size(PhysicalSize::new(640, 480)),
            )
            .unwrap(),
    );
    game.options.offscreen = true;
    game.renderer = Some(game.new_renderer(window.clone()).unwrap());
    game.window = Some(window);
    event_loop
}

/// Whether this is the test's parent run, which runs it again in a fresh process.
fn fresh(name: &str) -> bool {
    run_fresh_cases(
        &format!("game::native_client_screens::screen_input_actions_tests::{name}"),
        "HORIZON_SCREEN_INPUT_ACTIONS_CASE",
        &["1"],
    )
}

fn release(game: &mut Game<'_>) {
    let id = game.window.as_ref().unwrap().id();
    game.handle_window_event(
        &TestLoop,
        id,
        WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            state: ElementState::Released,
            button: MouseButton::Left,
        },
        InputOrigin::Agent,
    );
    assert!(game.error.is_none());
}

/// What the screen input action saw: the send's result and whether its screen was still open.
type Sends = Arc<Mutex<Vec<(Result<PayloadAccepted, PayloadSendError>, bool)>>>;

struct Counter(Arc<AtomicUsize>, Arc<Mutex<Vec<u8>>>);
impl IPayloadHandler for Counter {
    fn handle(
        &self,
        bytes: PayloadBytes,
        _: &mut dyn IPayloadContext,
    ) -> Result<(), mod_api::PayloadHandleError> {
        *self.1.lock().unwrap() = bytes.0;
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// `ValueSettingsScreen.saveAndClose`'s shape: on release the board sends its value and closes.
struct Board {
    received: Arc<AtomicUsize>,
    bytes: Arc<Mutex<Vec<u8>>>,
    sends: Sends,
}

#[mod_api::__subscriptions]
impl Hooks for Board {
    fn register(&self, registrar: &mut dyn Registrar, _: &mod_api::RegistrationContext) {
        registrar.payload_handlers().registrar("1").play_to_server(
            PayloadId(CHANNEL.into()),
            Arc::new(Counter(self.received.clone(), self.bytes.clone())),
        );
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some("screen_send") {
            return Flow::Continue;
        }
        event.queue(ScreenInputAction::new("screen_send", &42u8).unwrap());
        Flow::Cancel
    }

    fn screen_input_action(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ScreenInputActionEvent<'_>,
    ) {
        assert_eq!(event.moment, ScreenInputMoment::MouseButtonReleased);
        let value: u8 = event.action.decode().unwrap();
        let open = host.mod_screen() == Some("screen_send");
        let sent =
            host.send_payload_to_server(&PayloadId(CHANNEL.into()), PayloadBytes(vec![value]));
        host.mod_screen_close("screen_send");
        self.sends.lock().unwrap().push((sent, open));
    }
}

#[test]
#[ignore = "daily"]
fn a_payload_queued_on_a_release_reaches_the_server_before_the_next_client_tick() {
    if fresh("a_payload_queued_on_a_release_reaches_the_server_before_the_next_client_tick") {
        return;
    }
    let received = Arc::new(AtomicUsize::new(0));
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let sends = Sends::default();
    let mods = vec![ModEntry::new(
        "screen_send",
        Box::new(Board {
            received: received.clone(),
            bytes: bytes.clone(),
            sends: sends.clone(),
        }),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            game.settings.render_distance = 2;
            game.settings.simulation_distance = 2;
            let options = horizon_client::title::WorldOptions {
                world_type: horizon_client::save::WorldPreset::Flat,
                ..Default::default()
            };
            game.open_integrated(
                "screen_input_actions",
                Some("Screen input actions"),
                Some(1),
                true,
                Some(&options),
            )
            .unwrap();
            let deadline = Instant::now() + Duration::from_secs(180);
            while !(game.player.is_some()
                && game
                    .remote
                    .as_ref()
                    .is_some_and(|remote| remote.logged_in && remote.joined))
            {
                assert!(Instant::now() < deadline, "integrated play became ready");
                game.poll_remote().unwrap();
                std::thread::yield_now();
            }
            let _event_loop = give_a_window(game);
            game.remote.as_mut().unwrap().level_load.finish();
            game.title = None;
            game.screen = Screen::Playing;
            let host: &mut dyn ClientHost = game;
            assert!(host.mod_screen_open("screen_send"), "the board opens");

            release(game);
            // Sent and closed inside the release itself: no tick or frame ran.
            assert_eq!(
                *sends.lock().unwrap(),
                [(Ok(PayloadAccepted::Queued), true)],
                "the action ran with the board still open and the send was accepted"
            );
            assert_eq!(
                game.screen,
                Screen::Playing,
                "the board closed in the release"
            );
            // Only the network is read from here on, never the client's tick: a send held for
            // the tick's flush would never arrive.
            let deadline = Instant::now() + Duration::from_secs(30);
            while received.load(Ordering::SeqCst) == 0 {
                assert!(
                    Instant::now() < deadline,
                    "the server received the payload without a client tick"
                );
                game.poll_remote().unwrap();
                std::thread::yield_now();
            }
            assert_eq!(received.load(Ordering::SeqCst), 1);
            assert_eq!(*bytes.lock().unwrap(), [42]);
            game.leave_server(None).unwrap();
        });
    });
}

/// `AbstractSimiScreen.keyPressed`'s shape: the inventory key closes the mod's screen.
struct Closer(Arc<Mutex<Vec<(&'static str, ScreenInputMoment, u8)>>>);

#[mod_api::__subscriptions]
impl Hooks for Closer {
    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some("closer") || event.key != "key.keyboard.e" {
            return Flow::Continue;
        }
        for step in [1u8, 2] {
            event.queue(ScreenInputAction::new("closer", &step).unwrap());
        }
        Flow::Cancel
    }

    fn screen_input_action(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ScreenInputActionEvent<'_>,
    ) {
        let step: u8 = event.action.decode().unwrap();
        self.0.lock().unwrap().push(("closer", event.moment, step));
        if step == 2 {
            host.mod_screen_close("closer");
        }
    }
}

/// Another mod with the callback: it never hears the closer's actions.
struct Bystander(Arc<Mutex<Vec<(&'static str, ScreenInputMoment, u8)>>>);

#[mod_api::__subscriptions]
impl Hooks for Bystander {
    fn screen_input_action(&self, _: &mut dyn ClientHost, event: &mut ScreenInputActionEvent<'_>) {
        self.0.lock().unwrap().push(("bystander", event.moment, 0));
    }
}

#[test]
#[ignore = "daily"]
fn a_close_queued_on_a_key_press_closes_the_screen_before_the_next_frame() {
    if fresh("a_close_queued_on_a_key_press_closes_the_screen_before_the_next_frame") {
        return;
    }
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mods = vec![
        ModEntry::new("bystander", Box::new(Bystander(heard.clone()))),
        ModEntry::new("closer", Box::new(Closer(heard.clone()))),
    ]
    .into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            let _event_loop = give_a_window(game);
            let mut reader = logged_in(game);
            game.remote.as_mut().unwrap().level_load.finish();
            game.title = None;
            game.screen = Screen::Playing;
            let host: &mut dyn ClientHost = game;
            assert!(host.mod_screen_open("closer"), "the screen opens");
            assert_eq!(game.screen_view_now().map(|view| view.id), Some("mod"));

            let _ = game
                .control_command("key e tap", &std::sync::mpsc::channel().0, &TestLoop)
                .unwrap();
            assert_eq!(
                *heard.lock().unwrap(),
                [
                    ("closer", ScreenInputMoment::KeyPressed, 1),
                    ("closer", ScreenInputMoment::KeyPressed, 2),
                ],
                "the closer's actions ran in order, and only on the closer"
            );
            assert_eq!(game.screen, Screen::Playing, "closed before any frame");
            let host: &mut dyn ClientHost = game;
            assert_eq!(host.mod_screen(), None);
            // The press was cancelled, so the key never reached the game: no inventory opened.
            assert!(sent(&mut reader).is_empty(), "nothing else went out");
        });
    });
}
