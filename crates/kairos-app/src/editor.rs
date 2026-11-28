use kairos_math::{Capsule3D, Fix};
use kairos_mod::{BaseModPack, BudgetWarning};
use kairos_sim::{AttackHeight, FighterState, GameState, SimConfig};

use crate::i18n::{I18n, Locale};

/// Converts an `I48F16` fixed-point value to `f64` strictly for UI inspection/editing.
#[inline]
pub fn fix_to_f64(value: Fix) -> f64 {
    (value.to_bits() as f64) / 65_536.0
}

/// Converts a UI-edited `f64` back into exact `I48F16` fixed-point representation.
#[inline]
pub fn f64_to_fix(value: f64) -> Fix {
    Fix::from_bits((value * 65_536.0).round() as i64)
}

pub struct EditorUiOutput {
    pub sync_sim_config: bool,
    pub requested_locale: Option<Locale>,
}

/// In-game 60Hz Timeline, 3D Capsule Gizmo Editor, and Move Inspector (`F1`).
#[derive(Debug, Default)]
pub struct EditorState {
    pub open: bool,
    pub paused: bool,
    pub step_forward_requested: bool,
    pub step_back_requested: bool,
    pub preview_mode: bool,
    pub preview_frame: u16,
    saved_fighter_state: Option<FighterState>,
    pub status_msg: Option<String>,
}

impl EditorState {
    pub fn new() -> Self {
        Self::default()
    }

