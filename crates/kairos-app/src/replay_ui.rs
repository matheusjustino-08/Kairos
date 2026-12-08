use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use kairos_mod::BaseModPack;
use kairos_net::{DesyncReportInput, LogicModEntry, ReplayFile, ReplayPlayer, export_desync_report};
use kairos_render::camera::CameraMode;
use kairos_sim::SimConfig;

use crate::i18n::{I18n, Locale};
use crate::ui_screens::compute_main_menu_zones;
use crate::ui_theme::{
    BG_PANEL, BG_PANEL_ELEVATED, HAIRLINE, HAIRLINE_BRIGHT, SIGNAL_ACCENT, STAMINA_CYAN,
    TEXT_MUTED, TEXT_PRIMARY, font_body, font_display, font_mono, kairos_window_frame,
};
use crate::ui_widgets::{draw_chamfered_rect, draw_vignette_scrim, fullscreen_overlay_area};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ReplayCameraChoice {
    P1Shoulder,
    P2Shoulder,
    Broadcast,
    FreeOrbit,
}

#[derive(Clone, Debug)]
pub struct ReplayListEntry {
    pub path: PathBuf,
    pub display_label: String,
}

#[derive(Debug)]
pub struct ReplayUiState {
    pub open: bool,
    pub replays_dir: PathBuf,
    pub reports_dir: PathBuf,
    pub available_files: Vec<ReplayListEntry>,
    pub selected_idx: usize,
    pub player: Option<ReplayPlayer>,
    pub playback_speed: f32,
    pub show_debug_overlay: bool,
    pub camera_choice: ReplayCameraChoice,
    pub orbit_yaw: f32,
    pub orbit_pitch: f32,
    pub orbit_dist: f32,
    pub status_msg: Option<String>,
}

impl ReplayUiState {
    pub fn new(replays_dir: PathBuf, reports_dir: PathBuf) -> Self {
        let mut s = Self {
            open: false,
            replays_dir,
            reports_dir,
            available_files: Vec::new(),
            selected_idx: 0,
            player: None,
            playback_speed: 1.0,
            show_debug_overlay: false,
            camera_choice: ReplayCameraChoice::P1Shoulder,
            orbit_yaw: 0.6,
            orbit_pitch: 0.35,
            orbit_dist: 7.5,
            status_msg: None,
        };
        s.refresh_list();
        s
    }

    pub fn refresh_list(&mut self) {
        self.available_files.clear();
        let mut paths = Vec::new();
        if let Ok(entries) = fs::read_dir(&self.replays_dir) {
            for ent in entries.flatten() {
                let p = ent.path();
                if p.extension().and_then(|e| e.to_str()) == Some("krep") {
                    paths.push(p);
                }
            }
        }
        paths.sort();
        paths.reverse();
        for p in paths {
            let fname = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("replay.krep")
                .to_owned();
            let display_label = match ReplayFile::load_from_path(&p) {
                Ok(rep) if !rep.p1_fighter_id.is_empty() && !rep.p2_fighter_id.is_empty() => {
                    let w = match rep.winner {
                        0 => format!("W:{}", rep.p1_fighter_id.to_uppercase()),
                        1 => format!("W:{}", rep.p2_fighter_id.to_uppercase()),
                        _ => "DRAW".to_owned(),
                    };
                    format!(
                        "{} vs {} @ {} [{}-{} {} | {}f]",
                        rep.p1_fighter_id.to_uppercase(),
                        rep.p2_fighter_id.to_uppercase(),
                        rep.arena_id,
                        rep.p1_rounds,
                        rep.p2_rounds,
                        w,
                        rep.inputs.len()
                    )
                }
                _ => fname,
            };
            self.available_files.push(ReplayListEntry {
                path: p,
                display_label,
            });
        }
        if self.selected_idx >= self.available_files.len() {
            self.selected_idx = 0;
        }
    }

    pub fn camera_mode(&self) -> CameraMode {
        match self.camera_choice {
            ReplayCameraChoice::P1Shoulder => CameraMode::BehindShoulder { player_index: 0 },
            ReplayCameraChoice::P2Shoulder => CameraMode::BehindShoulder { player_index: 1 },
            ReplayCameraChoice::Broadcast => CameraMode::Broadcast,
            ReplayCameraChoice::FreeOrbit => CameraMode::FreeOrbit {
                yaw_rad: self.orbit_yaw,
                pitch_rad: self.orbit_pitch,
                distance: self.orbit_dist,
            },
        }
    }

