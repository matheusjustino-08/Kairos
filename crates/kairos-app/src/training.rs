use std::collections::VecDeque;

use kairos_render::DebugRenderFlags;
use kairos_sim::{Fighter, FighterState, GameState, RawInput, SimConfig, SimEvent, SimEventKind};

use crate::i18n::{I18n, Locale};

pub const DUMMY_SLOT_COUNT: usize = 5;
pub const MAX_DUMMY_RECORD_FRAMES: usize = 300;
pub const TIMELINE_WINDOW_FRAMES: usize = 60;
pub const INPUT_HISTORY_CAP: usize = 15;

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

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TimelinePhase {
    Neutral,
    Startup,
    Active,
    Recovery,
    Stun,
    HitstopOrInvuln,
}

impl TimelinePhase {
    pub fn color(self) -> egui::Color32 {
        match self {
            Self::Neutral => egui::Color32::from_rgb(38, 44, 56),
            Self::Startup => egui::Color32::from_rgb(46, 204, 113), // Green
            Self::Active => egui::Color32::from_rgb(255, 79, 23),   // Red/Vermilion
            Self::Recovery => egui::Color32::from_rgb(56, 152, 255), // Blue
            Self::Stun => egui::Color32::from_rgb(241, 196, 15),    // Yellow
            Self::HitstopOrInvuln => egui::Color32::from_rgb(244, 243, 239), // White
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputHistoryEntry {
    pub bits: u32,
    pub label: String,
    pub frames: u16,
}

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

/// Training Mode & Debug Pro state: Save/Load State (`F8`/`F9`), Frame-Step (`F5`/`F6`),
/// Slow-Mo (`F7`), Debug Pro Suite (`F3`: individual 3D wireframe layers, 60-frame live
/// timeline bar, 15-entry P1 Input History tape, Damage/Proration/Hitstun Decay),
/// and 5-slot Recordable P2 Dummy.
#[derive(Debug)]
pub struct TrainingState {
    pub open: bool,
    pub debug_pro_open: bool,
    pub debug_flags: DebugRenderFlags,
    pub show_frame_data: bool,
    pub frame_step_paused: bool,
    pub frame_step_one: bool,
    pub slow_mo_scale: f32,
    pub saved_state: Option<GameState>,
    pub slots: [Vec<RawInput>; DUMMY_SLOT_COUNT],
    pub selected_slot: usize,
    pub loop_playback: bool,
    pub mode: DummyMode,
    rng: SplitMix64,
    pub last_frame_advantage_p1: i32,
    pub last_hit_damage: i32,
    pub last_proration_pct: u16,
    pub last_hitstun_decay: u16,
    pub timeline_p1: VecDeque<TimelinePhase>,
    pub timeline_p2: VecDeque<TimelinePhase>,
    pub input_history: VecDeque<InputHistoryEntry>,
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
            debug_pro_open: false,
            debug_flags: DebugRenderFlags::all(),
            show_frame_data: false,
            frame_step_paused: false,
            frame_step_one: false,
            slow_mo_scale: 1.0,
            saved_state: None,
            slots: std::array::from_fn(|_| Vec::new()),
            selected_slot: 0,
            loop_playback: true,
            mode: DummyMode::Manual,
            rng: SplitMix64(0x9E37_79B9_7F4A_7C15),
            last_frame_advantage_p1: 0,
            last_hit_damage: 0,
            last_proration_pct: 100,
            last_hitstun_decay: 0,
            timeline_p1: VecDeque::with_capacity(TIMELINE_WINDOW_FRAMES),
            timeline_p2: VecDeque::with_capacity(TIMELINE_WINDOW_FRAMES),
            input_history: VecDeque::with_capacity(INPUT_HISTORY_CAP),
            status_msg: None,
        }
    }

    pub fn cycle_slow_mo(&mut self) -> f32 {
        self.slow_mo_scale = if (self.slow_mo_scale - 1.0).abs() < 0.05 {
            0.5
        } else if (self.slow_mo_scale - 0.5).abs() < 0.05 {
            0.25
        } else {
            1.0
        };
        self.slow_mo_scale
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

    pub fn remaining_action_frames(fighter: &Fighter, cfg: &SimConfig, player_idx: usize) -> i32 {
        match fighter.state {
            FighterState::Attack {
                move_id, elapsed, ..
            } => cfg
                .fighter_move(player_idx, move_id)
                .map(|m| m.total_frames().saturating_sub(elapsed) as i32)
                .unwrap_or(0),
            FighterState::Hitstun { remaining }
            | FighterState::Blockstun { remaining }
            | FighterState::GuardBreak { remaining }
            | FighterState::Knockdown { remaining }
            | FighterState::Thrown { remaining, .. } => (remaining as i32) + 1,
            _ => 0,
        }
    }

    pub fn record_p1_input(&mut self, raw: RawInput) {
        let bits = raw.0 & 0x7FFF;
        if bits == 0 {
            return;
        }
        if let Some(front) = self.input_history.front_mut()
            && front.bits == bits
        {
            front.frames = front.frames.saturating_add(1);
            return;
        }
        let label = format_input_bits(bits);
        if self.input_history.len() >= INPUT_HISTORY_CAP {
            self.input_history.pop_back();
        }
        self.input_history.push_front(InputHistoryEntry {
            bits,
            label,
            frames: 1,
        });
    }

    pub fn observe_events(&mut self, events: &[SimEvent], state: &GameState) {
        for evt in events {
            if let SimEventKind::AttackHit {
                attacker: 0,
                damage,
                ..
            } = evt.kind
            {
                self.last_hit_damage = damage;
                let hits = state.fighters[1].combo_hits_taken.max(1);
                let proration = 100u16.saturating_sub(hits.saturating_sub(1).saturating_mul(10)).max(20);
                self.last_proration_pct = proration;
                self.last_hitstun_decay =
                    ((state.fighters[1].combo_decay_accum.to_bits() as f32) / 65536.0 * 100.0)
                        .round()
                        .max(0.0) as u16;
            }
        }
    }

    pub fn observe_frame(&mut self, state: &GameState, cfg: &SimConfig) {
        let p0_phase = classify_timeline_phase(&state.fighters[0], cfg, 0, state.hitstop_remaining);
        let p1_phase = classify_timeline_phase(&state.fighters[1], cfg, 1, state.hitstop_remaining);
        push_timeline(&mut self.timeline_p1, p0_phase);
        push_timeline(&mut self.timeline_p2, p1_phase);

        if state.hitstop_remaining > 0 {
            return;
        }
        let rem0 = Self::remaining_action_frames(&state.fighters[0], cfg, 0);
        let rem1 = Self::remaining_action_frames(&state.fighters[1], cfg, 1);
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

    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        state: &GameState,
        cfg: &SimConfig,
        in_match: bool,
        online_locked: bool,
    ) -> TrainingUiAction {
        let mut action = TrainingUiAction::None;

        if in_match && self.show_frame_data && !online_locked && !self.debug_pro_open {
            let hud_title = i18n.get(locale, "training.frame_data_title").to_owned();
            let draw_readout = |ui: &mut egui::Ui| {
                self.draw_compact_readout(ui, locale, i18n, state, cfg);
            };
            if self.open {
                egui::Window::new(hud_title)
                    .frame(crate::ui_theme::kairos_window_frame())
                    .default_pos([24.0, 128.0])
                    .resizable(false)
                    .show(ctx, draw_readout);
            } else {
                egui::Area::new(egui::Id::unique("kairos_training_frame_data_hud"))
                    .order(egui::Order::Background)
                    .fixed_pos(egui::pos2(24.0, 118.0))
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::NONE
                            .fill(egui::Color32::from_rgba_unmultiplied(10, 13, 18, 195))
                            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 58, 72)))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.strong(hud_title);
                                draw_readout(ui);
                            });
                    });
            }
        }

        if self.debug_pro_open && !online_locked {
            self.draw_debug_pro_suite(ctx, locale, i18n, state, cfg, &mut action);
        }

        if !self.open || online_locked {
            return action;
        }

        let menu_title = i18n.get(locale, "training.title").to_owned();
        egui::Window::new(menu_title)
            .frame(crate::ui_theme::kairos_window_frame())
            .default_width(340.0)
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
                ui.checkbox(
                    &mut self.debug_pro_open,
                    i18n.get(locale, "debug_pro.toggle_label"),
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

    fn draw_compact_readout(
        &self,
        ui: &mut egui::Ui,
        locale: Locale,
        i18n: &I18n,
        state: &GameState,
        cfg: &SimConfig,
    ) {
        for p in 0..2 {
            let f = &state.fighters[p];
            let stats = &cfg.fighters[p];
            let p_lbl = i18n.get(
                locale,
                if p == 0 {
                    "training.p1_label"
                } else {
                    "training.p2_label"
                },
            );
            ui.horizontal(|ui| {
                ui.label(format!(
                    "{p_lbl} {}: {}/{}",
                    i18n.get(locale, "training.hp_label"),
                    f.hp,
                    stats.max_hp
                ));
                ui.separator();
                ui.label(format!(
                    "{}: {}/{}",
                    i18n.get(locale, "training.stamina_label"),
                    f.stamina,
                    stats.max_stamina
                ));
                ui.separator();
                ui.label(format!(
                    "{}: {}/{}",
                    i18n.get(locale, "training.guard_label"),
                    f.guard_gauge,
                    stats.max_guard_gauge
                ));
            });
            ui.label(format!(
                "{p_lbl} {}: {}",
                i18n.get(locale, "training.state_label"),
                format_fighter_state(f.state, locale, i18n)
            ));
        }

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

        let active_move = match state.fighters[0].state {
            FighterState::Attack { move_id, .. } => cfg.fighter_move(0, move_id),
            _ => cfg.fighter_move(0, 0),
        };
        if let Some(mv) = active_move {
            ui.label(i18n.format(
                locale,
                "training.move_startup_active_rec",
                &[
                    ("s", &mv.startup_frames.to_string()),
                    ("a", &mv.active_frames.to_string()),
                    ("r", &mv.recovery_frames.to_string()),
                ],
            ));
        }
    }

    fn draw_debug_pro_suite(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        state: &GameState,
        cfg: &SimConfig,
        action: &mut TrainingUiAction,
    ) {
        // 1. Live Frame Data + 3D Collision Layers + Frame-Step Control Panel (Bottom-Center)
        let title = i18n.get(locale, "debug_pro.title").to_owned();
        egui::Window::new(title)
            .frame(crate::ui_theme::kairos_window_frame())
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -14.0))
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_min_width(640.0);
                // 3D Collision Toggles
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(
                        &mut self.debug_flags.hurtboxes,
                        i18n.get(locale, "debug_pro.hurtboxes"),
                    );
                    ui.checkbox(
                        &mut self.debug_flags.hitboxes,
                        i18n.get(locale, "debug_pro.hitboxes"),
                    );
                    ui.checkbox(
                        &mut self.debug_flags.pushboxes,
                        i18n.get(locale, "debug_pro.pushboxes"),
                    );
                    ui.checkbox(
                        &mut self.debug_flags.projectiles,
                        i18n.get(locale, "debug_pro.projectiles"),
                    );
                    ui.checkbox(
                        &mut self.debug_flags.velocity_and_facing,
                        i18n.get(locale, "debug_pro.velocity"),
                    );
                });

                ui.separator();

                // 60-Frame Timeline Strip (Green=Startup, Red=Active, Blue=Recovery, Yellow=Stun, White=Hitstop/Invuln)
                ui.label(i18n.get(locale, "debug_pro.timeline_title"));
                for (label, queue) in [("P1", &self.timeline_p1), ("P2", &self.timeline_p2)] {
                    ui.horizontal(|ui| {
                        ui.monospace(label);
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(60.0 * 7.0, 14.0),
                            egui::Sense::hover(),
                        );
                        let painter = ui.painter();
                        painter.rect_filled(
                            rect,
                            0.0,
                            egui::Color32::from_rgb(16, 18, 24),
                        );
                        for i in 0..TIMELINE_WINDOW_FRAMES {
                            let phase = queue.get(i).copied().unwrap_or(TimelinePhase::Neutral);
                            let bar = egui::Rect::from_min_size(
                                egui::pos2(rect.min.x + (i as f32) * 7.0, rect.min.y + 1.0),
                                egui::vec2(5.5, 12.0),
                            );
                            painter.rect_filled(bar, 0.0, phase.color());
                        }
                    });
                }

                ui.separator();
                self.draw_compact_readout(ui, locale, i18n, state, cfg);
                ui.monospace(i18n.format(
                    locale,
                    "debug_pro.damage_metrics",
                    &[
                        ("dmg", &self.last_hit_damage.to_string()),
                        ("pror", &self.last_proration_pct.to_string()),
                        ("decay", &self.last_hitstun_decay.to_string()),
                    ],
                ));

                ui.separator();
                // Frame-Step (F5/F6/F7) + Save/Load (F8/F9)
                ui.horizontal(|ui| {
                    let freeze_lbl = if self.frame_step_paused {
                        i18n.get(locale, "debug_pro.resume_btn")
                    } else {
                        i18n.get(locale, "debug_pro.freeze_btn")
                    };
                    if ui.button(freeze_lbl).clicked() {
                        self.frame_step_paused = !self.frame_step_paused;
                    }
                    if ui.button(i18n.get(locale, "debug_pro.step_btn")).clicked() {
                        self.frame_step_paused = true;
                        self.frame_step_one = true;
                    }
                    if ui
                        .button(i18n.format(
                            locale,
                            "debug_pro.speed_btn",
                            &[("spd", &format!("{:.2}x", self.slow_mo_scale))],
                        ))
                        .clicked()
                    {
                        self.cycle_slow_mo();
                    }
                    if ui.button(i18n.get(locale, "debug_pro.save_f8")).clicked() {
                        *action = TrainingUiAction::SaveState;
                    }
                    if ui.button(i18n.get(locale, "debug_pro.load_f9")).clicked() {
                        *action = TrainingUiAction::LoadState;
                    }
                });
            });

        // 2. Side Tape: Last 15 P1 Commands + Hold Frames
        let tape_title = i18n.get(locale, "debug_pro.input_history_title").to_owned();
        egui::Area::new(egui::Id::unique("kairos_debug_input_tape"))
            .anchor(egui::Align2::LEFT_CENTER, egui::vec2(16.0, 0.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgba_unmultiplied(11, 12, 16, 224))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(255, 79, 23)))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_width(175.0);
                        ui.strong(tape_title);
                        ui.separator();
                        if self.input_history.is_empty() {
                            ui.monospace("--");
                        } else {
                            for item in &self.input_history {
                                ui.monospace(format!("{:<12} {:>3}f", item.label, item.frames));
                            }
                        }
                    });
            });
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TrainingUiAction {
    None,
    SaveState,
    LoadState,
}

