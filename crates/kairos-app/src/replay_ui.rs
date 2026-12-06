use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use kairos_net::{DesyncReportInput, LogicModEntry, ReplayFile, ReplayPlayer, export_desync_report};
use kairos_render::camera::CameraMode;
use kairos_sim::SimConfig;

use crate::i18n::{I18n, Locale};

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
        sim_cfg: &SimConfig,
        active_seed: u64,
        active_frame: u32,
        active_inputs: &[[u32; 2]],
        logic_mods: &[LogicModEntry],
    ) {
        if !self.open {
            return;
        }

        let title = i18n.get(locale, "replay.title").to_owned();
        egui::Window::new(title)
            .default_width(430.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(i18n.get(locale, "replay.refresh_list")).clicked() {
                        self.refresh_list();
                    }
                    if !self.available_files.is_empty()
                        && ui.button(i18n.get(locale, "replay.load_btn")).clicked()
                        && let Some(entry) = self.available_files.get(self.selected_idx)
                    {
                        match ReplayFile::load_from_path(&entry.path) {
                            Ok(rep) => {
                                self.player = Some(ReplayPlayer::new(rep, sim_cfg.clone()));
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
                    if ui.button(i18n.get(locale, "replay.open_folder")).clicked() {
                        if let Err(err) = self.open_replays_folder() {
                            self.status_msg = Some(err);
                        }
                    }
                    if ui.button(i18n.get(locale, "replay.export_desync")).clicked() {
                        let (seed, frame, inputs, mods): (u64, u32, &[[u32; 2]], &[LogicModEntry]) =
                            if let Some(ref p) = self.player {
                                (
                                    p.replay.seed,
                                    p.current_frame(),
                                    &p.replay.inputs,
                                    &p.replay.logic_mods,
                                )
                            } else {
                                (active_seed, active_frame, active_inputs, logic_mods)
                            };
                        let tag = timestamp_tag();
                        match export_desync_report(
                            &self.reports_dir,
                            &tag,
                            DesyncReportInput {
                                engine_version: kairos_net::ENGINE_PROTOCOL_VERSION,
                                mod_api_version: 1,
                                seed,
                                desync_frame: frame,
                                local_checksum: None,
                                remote_checksum: None,
                                logic_mods: mods,
                                inputs,
                            },
                        ) {
                            Ok(out_dir) => {
                                self.status_msg = Some(i18n.format(
                                    locale,
                                    "replay.desync_exported",
                                    &[("path", &out_dir.display().to_string())],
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

                if self.available_files.is_empty() {
                    ui.label(i18n.get(locale, "replay.no_replays"));
                } else {
                    egui::ScrollArea::vertical().max_height(130.0).show(ui, |ui| {
                        for (idx, entry) in self.available_files.iter().enumerate() {
                            ui.selectable_value(&mut self.selected_idx, idx, &entry.display_label);
                        }
                    });
                }

                ui.separator();

                ui.horizontal(|ui| {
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
                });
                ui.checkbox(
                    &mut self.show_debug_overlay,
                    i18n.get(locale, "replay.show_hitboxes"),
                );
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

                    ui.horizontal(|ui| {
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
                    });

                    ui.horizontal(|ui| {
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
                    ui.separator();
                    ui.label(msg);
                }
            });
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
