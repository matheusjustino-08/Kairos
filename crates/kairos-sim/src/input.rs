use serde::{Deserialize, Serialize};

/// Number of frames retained in the fixed-size input ring-buffer.
pub const INPUT_BUFFER_CAPACITY: usize = 60;
/// Input buffer tolerance window in frames for attack button buffering.
pub const BUFFER_TOLERANCE_FRAMES: usize = 6;

/// Raw bitflags representing player inputs for a single 60Hz tick.
///
/// Sent across the network / GGRS session and cleaned via SOCD before simulation use.
#[repr(transparent)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub struct RawInput(pub u16);

impl RawInput {
    pub const NONE: Self = Self(0);
    pub const UP: u16 = 1 << 0;
    pub const DOWN: u16 = 1 << 1;
    pub const BACK: u16 = 1 << 2;
    pub const FORWARD: u16 = 1 << 3;
    pub const ATTACK_1: u16 = 1 << 4;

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

    /// Applies Simultaneous Opposing Cardinal Direction (SOCD) cleaning:
    /// opposing directions cancel to neutral (`UP + DOWN -> 0`, `BACK + FORWARD -> 0`).
    #[inline]
    pub const fn clean_socd(self) -> CleanInput {
        let mut bits = self.0;
        if (bits & Self::UP) != 0 && (bits & Self::DOWN) != 0 {
            bits &= !(Self::UP | Self::DOWN);
        }
        if (bits & Self::BACK) != 0 && (bits & Self::FORWARD) != 0 {
            bits &= !(Self::BACK | Self::FORWARD);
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
    pub const fn up(self) -> bool {
        self.has(RawInput::UP)
    }

    #[inline]
    pub const fn down(self) -> bool {
        self.has(RawInput::DOWN)
    }

    #[inline]
    pub const fn back(self) -> bool {
        self.has(RawInput::BACK)
    }

    #[inline]
    pub const fn forward(self) -> bool {
        self.has(RawInput::FORWARD)
    }

    #[inline]
    pub const fn attack_1(self) -> bool {
        self.has(RawInput::ATTACK_1)
    }
}

/// Fixed-size 60-frame ring-buffer storing SOCD-cleaned inputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputBuffer {
    frames: [CleanInput; INPUT_BUFFER_CAPACITY],
    write_pos: u8,
    len: u8,
    last_consumed_attack_frame: i32,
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
            last_consumed_attack_frame: -1,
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

    /// Returns the input pushed `age` frames ago (`0` = latest), assuming `age < self.len`.
    #[inline]
    fn at_age(&self, age: usize) -> CleanInput {
        let latest_idx = (self.write_pos as usize + INPUT_BUFFER_CAPACITY - 1) % INPUT_BUFFER_CAPACITY;
        let idx = (latest_idx + INPUT_BUFFER_CAPACITY - age) % INPUT_BUFFER_CAPACITY;
        self.frames[idx]
    }

    /// Checks the last `BUFFER_TOLERANCE_FRAMES` entries for an unconsumed `ATTACK_1`
    /// rising edge (`0 -> 1`). Consumes and returns `true` on the earliest matching edge.
    pub fn consume_buffered_attack(&mut self, current_frame: u32) -> bool {
        let count = (self.len as usize).min(BUFFER_TOLERANCE_FRAMES);
        if count == 0 {
            return false;
        }

        // Scan from oldest in tolerance window to newest so earliest press wins.
        let mut age = count;
        while age > 0 {
            age -= 1;
            let entry_frame = current_frame as i32 - age as i32;
            if entry_frame <= self.last_consumed_attack_frame {
                continue;
            }
            let curr = self.at_age(age);
            let prev = if age + 1 < self.len as usize {
                self.at_age(age + 1)
            } else {
                CleanInput::default()
            };
            if curr.attack_1() && !prev.attack_1() {
                self.last_consumed_attack_frame = entry_frame;
                return true;
            }
        }
        false
    }

    pub fn hash_into(&self, hasher: &mut blake3::Hasher) {
        hasher.update(&[self.write_pos, self.len]);
        hasher.update(&self.last_consumed_attack_frame.to_le_bytes());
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
        let raw = RawInput(RawInput::BACK | RawInput::FORWARD | RawInput::UP | RawInput::DOWN | RawInput::ATTACK_1);
        let clean = raw.clean_socd();
        assert!(!clean.back());
        assert!(!clean.forward());
        assert!(!clean.up());
        assert!(!clean.down());
        assert!(clean.attack_1());
    }

    #[test]
    fn attack_buffer_respects_6_frame_window_and_single_consume() {
        let mut buf = InputBuffer::new();
        // Frame 0: neutral
        buf.push(RawInput::NONE.clean_socd());
        // Frame 1: press attack
        buf.push(RawInput(RawInput::ATTACK_1).clean_socd());
        // Frames 2..=5: release attack
        for _ in 2..=5 {
            buf.push(RawInput::NONE.clean_socd());
        }
        // On frame 5, age of frame 1 is 4 (< 6) -> buffered press succeeds once
        assert!(buf.consume_buffered_attack(5));
        // Re-checking on same or next frame without a new press returns false
        assert!(!buf.consume_buffered_attack(5));

        buf.push(RawInput::NONE.clean_socd());
        assert!(!buf.consume_buffered_attack(6));

        // If a press happened > 6 frames ago without being consumed, it expires
        let mut expired_buf = InputBuffer::new();
        expired_buf.push(RawInput(RawInput::ATTACK_1).clean_socd()); // frame 0
        for _ in 1..=6 {
            expired_buf.push(RawInput::NONE.clean_socd());
        }
        assert!(!expired_buf.consume_buffered_attack(6));
    }
}
