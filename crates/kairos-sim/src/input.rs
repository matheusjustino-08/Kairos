use serde::{Deserialize, Serialize};

/// Number of frames retained in the fixed-size input ring-buffer.
pub const INPUT_BUFFER_CAPACITY: usize = 60;
/// Input buffer tolerance window in frames for discrete combat actions.
pub const BUFFER_TOLERANCE_FRAMES: usize = 9;

const ACTION_SLOTS: usize = 10;
const SLOT_ATTACK_LIGHT: usize = 0;
const SLOT_ATTACK_PROJECTILE: usize = 1;
const SLOT_JUMP: usize = 2;
const SLOT_DASH: usize = 3;
const SLOT_DODGE: usize = 4;
const SLOT_ATTACK_GUARD_BREAK: usize = 5;
const SLOT_KAIROS_CANCEL: usize = 6;
const SLOT_THROW: usize = 7;
const SLOT_EX_SPECIAL: usize = 8;
const SLOT_SUPER: usize = 9;

/// Discrete attack button mapped in declarative move trigger tables.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TriggerButton {
    Light,
    Projectile,
    GuardBreak,
    Throw,
    ExSpecial,
    Super,
}

impl TriggerButton {
    #[inline]
    pub const fn raw_flag(self) -> u32 {
        match self {
            Self::Light => RawInput::ATTACK_LIGHT,
            Self::Projectile => RawInput::ATTACK_PROJECTILE,
            Self::GuardBreak => RawInput::ATTACK_GUARD_BREAK,
            Self::Throw => RawInput::THROW,
            Self::ExSpecial => RawInput::EX_SPECIAL,
            Self::Super => RawInput::SUPER_ATTACK,
        }
    }

    #[inline]
    const fn buffer_slot(self) -> usize {
        match self {
            Self::Light => SLOT_ATTACK_LIGHT,
            Self::Projectile => SLOT_ATTACK_PROJECTILE,
            Self::GuardBreak => SLOT_ATTACK_GUARD_BREAK,
            Self::Throw => SLOT_THROW,
            Self::ExSpecial => SLOT_EX_SPECIAL,
            Self::Super => SLOT_SUPER,
        }
    }
}

/// Raw bitflags representing player inputs for a single 60Hz tick in 3D Arena Fighter controls.
///
/// Sent across the network / GGRS session and cleaned via SOCD before simulation use.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub struct RawInput(pub u32);

impl RawInput {
    pub const NONE: Self = Self(0);
    pub const MOVE_FORWARD: u32 = 1 << 0;
    pub const MOVE_BACK: u32 = 1 << 1;
    pub const MOVE_LEFT: u32 = 1 << 2;
    pub const MOVE_RIGHT: u32 = 1 << 3;
    pub const ATTACK_LIGHT: u32 = 1 << 4;
    pub const ATTACK_PROJECTILE: u32 = 1 << 5;
    pub const JUMP: u32 = 1 << 6;
    pub const DASH: u32 = 1 << 7;
    pub const GUARD: u32 = 1 << 8;
    pub const DODGE: u32 = 1 << 9;
    pub const ATTACK_GUARD_BREAK: u32 = 1 << 10;
    pub const KAIROS_CANCEL: u32 = 1 << 11;
    pub const THROW: u32 = 1 << 12;
    pub const EX_SPECIAL: u32 = 1 << 13;
    pub const SUPER_ATTACK: u32 = 1 << 14;
    pub const YAW_STEP_SHIFT: u32 = 16;
    pub const YAW_STEP_MASK: u32 = 0b0001_1111 << 16;

    // Semantic aliases preserved for readability across tests/tools.
    pub const UP: u32 = Self::MOVE_FORWARD;
    pub const DOWN: u32 = Self::MOVE_BACK;
    pub const FORWARD: u32 = Self::MOVE_FORWARD;
    pub const BACK: u32 = Self::MOVE_BACK;
    pub const ATTACK_1: u32 = Self::ATTACK_LIGHT;
    pub const ATTACK_HEAVY: u32 = Self::ATTACK_GUARD_BREAK;

    #[inline]
    pub const fn empty() -> Self {
        Self(0)
    }