    pub fn open_replays_folder(&self) -> Result<(), String> {
        let _ = fs::create_dir_all(&self.replays_dir);
        #[cfg(target_os = "windows")]
        {
            Command::new("explorer")
                .arg(&self.replays_dir)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        #[cfg(not(target_os = "windows"))]
        {
            Command::new("xdg-open")
                .arg(&self.replays_dir)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        sim_cfg: &SimConfig,
        active_seed: u64,
        active_frame: u32,
        active_inputs: &[[u32; 2]],
        logic_mods: &[LogicModEntry],
    ) -> bool {
        if !self.open {
            return false;
        }
        let mut back_to_menu = false;

        if self.player.is_none() {
            let screen = ctx.content_rect();
            let zones = compute_main_menu_zones(screen, false);
            let s = zones.ui_scale;
            let pad_x = (40.0 * s).clamp(20.0, 52.0);
            fullscreen_overlay_area("kairos_replay_browser", egui::Order::Foreground).show(
                ctx,
                |ui| {
                    ui.set_clip_rect(screen);
                    let painter = ui.painter();
                    draw_vignette_scrim(painter, screen, false, 0.94);

                    let title_pos =
                        egui::Pos2::new(zones.top_bar.min.x + pad_x, zones.top_bar.min.y + 18.0 * s);
                    painter.text(
                        title_pos,
                        egui::Align2::LEFT_TOP,
                        i18n.get(locale, "replay.title").to_uppercase(),
                        font_display((34.0 * s).clamp(24.0, 40.0)),
                        SIGNAL_ACCENT,
                    );
                    painter.text(
                        egui::Pos2::new(title_pos.x, title_pos.y + (38.0 * s).clamp(26.0, 44.0)),
                        egui::Align2::LEFT_TOP,
                        i18n.get(locale, "replay.screen_subtitle"),
                        font_body((13.0 * s).clamp(11.0, 15.0)),
                        TEXT_MUTED,
                    );

                    let back_w = (128.0 * s).clamp(96.0, 150.0);
                    let back_h = (34.0 * s).clamp(28.0, 38.0);
                    let back_rect = egui::Rect::from_min_size(
                        egui::Pos2::new(
                            zones.top_bar.max.x - pad_x - back_w,
                            zones.top_bar.center().y - back_h * 0.5,
                        ),
                        egui::Vec2::new(back_w, back_h),
                    );
                    let back_resp = ui.interact(
                        back_rect,
                        ui.make_persistent_id("replay_back_btn"),
                        egui::Sense::click(),
                    );
                    draw_chamfered_rect(
                        ui.painter(),
                        back_rect,
                        6.0,
                        if back_resp.hovered() {
                            BG_PANEL_ELEVATED
                        } else {
                            BG_PANEL
                        },
                        egui::Stroke::new(
                            1.0,
                            if back_resp.hovered() {
                                SIGNAL_ACCENT
                            } else {
                                HAIRLINE_BRIGHT
                            },
                        ),
                    );
                    ui.painter().text(
                        back_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{} (ESC)", i18n.get(locale, "replay.back_btn")),
                        font_body((12.5 * s).clamp(11.0, 14.0)),
                        TEXT_PRIMARY,
                    );
                    if back_resp.clicked() {
                        back_to_menu = true;
                    }

                    let content_rect = egui::Rect::from_min_max(
                        egui::Pos2::new(
                            zones.content_area.min.x + pad_x,
                            zones.content_area.min.y + 8.0,
                        ),
                        egui::Pos2::new(
                            zones.content_area.max.x - pad_x,
                            zones.content_area.max.y - 8.0,
                        ),
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                        ui.set_clip_rect(content_rect);
                        egui::Frame::NONE
                            .fill(BG_PANEL)
                            .stroke(egui::Stroke::new(1.0, HAIRLINE))
                            .inner_margin(egui::Margin::same(16))
                            .show(ui, |ui| {
                                ui.set_min_width((content_rect.width() - 36.0).max(240.0));
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button(i18n.get(locale, "replay.refresh_list")).clicked() {
                                        self.refresh_list();
                                    }
                                    if !self.available_files.is_empty()
                                        && ui.button(i18n.get(locale, "replay.load_btn")).clicked()
                                        && let Some(entry) =
                                            self.available_files.get(self.selected_idx)
                                    {
                                        match ReplayFile::load_from_path(&entry.path) {
                                            Ok(rep) => {
                                                let replay_cfg = if !rep.p1_fighter_id.is_empty()
                                                    && !rep.p2_fighter_id.is_empty()
                                                {
                                                    pack.to_sim_config_with_arena(
                                                        &rep.p1_fighter_id,
                                                        &rep.p2_fighter_id,
                                                        &rep.arena_id,
                                                    )
                                                    .unwrap_or_else(|_| sim_cfg.clone())
                                                } else {
                                                    sim_cfg.clone()
                                                };
                                                self.player =
                                                    Some(ReplayPlayer::new(rep, replay_cfg));
                                            }
                                            Err(err) => {
                                                self.status_msg = Some(i18n.format(
                                                    locale,
                                                    "replay.desync_err",
                                                    &[("err", &err.to_string())],
                                                ));
                                            }
                                        }
                                    }
                                    if ui.button(i18n.get(locale, "replay.open_folder")).clicked()
                                        && let Err(err) = self.open_replays_folder()
                                    {
                                        self.status_msg = Some(err);
                                    }
                                    if ui.button(i18n.get(locale, "replay.export_desync")).clicked() {
                                        let tag = timestamp_tag();
                                        match export_desync_report(
                                            &self.reports_dir,
                                            &tag,
                                            DesyncReportInput {
                                                engine_version: kairos_net::ENGINE_PROTOCOL_VERSION,
                                                mod_api_version: 1,
                                                seed: active_seed,
                                                desync_frame: active_frame,
                                                local_checksum: None,
                                                remote_checksum: None,
                                                logic_mods,
                                                inputs: active_inputs,
                                            },
                                        ) {
                                            Ok(out_dir) => {
                                                self.status_msg = Some(i18n.format(
                                                    locale,
                                                    "replay.desync_exported",
                                                    &[(
                                                        "path",
                                                        &out_dir.display().to_string(),
                                                    )],
                                                ));
                                            }
                                            Err(err) => {
                                                self.status_msg = Some(i18n.format(
                                                    locale,
                                                    "replay.desync_err",
                                                    &[("err", &err.to_string())],
                                                ));
                                            }
                                        }
                                    }
                                });

                                ui.separator();
                                if self.available_files.is_empty() {
                                    ui.label(i18n.get(locale, "replay.no_replays"));
                                } else {
                                    let list_h = (content_rect.height() - 150.0).max(120.0);
                                    egui::ScrollArea::vertical()
                                        .id_salt("kairos_replay_list_scroll")
                                        .max_height(list_h)
                                        .show(ui, |ui| {
                                            for (idx, entry) in
                                                self.available_files.iter().enumerate()
                                            {
                                                ui.selectable_value(
                                                    &mut self.selected_idx,
                                                    idx,
                                                    &entry.display_label,
                                                );
                                            }
                                        });
                                }

                                if let Some(msg) = &self.status_msg {
                                    ui.separator();
                                    ui.colored_label(STAMINA_CYAN, msg);
                                }
                            });
                    });

                    ui.painter().text(
                        egui::Pos2::new(zones.hints_rect.min.x + pad_x, zones.hints_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        format!("ESC: {}", i18n.get(locale, "replay.back_btn")),
                        font_mono((11.0 * s).clamp(10.0, 12.5)),
                        TEXT_MUTED,
                    );
                },
            );
            return back_to_menu;
        }

        // Compact dark bottom transport bar during active replay playback
        egui::Area::new(egui::Id::unique("kairos_replay_transport"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_BOTTOM, egui::Vec2::new(0.0, -14.0))
            .show(ctx, |ui| {
                kairos_window_frame().show(ui, |ui| {
                    ui.set_min_width((ctx.content_rect().width() * 0.72).clamp(440.0, 780.0));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(i18n.get(locale, "replay.back_btn")).clicked() {
                            back_to_menu = true;
                        }
                        ui.separator();
                        ui.label(i18n.get(locale, "replay.camera_label"));
                        ui.selectable_value(
                            &mut self.camera_choice,
                            ReplayCameraChoice::P1Shoulder,
                            i18n.get(locale, "replay.camera_p1"),
                        );
                        ui.selectable_value(
                            &mut self.camera_choice,
                            ReplayCameraChoice::P2Shoulder,
                            i18n.get(locale, "replay.camera_p2"),
                        );
                        ui.selectable_value(
                            &mut self.camera_choice,
                            ReplayCameraChoice::Broadcast,
                            i18n.get(locale, "hud.cam_broadcast"),
                        );
                        ui.selectable_value(
                            &mut self.camera_choice,
                            ReplayCameraChoice::FreeOrbit,
                            i18n.get(locale, "replay.camera_free"),
                        );
                        ui.checkbox(
                            &mut self.show_debug_overlay,
                            i18n.get(locale, "replay.show_hitboxes"),
                        );
                    });
                    if self.camera_choice == ReplayCameraChoice::FreeOrbit {
                        ui.horizontal(|ui| {
                            ui.add(egui::Slider::new(&mut self.orbit_yaw, -3.14..=3.14));
                            ui.add(egui::Slider::new(&mut self.orbit_pitch, -0.5..=1.1));
                            ui.add(egui::Slider::new(&mut self.orbit_dist, 3.0..=15.0));
                        });
                    }
                    if let Some(player) = &mut self.player {
                        ui.separator();
                        let cur = player.current_frame();
                        let total = player.total_frames();
                        ui.horizontal(|ui| {
                            ui.label(i18n.format(
                                locale,
                                "replay.frame_progress",
                                &[("cur", &cur.to_string()), ("total", &total.to_string())],
                            ));
                            let mut scrub = cur;
                            if ui.add(egui::Slider::new(&mut scrub, 0..=total)).changed() {
                                player.paused = true;
                                player.seek_to_frame(scrub);
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            let key = if player.paused {
                                "replay.play"
                            } else {
                                "replay.pause"
                            };
                            if ui.button(i18n.get(locale, key)).clicked() {
                                player.paused = !player.paused;
                            }
                            if ui.button(i18n.get(locale, "replay.step_back")).clicked() {
                                player.step_back_one();
                            }
                            if ui.button(i18n.get(locale, "replay.step_forward")).clicked() {
                                player.step_forward_one();
                            }
                            if ui.button(i18n.get(locale, "replay.prev_round")).clicked() {
                                player.jump_prev_round();
                            }
                            if ui.button(i18n.get(locale, "replay.next_round")).clicked() {
                                player.jump_next_round();
                            }
                            ui.separator();
                            ui.label(i18n.get(locale, "replay.speed_label"));
                            for spd in [0.25_f32, 0.5, 1.0, 2.0] {
                                ui.selectable_value(
                                    &mut self.playback_speed,
                                    spd,
                                    format!("{spd:.2}x"),
                                );
                            }
                        });
                        ui.horizontal(|ui| {
                            if let Some(ref tk) = player.takeover {
                                ui.colored_label(
                                    egui::Color32::from_rgb(100, 220, 140),
                                    i18n.format(
                                        locale,
                                        "replay.takeover_active",
                                        &[
                                            ("player", &(tk.player_index + 1).to_string()),
                                            ("frame", &tk.anchor_frame.to_string()),
                                        ],
                                    ),
                                );
                                if ui.button(i18n.get(locale, "replay.return_paused")).clicked() {
                                    player.return_to_paused_frame();
                                }
                            } else if player.paused {
                                if ui.button(i18n.get(locale, "replay.takeover_p1")).clicked() {
                                    player.start_takeover(0);
                                    self.camera_choice = ReplayCameraChoice::P1Shoulder;
                                }
                                if ui.button(i18n.get(locale, "replay.takeover_p2")).clicked() {
                                    player.start_takeover(1);
                                    self.camera_choice = ReplayCameraChoice::P2Shoulder;
                                }
                            }
                        });
                    }
                    if let Some(msg) = &self.status_msg {
                        ui.label(msg);
                    }
                });
            });
        back_to_menu
    }
}