fn push_timeline(queue: &mut VecDeque<TimelinePhase>, phase: TimelinePhase) {
    if queue.len() >= TIMELINE_WINDOW_FRAMES {
        queue.pop_front();
    }
    queue.push_back(phase);
}

fn classify_timeline_phase(
    f: &Fighter,
    cfg: &SimConfig,
    player_idx: usize,
    hitstop: u16,
) -> TimelinePhase {
    if hitstop > 0 || f.wakeup_invuln_frames > 0 {
        return TimelinePhase::HitstopOrInvuln;
    }
    match f.state {
        FighterState::Idle | FighterState::Run | FighterState::Jump | FighterState::Guard => {
            TimelinePhase::Neutral
        }
        FighterState::Dodge { .. } => TimelinePhase::HitstopOrInvuln,
        FighterState::Dash { .. } => TimelinePhase::Startup,
        FighterState::Attack {
            move_id, elapsed, ..
        } => {
            if let Some(mv) = cfg.fighter_move(player_idx, move_id) {
                if elapsed < mv.startup_frames {
                    TimelinePhase::Startup
                } else if elapsed < mv.startup_frames + mv.active_frames {
                    TimelinePhase::Active
                } else {
                    TimelinePhase::Recovery
                }
            } else {
                TimelinePhase::Startup
            }
        }
        FighterState::Hitstun { .. }
        | FighterState::Blockstun { .. }
        | FighterState::GuardBreak { .. }
        | FighterState::Knockdown { .. }
        | FighterState::Thrown { .. } => TimelinePhase::Stun,
    }
}