    #[inline]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Encodes a quantized camera-relative yaw step (`0..32`, `step * 11.25 deg`, `0` = lock-on).
    #[inline]
    pub const fn with_yaw_step(self, step: u8) -> Self {
        let cleared = self.0 & !Self::YAW_STEP_MASK;
        Self(cleared | (((step as u32) & 0x1F) << Self::YAW_STEP_SHIFT))
    }

    #[inline]
    pub const fn yaw_step(self) -> u8 {
        ((self.0 & Self::YAW_STEP_MASK) >> Self::YAW_STEP_SHIFT) as u8
    }

    #[inline]
    pub const fn has(self, flag: u32) -> bool {
        (self.0 & flag) != 0
    }

    #[inline]
    pub fn set(&mut self, flag: u32, active: bool) {
        if active {
            self.0 |= flag;
        } else {
            self.0 &= !flag;
        }
    }

    /// Applies Simultaneous Opposing Cardinal Direction (SOCD) cleaning on 360° axes:
    /// `MOVE_FORWARD + MOVE_BACK -> 0`, `MOVE_LEFT + MOVE_RIGHT -> 0`,
    /// and deterministically synthesizes 2-button combat chords (`LMB+RMB -> THROW`,
    /// `Shift+E` / `E+F -> EX_SPECIAL`, `E+Q -> SUPER_ATTACK`).
    #[inline]
    pub const fn clean_socd(self) -> CleanInput {
        let mut bits = self.0;
        if (bits & Self::MOVE_FORWARD) != 0 && (bits & Self::MOVE_BACK) != 0 {
            bits &= !(Self::MOVE_FORWARD | Self::MOVE_BACK);
        }
        if (bits & Self::MOVE_LEFT) != 0 && (bits & Self::MOVE_RIGHT) != 0 {
            bits &= !(Self::MOVE_LEFT | Self::MOVE_RIGHT);
        }
        if (bits & Self::ATTACK_LIGHT) != 0 && (bits & Self::GUARD) != 0 {
            bits |= Self::THROW;
            bits &= !(Self::GUARD | Self::ATTACK_LIGHT);
        }
        if ((bits & Self::DASH) != 0 && (bits & Self::ATTACK_PROJECTILE) != 0)
            || ((bits & Self::ATTACK_PROJECTILE) != 0 && (bits & Self::ATTACK_GUARD_BREAK) != 0)
        {
            bits |= Self::EX_SPECIAL;
        }
        if (bits & Self::ATTACK_PROJECTILE) != 0 && (bits & Self::KAIROS_CANCEL) != 0 {
            bits |= Self::SUPER_ATTACK;
        }
        CleanInput(bits)
    }
}

/// SOCD-cleaned player input for a single frame.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash)]
pub struct CleanInput(pub u32);

impl CleanInput {
    #[inline]
    pub const fn has(self, flag: u32) -> bool {
        (self.0 & flag) != 0
    }

