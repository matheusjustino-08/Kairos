use std::collections::BTreeSet;

use gilrs::ff::{BaseEffect, BaseEffectType, Effect, EffectBuilder, Repeat, Replay, Ticks};
use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};
use kairos_sim::RawInput;
use winit::event::{ElementState, MouseButton};
use winit::keyboard::KeyCode;

use crate::settings::{ControlAction, ControlsConfig, InputBinding};

/// High-level shell shortcuts decoupled from simulation bitflags.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GlobalShortcut {
    Quit,
    ToggleEditor,
    ToggleTraining,
    ToggleDebugPro,
    ToggleOnline,
    ToggleFrameStepPause,
    FrameStepOne,
    CycleSlowMo,
    SaveState,
    LoadStateOrReturnTakeover,
    ToggleFighterSelect,
    ToggleReplay,
    CycleLocale,
}

/// Deterministic UI navigation intents shared between keyboard, mouse, and gamepads.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NavAction {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    Pause,
    Secondary,
    CycleLanguage,
}

/// Live non-deterministic diagnostic snapshot of a connected gamepad for Settings calibration UI.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GamepadLiveSnapshot {
    pub connected_name: Option<String>,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub pressed_buttons: Vec<&'static str>,
}

/// Tracks live keyboard, mouse, and `gilrs` gamepad state and maps inputs to
/// deterministic [`RawInput`] bitmasks, UI [`NavAction`]s, force-feedback rumble,
/// and global shortcuts.
pub struct InputRouter {
    pressed_keys: BTreeSet<KeyCode>,
    pressed_mouse: BTreeSet<MouseButton>,
    latched_keys: BTreeSet<KeyCode>,
    latched_mouse: BTreeSet<MouseButton>,
    gilrs: Option<Gilrs>,
    pad_slots: Vec<GamepadId>,
    stick_menu_dir: [i8; 2],
    nav_queue: Vec<NavAction>,
    active_rumble: Option<Effect>,
    pub lock_on_active: bool,
    pub free_cam_yaw_offset_deg: f32,
    pub cam_pitch_offset_deg: f32,
    pub soft_yaw_offset_deg: f32,
    pub soft_pitch_offset_deg: f32,
    pub last_raw_mouse_delta: (f64, f64),
    mouse_idle_secs: f32,
    awaiting_capture: bool,
    captured_binding: Option<InputBinding>,
    awaiting_gamepad_capture: bool,
    captured_gamepad_btn: Option<String>,
}

impl Default for InputRouter {
    fn default() -> Self {
        let gilrs = Gilrs::new().ok();
        let pad_slots = gilrs
            .as_ref()
            .map(|g| g.gamepads().map(|(id, _)| id).collect())
            .unwrap_or_default();
        Self {
            pressed_keys: BTreeSet::new(),
            pressed_mouse: BTreeSet::new(),
            latched_keys: BTreeSet::new(),
            latched_mouse: BTreeSet::new(),
            gilrs,
            pad_slots,
            stick_menu_dir: [0, 0],
            nav_queue: Vec::new(),
            active_rumble: None,
            lock_on_active: true,
            free_cam_yaw_offset_deg: 0.0,
            cam_pitch_offset_deg: 18.0,
            soft_yaw_offset_deg: 0.0,
            soft_pitch_offset_deg: 0.0,
            last_raw_mouse_delta: (0.0, 0.0),
            mouse_idle_secs: 0.0,
            awaiting_capture: false,
            captured_binding: None,
            awaiting_gamepad_capture: false,
            captured_gamepad_btn: None,
        }
    }
}

impl std::fmt::Debug for InputRouter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InputRouter")
            .field("pressed_keys", &self.pressed_keys.len())
            .field("pressed_mouse", &self.pressed_mouse.len())
            .field("latched_keys", &self.latched_keys.len())
            .field("latched_mouse", &self.latched_mouse.len())
            .field("pad_slots", &self.pad_slots.len())
            .finish()
    }
}

