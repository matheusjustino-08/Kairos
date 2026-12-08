use kairos_sim::{
    FighterState, GameState, MAX_KAIROS_METER, RawInput, SimConfig, SimEvent, SimEventKind,
};

use crate::i18n::{I18n, Locale};
use crate::ui_theme::{BG_PANEL, HAIRLINE, SIGNAL_ACCENT, TEXT_MUTED, TEXT_PRIMARY};

pub const TUTORIAL_LESSON_COUNT: usize = 5;

#[derive(Clone, Debug)]
pub struct TutorialState {
    pub active: bool,
    pub lesson_idx: usize,
    pub completed: bool,
    pub move_frames: u32,
    pub light_hits: u32,
    pub blocks_count: u32,
    pub perfect_parry_done: bool,
    pub snap_step_done: bool,
    pub guard_break_done: bool,
    pub special_done: bool,
    pub kairos_cancel_done: bool,
    pub advance_delay_frames: u16,
    dummy_clock: u32,
}

impl Default for TutorialState {
    fn default() -> Self {
        Self::new()
    }
}

impl TutorialState {
    pub fn new() -> Self {
        Self {
            active: false,
            lesson_idx: 0,
            completed: false,
            move_frames: 0,
            light_hits: 0,
            blocks_count: 0,
            perfect_parry_done: false,
            snap_step_done: false,
            guard_break_done: false,
            special_done: false,
            kairos_cancel_done: false,
            advance_delay_frames: 0,
            dummy_clock: 0,
        }
    }

    pub fn start(&mut self) {
        *self = Self::new();
        self.active = true;
    }

    pub fn stop(&mut self) {
        self.active = false;
    }

    /// Generates scripted P2 dummy input appropriate for the current lesson.
    pub fn dummy_input(&mut self) -> RawInput {
        if !self.active || self.completed {
            return RawInput::NONE;
        }
        self.dummy_clock = self.dummy_clock.wrapping_add(1);
        match self.lesson_idx {
            // Lesson 1: Movement + LMB combo -> passive target
            0 => RawInput::NONE,
            // Lesson 2: Defense & Perfect Parry -> telegraphed light strikes every 75 frames
            1 => match self.dummy_clock % 75 {
                0..=18 => RawInput(RawInput::MOVE_FORWARD),
                20 => RawInput(RawInput::ATTACK_LIGHT),
                _ => RawInput::NONE,
            },
            // Lesson 3: Snap-Step -> passive target
            2 => RawInput::NONE,
            // Lesson 4: Guard Break (F) + Special (E) -> dummy guards continuously
            3 => RawInput(RawInput::GUARD),
            // Lesson 5: Kairos Cancel -> passive target
            4 => RawInput::NONE,
            _ => RawInput::NONE,
        }
    }

    /// Keeps training/tutorial meter topped up in lessons 4 & 5 so players never stall waiting for resource gain.
    pub fn prepare_state_for_lesson(&self, state: &mut GameState, cfg: &SimConfig) {
        if !self.active || self.completed {
            return;
        }
        state.fighters[0].hp = kairos_sim::effective_max_hp(cfg.fighters[0].max_hp, &state.rules);
        if self.lesson_idx >= 3 {
            state.fighters[0].kairos_meter = MAX_KAIROS_METER;
        }
        let p2_max = kairos_sim::effective_max_hp(cfg.fighters[1].max_hp, &state.rules);
        if self.lesson_idx != 3 && state.fighters[1].hp < (p2_max / 4).max(1) {
            state.fighters[1].hp = p2_max;
        }
    }