    #[inline]
    pub const fn yaw_step(self) -> u8 {
        ((self.0 & RawInput::YAW_STEP_MASK) >> RawInput::YAW_STEP_SHIFT) as u8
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
    ticks: [u32; INPUT_BUFFER_CAPACITY],
    seqs: [u32; INPUT_BUFFER_CAPACITY],
    write_pos: u8,
    len: u8,
    next_seq: u32,
    last_consumed: [u32; ACTION_SLOTS],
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
            ticks: [0; INPUT_BUFFER_CAPACITY],
            seqs: [0; INPUT_BUFFER_CAPACITY],
            write_pos: 0,
            len: 0,
            next_seq: 1,
            last_consumed: [0; ACTION_SLOTS],
        }
    }

    /// Appends the latest cleaned input assuming monotonic 1-per-frame ticks.
    pub fn push(&mut self, input: CleanInput) {
        let next_tick = if self.len == 0 {
            0
        } else {
            let latest_idx =
                (self.write_pos as usize + INPUT_BUFFER_CAPACITY - 1) % INPUT_BUFFER_CAPACITY;
            self.ticks[latest_idx].wrapping_add(1)
        };
        self.push_at_tick(input, next_tick);
    }

    /// Appends the latest cleaned input tagged with `active_tick` (which pauses during hitstop).
    pub fn push_at_tick(&mut self, input: CleanInput, active_tick: u32) {
        let idx = self.write_pos as usize;
        self.frames[idx] = input;
        self.ticks[idx] = active_tick;
        self.seqs[idx] = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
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
    fn idx_at_age(&self, age: usize) -> usize {
        let latest_idx = (self.write_pos as usize + INPUT_BUFFER_CAPACITY - 1) % INPUT_BUFFER_CAPACITY;
        (latest_idx + INPUT_BUFFER_CAPACITY - age) % INPUT_BUFFER_CAPACITY
    }

    #[inline]
    fn at_age(&self, age: usize) -> CleanInput {
        self.frames[self.idx_at_age(age)]
    }

    fn find_buffered_edge_seq(&self, current_active_tick: u32, flag: u32, slot: usize) -> Option<u32> {
        let count = self.len as usize;
        if count == 0 {
            return None;
        }

        // Scan backwards across ring entries within BUFFER_TOLERANCE_FRAMES active ticks
        // so inputs pressed during hitstop freeze frames never expire before hitstop ends.
        let mut oldest_valid = 0usize;
        for age in 0..count {
            let idx = self.idx_at_age(age);
            if current_active_tick.saturating_sub(self.ticks[idx]) < BUFFER_TOLERANCE_FRAMES as u32
            {
                oldest_valid = age + 1;
            } else {
                break;
            }
        }

        let mut age = oldest_valid;
        while age > 0 {
            age -= 1;
            let idx = self.idx_at_age(age);
            let seq = self.seqs[idx];
            if seq <= self.last_consumed[slot] {
                continue;
            }
            let curr = self.frames[idx];
            let prev = if age + 1 < count {
                self.at_age(age + 1)
            } else {
                CleanInput::default()
            };
            if curr.has(flag) && !prev.has(flag) {
                return Some(seq);
            }
        }
        None
    }

    fn consume_buffered_flag(&mut self, current_active_tick: u32, flag: u32, slot: usize) -> bool {
        if let Some(seq) = self.find_buffered_edge_seq(current_active_tick, flag, slot) {
            self.last_consumed[slot] = seq;
            true
        } else {
            false
        }
    }

    #[inline]
    pub fn has_buffered_button(&self, current_active_tick: u32, button: TriggerButton) -> bool {
        self.find_buffered_edge_seq(
            current_active_tick,
            button.raw_flag(),
            button.buffer_slot(),
        )
        .is_some()
    }

    #[inline]
    pub fn consume_buffered_button(&mut self, current_active_tick: u32, button: TriggerButton) -> bool {
        self.consume_buffered_flag(
            current_active_tick,
            button.raw_flag(),
            button.buffer_slot(),
        )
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

    #[inline]
    pub fn has_buffered_kairos_cancel(&self, current_frame: u32) -> bool {
        self.find_buffered_edge_seq(current_frame, RawInput::KAIROS_CANCEL, SLOT_KAIROS_CANCEL)
            .is_some()
    }

    pub fn consume_buffered_kairos_cancel(&mut self, current_frame: u32) -> bool {
        self.consume_buffered_flag(current_frame, RawInput::KAIROS_CANCEL, SLOT_KAIROS_CANCEL)
    }

    #[inline]
    pub fn has_buffered_throw(&self, current_frame: u32) -> bool {
        self.find_buffered_edge_seq(current_frame, RawInput::THROW, SLOT_THROW)
            .is_some()
    }

    pub fn consume_buffered_throw(&mut self, current_frame: u32) -> bool {
        self.consume_buffered_flag(current_frame, RawInput::THROW, SLOT_THROW)
    }

    pub fn hash_into(&self, hasher: &mut blake3::Hasher) {
        hasher.update(&[self.write_pos, self.len]);
        hasher.update(&self.next_seq.to_le_bytes());
        for frame_consumed in &self.last_consumed {
            hasher.update(&frame_consumed.to_le_bytes());
        }
        for i in 0..INPUT_BUFFER_CAPACITY {
            hasher.update(&self.frames[i].0.to_le_bytes());
            hasher.update(&self.ticks[i].to_le_bytes());
            hasher.update(&self.seqs[i].to_le_bytes());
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
        for _ in 1..=9 {
            expired.push(RawInput::NONE.clean_socd());
        }
        assert!(!expired.consume_buffered_attack_light(9));
    }
}
