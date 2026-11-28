use kairos_math::Fix;
use kairos_sim::{Fighter, FighterState, GameState, RawInput, SimConfig};

use crate::i18n::{I18n, Locale};

pub const DUMMY_SLOT_COUNT: usize = 5;
pub const MAX_DUMMY_RECORD_FRAMES: usize = 600;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum DummyMode {
    #[default]
    Manual,
    Recording {
        slot: usize,
    },
    PlaybackSingle {
        slot: usize,
        cursor: usize,
    },
    PlaybackRandom {
        active_slot: usize,
        cursor: usize,
    },
}

/// Deterministic SplitMix64 generator used purely for Training Dummy slot randomization
/// outside `kairos-sim`.
#[derive(Copy, Clone, Debug)]
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn pick_index(&mut self, len: usize) -> usize {
        debug_assert!(len > 0);
        (self.next_u64() as usize) % len
    }
}

/// Training Mode state: 1-button Save/Load State (`F5`/`F6`), real-time Frame Data HUD,
/// and 5-slot Recordable P2 Dummy (`F7`/`F8`).
#[derive(Debug)]
pub struct TrainingState {
    pub open: bool,
    pub show_frame_data: bool,
    pub saved_state: Option<GameState>,
    pub slots: [Vec<RawInput>; DUMMY_SLOT_COUNT],
    pub selected_slot: usize,
    pub loop_playback: bool,
    pub mode: DummyMode,
    rng: SplitMix64,
    pub last_frame_advantage_p1: i32,
    pub status_msg: Option<String>,
}

impl Default for TrainingState {
    fn default() -> Self {
        Self::new()
    }
}

impl TrainingState {
    pub fn new() -> Self {
        Self {
            open: false,
            show_frame_data: true,
            saved_state: None,
            slots: std::array::from_fn(|_| Vec::new()),
            selected_slot: 0,
            loop_playback: true,
            mode: DummyMode::Manual,
            rng: SplitMix64(0x9E37_79B9_7F4A_7C15),
            last_frame_advantage_p1: 0,
            status_msg: None,
        }
    }

    pub fn save_state(&mut self, state: &GameState, locale: Locale, i18n: &I18n) {
        self.saved_state = Some(state.clone());
        self.status_msg = Some(i18n.format(
            locale,
            "training.state_saved",
            &[("frame", &state.frame.to_string())],
        ));
    }

    pub fn load_state(&mut self, locale: Locale, i18n: &I18n) -> Option<GameState> {
        let Some(ref saved) = self.saved_state else {
            self.status_msg = Some(i18n.get(locale, "training.no_saved_state").to_owned());
            return None;
        };
        let cloned = saved.clone();
        self.status_msg = Some(i18n.format(
            locale,
            "training.state_loaded",
            &[("frame", &cloned.frame.to_string())],
        ));
        Some(cloned)
    }

    /// Remaining busy frames for `fighter` in its current attack or stun state.
    pub fn remaining_action_frames(fighter: &Fighter, cfg: &SimConfig) -> i32 {
        match fighter.state {
            FighterState::Attack {
                move_id, elapsed, ..
            } => cfg
                .moves
                .get(move_id as usize)
                .map(|m| m.total_frames().saturating_sub(elapsed) as i32)
                .unwrap_or(0),
            FighterState::Hitstun { remaining } | FighterState::Blockstun { remaining } => {
                remaining as i32
            }
            FighterState::Idle | FighterState::Walk { .. } | FighterState::Sidestep { .. } => 0,
        }
    }

    /// Updates `last_frame_advantage_p1` whenever both fighters are simultaneously
    /// recovering from a hit/block exchange outside hitstop.
    pub fn observe_frame(&mut self, state: &GameState, cfg: &SimConfig) {
        if state.hitstop_remaining > 0 {
            return;
        }
        let rem0 = Self::remaining_action_frames(&state.fighters[0], cfg);
        let rem1 = Self::remaining_action_frames(&state.fighters[1], cfg);
        if rem0 > 0 && rem1 > 0 {
            self.last_frame_advantage_p1 = rem1 - rem0;
        }
    }

    pub fn toggle_record(&mut self) {
        let slot = self.selected_slot.min(DUMMY_SLOT_COUNT - 1);
        match self.mode {
            DummyMode::Recording { .. } => {
                self.mode = DummyMode::Manual;
            }
            _ => {
                self.slots[slot].clear();
                self.mode = DummyMode::Recording { slot };
            }
        }
    }

