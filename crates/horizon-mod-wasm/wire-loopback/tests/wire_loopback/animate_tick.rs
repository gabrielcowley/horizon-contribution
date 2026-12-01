use super::*;
use mod_api::RandomSource;
struct Puff;
#[mod_api::horizon_part]
impl mod_api::BlockPart for Puff {
    fn animate_tick(
        &self,
        _: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::AnimateTickEvent<'_>,
    ) {
        assert_eq!(event.pos, mod_api::BlockPos::new(3, 70, -2));
        // Two draws, as `GaugeBlock.animateTick` makes before it puffs.
        event.random.next_int_bound(4).unwrap();
        event.random.next_float();
    }
}
/// A wasm part's draws from the event's random come back to the game: the stream it gets is the
/// one it continues.
#[test]
fn wire_loopback_animate_tick_draws_come_back() {
    struct Client;
    impl mod_api::Host for Client {}
    mod_api::impl_host_areas!(Client);
    impl mod_api::ClientHost for Client {}
    mod_api::impl_client_host_areas!(Client);
    install_counter();
    // The platform phase this scope sets is process-wide state another test may not have installed yet.
    mod_api::__private::initialize().unwrap();
    let _phase = mod_api::__private::PhaseOwner::scope(mod_api::__private::ModPhase::World);
    let index = guest::add_handler(vec![guest::view::<dyn mod_api::BlockPart>(Arc::new(Puff))]);
    let proxy = WasmHandler {
        index,
        module: WasmMod {
            group: 0,
            subscribed: &[],
            listeners: &[],
            corrupt: false,
        },
    };
    let mut random = mod_api::LegacyRandom::new(1234);
    let mut event = mod_api::AnimateTickEvent {
        state: mod_api::BlockStateRecord::new(REGISTERED_BLOCK.get().unwrap(), 0).into(),
        pos: mod_api::BlockPos::new(3, 70, -2),
        random: &mut random,
    };
    mod_api::BlockPart::animate_tick(&proxy, &mut Client, &mut event);
    let mut expected = mod_api::LegacyRandom::new(1234);
    expected.next_int_bound(4).unwrap();
    expected.next_float();
    assert_eq!(random.next_long(), expected.next_long());
}