pub fn auto_save_replay_file(
    replays_dir: &Path,
    seed: u64,
    logic_mods: Vec<LogicModEntry>,
    inputs: Vec<[u32; 2]>,
    p1_fighter_id: &str,
    p2_fighter_id: &str,
    arena_id: &str,
    winner: Option<usize>,
    p1_rounds: u8,
    p2_rounds: u8,
    round_start_frames: Vec<u32>,
) -> Option<PathBuf> {
    if inputs.is_empty() {
        return None;
    }
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let replay = ReplayFile {
        engine_version: kairos_net::ENGINE_PROTOCOL_VERSION.to_owned(),
        mod_api_version: 1,
        seed,
        logic_mods,
        inputs,
        recorded_unix_secs: now_secs,
        p1_fighter_id: p1_fighter_id.to_owned(),
        p2_fighter_id: p2_fighter_id.to_owned(),
        arena_id: arena_id.to_owned(),
        winner: winner.map(|w| w.min(1) as u8).unwrap_or(255),
        p1_rounds,
        p2_rounds,
        round_start_frames: if round_start_frames.is_empty() {
            vec![0]
        } else {
            round_start_frames
        },
    };
    replay.auto_save_in_dir(replays_dir).ok()
}

fn timestamp_tag() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".into())
}