    pub fn toggle_playback(&mut self) {
        let slot = self.selected_slot.min(DUMMY_SLOT_COUNT - 1);
        match self.mode {
            DummyMode::PlaybackSingle { .. } | DummyMode::PlaybackRandom { .. } => {
                self.mode = DummyMode::Manual;
            }
            _ => {
                if !self.slots[slot].is_empty() {
                    self.mode = DummyMode::PlaybackSingle { slot, cursor: 0 };
                }
            }
        }
    }

    pub fn start_random_playback(&mut self) {
        if let Some(first_slot) = self.pick_non_empty_slot() {
            self.mode = DummyMode::PlaybackRandom {
                active_slot: first_slot,
                cursor: 0,
            };
        }
    }

    pub fn stop_dummy(&mut self) {
        self.mode = DummyMode::Manual;
    }

    fn pick_non_empty_slot(&mut self) -> Option<usize> {
        let non_empty: Vec<usize> = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(idx, rec)| (!rec.is_empty()).then_some(idx))
            .collect();
        if non_empty.is_empty() {
            None
        } else {
            let pick = self.rng.pick_index(non_empty.len());
            Some(non_empty[pick])
        }
    }

    /// Resolves P2's input for the upcoming 60Hz tick depending on the active Dummy mode.
    pub fn resolve_p2_input(&mut self, manual_p2: RawInput) -> RawInput {
        match self.mode {
            DummyMode::Manual => manual_p2,
            DummyMode::Recording { slot } => {
                let buf = &mut self.slots[slot];
                if buf.len() < MAX_DUMMY_RECORD_FRAMES {
                    buf.push(manual_p2);
                } else {
                    self.mode = DummyMode::Manual;
                }
                manual_p2
            }
            DummyMode::PlaybackSingle { slot, cursor } => {
                let len = self.slots[slot].len();
                if len == 0 {
                    self.mode = DummyMode::Manual;
                    return RawInput::NONE;
                }
                let out = self.slots[slot][cursor];
                let next_cursor = cursor + 1;
                if next_cursor >= len {
                    if self.loop_playback {
                        self.mode = DummyMode::PlaybackSingle { slot, cursor: 0 };
                    } else {
                        self.mode = DummyMode::Manual;
                    }
                } else {
                    self.mode = DummyMode::PlaybackSingle {
                        slot,
                        cursor: next_cursor,
                    };
                }
                out
            }
            DummyMode::PlaybackRandom {
                active_slot,
                cursor,
            } => {
                let len = self.slots[active_slot].len();
                if len == 0 {
                    if let Some(next_slot) = self.pick_non_empty_slot() {
                        self.mode = DummyMode::PlaybackRandom {
                            active_slot: next_slot,
                            cursor: 0,
                        };
                    } else {
                        self.mode = DummyMode::Manual;
                    }
                    return RawInput::NONE;
                }
                let out = self.slots[active_slot][cursor];
                let next_cursor = cursor + 1;
                if next_cursor >= len {
                    if self.loop_playback {
                        if let Some(next_slot) = self.pick_non_empty_slot() {
                            self.mode = DummyMode::PlaybackRandom {
                                active_slot: next_slot,
                                cursor: 0,
                            };
                        } else {
                            self.mode = DummyMode::Manual;
                        }
                    } else {
                        self.mode = DummyMode::Manual;
                    }
                } else {
                    self.mode = DummyMode::PlaybackRandom {
                        active_slot,
                        cursor: next_cursor,
                    };
                }
                out
            }
        }
    }

    /// Converts screen/directional input to character-relative P2 playback when dummy is playing.
    pub fn p2_facing_right(fighter: &Fighter) -> bool {
        fighter.facing.x >= Fix::ZERO
    }

    /// Renders both the live Frame Data HUD (when enabled) and Training Menu (`F2`).
    /// Returns `Some(true)` if Save State clicked, `Some(false)` if Load State clicked.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        state: &GameState,
        cfg: &SimConfig,
    ) -> TrainingUiAction {
        let mut action = TrainingUiAction::None;

        if self.show_frame_data {
            let hud_title = i18n.get(locale, "training.frame_data_title").to_owned();
            egui::Window::new(hud_title)
                .default_pos([16.0, 16.0])
                .resizable(false)
                .show(ctx, |ui| {
                    let p1 = &state.fighters[0];
                    let p2 = &state.fighters[1];

                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{} {}: {}",
                            i18n.get(locale, "training.p1_label"),
                            i18n.get(locale, "training.hp_label"),
                            p1.hp
                        ));
                        ui.separator();
                        ui.label(format!(
                            "{} {}: {}",
                            i18n.get(locale, "training.p2_label"),
                            i18n.get(locale, "training.hp_label"),
                            p2.hp
                        ));
                    });

                    let p1_state_str = format_fighter_state(p1.state, locale, i18n);
                    let p2_state_str = format_fighter_state(p2.state, locale, i18n);
                    ui.label(format!(
                        "{} {}: {}",
                        i18n.get(locale, "training.p1_label"),
                        i18n.get(locale, "training.state_label"),
                        p1_state_str
                    ));
                    ui.label(format!(
                        "{} {}: {}",
                        i18n.get(locale, "training.p2_label"),
                        i18n.get(locale, "training.state_label"),
                        p2_state_str
                    ));

                    ui.horizontal(|ui| {
                        ui.label(i18n.get(locale, "training.advantage_label"));
                        let adv = self.last_frame_advantage_p1;
                        let color = if adv > 0 {
                            egui::Color32::from_rgb(90, 220, 120)
                        } else if adv < 0 {
                            egui::Color32::from_rgb(240, 100, 100)
                        } else {
                            egui::Color32::LIGHT_GRAY
                        };
                        ui.colored_label(color, format!("{adv:+}"));
                    });

                    let mv = &cfg.moves[0];
                    ui.label(i18n.format(
                        locale,
                        "training.move_startup_active_rec",
                        &[
                            ("s", &mv.startup_frames.to_string()),
                            ("a", &mv.active_frames.to_string()),
                            ("r", &mv.recovery_frames.to_string()),
                        ],
                    ));
                });
        }

        if !self.open {
            return action;
        }

        let menu_title = i18n.get(locale, "training.title").to_owned();
        egui::Window::new(menu_title)
            .default_width(330.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(i18n.get(locale, "training.save_state")).clicked() {
                        action = TrainingUiAction::SaveState;
                    }
                    if ui.button(i18n.get(locale, "training.load_state")).clicked() {
                        action = TrainingUiAction::LoadState;
                    }
                });

                ui.checkbox(
                    &mut self.show_frame_data,
                    i18n.get(locale, "training.frame_data_overlay"),
                );

                ui.separator();
                ui.label(i18n.get(locale, "training.dummy_section"));

                for idx in 0..DUMMY_SLOT_COUNT {
                    let count = self.slots[idx].len();
                    let slot_label = i18n.format(
                        locale,
                        "training.dummy_slot",
                        &[("slot", &(idx + 1).to_string())],
                    );
                    let count_label = if count == 0 {
                        i18n.get(locale, "training.dummy_empty").to_owned()
                    } else {
                        i18n.format(
                            locale,
                            "training.dummy_frames",
                            &[("count", &count.to_string())],
                        )
                    };
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut self.selected_slot,
                            idx,
                            format!("{slot_label} ({count_label})"),
                        );
                    });
                }

                ui.horizontal(|ui| {
                    if ui.button(i18n.get(locale, "training.record_dummy")).clicked() {
                        self.toggle_record();
                    }
                    if ui.button(i18n.get(locale, "training.playback_dummy")).clicked() {
                        self.toggle_playback();
                    }
                    if ui.button(i18n.get(locale, "training.dummy_random_btn")).clicked() {
                        self.start_random_playback();
                    }
                    if ui.button(i18n.get(locale, "training.dummy_stop")).clicked() {
                        self.stop_dummy();
                    }
                });

                ui.checkbox(
                    &mut self.loop_playback,
                    i18n.get(locale, "training.dummy_loop"),
                );

                let mode_text = match self.mode {
                    DummyMode::Manual => i18n.get(locale, "training.dummy_mode_manual").to_owned(),
                    DummyMode::Recording { slot } => i18n.format(
                        locale,
                        "training.dummy_mode_recording",
                        &[("slot", &(slot + 1).to_string())],
                    ),
                    DummyMode::PlaybackSingle { slot, .. } => i18n.format(
                        locale,
                        "training.dummy_mode_playback",
                        &[("slot", &(slot + 1).to_string())],
                    ),
                    DummyMode::PlaybackRandom { .. } => {
                        i18n.get(locale, "training.dummy_mode_random").to_owned()
                    }
                };
                ui.label(mode_text);

                if let Some(msg) = &self.status_msg {
                    ui.separator();
                    ui.label(msg);
                }
            });

        action
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TrainingUiAction {
    None,
    SaveState,
    LoadState,
}

