use serde::{Deserialize, Serialize};

/// Number of frames retained in the fixed-size input ring-buffer.
pub const INPUT_BUFFER_CAPACITY: usize = 60;
/// Input buffer tolerance window in frames for discrete combat actions.
pub const BUFFER_TOLERANCE_FRAMES: usize = 6;

const ACTION_SLOTS: usize = 6;
const SLOT_ATTACK_LIGHT: usize = 0;
const SLOT_ATTACK_PROJECTILE: usize = 1;
const SLOT_JUMP: usize = 2;
const SLOT_DASH: usize = 3;
const SLOT_DODGE: usize = 4;
const SLOT_ATTACK_GUARD_BREAK: usize = 5;

/// Discrete attack button mapped in declarative move trigger tables.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TriggerButton {
    Light,
    Projectile,
    GuardBreak,
}

impl TriggerButton {
    #[inline]
    pub const fn raw_flag(self) -> u16 {
        match self {
            Self::Light => RawInput::ATTACK_LIGHT,
            Self::Projectile => RawInput::ATTACK_PROJECTILE,
            Self::GuardBreak => RawInput::ATTACK_GUARD_BREAK,
        }
    }

    #[inline]
    const fn buffer_slot(self) -> usize {
        match self {
            Self::Light => SLOT_ATTACK_LIGHT,
            Self::Projectile => SLOT_ATTACK_PROJECTILE,
            Self::GuardBreak => SLOT_ATTACK_GUARD_BREAK,
        }
    }
}

/// Raw bitflags representing player inputs for a single 60Hz tick in 3D Arena Fighter controls.
///
/// Sent across the network / GGRS session and cleaned via SOCD before simulation use.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub struct RawInput(pub u16);

impl RawInput {
    pub const NONE: Self = Self(0);
    pub const MOVE_FORWARD: u16 = 1 << 0;
    pub const MOVE_BACK: u16 = 1 << 1;
    pub const MOVE_LEFT: u16 = 1 << 2;
    pub const MOVE_RIGHT: u16 = 1 << 3;
    pub const ATTACK_LIGHT: u16 = 1 << 4;
    pub const ATTACK_PROJECTILE: u16 = 1 << 5;
    pub const JUMP: u16 = 1 << 6;
    pub const DASH: u16 = 1 << 7;
    pub const GUARD: u16 = 1 << 8;
    pub const DODGE: u16 = 1 << 9;
    pub const ATTACK_GUARD_BREAK: u16 = 1 << 10;

    // Semantic aliases preserved for readability across tests/tools.
    pub const UP: u16 = Self::MOVE_FORWARD;
    pub const DOWN: u16 = Self::MOVE_BACK;
    pub const FORWARD: u16 = Self::MOVE_FORWARD;
    pub const BACK: u16 = Self::MOVE_BACK;
    pub const ATTACK_1: u16 = Self::ATTACK_LIGHT;
    pub const ATTACK_HEAVY: u16 = Self::ATTACK_GUARD_BREAK;

    #[inline]
    pub const fn empty() -> Self {
        Self(0)
    }

    #[inline]
    pub const fn from_bits(bits: u16) -> Self {
        Self(bits)
    }

    #[inline]
    pub const fn has(self, flag: u16) -> bool {
        (self.0 & flag) != 0
    }

    #[inline]
    pub fn set(&mut self, flag: u16, active: bool) {
        if active {
            self.0 |= flag;
        } else {
            self.0 &= !flag;
        }
    }

    /// Applies Simultaneous Opposing Cardinal Direction (SOCD) cleaning on 360° axes:
    /// `MOVE_FORWARD + MOVE_BACK -> 0`, `MOVE_LEFT + MOVE_RIGHT -> 0`.
    #[inline]
    pub const fn clean_socd(self) -> CleanInput {
        let mut bits = self.0;
        if (bits & Self::MOVE_FORWARD) != 0 && (bits & Self::MOVE_BACK) != 0 {
            bits &= !(Self::MOVE_FORWARD | Self::MOVE_BACK);
        }
        if (bits & Self::MOVE_LEFT) != 0 && (bits & Self::MOVE_RIGHT) != 0 {
            bits &= !(Self::MOVE_LEFT | Self::MOVE_RIGHT);
        }
        CleanInput(bits)
    }
}

/// SOCD-cleaned player input for a single frame.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash)]
pub struct CleanInput(pub u16);

impl CleanInput {
    #[inline]
    pub const fn has(self, flag: u16) -> bool {
        (self.0 & flag) != 0
    }

    #[inline]
    pub const fn forward_axis(self) -> i32 {
        match (self.has(RawInput::MOVE_FORWARD), self.has(RawInput::MOVE_BACK)) {
            (true, false) => 1,
            (false, true) => -1,
            _ => 0,
        }
    }

    #[inline]
    pub const fn right_axis(self) -> i32 {
        match (self.has(RawInput::MOVE_RIGHT), self.has(RawInput::MOVE_LEFT)) {
            (true, false) => 1,
            (false, true) => -1,
            _ => 0,
        }
    }

    #[inline]
    pub const fn guard(self) -> bool {
        self.has(RawInput::GUARD)
    }
}

/// Fixed-size 60-frame ring-buffer storing SOCD-cleaned inputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputBuffer {
    frames: [CleanInput; INPUT_BUFFER_CAPACITY],
    write_pos: u8,
    len: u8,
    last_consumed: [i32; ACTION_SLOTS],
}

impl Default for InputBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl InputBuffer {
    pub const fn new() -> Self {
        Self {
            frames: [CleanInput(0); INPUT_BUFFER_CAPACITY],
            write_pos: 0,
            len: 0,
            last_consumed: [-1; ACTION_SLOTS],
        }
    }