    /// When Move Preview is active, temporarily overrides P1's state to the chosen
    /// `preview_frame` of move `0` (`jab`) and returns the world-space hitbox capsule
    /// for gizmo rendering. Restores the saved state when preview exits.
    pub fn apply_preview_pose(
        &mut self,
        state: &mut GameState,
        cfg: &SimConfig,
    ) -> Option<Capsule3D> {
        if self.preview_mode {
            if self.saved_fighter_state.is_none() {
                self.saved_fighter_state = Some(state.fighters[0].state);
            }
            let max_frame = cfg.moves[0].total_frames().saturating_sub(1);
            if self.preview_frame > max_frame {
                self.preview_frame = max_frame;
            }
            state.fighters[0].state = FighterState::Attack {
                move_id: 0,
                elapsed: self.preview_frame,
                has_connected: false,
            };
            Some(state.fighters[0].local_hitbox_capsule(&cfg.moves[0]))
        } else {
            if let Some(prev) = self.saved_fighter_state.take() {
                state.fighters[0].state = prev;
            }
            None
        }
    }

    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        sim_frame: u32,
        pack: &mut BaseModPack,
        show_debug_capsules: &mut bool,
    ) -> EditorUiOutput {
        let mut out = EditorUiOutput {
            sync_sim_config: false,
            requested_locale: None,
        };

        if !self.open {
            return out;
        }

        let title = i18n.get(locale, "editor.title").to_owned();
        egui::Window::new(title)
            .default_width(370.0)
            .show(ctx, |ui| {
                // Header: Language selector + Debug Capsules + Hot-Reload status
                ui.horizontal(|ui| {
                    ui.label(i18n.get(locale, "menu.language"));
                    for candidate in Locale::ALL {
                        if ui
                            .selectable_label(locale == candidate, candidate.as_code())
                            .clicked()
                        {
                            out.requested_locale = Some(candidate);
                        }
                    }
                });

                ui.horizontal(|ui| {
                    ui.checkbox(show_debug_capsules, i18n.get(locale, "menu.debug_capsules"));
                    ui.separator();
                    ui.colored_label(
                        egui::Color32::from_rgb(100, 220, 140),
                        i18n.get(locale, "editor.hot_reload_active"),
                    );
                });

                if let Some(report) = &pack.budget_report {
                    ui.label(i18n.format(
                        locale,
                        "editor.budget_summary",
                        &[
                            ("tris", &report.triangle_count.to_string()),
                            ("bones", &report.bone_count.to_string()),
                        ],
                    ));
                    for warn in &report.warnings {
                        match warn {
                            BudgetWarning::TriangleCountExceeded { actual, .. } => {
                                ui.colored_label(
                                    egui::Color32::from_rgb(245, 180, 70),
                                    i18n.format(
                                        locale,
                                        "editor.budget_warning",
                                        &[("tris", &actual.to_string())],
                                    ),
                                );
                            }
                        }
                    }
                }

                ui.separator();

                egui::ScrollArea::vertical()
                    .max_height(520.0)
                    .show(ui, |ui| {
                        // 1. 60Hz Timeline
                        egui::CollapsingHeader::new(i18n.get(locale, "editor.timeline_60hz"))
                            .default_open(true)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let play_pause_key = if self.paused {
                                        "editor.play"
                                    } else {
                                        "editor.pause"
                                    };
                                    if ui.button(i18n.get(locale, play_pause_key)).clicked() {
                                        self.paused = !self.paused;
                                        if !self.paused {
                                            self.preview_mode = false;
                                        }
                                    }
                                    if ui.button(i18n.get(locale, "editor.step_back")).clicked() {
                                        self.paused = true;
                                        self.preview_mode = false;
                                        self.step_back_requested = true;
                                    }
                                    if ui.button(i18n.get(locale, "editor.step_forward")).clicked() {
                                        self.paused = true;
                                        self.preview_mode = false;
                                        self.step_forward_requested = true;
                                    }
                                    ui.label(i18n.format(
                                        locale,
                                        "editor.frame_counter",
                                        &[("frame", &sim_frame.to_string())],
                                    ));
                                });

                                ui.horizontal(|ui| {
                                    let preview_key = if self.preview_mode {
                                        "editor.exit_preview"
                                    } else {
                                        "editor.preview_attack"
                                    };
                                    if ui.button(i18n.get(locale, preview_key)).clicked() {
                                        self.preview_mode = !self.preview_mode;
                                        if self.preview_mode {
                                            self.paused = true;
                                            *show_debug_capsules = true;
                                        }
                                    }
                                    if self.preview_mode {
                                        let max_f = pack.jab.total_frames().saturating_sub(1);
                                        ui.add(
                                            egui::Slider::new(&mut self.preview_frame, 0..=max_f)
                                                .text(i18n.get(locale, "editor.preview_frame_label")),
                                        );
                                    }
                                });
                            });

                        // 2. 3D Capsule Editor
                        egui::CollapsingHeader::new(i18n.get(locale, "editor.capsules_section"))
                            .default_open(true)
                            .show(ui, |ui| {
                                let mut capsule_changed = false;
                                egui::Grid::new("kairos_capsule_grid")
                                    .num_columns(2)
                                    .spacing([8.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label(i18n.get(locale, "editor.hitbox_a"));
                                        ui.horizontal(|ui| {
                                            capsule_changed |= drag_fix(ui, &mut pack.jab.hitbox_a.x, 0.01, -3.0..=3.0);
                                            capsule_changed |= drag_fix(ui, &mut pack.jab.hitbox_a.y, 0.01, 0.0..=3.0);
                                            capsule_changed |= drag_fix(ui, &mut pack.jab.hitbox_a.z, 0.01, -3.0..=3.0);
                                        });
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.hitbox_b"));
                                        ui.horizontal(|ui| {
                                            capsule_changed |= drag_fix(ui, &mut pack.jab.hitbox_b.x, 0.01, -3.0..=3.0);
                                            capsule_changed |= drag_fix(ui, &mut pack.jab.hitbox_b.y, 0.01, 0.0..=3.0);
                                            capsule_changed |= drag_fix(ui, &mut pack.jab.hitbox_b.z, 0.01, -3.0..=3.0);
                                        });
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.hitbox_radius"));
                                        capsule_changed |= drag_fix(ui, &mut pack.jab.hitbox_radius, 0.005, 0.02..=1.5);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.hurtbox_bottom"));
                                        capsule_changed |= drag_fix(ui, &mut pack.stats.hurtbox_bottom_y, 0.01, 0.0..=2.0);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.hurtbox_top"));
                                        capsule_changed |= drag_fix(ui, &mut pack.stats.hurtbox_top_y, 0.01, 0.2..=3.0);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.hurtbox_radius"));
                                        capsule_changed |= drag_fix(ui, &mut pack.stats.hurtbox_radius, 0.005, 0.05..=1.5);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.pushbox_height"));
                                        capsule_changed |= drag_fix(ui, &mut pack.stats.pushbox_height, 0.01, 0.2..=3.0);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.pushbox_radius"));
                                        capsule_changed |= drag_fix(ui, &mut pack.stats.pushbox_radius, 0.005, 0.05..=1.5);
                                        ui.end_row();
                                    });

                                if capsule_changed {
                                    out.sync_sim_config = true;
                                    *show_debug_capsules = true;
                                }
                            });

                        // 3. Move Inspector (moves/jab.toml)
                        egui::CollapsingHeader::new(i18n.get(locale, "editor.move_section"))
                            .default_open(true)
                            .show(ui, |ui| {
                                let mut move_changed = false;
                                egui::Grid::new("kairos_move_grid")
                                    .num_columns(2)
                                    .spacing([8.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label(i18n.get(locale, "editor.startup"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.jab.startup_frames).range(1..=120))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.active"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.jab.active_frames).range(1..=60))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.recovery"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.jab.recovery_frames).range(1..=120))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.damage"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.jab.damage).range(0..=1000))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.chip_damage"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.jab.chip_damage).range(0..=500))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.height"));
                                        let current_height_label = i18n.get(locale, height_key(pack.jab.height));
                                        egui::ComboBox::from_id_salt("kairos_attack_height")
                                            .selected_text(current_height_label)
                                            .show_ui(ui, |ui| {
                                                for h in [
                                                    AttackHeight::High,
                                                    AttackHeight::Mid,
                                                    AttackHeight::Low,
                                                    AttackHeight::SpecialMid,
                                                ] {
                                                    let label = i18n.get(locale, height_key(h));
                                                    if ui.selectable_value(&mut pack.jab.height, h, label).changed() {
                                                        move_changed = true;
                                                    }
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.hitstop"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.jab.hitstop_frames).range(0..=60))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.hitstun"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.jab.hitstun_frames).range(0..=120))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.blockstun"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.jab.blockstun_frames).range(0..=120))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.pushback_hit"));
                                        move_changed |= drag_fix(ui, &mut pack.jab.pushback_on_hit, 0.01, 0.0..=5.0);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.pushback_block"));
                                        move_changed |= drag_fix(ui, &mut pack.jab.pushback_on_block, 0.01, 0.0..=5.0);
                                        ui.end_row();
                                    });

                                ui.horizontal(|ui| {
                                    move_changed |= ui
                                        .checkbox(&mut pack.jab.homing, i18n.get(locale, "editor.homing"))
                                        .changed();
                                    move_changed |= ui
                                        .checkbox(&mut pack.jab.high_crush, i18n.get(locale, "editor.high_crush"))
                                        .changed();
                                    move_changed |= ui
                                        .checkbox(&mut pack.jab.low_crush, i18n.get(locale, "editor.low_crush"))
                                        .changed();
                                });

                                if move_changed {
                                    out.sync_sim_config = true;
                                }

                                ui.separator();
                                if ui.button(i18n.get(locale, "editor.save_toml")).clicked() {
                                    match pack.save_editable_files() {
                                        Ok(()) => {
                                            self.status_msg = Some(i18n.get(locale, "editor.save_ok").to_owned());
                                        }
                                        Err(err) => {
                                            self.status_msg = Some(i18n.format(
                                                locale,
                                                "editor.save_err",
                                                &[("err", &err.to_string())],
                                            ));
                                        }
                                    }
                                }
                            });
                    });

                if let Some(msg) = &self.status_msg {
                    ui.separator();
                    ui.label(msg);
                }
            });

        out
    }
}

