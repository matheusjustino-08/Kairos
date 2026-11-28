use std::collections::BTreeSet;

use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};
use kairos_sim::RawInput;
use winit::event::ElementState;
use winit::keyboard::KeyCode;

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

/// Tracks live keyboard + `gilrs` gamepad state and maps inputs to [`RawInput`] bitmasks,
/// UI [`NavAction`]s, and global debug shortcuts.
pub struct InputRouter {
    pressed_keys: BTreeSet<KeyCode>,
    gilrs: Option<Gilrs>,
    pad_slots: Vec<GamepadId>,
    stick_menu_dir: [i8; 2],
    nav_queue: Vec<NavAction>,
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
            gilrs,
            pad_slots,
            stick_menu_dir: [0, 0],
            nav_queue: Vec::new(),
        }
    }
}

impl std::fmt::Debug for InputRouter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InputRouter")
            .field("pressed_keys", &self.pressed_keys.len())
            .field("pad_slots", &self.pad_slots.len())
            .finish()
    }
}

impl InputRouter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.pressed_keys.clear();
        self.nav_queue.clear();
    }

    pub fn connected_gamepad_count(&self) -> usize {
        self.pad_slots.len()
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
                    self.pressed_keys.insert(code);
                }
                None
            }
            ElementState::Released => {
                self.pressed_keys.remove(&code);
                None
            }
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
                EventType::AxisChanged(axis, val, _) if menu_mode && Some(&ev.id) == self.pad_slots.first() => {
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

    /// Samples current P1 and P2 combat inputs from keyboard merged with connected gamepads.
    pub fn sample_inputs(&self) -> [RawInput; 2] {
        let mut p1 = self.sample_p1_keyboard();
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

    fn sample_p1_keyboard(&self) -> RawInput {
        let mut p1 = RawInput::NONE;
        if self.pressed_keys.contains(&KeyCode::KeyW) {
            p1.set(RawInput::MOVE_FORWARD, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyS) {
            p1.set(RawInput::MOVE_BACK, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyA) {
            p1.set(RawInput::MOVE_LEFT, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyD) {
            p1.set(RawInput::MOVE_RIGHT, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyJ) {
            p1.set(RawInput::ATTACK_LIGHT, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyU) {
            p1.set(RawInput::ATTACK_PROJECTILE, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyH) {
            p1.set(RawInput::ATTACK_GUARD_BREAK, true);
        }
        if self.pressed_keys.contains(&KeyCode::Space) {
            p1.set(RawInput::JUMP, true);
        }
        if self.pressed_keys.contains(&KeyCode::ShiftLeft) {
            p1.set(RawInput::DASH, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyL) {
            p1.set(RawInput::GUARD, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyO) {
            p1.set(RawInput::DODGE, true);
        }
        p1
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
    fn gamepad_button_mapping_and_stick_quantization_work_deterministically() {
        assert_eq!(menu_nav_from_gamepad(Button::South), Some(NavAction::Confirm));
        assert_eq!(menu_nav_from_gamepad(Button::East), Some(NavAction::Back));
        assert_eq!(menu_nav_from_gamepad(Button::DPadLeft), Some(NavAction::Left));
        assert_eq!(quantize_axis(0.2), 0);
        assert_eq!(quantize_axis(0.6), 1);
        assert_eq!(quantize_axis(-0.7), -1);
    }
}
