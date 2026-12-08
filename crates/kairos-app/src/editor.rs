use kairos_math::{Capsule3D, Fix};
use kairos_mod::{BaseModPack, BudgetWarning, MoveKind};
use kairos_sim::{FighterState, GameState, SimConfig};

use crate::i18n::{I18n, Locale};

#[inline]
pub fn fix_to_f64(value: Fix) -> f64 {
    (value.to_bits() as f64) / 65_536.0
}

#[inline]
pub fn f64_to_fix(value: f64) -> Fix {
    Fix::from_bits((value * 65_536.0).round() as i64)
}

pub struct EditorUiOutput {
    pub sync_sim_config: bool,
    pub requested_locale: Option<Locale>,
}

/// In-game 60Hz Timeline, Arena Fighter Parameter Editor, 3D Capsule Gizmos, and Move Inspector (`F1`).
#[derive(Debug, Default)]
pub struct EditorState {
    pub open: bool,
    pub paused: bool,
    pub step_forward_requested: bool,
    pub step_back_requested: bool,
    pub preview_mode: bool,
    pub preview_frame: u16,
    pub selected_move_idx: usize,
    saved_fighter_state: Option<FighterState>,
    pub status_msg: Option<String>,
}

impl EditorState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply_preview_pose(
        &mut self,
        state: &mut GameState,
        cfg: &SimConfig,
    ) -> Option<Capsule3D> {
        let p1_moves = cfg.fighter_moves(0);
        if p1_moves.is_empty() {
            return None;
        }
        let move_idx = self.selected_move_idx.min(p1_moves.len().saturating_sub(1));
        if self.preview_mode {
            if self.saved_fighter_state.is_none() {
                self.saved_fighter_state = Some(state.fighters[0].state);
            }
            let max_frame = p1_moves[move_idx].total_frames().saturating_sub(1);
            if self.preview_frame > max_frame {
                self.preview_frame = max_frame;
            }
            state.fighters[0].state = FighterState::Attack {
                move_id: move_idx as u16,
                elapsed: self.preview_frame,
                has_connected: false,
            };
            Some(state.fighters[0].local_hitbox_capsule(&p1_moves[move_idx]))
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

        if self.selected_move_idx >= pack.moves.len() {
            self.selected_move_idx = 0;
        }

        let title = i18n.get(locale, "editor.title").to_owned();
        egui::Window::new(title)
            .frame(crate::ui_theme::kairos_window_frame())
            .default_width(390.0)
            .show(ctx, |ui| {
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
                    .max_height(540.0)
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
                                        let max_f = pack.moves[self.selected_move_idx]
                                            .total_frames()
                                            .saturating_sub(1);
                                        ui.add(
                                            egui::Slider::new(&mut self.preview_frame, 0..=max_f)
                                                .text(i18n.get(locale, "editor.preview_frame_label")),
                                        );
                                    }
                                });
                            });

                        // 2. Arena Fighter Parameters (stats.toml)
                        egui::CollapsingHeader::new(i18n.get(locale, "editor.stats_section"))
                            .default_open(false)
                            .show(ui, |ui| {
                                let mut stats_changed = false;
                                egui::Grid::new("kairos_stats_grid")
                                    .num_columns(2)
                                    .spacing([8.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label(i18n.get(locale, "editor.max_stamina"));
                                        stats_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.stats.max_stamina).range(100..=5000))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.max_guard_gauge"));
                                        stats_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.stats.max_guard_gauge).range(50..=5000))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.run_speed"));
                                        stats_changed |= drag_fix(ui, &mut pack.stats.run_speed, 0.005, 0.02..=0.5);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.jump_velocity"));
                                        stats_changed |= drag_fix(ui, &mut pack.stats.jump_velocity, 0.005, 0.05..=0.8);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.gravity"));
                                        stats_changed |= drag_fix(ui, &mut pack.stats.gravity, 0.001, 0.002..=0.1);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.dash_speed"));
                                        stats_changed |= drag_fix(ui, &mut pack.stats.dash_speed, 0.005, 0.05..=1.0);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.dash_cancel_frame"));
                                        stats_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.stats.dash_cancel_frame).range(0..=30))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.dash_stamina_cost"));
                                        stats_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.stats.dash_stamina_cost).range(0..=1000))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.dodge_invuln"));
                                        stats_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.stats.dodge_invuln_frames).range(1..=30))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.substitution_cost"));
                                        stats_changed |= ui
                                            .add(egui::DragValue::new(&mut pack.stats.substitution_stamina_cost).range(0..=2000))
                                            .changed();
                                        ui.end_row();
                                    });
                                if stats_changed {
                                    out.sync_sim_config = true;
                                }
                            });

                        // 3. 3D Capsule Editor
                        egui::CollapsingHeader::new(i18n.get(locale, "editor.capsules_section"))
                            .default_open(false)
                            .show(ui, |ui| {
                                let mut capsule_changed = false;
                                let mv = &mut pack.moves[self.selected_move_idx];
                                egui::Grid::new("kairos_capsule_grid")
                                    .num_columns(2)
                                    .spacing([8.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label(i18n.get(locale, "editor.hitbox_a"));
                                        ui.horizontal(|ui| {
                                            capsule_changed |= drag_fix(ui, &mut mv.hitbox_a.x, 0.01, -3.0..=3.0);
                                            capsule_changed |= drag_fix(ui, &mut mv.hitbox_a.y, 0.01, 0.0..=3.0);
                                            capsule_changed |= drag_fix(ui, &mut mv.hitbox_a.z, 0.01, -3.0..=3.0);
                                        });
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.hitbox_b"));
                                        ui.horizontal(|ui| {
                                            capsule_changed |= drag_fix(ui, &mut mv.hitbox_b.x, 0.01, -3.0..=3.0);
                                            capsule_changed |= drag_fix(ui, &mut mv.hitbox_b.y, 0.01, 0.0..=3.0);
                                            capsule_changed |= drag_fix(ui, &mut mv.hitbox_b.z, 0.01, -3.0..=3.0);
                                        });
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.hitbox_radius"));
                                        capsule_changed |= drag_fix(ui, &mut mv.hitbox_radius, 0.005, 0.02..=1.5);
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

                        // 4. Move Inspector (moves/*.toml)
                        egui::CollapsingHeader::new(i18n.get(locale, "editor.move_section"))
                            .default_open(true)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(i18n.get(locale, "editor.move_select"));
                                    for (idx, mv) in pack.moves.iter().enumerate() {
                                        let label = pack.move_display_name(&mv.id, locale.as_code());
                                        ui.selectable_value(&mut self.selected_move_idx, idx, label);
                                    }
                                });

                                let mut move_changed = false;
                                let mv = &mut pack.moves[self.selected_move_idx];
                                egui::Grid::new("kairos_move_grid")
                                    .num_columns(2)
                                    .spacing([8.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label(i18n.get(locale, "editor.kind_label"));
                                        let kind_txt = i18n.get(locale, kind_key(mv.kind));
                                        egui::ComboBox::from_id_salt("kairos_move_kind")
                                            .selected_text(kind_txt)
                                            .show_ui(ui, |ui| {
                                                for k in [
                                                    MoveKind::Melee,
                                                    MoveKind::Projectile,
                                                    MoveKind::Throw,
                                                    MoveKind::CommandGrab,
                                                ] {
                                                    let lbl = i18n.get(locale, kind_key(k));
                                                    if ui.selectable_value(&mut mv.kind, k, lbl).changed() {
                                                        move_changed = true;
                                                    }
                                                }
                                            });
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.startup"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut mv.startup_frames).range(1..=120))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.active"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut mv.active_frames).range(1..=60))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.recovery"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut mv.recovery_frames).range(1..=120))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.tracking_frames"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut mv.tracking_frames).range(0..=30))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.damage"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut mv.damage).range(0..=1000))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.chip_damage"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut mv.chip_damage).range(0..=500))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.guard_damage"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut mv.guard_damage).range(0..=1000))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.stamina_cost"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut mv.stamina_cost).range(0..=1000))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.hitstop"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut mv.hitstop_frames).range(0..=60))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.hitstun"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut mv.hitstun_frames).range(0..=120))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.blockstun"));
                                        move_changed |= ui
                                            .add(egui::DragValue::new(&mut mv.blockstun_frames).range(0..=120))
                                            .changed();
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.pushback_hit"));
                                        move_changed |= drag_fix(ui, &mut mv.pushback_on_hit, 0.01, 0.0..=5.0);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.pushback_block"));
                                        move_changed |= drag_fix(ui, &mut mv.pushback_on_block, 0.01, 0.0..=5.0);
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.launch_vel_y"));
                                        move_changed |= drag_fix(ui, &mut mv.launch_vel_y, 0.005, 0.0..=0.8);
                                        ui.end_row();

                                        if mv.kind == MoveKind::Projectile {
                                            ui.label(i18n.get(locale, "editor.projectile_speed"));
                                            move_changed |= drag_fix(ui, &mut mv.projectile_speed, 0.01, 0.05..=1.5);
                                            ui.end_row();

                                            ui.label(i18n.get(locale, "editor.projectile_radius"));
                                            move_changed |= drag_fix(ui, &mut mv.projectile_radius, 0.005, 0.05..=1.0);
                                            ui.end_row();

                                            ui.label(i18n.get(locale, "editor.projectile_lifetime"));
                                            move_changed |= ui
                                                .add(egui::DragValue::new(&mut mv.projectile_lifetime_frames).range(1..=300))
                                                .changed();
                                            ui.end_row();
                                        }
                                    });

                                ui.horizontal(|ui| {
                                    move_changed |= ui
                                        .checkbox(&mut mv.air_ok, i18n.get(locale, "editor.air_ok"))
                                        .changed();
                                    move_changed |= ui
                                        .checkbox(
                                            &mut mv.cancel_into_dash_on_hit,
                                            i18n.get(locale, "editor.cancel_dash_on_hit"),
                                        )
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

                        // 5. Visuals & Shaders (visuals.toml — client-only)
                        egui::CollapsingHeader::new(i18n.get(locale, "editor.visual_section"))
                            .default_open(false)
                            .show(ui, |ui| {
                                let v = &mut pack.visuals;
                                egui::ComboBox::from_label(i18n.get(locale, "editor.filter_preset"))
                                    .selected_text(i18n.get(locale, filter_key(v.filter_preset)))
                                    .show_ui(ui, |ui| {
                                        for preset in kairos_mod::PostFilterPreset::ALL {
                                            ui.selectable_value(
                                                &mut v.filter_preset,
                                                preset,
                                                i18n.get(locale, filter_key(preset)),
                                            );
                                        }
                                    });

                                ui.checkbox(
                                    &mut v.outline_enabled,
                                    i18n.get(locale, "editor.outline_enabled"),
                                );

                                egui::Grid::new("kairos_visuals_grid")
                                    .num_columns(2)
                                    .spacing([8.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label(i18n.get(locale, "editor.outline_thickness"));
                                        ui.add(
                                            egui::Slider::new(&mut v.outline_thickness, 0.0..=0.06)
                                                .fixed_decimals(3),
                                        );
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.outline_color"));
                                        let mut rgb = v.outline_rgb_u8();
                                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                                            v.set_outline_rgb_u8(rgb);
                                        }
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.cel_bands"));
                                        ui.add(egui::Slider::new(&mut v.cel_bands, 2..=6));
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.cel_smoothness"));
                                        ui.add(
                                            egui::Slider::new(&mut v.cel_smoothness, 0.01..=0.4)
                                                .fixed_decimals(2),
                                        );
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.rim_strength"));
                                        ui.add(
                                            egui::Slider::new(&mut v.rim_strength, 0.0..=1.0)
                                                .fixed_decimals(2),
                                        );
                                        ui.end_row();

                                        ui.label(i18n.get(locale, "editor.shadow_intensity"));
                                        ui.add(
                                            egui::Slider::new(&mut v.shadow_intensity, 0.0..=1.0)
                                                .fixed_decimals(2),
                                        );
                                        ui.end_row();
                                    });

                                ui.separator();
                                if ui.button(i18n.get(locale, "editor.save_visuals")).clicked() {
                                    match pack.save_visuals_toml() {
                                        Ok(()) => {
                                            self.status_msg = Some(
                                                i18n.get(locale, "editor.save_visuals_ok").to_owned(),
                                            );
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

fn kind_key(kind: MoveKind) -> &'static str {
    match kind {
        MoveKind::Melee => "editor.kind_melee",
        MoveKind::Projectile => "editor.kind_projectile",
        MoveKind::Throw => "editor.kind_throw",
        MoveKind::CommandGrab => "editor.kind_command_grab",
    }
}

fn filter_key(preset: kairos_mod::PostFilterPreset) -> &'static str {
    match preset {
        kairos_mod::PostFilterPreset::None => "editor.filter_none",
        kairos_mod::PostFilterPreset::SwissBrutalist => "editor.filter_swiss",
        kairos_mod::PostFilterPreset::AnimeCel => "editor.filter_anime",
        kairos_mod::PostFilterPreset::ComicHalftone => "editor.filter_comic",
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
        editor.preview_frame = cfg.movesets[0].moves[0].startup_frames;

        let cap = editor.apply_preview_pose(&mut state, &cfg);
        assert!(cap.is_some());
        assert!(matches!(
            state.fighters[0].state,
            FighterState::Attack {
                move_id: 0,
                elapsed,
                has_connected: false
            } if elapsed == cfg.movesets[0].moves[0].startup_frames
        ));

        editor.preview_mode = false;
        let cap_off = editor.apply_preview_pose(&mut state, &cfg);
        assert!(cap_off.is_none());
        assert_eq!(state.fighters[0].state, FighterState::Idle);
    }
}