impl InputRouter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.clear_combat();
        self.nav_queue.clear();
    }

    pub fn clear_combat(&mut self) {
        self.pressed_keys.clear();
        self.pressed_mouse.clear();
        self.latched_keys.clear();
        self.latched_mouse.clear();
    }

    pub fn connected_gamepad_count(&self) -> usize {
        self.pad_slots.len()
    }

    pub fn set_awaiting_capture(&mut self, active: bool) {
        if self.awaiting_capture != active {
            self.awaiting_capture = active;
            self.captured_binding = None;
        }
    }

    pub fn set_awaiting_gamepad_capture(&mut self, active: bool) {
        if self.awaiting_gamepad_capture != active {
            self.awaiting_gamepad_capture = active;
            self.captured_gamepad_btn = None;
        }
    }

    pub fn take_captured_binding(&mut self) -> Option<InputBinding> {
        self.captured_binding.take()
    }

    pub fn take_captured_gamepad_button(&mut self) -> Option<String> {
        self.captured_gamepad_btn.take()
    }

    /// Plays calibrated force-feedback rumble on connected FF-capable gamepads.
    /// Safely no-ops if no gamepad or force feedback driver is available.
    pub fn trigger_rumble(&mut self, strength: f32, duration_ms: u32) {
        let Some(ref mut gilrs) = self.gilrs else {
            return;
        };
        let ff_ids: Vec<GamepadId> = gilrs
            .gamepads()
            .filter_map(|(id, gp)| gp.is_ff_supported().then_some(id))
            .collect();
        if ff_ids.is_empty() {
            return;
        }
        let cl = strength.clamp(0.05, 1.0);
        let mag_strong = ((u16::MAX as f32) * cl) as u16;
        let mag_weak = ((u16::MAX as f32) * (cl * 0.65)) as u16;
        let dur = Ticks::from_ms(duration_ms.clamp(30, 800));
        if let Ok(eff) = EffectBuilder::new()
            .add_effect(BaseEffect {
                kind: BaseEffectType::Strong {
                    magnitude: mag_strong,
                },
                scheduling: Replay {
                    play_for: dur,
                    with_delay: dur,
                    ..Default::default()
                },
                envelope: Default::default(),
            })
            .add_effect(BaseEffect {
                kind: BaseEffectType::Weak {
                    magnitude: mag_weak,
                },
                scheduling: Replay {
                    play_for: dur,
                    with_delay: dur,
                    ..Default::default()
                },
                envelope: Default::default(),
            })
            .repeat(Repeat::For(dur))
            .gamepads(&ff_ids)
            .finish(gilrs)
        {
            let _ = eff.play();
            self.active_rumble = Some(eff);
        }
    }

    /// Triggers a short calibration pulse on the requested gamepad slot (falling back to all FF pads).
    pub fn test_rumble(&mut self, _slot: usize) {
        self.trigger_rumble(0.75, 220);
    }

    /// Captures non-deterministic live stick & button diagnostics for Settings calibration UI.
    pub fn gamepad_live_snapshot(&self, slot: usize) -> GamepadLiveSnapshot {
        let Some(ref gilrs) = self.gilrs else {
            return GamepadLiveSnapshot::default();
        };
        let Some(&id) = self.pad_slots.get(slot) else {
            return GamepadLiveSnapshot::default();
        };
        let Some(pad) = gilrs.connected_gamepad(id) else {
            return GamepadLiveSnapshot::default();
        };
        const CHECK_BTNS: [Button; 14] = [
            Button::South,
            Button::East,
            Button::West,
            Button::North,
            Button::LeftTrigger,
            Button::LeftTrigger2,
            Button::RightTrigger,
            Button::RightTrigger2,
            Button::LeftThumb,
            Button::RightThumb,
            Button::DPadUp,
            Button::DPadDown,
            Button::DPadLeft,
            Button::DPadRight,
        ];
        let mut pressed_buttons = Vec::new();
        for btn in CHECK_BTNS {
            if pad.is_pressed(btn)
                && let Some(label) = gamepad_button_to_name(btn)
            {
                pressed_buttons.push(label);
            }
        }
        GamepadLiveSnapshot {
            connected_name: Some(pad.name().to_owned()),
            lx: pad.value(Axis::LeftStickX),
            ly: pad.value(Axis::LeftStickY),
            rx: pad.value(Axis::RightStickX),
            ry: pad.value(Axis::RightStickY),
            pressed_buttons,
        }
    }

    /// Continuous world-space camera yaw (`0..2*PI` radians) for behind-the-shoulder look.
    #[inline]
    pub fn camera_yaw_offset_rad(&self) -> f32 {
        self.camera_yaw_deg().to_radians()
    }

    #[inline]
    pub fn camera_pitch_offset_rad(&self) -> f32 {
        self.camera_pitch_deg().to_radians()
    }

    #[inline]
    pub fn camera_yaw_deg(&self) -> f32 {
        if self.lock_on_active {
            (self.free_cam_yaw_offset_deg + self.soft_yaw_offset_deg).rem_euclid(360.0)
        } else {
            self.free_cam_yaw_offset_deg
        }
    }

    #[inline]
    pub fn camera_pitch_deg(&self) -> f32 {
        if self.lock_on_active {
            self.soft_pitch_offset_deg
        } else {
            self.cam_pitch_offset_deg
        }
    }

    /// Initializes the world camera angle cleanly behind `local_player_idx` facing the opponent.
    pub fn reset_camera_for_match(&mut self, state: &kairos_sim::GameState, local_player_idx: usize) {
        self.free_cam_yaw_offset_deg = lock_dir_yaw_deg(state, local_player_idx);
        self.cam_pitch_offset_deg = 18.0;
        self.soft_yaw_offset_deg = 0.0;
        self.soft_pitch_offset_deg = 0.0;
        self.lock_on_active = true;
        self.mouse_idle_secs = 0.0;
        self.last_raw_mouse_delta = (0.0, 0.0);
    }

    /// Returns currently held/latched `[W, A, S, D]` directional states for telemetry HUDs.
    pub fn held_wasd(&self, controls: &ControlsConfig) -> [bool; 4] {
        [
            self.is_bound_pressed(controls, ControlAction::MoveForward),
            self.is_bound_pressed(controls, ControlAction::MoveLeft),
            self.is_bound_pressed(controls, ControlAction::MoveBack),
            self.is_bound_pressed(controls, ControlAction::MoveRight),
        ]
    }

    /// Processes a keyboard event, queuing menu [`NavAction`]s when `menu_mode` is true and
    /// updating held combat keys when `egui_wants_keyboard` is false.
    pub fn handle_key(
        &mut self,
        code: KeyCode,
        state: ElementState,
        egui_wants_keyboard: bool,
    ) -> Option<GlobalShortcut> {
        self.handle_key_with_mode(code, state, egui_wants_keyboard, false)
    }

    /// Context-aware key router: in `menu_mode`, directional/confirm/back keys emit [`NavAction`]
    /// cleanly without firing combat actions or fighting `egui` focus; in match mode, `Escape`
    /// triggers [`NavAction::Pause`] instead of closing the process.
    pub fn handle_key_with_mode(
        &mut self,
        code: KeyCode,
        state: ElementState,
        egui_wants_keyboard: bool,
        menu_mode: bool,
    ) -> Option<GlobalShortcut> {
        match state {
            ElementState::Pressed => {
                if self.awaiting_capture {
                    if code == KeyCode::Escape {
                        self.awaiting_capture = false;
                        self.nav_queue.push(NavAction::Back);
                        return None;
                    }
                    if let Some(binding) = InputBinding::from_key_code(code) {
                        self.captured_binding = Some(binding);
                        self.awaiting_capture = false;
                        return None;
                    }
                }

                match code {
                    KeyCode::Escape => {
                        self.nav_queue.push(if menu_mode {
                            NavAction::Back
                        } else {
                            NavAction::Pause
                        });
                        return None;
                    }
                    KeyCode::F1 => return Some(GlobalShortcut::ToggleEditor),
                    KeyCode::F2 => return Some(GlobalShortcut::ToggleTraining),
                    KeyCode::F3 => return Some(GlobalShortcut::ToggleDebugPro),
                    KeyCode::F4 => return Some(GlobalShortcut::ToggleOnline),
                    KeyCode::F5 => return Some(GlobalShortcut::ToggleFrameStepPause),
                    KeyCode::F6 => return Some(GlobalShortcut::FrameStepOne),
                    KeyCode::F7 => return Some(GlobalShortcut::CycleSlowMo),
                    KeyCode::F8 => return Some(GlobalShortcut::SaveState),
                    KeyCode::F9 => return Some(GlobalShortcut::LoadStateOrReturnTakeover),
                    KeyCode::F10 => return Some(GlobalShortcut::ToggleFighterSelect),
                    KeyCode::F11 => return Some(GlobalShortcut::ToggleReplay),
                    KeyCode::F12 => return Some(GlobalShortcut::CycleLocale),
                    _ => {}
                }

                if menu_mode {
                    if let Some(nav) = menu_nav_from_key(code) {
                        self.nav_queue.push(nav);
                        return None;
                    }
                } else if !egui_wants_keyboard {
                    if code == KeyCode::Tab && !self.pressed_keys.contains(&code) {
                        self.toggle_or_recenter_lock_on();
                    }
                    self.pressed_keys.insert(code);
                    self.latched_keys.insert(code);
                }
                None
            }
            ElementState::Released => {
                self.pressed_keys.remove(&code);
                None
            }
        }
    }

    /// Processes a mouse button event for combat attacks, lock-on toggle/recenter, or rebinding.
    pub fn handle_mouse_button(
        &mut self,
        button: MouseButton,
        state: ElementState,
        controls: &ControlsConfig,
        in_active_combat: bool,
    ) {
        match state {
            ElementState::Pressed => {
                if self.awaiting_capture {
                    if let Some(binding) = InputBinding::from_mouse_button(button) {
                        self.captured_binding = Some(binding);
                        self.awaiting_capture = false;
                    }
                    return;
                }
                if !in_active_combat {
                    return;
                }
                if controls
                    .binding_for(ControlAction::LockOnToggle)
                    .and_then(InputBinding::as_mouse_button)
                    == Some(button)
                    && !self.pressed_mouse.contains(&button)
                {
                    self.toggle_or_recenter_lock_on();
                }
                self.pressed_mouse.insert(button);
                self.latched_mouse.insert(button);
            }
            ElementState::Released => {
                self.pressed_mouse.remove(&button);
            }
        }
    }

    pub fn handle_mouse_motion(
        &mut self,
        dx: f64,
        dy: f64,
        controls: &ControlsConfig,
        camera_active: bool,
    ) {
        if !camera_active {
            return;
        }
        self.last_raw_mouse_delta = (dx, dy);
        if dx.abs() + dy.abs() > 0.25 {
            self.mouse_idle_secs = 0.0;
        }
        let sens = controls.mouse_sensitivity.clamp(0.1, 3.0);
        let y_sign = if controls.invert_mouse_y { -1.0 } else { 1.0 };

        if self.lock_on_active {
            self.soft_yaw_offset_deg =
                (self.soft_yaw_offset_deg + (dx as f32) * 0.14 * sens).clamp(-40.0, 40.0);
            self.soft_pitch_offset_deg =
                (self.soft_pitch_offset_deg + (dy as f32) * 0.11 * sens * y_sign)
                    .clamp(-12.0, 12.0);
        } else {
            self.free_cam_yaw_offset_deg =
                (self.free_cam_yaw_offset_deg + (dx as f32) * 0.16 * sens).rem_euclid(360.0);
            self.cam_pitch_offset_deg =
                (self.cam_pitch_offset_deg + (dy as f32) * 0.13 * sens * y_sign)
                    .clamp(-20.0, 55.0);
        }
    }

    pub fn toggle_or_recenter_lock_on(&mut self) {
        if self.lock_on_active {
            self.free_cam_yaw_offset_deg = self.camera_yaw_deg();
            self.cam_pitch_offset_deg = (18.0 + self.soft_pitch_offset_deg).clamp(-20.0, 55.0);
            self.soft_yaw_offset_deg = 0.0;
            self.soft_pitch_offset_deg = 0.0;
            self.lock_on_active = false;
        } else {
            self.free_cam_yaw_offset_deg = self.camera_yaw_deg();
            self.soft_yaw_offset_deg = 0.0;
            self.soft_pitch_offset_deg = 0.0;
            self.lock_on_active = true;
            self.mouse_idle_secs = 0.0;
        }
    }

    pub fn apply_lock_on_follow(
        &mut self,
        state: &kairos_sim::GameState,
        local_player_idx: usize,
        dt_secs: f32,
    ) {
        let dt = dt_secs.clamp(1.0 / 240.0, 0.05);
        self.mouse_idle_secs = (self.mouse_idle_secs + dt).min(10.0);
        if !self.lock_on_active {
            return;
        }
        let idx = local_player_idx.min(1);
        let dx = ((state.fighters[1 - idx].pos.x - state.fighters[idx].pos.x).to_bits() as f32)
            / 65536.0;
        let dz = ((state.fighters[1 - idx].pos.z - state.fighters[idx].pos.z).to_bits() as f32)
            / 65536.0;
        let dist_m = (dx * dx + dz * dz).sqrt();

        let rate = if dist_m < 1.1 {
            0.45
        } else {
            let t = ((dist_m - 1.1) / 0.8).clamp(0.0, 1.0);
            0.45 + t * (7.5 - 0.45)
        };

        let target_deg = lock_dir_yaw_deg(state, local_player_idx);
        let mut diff = (target_deg - self.free_cam_yaw_offset_deg).rem_euclid(360.0);
        if diff > 180.0 {
            diff -= 360.0;
        }
        let alpha = (1.0 - (-rate * dt).exp()).clamp(0.0, 1.0);
        let step_deg = (diff * alpha).clamp(-12.0, 12.0);
        self.free_cam_yaw_offset_deg =
            (self.free_cam_yaw_offset_deg + step_deg).rem_euclid(360.0);

        if self.mouse_idle_secs > 1.0 {
            let decay = (1.0 - (-2.0 * dt).exp()).clamp(0.0, 1.0);
            self.soft_yaw_offset_deg += (0.0 - self.soft_yaw_offset_deg) * decay;
            self.soft_pitch_offset_deg += (0.0 - self.soft_pitch_offset_deg) * decay;
        }
    }

    /// Polls `gilrs` events (hot-plug connect/disconnect, gamepad capture, + menu navigation edges).
    pub fn poll_gamepads(&mut self, menu_mode: bool) {
        let Some(ref mut gilrs) = self.gilrs else {
            return;
        };
        while let Some(ev) = gilrs.next_event() {
            match ev.event {
                EventType::Connected => {
                    if !self.pad_slots.contains(&ev.id) {
                        self.pad_slots.push(ev.id);
                    }
                }
                EventType::Disconnected => {
                    self.pad_slots.retain(|id| *id != ev.id);
                }
                EventType::ButtonPressed(btn, _) => {
                    if self.awaiting_gamepad_capture {
                        if let Some(name) = gamepad_button_to_name(btn) {
                            self.captured_gamepad_btn = Some(name.to_owned());
                            self.awaiting_gamepad_capture = false;
                        }
                        continue;
                    }
                    if menu_mode {
                        if let Some(nav) = menu_nav_from_gamepad(btn) {
                            self.nav_queue.push(nav);
                        }
                    } else if matches!(btn, Button::Start) {
                        self.nav_queue.push(NavAction::Pause);
                    } else if matches!(btn, Button::Select) {
                        self.nav_queue.push(NavAction::CycleLanguage);
                    }
                }
                EventType::AxisChanged(axis, val, _)
                    if menu_mode && Some(&ev.id) == self.pad_slots.first() =>
                {
                    match axis {
                        Axis::LeftStickX => {
                            let dir = quantize_axis(val);
                            if dir != self.stick_menu_dir[0] {
                                self.stick_menu_dir[0] = dir;
                                if dir < 0 {
                                    self.nav_queue.push(NavAction::Left);
                                } else if dir > 0 {
                                    self.nav_queue.push(NavAction::Right);
                                }
                            }
                        }
                        Axis::LeftStickY => {
                            let dir = quantize_axis(val);
                            if dir != self.stick_menu_dir[1] {
                                self.stick_menu_dir[1] = dir;
                                if dir > 0 {
                                    self.nav_queue.push(NavAction::Up);
                                } else if dir < 0 {
                                    self.nav_queue.push(NavAction::Down);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    pub fn drain_nav_actions(&mut self) -> Vec<NavAction> {
        std::mem::take(&mut self.nav_queue)
    }

    pub fn sample_inputs(&self) -> [RawInput; 2] {
        self.sample_inputs_with_controls(&ControlsConfig::default())
    }

    pub fn sample_inputs_for_state(
        &self,
        controls: &ControlsConfig,
        state: &kairos_sim::GameState,
        local_player_idx: usize,
    ) -> [RawInput; 2] {
        let lock_deg = lock_dir_yaw_deg(state, local_player_idx);
        let rel_deg = (self.camera_yaw_deg() - lock_deg).rem_euclid(360.0);
        self.sample_inputs_with_rel_yaw(controls, rel_deg)
    }

    pub fn sample_inputs_for_state_and_consume(
        &mut self,
        controls: &ControlsConfig,
        state: &kairos_sim::GameState,
        local_player_idx: usize,
    ) -> [RawInput; 2] {
        let sampled = self.sample_inputs_for_state(controls, state, local_player_idx);
        self.latched_keys.clear();
        self.latched_mouse.clear();
        sampled
    }

    pub fn sample_inputs_and_consume(&mut self, controls: &ControlsConfig) -> [RawInput; 2] {
        let sampled = self.sample_inputs_with_controls(controls);
        self.latched_keys.clear();
        self.latched_mouse.clear();
        sampled
    }

    pub fn sample_inputs_with_controls(&self, controls: &ControlsConfig) -> [RawInput; 2] {
        self.sample_inputs_with_rel_yaw(controls, self.camera_yaw_deg())
    }

    fn sample_inputs_with_rel_yaw(
        &self,
        controls: &ControlsConfig,
        rel_yaw_deg: f32,
    ) -> [RawInput; 2] {
        let mut p1 = self.sample_p1_kbm(controls, rel_yaw_deg);
        let mut p2 = self.sample_p2_keyboard();

        if let Some(ref gilrs) = self.gilrs {
            if let Some(&id) = self.pad_slots.first()
                && let Some(pad) = gilrs.connected_gamepad(id)
            {
                p1.0 |= sample_gamepad_with_controls(pad, Some(controls)).0;
            }
            if let Some(&id) = self.pad_slots.get(1)
                && let Some(pad) = gilrs.connected_gamepad(id)
            {
                p2.0 |= sample_gamepad_with_controls(pad, None).0;
            }
        }

        [p1, p2]
    }

    #[inline]
    fn is_key_active(&self, code: KeyCode) -> bool {
        self.pressed_keys.contains(&code) || self.latched_keys.contains(&code)
    }

    #[inline]
    fn is_mouse_active(&self, btn: MouseButton) -> bool {
        self.pressed_mouse.contains(&btn) || self.latched_mouse.contains(&btn)
    }

    fn is_bound_pressed(&self, controls: &ControlsConfig, action: ControlAction) -> bool {
        let Some(binding) = controls.binding_for(action) else {
            return false;
        };
        if let Some(code) = binding.as_key_code() {
            return self.is_key_active(code);
        }
        if let Some(btn) = binding.as_mouse_button() {
            return self.is_mouse_active(btn);
        }
        false
    }

    fn sample_p1_kbm(&self, controls: &ControlsConfig, rel_yaw_deg: f32) -> RawInput {
        let mut p1 = RawInput::NONE;
        if self.is_bound_pressed(controls, ControlAction::MoveForward) {
            p1.set(RawInput::MOVE_FORWARD, true);
        }
        if self.is_bound_pressed(controls, ControlAction::MoveBack) {
            p1.set(RawInput::MOVE_BACK, true);
        }
        if self.is_bound_pressed(controls, ControlAction::MoveLeft) {
            p1.set(RawInput::MOVE_LEFT, true);
        }
        if self.is_bound_pressed(controls, ControlAction::MoveRight) {
            p1.set(RawInput::MOVE_RIGHT, true);
        }
        if self.is_bound_pressed(controls, ControlAction::Jump) {
            p1.set(RawInput::JUMP, true);
        }
        if self.is_bound_pressed(controls, ControlAction::Dash) {
            p1.set(RawInput::DASH, true);
        }

        if self.is_bound_pressed(controls, ControlAction::AttackLight)
            || (!is_key_claimed(controls, KeyCode::KeyJ) && self.is_key_active(KeyCode::KeyJ))
        {
            p1.set(RawInput::ATTACK_LIGHT, true);
        }

        if self.is_bound_pressed(controls, ControlAction::Guard)
            || (!is_key_claimed(controls, KeyCode::KeyL) && self.is_key_active(KeyCode::KeyL))
        {
            p1.set(RawInput::GUARD, true);
        }

        if self.is_bound_pressed(controls, ControlAction::SkillProjectile)
            || (!is_key_claimed(controls, KeyCode::KeyU) && self.is_key_active(KeyCode::KeyU))
        {
            p1.set(RawInput::ATTACK_PROJECTILE, true);
        }

        if self.is_bound_pressed(controls, ControlAction::SkillGuardBreak)
            || (!is_key_claimed(controls, KeyCode::KeyH) && self.is_key_active(KeyCode::KeyH))
        {
            p1.set(RawInput::ATTACK_GUARD_BREAK, true);
        }

        if self.is_bound_pressed(controls, ControlAction::KairosCancel) {
            p1.set(RawInput::KAIROS_CANCEL, true);
        }

        if self.is_bound_pressed(controls, ControlAction::Throw) {
            p1.set(RawInput::THROW, true);
        }

        let yaw_step = quantize_yaw_step(rel_yaw_deg);
        p1.with_yaw_step(yaw_step)
    }

    fn sample_p2_keyboard(&self) -> RawInput {
        let mut p2 = RawInput::NONE;
        if self.pressed_keys.contains(&KeyCode::ArrowUp) {
            p2.set(RawInput::MOVE_FORWARD, true);
        }
        if self.pressed_keys.contains(&KeyCode::ArrowDown) {
            p2.set(RawInput::MOVE_BACK, true);
        }
        if self.pressed_keys.contains(&KeyCode::ArrowLeft) {
            p2.set(RawInput::MOVE_LEFT, true);
        }
        if self.pressed_keys.contains(&KeyCode::ArrowRight) {
            p2.set(RawInput::MOVE_RIGHT, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyK) {
            p2.set(RawInput::ATTACK_LIGHT, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyI) {
            p2.set(RawInput::ATTACK_PROJECTILE, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyN) {
            p2.set(RawInput::ATTACK_GUARD_BREAK, true);
        }
        if self.pressed_keys.contains(&KeyCode::Numpad0)
            || self.pressed_keys.contains(&KeyCode::Enter)
        {
            p2.set(RawInput::JUMP, true);
        }
        if self.pressed_keys.contains(&KeyCode::ShiftRight) {
            p2.set(RawInput::DASH, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyM) {
            p2.set(RawInput::GUARD, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyP) {
            p2.set(RawInput::DODGE, true);
        }
        if self.pressed_keys.contains(&KeyCode::ControlRight) {
            p2.set(RawInput::KAIROS_CANCEL, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyY) {
            p2.set(RawInput::THROW, true);
        }
        p2
    }
}

fn is_key_claimed(controls: &ControlsConfig, key: KeyCode) -> bool {
    controls
        .bindings
        .values()
        .any(|b| b.as_key_code() == Some(key))
}

#[inline]
pub fn quantize_yaw_step(yaw_deg: f32) -> u8 {
    let wrapped = yaw_deg.rem_euclid(360.0);
    if wrapped < 5.625 || wrapped > 354.375 {
        return 0;
    }
    ((wrapped / 11.25).round() as u8) & 0x1F
}

pub fn lock_dir_yaw_deg(state: &kairos_sim::GameState, local_player_idx: usize) -> f32 {
    let idx = local_player_idx.min(1);
    let me = &state.fighters[idx];
    let opp = &state.fighters[1 - idx];
    let dx = (opp.pos.x - me.pos.x).to_bits() as f32;
    let dz = (opp.pos.z - me.pos.z).to_bits() as f32;
    if dx * dx + dz * dz > 16.0 {
        dz.atan2(dx).to_degrees().rem_euclid(360.0)
    } else {
        let fx = me.facing.x.to_bits() as f32;
        let fz = me.facing.z.to_bits() as f32;
        if fx * fx + fz * fz > 16.0 {
            fz.atan2(fx).to_degrees().rem_euclid(360.0)
        } else {
            0.0
        }
    }
}

pub fn menu_nav_from_key(code: KeyCode) -> Option<NavAction> {
    match code {
        KeyCode::KeyW | KeyCode::ArrowUp => Some(NavAction::Up),
        KeyCode::KeyS | KeyCode::ArrowDown => Some(NavAction::Down),
        KeyCode::KeyA | KeyCode::ArrowLeft => Some(NavAction::Left),
        KeyCode::KeyD | KeyCode::ArrowRight => Some(NavAction::Right),
        KeyCode::Enter | KeyCode::Space | KeyCode::KeyJ | KeyCode::KeyK => Some(NavAction::Confirm),
        KeyCode::Escape | KeyCode::Backspace | KeyCode::KeyL => Some(NavAction::Back),
        KeyCode::KeyU | KeyCode::KeyI | KeyCode::Tab => Some(NavAction::Secondary),
        _ => None,
    }
}

pub fn menu_nav_from_gamepad(btn: Button) -> Option<NavAction> {
    match btn {
        Button::DPadUp => Some(NavAction::Up),
        Button::DPadDown => Some(NavAction::Down),
        Button::DPadLeft => Some(NavAction::Left),
        Button::DPadRight => Some(NavAction::Right),
        Button::South | Button::Start => Some(NavAction::Confirm),
        Button::East => Some(NavAction::Back),
        Button::West | Button::North => Some(NavAction::Secondary),
        Button::Select => Some(NavAction::CycleLanguage),
        _ => None,
    }
}

pub fn gamepad_button_to_name(btn: Button) -> Option<&'static str> {
    Some(match btn {
        Button::South => "South",
        Button::East => "East",
        Button::West => "West",
        Button::North => "North",
        Button::LeftTrigger => "LeftTrigger",
        Button::LeftTrigger2 => "LeftTrigger2",
        Button::RightTrigger => "RightTrigger",
        Button::RightTrigger2 => "RightTrigger2",
        Button::LeftThumb => "LeftThumb",
        Button::RightThumb => "RightThumb",
        Button::DPadUp => "DPadUp",
        Button::DPadDown => "DPadDown",
        Button::DPadLeft => "DPadLeft",
        Button::DPadRight => "DPadRight",
        _ => return None,
    })
}

pub fn name_to_gamepad_button(name: &str) -> Option<Button> {
    Some(match name {
        "South" => Button::South,
        "East" => Button::East,
        "West" => Button::West,
        "North" => Button::North,
        "LeftTrigger" => Button::LeftTrigger,
        "LeftTrigger2" => Button::LeftTrigger2,
        "RightTrigger" => Button::RightTrigger,
        "RightTrigger2" => Button::RightTrigger2,
        "LeftThumb" => Button::LeftThumb,
        "RightThumb" => Button::RightThumb,
        "DPadUp" => Button::DPadUp,
        "DPadDown" => Button::DPadDown,
        "DPadLeft" => Button::DPadLeft,
        "DPadRight" => Button::DPadRight,
        _ => return None,
    })
}

#[inline]
fn quantize_axis(val: f32) -> i8 {
    if val > 0.45 {
        1
    } else if val < -0.45 {
        -1
    } else {
        0
    }
}

fn pad_action_pressed(
    pad: gilrs::Gamepad<'_>,
    controls: Option<&ControlsConfig>,
    action: ControlAction,
    fallback: Button,
) -> bool {
    let btn = controls
        .and_then(|c| c.gamepad_binding_for(action))
        .and_then(name_to_gamepad_button)
        .unwrap_or(fallback);
    pad.is_pressed(btn)
}

fn sample_gamepad_with_controls(
    pad: gilrs::Gamepad<'_>,
    controls: Option<&ControlsConfig>,
) -> RawInput {
    let mut raw = RawInput::NONE;
    let dz = controls
        .map(|c| c.gamepad_deadzone.clamp(0.05, 0.35))
        .unwrap_or(0.22);
    let sx = pad.value(Axis::LeftStickX);
    let sy = pad.value(Axis::LeftStickY);
    if pad_action_pressed(pad, controls, ControlAction::MoveForward, Button::DPadUp) || sy > dz {
        raw.set(RawInput::MOVE_FORWARD, true);
    }
    if pad_action_pressed(pad, controls, ControlAction::MoveBack, Button::DPadDown) || sy < -dz {
        raw.set(RawInput::MOVE_BACK, true);
    }
    if pad_action_pressed(pad, controls, ControlAction::MoveLeft, Button::DPadLeft) || sx < -dz {
        raw.set(RawInput::MOVE_LEFT, true);
    }
    if pad_action_pressed(pad, controls, ControlAction::MoveRight, Button::DPadRight) || sx > dz {
        raw.set(RawInput::MOVE_RIGHT, true);
    }
    if pad_action_pressed(pad, controls, ControlAction::AttackLight, Button::West) {
        raw.set(RawInput::ATTACK_LIGHT, true);
    }
    if pad_action_pressed(pad, controls, ControlAction::SkillProjectile, Button::North) {
        raw.set(RawInput::ATTACK_PROJECTILE, true);
    }
    if pad_action_pressed(pad, controls, ControlAction::SkillGuardBreak, Button::RightTrigger) {
        raw.set(RawInput::ATTACK_GUARD_BREAK, true);
    }
    if pad_action_pressed(pad, controls, ControlAction::Jump, Button::South) {
        raw.set(RawInput::JUMP, true);
    }
    if pad_action_pressed(pad, controls, ControlAction::Dash, Button::RightTrigger2) {
        raw.set(RawInput::DASH, true);
    }
    if pad_action_pressed(pad, controls, ControlAction::KairosCancel, Button::LeftTrigger) {
        raw.set(RawInput::KAIROS_CANCEL, true);
    }
    if pad_action_pressed(pad, controls, ControlAction::Guard, Button::LeftTrigger2) {
        raw.set(RawInput::GUARD, true);
    }
    if pad_action_pressed(pad, controls, ControlAction::Throw, Button::LeftThumb) {
        raw.set(RawInput::THROW, true);
    }
    if pad.is_pressed(Button::East) {
        raw.set(RawInput::DODGE, true);
    }
    raw
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_menu_mode_routes_nav_actions_without_leaking_combat_inputs() {
        let mut router = InputRouter::new();
        router.handle_key_with_mode(KeyCode::KeyW, ElementState::Pressed, false, true);
        router.handle_key_with_mode(KeyCode::KeyJ, ElementState::Pressed, false, true);
        router.handle_key_with_mode(KeyCode::Escape, ElementState::Pressed, false, true);
        assert_eq!(
            router.drain_nav_actions(),
            vec![NavAction::Up, NavAction::Confirm, NavAction::Back]
        );
        assert_eq!(router.sample_inputs(), [RawInput::NONE, RawInput::NONE]);
    }

    #[test]
    fn kbm_modern_defaults_route_mouse_buttons_skills_and_yaw_offset() {
        let mut router = InputRouter::new();
        let controls = ControlsConfig::default();

        router.handle_mouse_button(MouseButton::Left, ElementState::Pressed, &controls, true);
        router.handle_mouse_button(MouseButton::Right, ElementState::Pressed, &controls, true);
        router.handle_key_with_mode(KeyCode::KeyE, ElementState::Pressed, false, false);
        router.handle_key_with_mode(KeyCode::KeyF, ElementState::Pressed, false, false);
        router.handle_key_with_mode(KeyCode::KeyQ, ElementState::Pressed, false, false);
        router.handle_key_with_mode(KeyCode::ShiftLeft, ElementState::Pressed, false, false);
        router.handle_mouse_motion(160.0, 0.0, &controls, true);

        let [p1, _] = router.sample_inputs_with_controls(&controls);
        assert!(p1.has(RawInput::ATTACK_LIGHT));
        assert!(p1.has(RawInput::GUARD));
        assert!(p1.has(RawInput::ATTACK_PROJECTILE));
        assert!(p1.has(RawInput::DASH));
        assert!(p1.has(RawInput::ATTACK_GUARD_BREAK));
        assert!(p1.has(RawInput::KAIROS_CANCEL));
        assert!(router.lock_on_active, "soft lock-on must remain armed after mouse motion");
        assert_ne!(p1.yaw_step(), 0);
    }

    #[test]
    fn debug_pro_and_frame_step_shortcuts_map_cleanly() {
        let mut router = InputRouter::new();
        assert_eq!(
            router.handle_key_with_mode(KeyCode::F3, ElementState::Pressed, false, false),
            Some(GlobalShortcut::ToggleDebugPro)
        );
        assert_eq!(
            router.handle_key_with_mode(KeyCode::F5, ElementState::Pressed, false, false),
            Some(GlobalShortcut::ToggleFrameStepPause)
        );
        assert_eq!(
            router.handle_key_with_mode(KeyCode::F6, ElementState::Pressed, false, false),
            Some(GlobalShortcut::FrameStepOne)
        );
        assert_eq!(
            router.handle_key_with_mode(KeyCode::F7, ElementState::Pressed, false, false),
            Some(GlobalShortcut::CycleSlowMo)
        );
        assert_eq!(
            router.handle_key_with_mode(KeyCode::F8, ElementState::Pressed, false, false),
            Some(GlobalShortcut::SaveState)
        );
        assert_eq!(
            router.handle_key_with_mode(KeyCode::F9, ElementState::Pressed, false, false),
            Some(GlobalShortcut::LoadStateOrReturnTakeover)
        );
        assert_eq!(
            router.handle_key_with_mode(KeyCode::F11, ElementState::Pressed, false, false),
            Some(GlobalShortcut::ToggleReplay)
        );
        assert_eq!(
            router.handle_key_with_mode(KeyCode::F12, ElementState::Pressed, false, false),
            Some(GlobalShortcut::CycleLocale)
        );
    }

    #[test]
    fn hybrid_soft_lock_on_waits_for_mouse_idle_before_steering_yaw() {
        let pack = kairos_mod::BaseModPack::load_default().expect("mods/base");
        let cfg = pack.to_sim_config().expect("cfg");
        let mut state = kairos_sim::GameState::new(&cfg);
        state.fighters[0].pos.x = kairos_math::Fix::lit("-3.0");
        state.fighters[1].pos.x = kairos_math::Fix::lit("3.0");

        let mut router = InputRouter::new();
        let controls = ControlsConfig::default();
        router.reset_camera_for_match(&state, 0);
        assert!(router.lock_on_active);

        router.handle_mouse_motion(320.0, 0.0, &controls, true);
        let yaw_after_mouse = router.camera_yaw_deg();
        assert!(router.soft_yaw_offset_deg > 10.0 && router.soft_yaw_offset_deg <= 40.0);
        for _ in 0..40 {
            router.apply_lock_on_follow(&state, 0, 1.0 / 60.0);
        }
        assert!(
            (router.camera_yaw_deg() - yaw_after_mouse).abs() < 1e-3,
            "soft mouse offset must hold steady while mouse_idle_secs <= 1.0s"
        );

        for _ in 0..90 {
            router.apply_lock_on_follow(&state, 0, 1.0 / 60.0);
        }
        assert!(
            router.soft_yaw_offset_deg.abs() < 10.0,
            "expected soft yaw offset to decay gently after >1.0s idle, got {}",
            router.soft_yaw_offset_deg
        );
    }

    #[test]
    fn gamepad_button_mapping_and_stick_quantization_work_deterministically() {
        assert_eq!(menu_nav_from_gamepad(Button::South), Some(NavAction::Confirm));
        assert_eq!(menu_nav_from_gamepad(Button::East), Some(NavAction::Back));
        assert_eq!(menu_nav_from_gamepad(Button::DPadLeft), Some(NavAction::Left));
        assert_eq!(name_to_gamepad_button("RightTrigger2"), Some(Button::RightTrigger2));
        assert_eq!(gamepad_button_to_name(Button::West), Some("West"));
        assert_eq!(quantize_axis(0.2), 0);
        assert_eq!(quantize_axis(0.6), 1);
        assert_eq!(quantize_axis(-0.7), -1);
        assert_eq!(quantize_yaw_step(0.0), 0);
        assert_eq!(quantize_yaw_step(90.0), 8);

        let mut router = InputRouter::new();
        router.trigger_rumble(0.8, 120);
    }

    #[test]
    fn rapid_press_and_release_before_tick_is_latched_for_one_frame() {
        let mut router = InputRouter::new();
        let controls = ControlsConfig::default();
        router.handle_mouse_button(MouseButton::Left, ElementState::Pressed, &controls, true);
        router.handle_mouse_button(MouseButton::Left, ElementState::Released, &controls, true);
        router.handle_key_with_mode(KeyCode::Space, ElementState::Pressed, false, false);
        router.handle_key_with_mode(KeyCode::Space, ElementState::Released, false, false);

        let [first_tick, _] = router.sample_inputs_and_consume(&controls);
        assert!(first_tick.has(RawInput::ATTACK_LIGHT));
        assert!(first_tick.has(RawInput::JUMP));

        let [second_tick, _] = router.sample_inputs_and_consume(&controls);
        assert!(!second_tick.has(RawInput::ATTACK_LIGHT));
        assert!(!second_tick.has(RawInput::JUMP));
    }
}