    /// Appends the latest cleaned input into the 60-frame ring-buffer.
    pub fn push(&mut self, input: CleanInput) {
        let idx = self.write_pos as usize;
        self.frames[idx] = input;
        self.write_pos = ((idx + 1) % INPUT_BUFFER_CAPACITY) as u8;
        if (self.len as usize) < INPUT_BUFFER_CAPACITY {
            self.len += 1;
        }
    }

    /// Returns the most recently pushed input, or empty if no inputs have been pushed yet.
    pub fn latest(&self) -> CleanInput {
        if self.len == 0 {
            CleanInput::default()
        } else {
            self.at_age(0)
        }
    }

    #[inline]
    fn at_age(&self, age: usize) -> CleanInput {
        let latest_idx = (self.write_pos as usize + INPUT_BUFFER_CAPACITY - 1) % INPUT_BUFFER_CAPACITY;
        let idx = (latest_idx + INPUT_BUFFER_CAPACITY - age) % INPUT_BUFFER_CAPACITY;
        self.frames[idx]
    }

    fn find_buffered_edge_frame(&self, current_frame: u32, flag: u16, slot: usize) -> Option<i32> {
        let count = (self.len as usize).min(BUFFER_TOLERANCE_FRAMES);
        if count == 0 {
            return None;
        }

        let mut age = count;
        while age > 0 {
            age -= 1;
            let entry_frame = current_frame as i32 - age as i32;
            if entry_frame <= self.last_consumed[slot] {
                continue;
            }
            let curr = self.at_age(age);
            let prev = if age + 1 < self.len as usize {
                self.at_age(age + 1)
            } else {
                CleanInput::default()
            };
            if curr.has(flag) && !prev.has(flag) {
                return Some(entry_frame);
            }
        }
        None
    }

    fn consume_buffered_flag(&mut self, current_frame: u32, flag: u16, slot: usize) -> bool {
        if let Some(entry_frame) = self.find_buffered_edge_frame(current_frame, flag, slot) {
            self.last_consumed[slot] = entry_frame;
            true
        } else {
            false
        }
    }

    #[inline]
    pub fn has_buffered_button(&self, current_frame: u32, button: TriggerButton) -> bool {
        self.find_buffered_edge_frame(current_frame, button.raw_flag(), button.buffer_slot())
            .is_some()
    }

    #[inline]
    pub fn consume_buffered_button(&mut self, current_frame: u32, button: TriggerButton) -> bool {
        self.consume_buffered_flag(current_frame, button.raw_flag(), button.buffer_slot())
    }

    pub fn consume_buffered_attack_light(&mut self, current_frame: u32) -> bool {
        self.consume_buffered_flag(current_frame, RawInput::ATTACK_LIGHT, SLOT_ATTACK_LIGHT)
    }

    pub fn consume_buffered_projectile(&mut self, current_frame: u32) -> bool {
        self.consume_buffered_flag(
            current_frame,
            RawInput::ATTACK_PROJECTILE,
            SLOT_ATTACK_PROJECTILE,
        )
    }

    pub fn consume_buffered_guard_break(&mut self, current_frame: u32) -> bool {
        self.consume_buffered_flag(
            current_frame,
            RawInput::ATTACK_GUARD_BREAK,
            SLOT_ATTACK_GUARD_BREAK,
        )
    }

    pub fn consume_buffered_jump(&mut self, current_frame: u32) -> bool {
        self.consume_buffered_flag(current_frame, RawInput::JUMP, SLOT_JUMP)
    }

    pub fn consume_buffered_dash(&mut self, current_frame: u32) -> bool {
        self.consume_buffered_flag(current_frame, RawInput::DASH, SLOT_DASH)
    }

    pub fn consume_buffered_dodge(&mut self, current_frame: u32) -> bool {
        self.consume_buffered_flag(current_frame, RawInput::DODGE, SLOT_DODGE)
    }

    pub fn hash_into(&self, hasher: &mut blake3::Hasher) {
        hasher.update(&[self.write_pos, self.len]);
        for frame_consumed in &self.last_consumed {
            hasher.update(&frame_consumed.to_le_bytes());
        }
        for frame in &self.frames {
            hasher.update(&frame.0.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socd_cleaning_cancels_opposites_to_neutral() {
        let raw = RawInput(
            RawInput::MOVE_FORWARD
                | RawInput::MOVE_BACK
                | RawInput::MOVE_LEFT
                | RawInput::MOVE_RIGHT
                | RawInput::ATTACK_LIGHT
                | RawInput::DASH,
        );
        let clean = raw.clean_socd();
        assert_eq!(clean.forward_axis(), 0);
        assert_eq!(clean.right_axis(), 0);
        assert!(clean.has(RawInput::ATTACK_LIGHT));
        assert!(clean.has(RawInput::DASH));
    }

    #[test]
    fn buffered_actions_respect_window_and_single_consume() {
        let mut buf = InputBuffer::new();
        buf.push(RawInput::NONE.clean_socd());
        buf.push(RawInput(RawInput::ATTACK_LIGHT | RawInput::DASH).clean_socd());
        for _ in 2..=5 {
            buf.push(RawInput::NONE.clean_socd());
        }
        assert!(buf.consume_buffered_attack_light(5));
        assert!(!buf.consume_buffered_attack_light(5));
        assert!(buf.consume_buffered_dash(5));
        assert!(!buf.consume_buffered_dash(5));

        buf.push(RawInput::NONE.clean_socd());
        assert!(!buf.consume_buffered_attack_light(6));

        let mut expired = InputBuffer::new();
        expired.push(RawInput(RawInput::ATTACK_LIGHT).clean_socd());
        for _ in 1..=6 {
            expired.push(RawInput::NONE.clean_socd());
        }
        assert!(!expired.consume_buffered_attack_light(6));
    }
}