fn format_input_bits(bits: u32) -> String {
    let mut parts: Vec<&'static str> = Vec::new();
    if bits & RawInput::MOVE_FORWARD != 0 {
        parts.push("W");
    }
    if bits & RawInput::MOVE_LEFT != 0 {
        parts.push("A");
    }
    if bits & RawInput::MOVE_BACK != 0 {
        parts.push("S");
    }
    if bits & RawInput::MOVE_RIGHT != 0 {
        parts.push("D");
    }
    if bits & RawInput::ATTACK_LIGHT != 0 {
        parts.push("LMB");
    }
    if bits & RawInput::GUARD != 0 {
        parts.push("RMB");
    }
    if bits & RawInput::ATTACK_GUARD_BREAK != 0 {
        parts.push("BRK");
    }
    if bits & RawInput::ATTACK_PROJECTILE != 0 {
        parts.push("SPL");
    }
    if bits & RawInput::DASH != 0 {
        parts.push("DSH");
    }
    if bits & RawInput::JUMP != 0 {
        parts.push("JMP");
    }
    if bits & RawInput::KAIROS_CANCEL != 0 {
        parts.push("KRC");
    }
    if bits & RawInput::DODGE != 0 {
        parts.push("DDG");
    }
    if bits & RawInput::THROW != 0 {
        parts.push("THW");
    }
    if bits & RawInput::EX_SPECIAL != 0 {
        parts.push("EX");
    }
    if bits & RawInput::SUPER_ATTACK != 0 {
        parts.push("SUP");
    }
    if parts.is_empty() {
        "-".to_owned()
    } else {
        parts.join("+")
    }
}