    pub fn observe_step(
        &mut self,
        p1_input: RawInput,
        state: &GameState,
        events: &[SimEvent],
    ) {
        if !self.active || self.completed {
            return;
        }

        if self.advance_delay_frames > 0 {
            self.advance_delay_frames -= 1;
            if self.advance_delay_frames == 0 {
                if self.lesson_idx + 1 >= TUTORIAL_LESSON_COUNT {
                    self.completed = true;
                } else {
                    self.lesson_idx += 1;
                    self.dummy_clock = 0;
                }
            }
            return;
        }

        let moved_now = p1_input.0
            & (RawInput::MOVE_FORWARD
                | RawInput::MOVE_BACK
                | RawInput::MOVE_LEFT
                | RawInput::MOVE_RIGHT)
            != 0
            || matches!(state.fighters[0].state, FighterState::Run);
        if self.lesson_idx == 0 && moved_now {
            self.move_frames = self.move_frames.saturating_add(1);
        }

        if self.lesson_idx == 3
            && (p1_input.0 & RawInput::ATTACK_GUARD_BREAK != 0)
        {
            self.guard_break_done = true;
        }
        if self.lesson_idx == 3
            && (p1_input.0 & RawInput::ATTACK_PROJECTILE != 0)
        {
            self.special_done = true;
        }

        for evt in events {
            match evt.kind {
                SimEventKind::AttackHit { attacker: 0, .. } if self.lesson_idx == 0 => {
                    self.light_hits = self.light_hits.saturating_add(1);
                }
                SimEventKind::AttackBlocked { defender: 0, .. } if self.lesson_idx == 1 => {
                    self.blocks_count = self.blocks_count.saturating_add(1);
                }
                SimEventKind::PerfectParry { defender: 0, .. } if self.lesson_idx == 1 => {
                    self.perfect_parry_done = true;
                }
                SimEventKind::DashStarted { player: 0, .. } if self.lesson_idx == 2 => {
                    self.snap_step_done = true;
                }
                SimEventKind::GuardBroken { player: 1 } if self.lesson_idx == 3 => {
                    self.guard_break_done = true;
                }
                SimEventKind::ProjectileSpawned { owner: 0, .. } if self.lesson_idx == 3 => {
                    self.special_done = true;
                }
                SimEventKind::KairosCancel { player: 0, .. } if self.lesson_idx == 4 => {
                    self.kairos_cancel_done = true;
                }
                _ => {}
            }
        }

        let lesson_done = match self.lesson_idx {
            0 => self.move_frames >= 10 && self.light_hits >= 2,
            1 => self.perfect_parry_done || self.blocks_count >= 2,
            2 => self.snap_step_done,
            3 => self.guard_break_done && self.special_done,
            4 => self.kairos_cancel_done,
            _ => false,
        };
        if lesson_done {
            self.advance_delay_frames = 24;
        }
    }

    pub fn draw_hud(&self, ctx: &egui::Context, locale: Locale, i18n: &I18n) {
        if !self.active {
            return;
        }
        egui::Area::new(egui::Id::unique("kairos_tutorial_banner"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 74.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgba_unmultiplied(
                        BG_PANEL.r(),
                        BG_PANEL.g(),
                        BG_PANEL.b(),
                        236,
                    ))
                    .stroke(egui::Stroke::new(1.5, SIGNAL_ACCENT))
                    .inner_margin(egui::Margin::symmetric(18, 12))
                    .show(ui, |ui| {
                        ui.set_min_width(480.0);
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                SIGNAL_ACCENT,
                                egui::RichText::new(i18n.get(locale, "tutorial.title"))
                                    .strong()
                                    .monospace(),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.colored_label(
                                        TEXT_MUTED,
                                        egui::RichText::new(format!(
                                            "{}/{}",
                                            (self.lesson_idx + 1).min(TUTORIAL_LESSON_COUNT),
                                            TUTORIAL_LESSON_COUNT
                                        ))
                                        .monospace(),
                                    );
                                },
                            );
                        });
                        ui.separator();

