use std::collections::BTreeSet;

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

/// Tracks live keyboard state and maps physical keys to deterministic [`RawInput`] bitmasks
/// and global UI shortcuts.
#[derive(Debug, Default)]
pub struct InputRouter {
    pressed_keys: BTreeSet<KeyCode>,
}

impl InputRouter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.pressed_keys.clear();
    }

    /// Processes a keyboard event, returning a [`GlobalShortcut`] if pressed or updating held keys
    /// when `egui_wants_keyboard` is false.
    pub fn handle_key(
        &mut self,
        code: KeyCode,
        state: ElementState,
        egui_wants_keyboard: bool,
    ) -> Option<GlobalShortcut> {
        match state {
            ElementState::Pressed => {
                if let Some(shortcut) = match code {
                    KeyCode::Escape => Some(GlobalShortcut::Quit),
                    KeyCode::F1 => Some(GlobalShortcut::ToggleEditor),
                    KeyCode::F2 => Some(GlobalShortcut::ToggleTraining),
                    KeyCode::F3 => Some(GlobalShortcut::ToggleReplay),
                    KeyCode::F4 => Some(GlobalShortcut::ToggleOnline),
                    KeyCode::F5 => Some(GlobalShortcut::SaveState),
                    KeyCode::F6 => Some(GlobalShortcut::LoadStateOrReturnTakeover),
                    KeyCode::F7 => Some(GlobalShortcut::ToggleDummyRecord),
                    KeyCode::F8 => Some(GlobalShortcut::ToggleDummyPlayback),
                    KeyCode::F9 | KeyCode::Tab => Some(GlobalShortcut::CycleLocale),
                    KeyCode::F10 => Some(GlobalShortcut::ToggleFighterSelect),
                    _ => None,
                } {
                    return Some(shortcut);
                }

                if !egui_wants_keyboard {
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

    /// Samples current P1 and P2 combat inputs from held keys.
    pub fn sample_inputs(&self) -> [RawInput; 2] {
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

        [p1, p2]
    }
}