fn format_fighter_state(fs: FighterState, locale: Locale, i18n: &I18n) -> String {
    match fs {
        FighterState::Idle => i18n.get(locale, "training.state_idle").to_owned(),
        FighterState::Walk { .. } => i18n.get(locale, "training.state_walk").to_owned(),
        FighterState::Sidestep { .. } => i18n.get(locale, "training.state_sidestep").to_owned(),
        FighterState::Attack { elapsed, .. } => i18n.format(
            locale,
            "training.state_attack",
            &[("elapsed", &elapsed.to_string())],
        ),
        FighterState::Hitstun { remaining } => i18n.format(
            locale,
            "training.state_hitstun",
            &[("rem", &remaining.to_string())],
        ),
        FighterState::Blockstun { remaining } => i18n.format(
            locale,
            "training.state_blockstun",
            &[("rem", &remaining.to_string())],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_mod::BaseModPack;

    #[test]
    fn save_and_load_state_roundtrips_identical_blake3_hash() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid config");
        let i18n = I18n::load_default().expect("locales must load");

        let mut state = GameState::new(&cfg);
        for _ in 0..10 {
            state.advance_frame(&cfg, [RawInput(RawInput::FORWARD), RawInput::NONE]);
        }
        let saved_hash = state.blake3_hash();

        let mut training = TrainingState::new();
        training.save_state(&state, Locale::En, &i18n);

        // Mutate state significantly before loading.
        for _ in 0..20 {
            state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_1), RawInput(RawInput::BACK)]);
        }
        assert_ne!(state.blake3_hash(), saved_hash);

        let loaded = training
            .load_state(Locale::En, &i18n)
            .expect("saved state must load");
        assert_eq!(loaded.frame, 10);
        assert_eq!(loaded.blake3_hash(), saved_hash);
    }

    #[test]
    fn frame_advantage_tracks_positive_on_hit_and_negative_on_block() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid config");

        // Hit scenario: walk into range, P1 jabs, P2 stays neutral.
        let mut hit_state = GameState::new(&cfg);
        let mut hit_training = TrainingState::new();
        for _ in 0..15 {
            hit_state.advance_frame(&cfg, [RawInput(RawInput::FORWARD), RawInput(RawInput::FORWARD)]);
        }
        for f in 0..25 {
            let p1 = if f == 0 {
                RawInput(RawInput::ATTACK_1)
            } else {
                RawInput::NONE
            };
            hit_state.advance_frame(&cfg, [p1, RawInput::NONE]);
            hit_training.observe_frame(&hit_state, &cfg);
        }
        assert!(
            hit_training.last_frame_advantage_p1 > 0,
            "expected positive P1 frame advantage on jab hit, got {}",
            hit_training.last_frame_advantage_p1
        );

        // Block scenario: walk into range, P1 jabs, P2 holds Back to block.
        let mut blk_state = GameState::new(&cfg);
        let mut blk_training = TrainingState::new();
        for _ in 0..15 {
            blk_state.advance_frame(&cfg, [RawInput(RawInput::FORWARD), RawInput(RawInput::FORWARD)]);
        }
        for f in 0..25 {
            let p1 = if f == 0 {
                RawInput(RawInput::ATTACK_1)
            } else {
                RawInput::NONE
            };
            blk_state.advance_frame(&cfg, [p1, RawInput(RawInput::BACK)]);
            blk_training.observe_frame(&blk_state, &cfg);
        }
        assert!(
            blk_training.last_frame_advantage_p1 < 0,
            "expected negative P1 frame advantage on jab block, got {}",
            blk_training.last_frame_advantage_p1
        );
    }

    #[test]
    fn dummy_records_and_plays_single_and_random_slots() {
        let mut training = TrainingState::new();
        training.selected_slot = 0;
        training.toggle_record();

        let rec_a = [RawInput(RawInput::BACK), RawInput(RawInput::ATTACK_1)];
        for &inp in &rec_a {
            assert_eq!(training.resolve_p2_input(inp), inp);
        }
        training.toggle_record();
        assert_eq!(training.slots[0], rec_a);

        // Record slot 1 as well
        training.selected_slot = 1;
        training.toggle_record();
        let rec_b = [RawInput(RawInput::UP), RawInput(RawInput::DOWN)];
        for &inp in &rec_b {
            training.resolve_p2_input(inp);
        }
        training.toggle_record();
        assert_eq!(training.slots[1], rec_b);

        // Single slot loop playback on slot 0
        training.selected_slot = 0;
        training.toggle_playback();
        let played: Vec<RawInput> = (0..4)
            .map(|_| training.resolve_p2_input(RawInput::NONE))
            .collect();
        assert_eq!(played, vec![rec_a[0], rec_a[1], rec_a[0], rec_a[1]]);

        // Random playback emits valid recorded sequences from populated slots
        training.start_random_playback();
        for _ in 0..6 {
            let out = training.resolve_p2_input(RawInput::NONE);
            assert!(rec_a.contains(&out) || rec_b.contains(&out));
        }
    }
}
