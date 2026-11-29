use std::collections::BTreeSet;

use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};
use kairos_sim::RawInput;
use winit::event::{ElementState, MouseButton};
use winit::keyboard::KeyCode;

use crate::settings::{ControlAction, ControlsConfig, InputBinding, RmbMode};

/// High-level shell shortcuts decoupled from simulation bitflags.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GlobalShortcut {
    Quit,
    ToggleEditor,
    ToggleTraining,
    ToggleReplay,
    ToggleOnline,
    ToggleFighterSelect,
    SaveState,
    LoadStateOrReturnTakeover,
    ToggleDummyRecord,
    ToggleDummyPlayback,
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

/// Tracks live keyboard, mouse, and `gilrs` gamepad state and maps inputs to
/// deterministic [`RawInput`] bitmasks, UI [`NavAction`]s, and global debug shortcuts.
pub struct InputRouter {
    pressed_keys: BTreeSet<KeyCode>,
    pressed_mouse: BTreeSet<MouseButton>,
    latched_keys: BTreeSet<KeyCode>,
    latched_mouse: BTreeSet<MouseButton>,
    gilrs: Option<Gilrs>,
    pad_slots: Vec<GamepadId>,
    stick_menu_dir: [i8; 2],
    nav_queue: Vec<NavAction>,
    pub lock_on_active: bool,
    pub free_cam_yaw_offset_deg: f32,
    pub cam_pitch_offset_deg: f32,
    awaiting_capture: bool,
    captured_binding: Option<InputBinding>,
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
            lock_on_active: true,
            free_cam_yaw_offset_deg: 0.0,
            cam_pitch_offset_deg: 0.0,
            awaiting_capture: false,
            captured_binding: None,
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

    pub fn take_captured_binding(&mut self) -> Option<InputBinding> {
        self.captured_binding.take()
    }

    /// Quantized camera yaw offset (`-PI..PI` approx radians) for visual `ArenaCamera` orbit.
    #[inline]
    pub fn camera_yaw_offset_rad(&self) -> f32 {
        self.free_cam_yaw_offset_deg.to_radians()
    }