fn height_key(h: AttackHeight) -> &'static str {
    match h {
        AttackHeight::High => "editor.height_high",
        AttackHeight::Mid => "editor.height_mid",
        AttackHeight::Low => "editor.height_low",
        AttackHeight::SpecialMid => "editor.height_special_mid",
    }
}

fn drag_fix(
    ui: &mut egui::Ui,
    fix: &mut Fix,
    speed: f64,
    range: std::ops::RangeInclusive<f64>,
) -> bool {
    let mut val = fix_to_f64(*fix);
    let resp = ui.add(
        egui::DragValue::new(&mut val)
            .speed(speed)
            .range(range)
            .fixed_decimals(3),
    );
    if resp.changed() {
        *fix = f64_to_fix(val);
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fix_ui_conversion_preserves_exact_fixed_point_values() {
        let samples = [Fix::lit("0.0"), Fix::lit("0.18"), Fix::lit("1.75"), Fix::lit("-0.25")];
        for s in samples {
            let decoded = f64_to_fix(fix_to_f64(s));
            assert_eq!(s, decoded, "roundtrip mismatch for {s}");
        }
    }

    #[test]
    fn preview_pose_overrides_and_restores_p1_fighter_state() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid config");
        let mut state = GameState::new(&cfg);
        assert_eq!(state.fighters[0].state, FighterState::Idle);

        let mut editor = EditorState::new();
        editor.preview_mode = true;
        editor.preview_frame = cfg.moves[0].startup_frames;

        let cap = editor.apply_preview_pose(&mut state, &cfg);
        assert!(cap.is_some(), "preview mode must emit hitbox gizmo capsule");
        assert!(matches!(
            state.fighters[0].state,
            FighterState::Attack {
                move_id: 0,
                elapsed,
                has_connected: false
            } if elapsed == cfg.moves[0].startup_frames
        ));

        editor.preview_mode = false;
        let cap_off = editor.apply_preview_pose(&mut state, &cfg);
        assert!(cap_off.is_none());
        assert_eq!(state.fighters[0].state, FighterState::Idle);
    }
}