                        if self.completed {
                            ui.colored_label(
                                egui::Color32::from_rgb(24, 210, 110),
                                egui::RichText::new(i18n.get(locale, "tutorial.completed"))
                                    .strong(),
                            );
                        } else {
                            let (title_key, desc_key, progress_text) = match self.lesson_idx {
                                0 => (
                                    "tutorial.lesson1_title",
                                    "tutorial.lesson1_desc",
                                    format!(
                                        "MOVE: {}/10f | COMBO: {}/2",
                                        self.move_frames.min(10),
                                        self.light_hits.min(2)
                                    ),
                                ),
                                1 => (
                                    "tutorial.lesson2_title",
                                    "tutorial.lesson2_desc",
                                    format!(
                                        "GUARD: {}/2 | PARRY: {}",
                                        self.blocks_count.min(2),
                                        if self.perfect_parry_done { "OK" } else { "--" }
                                    ),
                                ),
                                2 => (
                                    "tutorial.lesson3_title",
                                    "tutorial.lesson3_desc",
                                    format!(
                                        "SNAP-STEP: {}",
                                        if self.snap_step_done { "OK" } else { "--" }
                                    ),
                                ),
                                3 => (
                                    "tutorial.lesson4_title",
                                    "tutorial.lesson4_desc",
                                    format!(
                                        "BREAK (F): {} | SPECIAL (E): {}",
                                        if self.guard_break_done { "OK" } else { "--" },
                                        if self.special_done { "OK" } else { "--" }
                                    ),
                                ),
                                _ => (
                                    "tutorial.lesson5_title",
                                    "tutorial.lesson5_desc",
                                    format!(
                                        "KAIRÓS CANCEL (Q): {}",
                                        if self.kairos_cancel_done { "OK" } else { "--" }
                                    ),
                                ),
                            };
                            ui.colored_label(
                                TEXT_PRIMARY,
                                egui::RichText::new(i18n.get(locale, title_key))
                                    .strong()
                                    .size(16.0),
                            );
                            ui.colored_label(TEXT_MUTED, i18n.get(locale, desc_key));
                            ui.add_space(4.0);
                            egui::Frame::NONE
                                .fill(egui::Color32::from_rgb(9, 10, 12))
                                .stroke(egui::Stroke::new(1.0, HAIRLINE))
                                .inner_margin(egui::Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.colored_label(
                                        egui::Color32::from_rgb(24, 210, 110),
                                        egui::RichText::new(progress_text).monospace().size(12.0),
                                    );
                                });
                        }
                    });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_mod::BaseModPack;
    use kairos_sim::MatchRules;

    #[test]
    fn tutorial_five_lessons_advance_automatically_on_actions() {
        let pack = BaseModPack::load_default().expect("mods/base");
        let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
        let mut state = GameState::new_match(&cfg, 777, MatchRules::training());
        let mut tut = TutorialState::new();
        tut.start();

        let step_delay = |tut: &mut TutorialState, state: &mut GameState| {
            for _ in 0..30 {
                state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
                let evs: Vec<_> = state.events.iter().copied().collect();
                tut.observe_step(RawInput::NONE, state, &evs);
            }
        };

        // Lesson 0: movement + 2 hits
        for f in 0..45u32 {
            let p1 = if f < 14 {
                RawInput(RawInput::MOVE_FORWARD)
            } else if f == 16 || f == 30 {
                RawInput(RawInput::ATTACK_LIGHT)
            } else {
                RawInput::NONE
            };
            state.advance_frame(&cfg, [p1, RawInput::NONE]);
            let evs: Vec<_> = state.events.iter().copied().collect();
            tut.observe_step(p1, &state, &evs);
        }
        step_delay(&mut tut, &mut state);
        assert_eq!(tut.lesson_idx, 1, "should advance to lesson 2 (defense/parry)");

        // Lesson 1: simulate PerfectParry event
        tut.observe_step(
            RawInput(RawInput::GUARD),
            &state,
            &[SimEvent {
                frame: state.frame,
                seq: 0,
                pos: kairos_math::Vec3Fix::ZERO,
                kind: SimEventKind::PerfectParry {
                    attacker: 1,
                    defender: 0,
                    move_id: 0,
                },
            }],
        );
        step_delay(&mut tut, &mut state);
        assert_eq!(tut.lesson_idx, 2, "should advance to lesson 3 (Snap-Step)");

        // Lesson 2: Dash / Snap-Step
        state.advance_frame(&cfg, [RawInput(RawInput::DASH), RawInput::NONE]);
        let evs: Vec<_> = state.events.iter().copied().collect();
        tut.observe_step(RawInput(RawInput::DASH), &state, &evs);
        step_delay(&mut tut, &mut state);
        assert_eq!(tut.lesson_idx, 3, "should advance to lesson 4 (Break + Special)");

        // Lesson 3: Guard Break + Special
        tut.prepare_state_for_lesson(&mut state, &cfg);
        tut.observe_step(
            RawInput(RawInput::ATTACK_GUARD_BREAK | RawInput::ATTACK_PROJECTILE),
            &state,
            &[],
        );
        step_delay(&mut tut, &mut state);
        assert_eq!(tut.lesson_idx, 4, "should advance to lesson 5 (Kairos Cancel)");

        // Lesson 4: Kairos Cancel event
        tut.prepare_state_for_lesson(&mut state, &cfg);
        tut.observe_step(
            RawInput(RawInput::KAIROS_CANCEL),
            &state,
            &[SimEvent {
                frame: state.frame,
                seq: 0,
                pos: kairos_math::Vec3Fix::ZERO,
                kind: SimEventKind::KairosCancel {
                    player: 0,
                    kind: kairos_sim::KairosCancelKind::Offensive,
                },
            }],
        );
        step_delay(&mut tut, &mut state);
        assert!(tut.completed, "tutorial should complete after all 5 lessons");
    }
}