    #[inline]
    pub fn camera_pitch_offset_rad(&self) -> f32 {
        self.cam_pitch_offset_deg.to_radians()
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
                    KeyCode::F3 => return Some(GlobalShortcut::ToggleReplay),
                    KeyCode::F4 => return Some(GlobalShortcut::ToggleOnline),
                    KeyCode::F5 => return Some(GlobalShortcut::SaveState),
                    KeyCode::F6 => return Some(GlobalShortcut::LoadStateOrReturnTakeover),
                    KeyCode::F7 => return Some(GlobalShortcut::ToggleDummyRecord),
                    KeyCode::F8 => return Some(GlobalShortcut::ToggleDummyPlayback),
                    KeyCode::F9 => return Some(GlobalShortcut::CycleLocale),
                    KeyCode::F10 => return Some(GlobalShortcut::ToggleFighterSelect),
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

    /// Applies raw mouse deltas to the camera orbit / look offset when cursor grab is active.
    pub fn handle_mouse_motion(
        &mut self,
        dx: f64,
        dy: f64,
        controls: &ControlsConfig,
        cursor_grabbed: bool,
    ) {
        if !cursor_grabbed {
            return;
        }
        let sens = controls.mouse_sensitivity.clamp(0.1, 3.0);
        let y_sign = if controls.invert_mouse_y { -1.0 } else { 1.0 };

        if self.lock_on_active {
            self.free_cam_yaw_offset_deg =
                (self.free_cam_yaw_offset_deg + (dx as f32) * 0.14 * sens).clamp(-45.0, 45.0);
        } else {
            self.free_cam_yaw_offset_deg =
                (self.free_cam_yaw_offset_deg + (dx as f32) * 0.18 * sens).rem_euclid(360.0);
        }
        self.cam_pitch_offset_deg =
            (self.cam_pitch_offset_deg + (dy as f32) * 0.10 * sens * y_sign).clamp(-22.0, 28.0);
    }

    fn toggle_or_recenter_lock_on(&mut self) {
        self.lock_on_active = !self.lock_on_active;
        if self.lock_on_active {
            self.free_cam_yaw_offset_deg = 0.0;
            self.cam_pitch_offset_deg = 0.0;
        }
    }

    /// Polls `gilrs` events (hot-plug connect/disconnect + menu navigation edges).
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

    /// Samples current P1 and P2 combat inputs using default controls.
    pub fn sample_inputs(&self) -> [RawInput; 2] {
        self.sample_inputs_with_controls(&ControlsConfig::default())
    }

    /// Samples P1/P2 combat inputs and clears one-tick edge latches so rapid clicks/taps
    /// shorter than a 60 Hz frame always register cleanly once.
    pub fn sample_inputs_and_consume(&mut self, controls: &ControlsConfig) -> [RawInput; 2] {
        let sampled = self.sample_inputs_with_controls(controls);
        self.latched_keys.clear();
        self.latched_mouse.clear();
        sampled
    }

    /// Samples P1 (configured KBM + mouse + P1 gamepad) and P2 (local arrows + P2 gamepad).
    pub fn sample_inputs_with_controls(&self, controls: &ControlsConfig) -> [RawInput; 2] {
        let mut p1 = self.sample_p1_kbm(controls);
        let mut p2 = self.sample_p2_keyboard();

        if let Some(ref gilrs) = self.gilrs {
            if let Some(&id) = self.pad_slots.first()
                && let Some(pad) = gilrs.connected_gamepad(id)
            {
                p1.0 |= sample_gamepad_raw(pad).0;
            }
            if let Some(&id) = self.pad_slots.get(1)
                && let Some(pad) = gilrs.connected_gamepad(id)
            {
                p2.0 |= sample_gamepad_raw(pad).0;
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

    fn sample_p1_kbm(&self, controls: &ControlsConfig) -> RawInput {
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

        // Light attack + legacy J fallback (only when J isn't bound elsewhere)
        if self.is_bound_pressed(controls, ControlAction::AttackLight)
            || (!is_key_claimed(controls, KeyCode::KeyJ) && self.is_key_active(KeyCode::KeyJ))
        {
            p1.set(RawInput::ATTACK_LIGHT, true);
        }

        // Secondary mouse action (Guard by default, or HeavyAttack when configured)
        if self.is_bound_pressed(controls, ControlAction::SecondaryMouse) {
            match controls.rmb_mode {
                RmbMode::Guard => p1.set(RawInput::GUARD, true),
                RmbMode::HeavyAttack => p1.set(RawInput::ATTACK_GUARD_BREAK, true),
            }
        }

        // Projectile skill (`F` / `Z` + legacy `U` fallback)
        if self.is_bound_pressed(controls, ControlAction::SkillProjectile)
            || self.is_bound_pressed(controls, ControlAction::SkillExtra1)
            || (!is_key_claimed(controls, KeyCode::KeyU) && self.is_key_active(KeyCode::KeyU))
        {
            p1.set(RawInput::ATTACK_PROJECTILE, true);
        }

        // Guard-break skill (`X` / `V` + legacy `H` fallback)
        if self.is_bound_pressed(controls, ControlAction::SkillGuardBreak)
            || self.is_bound_pressed(controls, ControlAction::SkillExtra2)
            || (!is_key_claimed(controls, KeyCode::KeyH) && self.is_key_active(KeyCode::KeyH))
        {
            p1.set(RawInput::ATTACK_GUARD_BREAK, true);
        }

        // Dodge / Substitution skill (`C` + legacy `O` fallback)
        if self.is_bound_pressed(controls, ControlAction::SkillDodge)
            || (!is_key_claimed(controls, KeyCode::KeyO) && self.is_key_active(KeyCode::KeyO))
        {
            p1.set(RawInput::DODGE, true);
        }

        // Legacy L fallback for Guard
        if !is_key_claimed(controls, KeyCode::KeyL) && self.is_key_active(KeyCode::KeyL) {
            p1.set(RawInput::GUARD, true);
        }

        let yaw_step = quantize_yaw_step(self.free_cam_yaw_offset_deg);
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

fn sample_gamepad_raw(pad: gilrs::Gamepad<'_>) -> RawInput {
    let mut raw = RawInput::NONE;
    let sx = pad.value(Axis::LeftStickX);
    let sy = pad.value(Axis::LeftStickY);
    if pad.is_pressed(Button::DPadUp) || sy > 0.35 {
        raw.set(RawInput::MOVE_FORWARD, true);
    }
    if pad.is_pressed(Button::DPadDown) || sy < -0.35 {
        raw.set(RawInput::MOVE_BACK, true);
    }
    if pad.is_pressed(Button::DPadLeft) || sx < -0.35 {
        raw.set(RawInput::MOVE_LEFT, true);
    }
    if pad.is_pressed(Button::DPadRight) || sx > 0.35 {
        raw.set(RawInput::MOVE_RIGHT, true);
    }
    if pad.is_pressed(Button::West) {
        raw.set(RawInput::ATTACK_LIGHT, true);
    }
    if pad.is_pressed(Button::North) {
        raw.set(RawInput::ATTACK_PROJECTILE, true);
    }
    if pad.is_pressed(Button::RightTrigger) {
        raw.set(RawInput::ATTACK_GUARD_BREAK, true);
    }
    if pad.is_pressed(Button::South) {
        raw.set(RawInput::JUMP, true);
    }
    if pad.is_pressed(Button::RightTrigger2) {
        raw.set(RawInput::DASH, true);
    }
    if pad.is_pressed(Button::LeftTrigger) || pad.is_pressed(Button::LeftTrigger2) {
        raw.set(RawInput::GUARD, true);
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
        // Menu key presses must not linger in combat pressed_keys.
        assert_eq!(router.sample_inputs(), [RawInput::NONE, RawInput::NONE]);
    }

    #[test]
    fn kbm_modern_defaults_route_mouse_buttons_skills_and_yaw_offset() {
        let mut router = InputRouter::new();
        let controls = ControlsConfig::default();

        router.handle_mouse_button(MouseButton::Left, ElementState::Pressed, &controls, true);
        router.handle_mouse_button(MouseButton::Right, ElementState::Pressed, &controls, true);
        router.handle_key_with_mode(KeyCode::KeyF, ElementState::Pressed, false, false);
        router.handle_key_with_mode(KeyCode::KeyC, ElementState::Pressed, false, false);
        router.handle_key_with_mode(KeyCode::KeyX, ElementState::Pressed, false, false);
        router.handle_mouse_motion(160.0, 0.0, &controls, true);

        let [p1, _] = router.sample_inputs_with_controls(&controls);
        assert!(p1.has(RawInput::ATTACK_LIGHT));
        assert!(p1.has(RawInput::GUARD));
        assert!(p1.has(RawInput::ATTACK_PROJECTILE));
        assert!(p1.has(RawInput::DODGE));
        assert!(p1.has(RawInput::ATTACK_GUARD_BREAK));
        assert_ne!(p1.yaw_step(), 0);
    }

    #[test]
    fn gamepad_button_mapping_and_stick_quantization_work_deterministically() {
        assert_eq!(menu_nav_from_gamepad(Button::South), Some(NavAction::Confirm));
        assert_eq!(menu_nav_from_gamepad(Button::East), Some(NavAction::Back));
        assert_eq!(menu_nav_from_gamepad(Button::DPadLeft), Some(NavAction::Left));
        assert_eq!(quantize_axis(0.2), 0);
        assert_eq!(quantize_axis(0.6), 1);
        assert_eq!(quantize_axis(-0.7), -1);
        assert_eq!(quantize_yaw_step(0.0), 0);
        assert_eq!(quantize_yaw_step(90.0), 8);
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
