use kairos_math::{Fix, Vec3Fix};
use kairos_sim::{CUSTOM_DATA_BYTES, GameState, SimConfig, SimHook, SimScriptHost};
use wasmi::{Caller, Config, Engine, Error as WasmiError, Linker, Module, Store, TrapCode};

use crate::ModError;

/// Hard per-hook instruction/fuel cap preventing infinite loops (DoS) in mod scripts.
pub const DEFAULT_FUEL_PER_HOOK: u64 = 50_000;
/// Base linear memory offset where the fighter's 4096-byte `custom_data` slice is mapped.
pub const CUSTOM_DATA_OFFSET: usize = 0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptFaultReason {
    OutOfFuel { limit: u64 },
    Trap(String),
    MissingMemory,
    MemoryOutOfBounds,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptFault {
    pub mod_id: String,
    pub hook: &'static str,
    pub reason: ScriptFaultReason,
}

/// Pre-compiled WebAssembly module tied to a mod identifier.
#[derive(Clone, Debug)]
pub struct CompiledScript {
    pub mod_id: String,
    module: Module,
}

#[derive(Copy, Clone, Debug)]
struct FighterReadSnapshot {
    pos: Vec3Fix,
    hp: i32,
    stamina: i32,
    guard_gauge: i32,
}

#[derive(Copy, Clone, Debug)]
enum HostCommand {
    ApplyImpulse {
        delta_vel: Vec3Fix,
    },
    SpawnProjectile {
        offset: Vec3Fix,
        speed: Fix,
        radius: Fix,
        damage: i32,
        lifetime_frames: u16,
    },
    EmitEvent {
        code: u32,
        payload: i32,
    },
}

#[derive(Debug)]
struct HostCallState {
    frame: u32,
    fighters: [FighterReadSnapshot; 2],
    commands: Vec<HostCommand>,
    next_proj_id: u32,
}

/// Stateless `wasmi` script runtime with strict fuel metering and rollback-safe `custom_data`
/// round-tripping. Zero persistent VM state is retained between frames or hooks.
pub struct WasmScriptRuntime {
    engine: Engine,
    fighter_scripts: [Option<CompiledScript>; 2],
    fuel_limit: u64,
    faults: Vec<ScriptFault>,
}

impl Default for WasmScriptRuntime {
    fn default() -> Self {
        Self::new(DEFAULT_FUEL_PER_HOOK)
    }
}

impl WasmScriptRuntime {
    pub fn new(fuel_limit: u64) -> Self {
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        Self {
            engine,
            fighter_scripts: [None, None],
            fuel_limit: fuel_limit.max(1),
            faults: Vec::new(),
        }
    }

    pub fn fuel_limit(&self) -> u64 {
        self.fuel_limit
    }

    pub fn faults(&self) -> &[ScriptFault] {
        &self.faults
    }

    pub fn clear_faults(&mut self) {
        self.faults.clear();
    }

    /// Compiles binary `.wasm` bytes using the deterministic fuel-metered `wasmi` engine.
    pub fn compile_wasm(
        &self,
        mod_id: impl Into<String>,
        bytes: &[u8],
    ) -> Result<CompiledScript, ModError> {
        let mod_id = mod_id.into();
        let module = Module::new(&self.engine, bytes).map_err(|e| {
            ModError::Validation(format!("failed to compile WASM for mod '{mod_id}': {e}"))
        })?;
        Ok(CompiledScript { mod_id, module })
    }

    /// Compiles WebAssembly Text (`.wat`) source into a [`CompiledScript`].
    pub fn compile_wat(
        &self,
        mod_id: impl Into<String>,
        wat_src: &str,
    ) -> Result<CompiledScript, ModError> {
        self.compile_wasm(mod_id, wat_src.as_bytes())
    }

    pub fn set_fighter_script(&mut self, player: usize, script: Option<CompiledScript>) {
        if let Some(slot) = self.fighter_scripts.get_mut(player) {
            *slot = script;
        }
    }

    fn execute_hook(&mut self, player: usize, hook: SimHook, state: &mut GameState) {
        let Some(script) = self.fighter_scripts.get(player).and_then(|s| s.as_ref()) else {
            return;
        };
        let hook_name = match hook {
            SimHook::OnTick => "on_tick",
            SimHook::OnMoveStart { .. } => "on_move_start",
            SimHook::OnHit { .. } => "on_hit",
        };

        // Fast-path: skip Store allocation when the script does not export this hook.
        if !script.module.exports().any(|e| e.name() == hook_name) {
            return;
        }

        let host_state = HostCallState {
            frame: state.frame,
            fighters: [
                FighterReadSnapshot {
                    pos: state.fighters[0].pos,
                    hp: state.fighters[0].hp,
                    stamina: state.fighters[0].stamina,
                    guard_gauge: state.fighters[0].guard_gauge,
                },
                FighterReadSnapshot {
                    pos: state.fighters[1].pos,
                    hp: state.fighters[1].hp,
                    stamina: state.fighters[1].stamina,
                    guard_gauge: state.fighters[1].guard_gauge,
                },
            ],
            commands: Vec::new(),
            next_proj_id: state.next_projectile_id,
        };

        let mut store = Store::new(&self.engine, host_state);
        if let Err(err) = store.set_fuel(self.fuel_limit) {
            record_fault(
                &mut self.faults,
                &script.mod_id,
                hook_name,
                ScriptFaultReason::Trap(err.to_string()),
            );
            return;
        }

        let linker = build_linker(&self.engine);
        let instance = match linker.instantiate_and_start(&mut store, &script.module) {
            Ok(inst) => inst,
            Err(err) => {
                let reason = classify_wasmi_error(&err, self.fuel_limit);
                record_fault(&mut self.faults, &script.mod_id, hook_name, reason);
                return;
            }
        };

        let Some(memory) = instance.get_memory(&store, "memory") else {
            record_fault(
                &mut self.faults,
                &script.mod_id,
                hook_name,
                ScriptFaultReason::MissingMemory,
            );
            return;
        };

        // Copy fighter custom_data slice into WASM linear memory before execution.
        if memory
            .write(&mut store, CUSTOM_DATA_OFFSET, &state.fighters[player].custom_data)
            .is_err()
        {
            record_fault(
                &mut self.faults,
                &script.mod_id,
                hook_name,
                ScriptFaultReason::MemoryOutOfBounds,
            );
            return;
        }

        let call_res = match hook {
            SimHook::OnTick => match instance.get_typed_func::<(i32, i32), ()>(&store, hook_name) {
                Ok(func) => func.call(&mut store, (player as i32, state.frame as i32)),
                Err(err) => Err(err),
            },
            SimHook::OnMoveStart { move_id } => {
                match instance.get_typed_func::<(i32, i32), ()>(&store, hook_name) {
                    Ok(func) => func.call(&mut store, (player as i32, move_id as i32)),
                    Err(err) => Err(err),
                }
            }
            SimHook::OnHit {
                defender,
                move_id,
                damage,
            } => {
                match instance
                    .get_typed_func::<(i32, i32, i32, i32), ()>(&store, hook_name)
                {
                    Ok(func) => func.call(
                        &mut store,
                        (player as i32, defender as i32, move_id as i32, damage),
                    ),
                    Err(err) => Err(err),
                }
            }
        };

        if let Err(err) = call_res {
            let reason = classify_wasmi_error(&err, self.fuel_limit);
            record_fault(&mut self.faults, &script.mod_id, hook_name, reason);
            return;
        }

        // Copy updated custom_data back into flat GameState (rollback-safe).
        let mut updated_custom = [0u8; CUSTOM_DATA_BYTES];
        if memory
            .read(&store, CUSTOM_DATA_OFFSET, &mut updated_custom)
            .is_err()
        {
            record_fault(
                &mut self.faults,
                &script.mod_id,
                hook_name,
                ScriptFaultReason::MemoryOutOfBounds,
            );
            return;
        }
        state.fighters[player].custom_data = updated_custom;

        let commands = std::mem::take(&mut store.data_mut().commands);
        for cmd in commands {
            match cmd {
                HostCommand::ApplyImpulse { delta_vel } => {
                    state.apply_fighter_impulse(player, delta_vel);
                }
                HostCommand::SpawnProjectile {
                    offset,
                    speed,
                    radius,
                    damage,
                    lifetime_frames,
                } => {
                    state.spawn_script_projectile(
                        player,
                        offset,
                        speed,
                        radius,
                        damage,
                        lifetime_frames,
                    );
                }
                HostCommand::EmitEvent { code, payload } => {
                    state.emit_mod_event(player, code, payload);
                }
            }
        }
    }
}

fn record_fault(
    faults: &mut Vec<ScriptFault>,
    mod_id: &str,
    hook: &'static str,
    reason: ScriptFaultReason,
) {
    match &reason {
        ScriptFaultReason::OutOfFuel { limit } => {
            eprintln!(
                "[kairos-mod][wasm] mod '{mod_id}' aborted in '{hook}': exceeded fuel limit ({limit})"
            );
        }
        ScriptFaultReason::Trap(msg) => {
            eprintln!("[kairos-mod][wasm] mod '{mod_id}' trapped in '{hook}': {msg}");
        }
        ScriptFaultReason::MissingMemory => {
            eprintln!(
                "[kairos-mod][wasm] mod '{mod_id}' aborted in '{hook}': missing exported 'memory'"
            );
        }
        ScriptFaultReason::MemoryOutOfBounds => {
            eprintln!(
                "[kairos-mod][wasm] mod '{mod_id}' aborted in '{hook}': memory < 4096 bytes"
            );
        }
    }
    faults.push(ScriptFault {
        mod_id: mod_id.to_owned(),
        hook,
        reason,
    });
}

impl SimScriptHost for WasmScriptRuntime {
    fn on_hook(
        &mut self,
        player: usize,
        hook: SimHook,
        state: &mut GameState,
        _cfg: &SimConfig,
    ) {
        self.execute_hook(player, hook, state);
    }
}

fn classify_wasmi_error(err: &WasmiError, limit: u64) -> ScriptFaultReason {
    if err.as_trap_code() == Some(TrapCode::OutOfFuel) {
        ScriptFaultReason::OutOfFuel { limit }
    } else {
        ScriptFaultReason::Trap(err.to_string())
    }
}

fn build_linker(engine: &Engine) -> Linker<HostCallState> {
    let mut linker = Linker::<HostCallState>::new(engine);

    let _ = linker.func_wrap(
        "env",
        "kairos_get_frame",
        |caller: Caller<'_, HostCallState>| -> i32 { caller.data().frame as i32 },
    );
    let _ = linker.func_wrap(
        "env",
        "kairos_get_pos_x",
        |caller: Caller<'_, HostCallState>, player: i32| -> i64 {
            caller
                .data()
                .fighters
                .get(player as usize)
                .map(|f| f.pos.x.to_bits())
                .unwrap_or(0)
        },
    );
    let _ = linker.func_wrap(
        "env",
        "kairos_get_pos_y",
        |caller: Caller<'_, HostCallState>, player: i32| -> i64 {
            caller
                .data()
                .fighters
                .get(player as usize)
                .map(|f| f.pos.y.to_bits())
                .unwrap_or(0)
        },
    );
    let _ = linker.func_wrap(
        "env",
        "kairos_get_pos_z",
        |caller: Caller<'_, HostCallState>, player: i32| -> i64 {
            caller
                .data()
                .fighters
                .get(player as usize)
                .map(|f| f.pos.z.to_bits())
                .unwrap_or(0)
        },
    );
    let _ = linker.func_wrap(
        "env",
        "kairos_get_hp",
        |caller: Caller<'_, HostCallState>, player: i32| -> i32 {
            caller
                .data()
                .fighters
                .get(player as usize)
                .map(|f| f.hp)
                .unwrap_or(0)
        },
    );
    let _ = linker.func_wrap(
        "env",
        "kairos_get_stamina",
        |caller: Caller<'_, HostCallState>, player: i32| -> i32 {
            caller
                .data()
                .fighters
                .get(player as usize)
                .map(|f| f.stamina)
                .unwrap_or(0)
        },
    );
    let _ = linker.func_wrap(
        "env",
        "kairos_get_guard",
        |caller: Caller<'_, HostCallState>, player: i32| -> i32 {
            caller
                .data()
                .fighters
                .get(player as usize)
                .map(|f| f.guard_gauge)
                .unwrap_or(0)
        },
    );
    let _ = linker.func_wrap(
        "env",
        "kairos_apply_impulse",
        |mut caller: Caller<'_, HostCallState>, vx_bits: i64, vy_bits: i64, vz_bits: i64| {
            let delta_vel = Vec3Fix::new(
                Fix::from_bits(vx_bits),
                Fix::from_bits(vy_bits),
                Fix::from_bits(vz_bits),
            );
            caller
                .data_mut()
                .commands
                .push(HostCommand::ApplyImpulse { delta_vel });
        },
    );
    let _ = linker.func_wrap(
        "env",
        "kairos_spawn_projectile",
        |mut caller: Caller<'_, HostCallState>,
         ox_bits: i64,
         oy_bits: i64,
         oz_bits: i64,
         speed_bits: i64,
         radius_bits: i64,
         damage: i32,
         lifetime: i32|
         -> i32 {
            let data = caller.data_mut();
            let id = data.next_proj_id;
            data.next_proj_id = data.next_proj_id.wrapping_add(1);
            data.commands.push(HostCommand::SpawnProjectile {
                offset: Vec3Fix::new(
                    Fix::from_bits(ox_bits),
                    Fix::from_bits(oy_bits),
                    Fix::from_bits(oz_bits),
                ),
                speed: Fix::from_bits(speed_bits),
                radius: Fix::from_bits(radius_bits),
                damage,
                lifetime_frames: lifetime.clamp(1, u16::MAX as i32) as u16,
            });
            id as i32
        },
    );
    let _ = linker.func_wrap(
        "env",
        "kairos_emit_event",
        |mut caller: Caller<'_, HostCallState>, code: i32, payload: i32| {
            caller.data_mut().commands.push(HostCommand::EmitEvent {
                code: code as u32,
                payload,
            });
        },
    );

    linker
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BaseModPack;
    use kairos_sim::{RawInput, SimEventKind};

    const TEST_COUNTER_WAT: &str = r#"
        (module
            (import "env" "kairos_emit_event" (func $emit (param i32 i32)))
            (import "env" "kairos_apply_impulse" (func $impulse (param i64 i64 i64)))
            (memory (export "memory") 1)
            (func (export "on_tick") (param $player i32) (param $frame i32)
                ;; Increment u32 counter stored at custom_data[0..4]
                (i32.store (i32.const 0)
                    (i32.add (i32.load (i32.const 0)) (i32.const 1)))
            )
            (func (export "on_move_start") (param $player i32) (param $move_id i32)
                (call $emit (i32.const 77) (local.get $move_id))
            )
            (func (export "on_hit") (param $player i32) (param $defender i32) (param $move_id i32) (param $dmg i32)
                ;; Apply deterministic upward hop (0.0625 = 4096 bits in I48F16)
                (call $impulse (i64.const 0) (i64.const 4096) (i64.const 0))
            )
        )
    "#;

    const INFINITE_LOOP_WAT: &str = r#"
        (module
            (memory (export "memory") 1)
            (func (export "on_tick") (param $player i32) (param $frame i32)
                (loop $inf
                    (br $inf)
                )
            )
        )
    "#;

    #[test]
    fn stateless_wasm_hooks_roundtrip_custom_data_and_emit_events() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid SimConfig");
        let mut state = GameState::new(&cfg);

        let mut rt = WasmScriptRuntime::new(DEFAULT_FUEL_PER_HOOK);
        let script = rt.compile_wat("test_mod", TEST_COUNTER_WAT).expect("valid wat");
        rt.set_fighter_script(0, Some(script));

        state.advance_frame_with_host(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE], &mut rt);
        state.advance_frame_with_host(&cfg, [RawInput::NONE, RawInput::NONE], &mut rt);

        assert!(rt.faults().is_empty());
        let counter = u32::from_le_bytes(state.fighters[0].custom_data[0..4].try_into().unwrap());
        assert_eq!(counter, 2, "on_tick must persist counter solely inside GameState.custom_data");
        assert!(
            state
                .events
                .iter()
                .any(|e| matches!(e.kind, SimEventKind::ModCustom { player: 0, code: 77, payload: 0 })),
            "on_move_start must emit ModCustom event"
        );
    }

    #[test]
    fn infinite_loop_wasm_is_halted_cleanly_by_fuel_metering_without_panic() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid SimConfig");
        let mut state = GameState::new(&cfg);
        state.fighters[0].custom_data[0] = 0xAA;
        let pre_custom = state.fighters[0].custom_data;

        let mut rt = WasmScriptRuntime::new(5_000);
        let bad_script = rt
            .compile_wat("bad_loop_mod", INFINITE_LOOP_WAT)
            .expect("valid wat");
        rt.set_fighter_script(0, Some(bad_script));

        state.advance_frame_with_host(&cfg, [RawInput::NONE, RawInput::NONE], &mut rt);

        assert_eq!(rt.faults().len(), 1);
        assert_eq!(rt.faults()[0].mod_id, "bad_loop_mod");
        assert_eq!(rt.faults()[0].hook, "on_tick");
        assert_eq!(
            rt.faults()[0].reason,
            ScriptFaultReason::OutOfFuel { limit: 5_000 }
        );
        assert_eq!(
            state.fighters[0].custom_data, pre_custom,
            "aborted script must not corrupt fighter custom_data"
        );
    }
}