fn format_fighter_state(fs: FighterState, locale: Locale, i18n: &I18n) -> String {
    match fs {
        FighterState::Idle => i18n.get(locale, "training.state_idle").to_owned(),
        FighterState::Run => i18n.get(locale, "training.state_run").to_owned(),
        FighterState::Jump => i18n.get(locale, "training.state_jump").to_owned(),
        FighterState::Dash { elapsed, .. } => i18n.format(
            locale,
            "training.state_dash",
            &[("elapsed", &elapsed.to_string())],
        ),
        FighterState::Guard => i18n.get(locale, "training.state_guard").to_owned(),
        FighterState::Dodge { elapsed, .. } => i18n.format(
            locale,
            "training.state_dodge",
            &[("elapsed", &elapsed.to_string())],
        ),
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
        FighterState::GuardBreak { remaining } => i18n.format(
            locale,
            "training.state_guard_break",
            &[("rem", &remaining.to_string())],
        ),
        FighterState::Knockdown { remaining } => i18n.format(
            locale,
            "training.state_knockdown",
            &[("rem", &remaining.to_string())],
        ),
        FighterState::Thrown { remaining, .. } => i18n.format(
            locale,
            "training.state_thrown",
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
            state.advance_frame(&cfg, [RawInput(RawInput::MOVE_FORWARD), RawInput::NONE]);
        }
        let saved_hash = state.blake3_hash();

        let mut training = TrainingState::new();
        training.save_state(&state, Locale::En, &i18n);

        for _ in 0..20 {
            state.advance_frame(
                &cfg,
                [RawInput(RawInput::ATTACK_LIGHT), RawInput(RawInput::MOVE_BACK)],
            );
        }
        assert_ne!(state.blake3_hash(), saved_hash);

        let loaded = training
            .load_state(Locale::En, &i18n)
            .expect("saved state must load");
        assert_eq!(loaded.frame, 10);
        assert_eq!(loaded.blake3_hash(), saved_hash);
    }

    #[test]
    fn debug_pro_timeline_60f_input_history_15_and_slow_mo_cycle() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid config");
        let mut state = GameState::new(&cfg);
        let mut training = TrainingState::new();

        for i in 0..70u32 {
            let inp = match i % 3 {
                0 => RawInput(RawInput::MOVE_FORWARD),
                1 => RawInput(RawInput::ATTACK_LIGHT),
                _ => RawInput(RawInput::DASH),
            };
            training.record_p1_input(inp);
            state.advance_frame(&cfg, [inp, RawInput::NONE]);
            let evs: Vec<_> = state.events.iter().copied().collect();
            training.observe_events(&evs, &state);
            training.observe_frame(&state, &cfg);
        }

        assert_eq!(training.timeline_p1.len(), TIMELINE_WINDOW_FRAMES);
        assert_eq!(training.timeline_p2.len(), TIMELINE_WINDOW_FRAMES);
        assert_eq!(training.input_history.len(), INPUT_HISTORY_CAP);
        assert_eq!(training.cycle_slow_mo(), 0.5);
        assert_eq!(training.cycle_slow_mo(), 0.25);
        assert_eq!(training.cycle_slow_mo(), 1.0);
    }

    #[test]
    fn dummy_recording_caps_at_300_frames_5s_at_60hz() {
        assert_eq!(MAX_DUMMY_RECORD_FRAMES, 300);
        let mut training = TrainingState::new();
        training.toggle_record();
        for _ in 0..320 {
            training.resolve_p2_input(RawInput(RawInput::ATTACK_LIGHT));
        }
        assert_eq!(training.slots[0].len(), 300);
        assert_eq!(training.mode, DummyMode::Manual);
    }

    #[test]
    fn frame_advantage_tracks_positive_on_hit_and_negative_on_block() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid config");

        let mut hit_state = GameState::new(&cfg);
        let mut hit_training = TrainingState::new();
        for _ in 0..15 {
            hit_state.advance_frame(
                &cfg,
                [RawInput(RawInput::MOVE_FORWARD), RawInput(RawInput::MOVE_FORWARD)],
            );
        }
        for f in 0..25 {
            let p1 = if f == 0 {
                RawInput(RawInput::ATTACK_LIGHT)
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

        let mut blk_state = GameState::new(&cfg);
        let mut blk_training = TrainingState::new();
        for _ in 0..15 {
            blk_state.advance_frame(
                &cfg,
                [RawInput(RawInput::MOVE_FORWARD), RawInput(RawInput::MOVE_FORWARD)],
            );
        }
        for f in 0..25 {
            let p1 = if f == 0 {
                RawInput(RawInput::ATTACK_LIGHT)
            } else {
                RawInput::NONE
            };
            blk_state.advance_frame(&cfg, [p1, RawInput(RawInput::GUARD)]);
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

        let rec_a = [RawInput(RawInput::GUARD), RawInput(RawInput::ATTACK_LIGHT)];
        for &inp in &rec_a {
            assert_eq!(training.resolve_p2_input(inp), inp);
        }
        training.toggle_record();
        assert_eq!(training.slots[0], rec_a);

        training.selected_slot = 1;
        training.toggle_record();
        let rec_b = [RawInput(RawInput::MOVE_LEFT), RawInput(RawInput::MOVE_RIGHT)];
        for &inp in &rec_b {
            training.resolve_p2_input(inp);
        }
        training.toggle_record();
        assert_eq!(training.slots[1], rec_b);

        training.selected_slot = 0;
        training.toggle_playback();
        let played: Vec<RawInput> = (0..4)
            .map(|_| training.resolve_p2_input(RawInput::NONE))
            .collect();
        assert_eq!(played, vec![rec_a[0], rec_a[1], rec_a[0], rec_a[1]]);

        training.start_random_playback();
        for _ in 0..6 {
            let out = training.resolve_p2_input(RawInput::NONE);
            assert!(rec_a.contains(&out) || rec_b.contains(&out));
        }
    }
}
