use crate::SimConfig;
use crate::state::GameState;

/// Deterministic simulation lifecycle hook dispatched to stateless mod scripts.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SimHook {
    OnTick,
    OnMoveStart { move_id: u16 },
    OnHit { defender: u8, move_id: u16, damage: i32 },
}

/// Host interface bridging `kairos-sim` deterministic frames to external stateless VMs
/// (such as `wasmi` in `kairos-mod`) without coupling `kairos-sim` to any runtime crate.
pub trait SimScriptHost {
    fn on_hook(
        &mut self,
        player: usize,
        hook: SimHook,
        state: &mut GameState,
        cfg: &SimConfig,
    );
}

/// Default zero-overhead script host used when no WASM mod scripts are attached.
#[derive(Copy, Clone, Debug, Default)]
pub struct NoopScriptHost;

impl SimScriptHost for NoopScriptHost {
    #[inline]
    fn on_hook(
        &mut self,
        _player: usize,
        _hook: SimHook,
        _state: &mut GameState,
        _cfg: &SimConfig,
    ) {
    }
}
