use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use kairos_mod::{BaseModPack, TriggerButton, TriggerContext};
use kairos_render::camera::CameraMode;
use kairos_sim::GameState;

use crate::i18n::{I18n, Locale};
use crate::input_router::NavAction;
use crate::mode::SessionMode;
use crate::ui_theme::{
    BG_PANEL, BG_PANEL_ELEVATED, DANGER_RED, GUARD_AMBER, HAIRLINE, HAIRLINE_BRIGHT,
    P1_DEFAULT_ACCENT, P2_DEFAULT_ACCENT, STAMINA_CYAN, TEXT_DARK, TEXT_MUTED, TEXT_PRIMARY,
    approach_exp, color_from_rgb, ease_out_expo, font_body, font_display, font_mono, with_alpha,
};
use crate::ui_widgets::{
    draw_chamfered_rect, draw_fighter_emblem, draw_footer_hints, draw_health_bar,
    draw_menu_button, draw_rating_bar, draw_resource_bar, draw_vignette_scrim,
    fullscreen_overlay_area,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PendingLaunchMode {
    LocalVersus,
    Training,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AppScreen {
    MainMenu,
    CharacterSelect {
        p1_idx: usize,
        p2_idx: usize,
        p1_ready: bool,
        p2_ready: bool,
        active_slot: usize,
    },
    InMatch {
        paused: bool,
        show_move_list: bool,
        move_list_player: usize,
        pause_cursor: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiScreenAction {
    None,
    PreviewMatchup { p1_id: String, p2_id: String },
    EnterMatch { p1_id: String, p2_id: String, training: bool },
    OpenOnlineLobby,
    OpenReplays,
    CycleLocale,
    ExitApp,
}

/// Manages screen state machine, explicit keyboard/gamepad focus indices, and 60 FPS UI animations.
pub struct UiFlowState {
    pub screen: AppScreen,
    pub main_cursor: usize,
    pub launch_mode: PendingLaunchMode,
    pub screen_enter_t: f32,
    pub stat_bar_anim: f32,
    pub orbit_yaw: f32,
    pub main_hover_anim: [f32; 6],
    pub pause_hover_anim: [f32; 6],
    pub p1_hp_trail: f32,
    pub p2_hp_trail: f32,
    pub pending_actions: Vec<UiScreenAction>,
}

impl Default for UiFlowState {
    fn default() -> Self {
        Self {
            screen: AppScreen::MainMenu,
            main_cursor: 0,
            launch_mode: PendingLaunchMode::LocalVersus,
            screen_enter_t: 0.0,
            stat_bar_anim: 1.0,
            orbit_yaw: 0.35,
            main_hover_anim: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            pause_hover_anim: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            p1_hp_trail: 1.0,
            p2_hp_trail: 1.0,
            pending_actions: Vec::new(),
        }
    }
}

impl UiFlowState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_menu_or_paused(&self) -> bool {
        match self.screen {
            AppScreen::MainMenu | AppScreen::CharacterSelect { .. } => true,
            AppScreen::InMatch { paused, .. } => paused,
        }
    }

    pub fn should_step_simulation(&self, active_mode: SessionMode) -> bool {
        if active_mode == SessionMode::Online {
            return true;
        }
        matches!(self.screen, AppScreen::InMatch { paused: false, .. })
    }

    pub fn override_camera_mode(&self) -> Option<CameraMode> {
        match self.screen {
            AppScreen::MainMenu => Some(CameraMode::FreeOrbit {
                yaw_rad: self.orbit_yaw,
                pitch_rad: 0.24,
                distance: 8.5,
            }),
            AppScreen::CharacterSelect { .. } => Some(CameraMode::FreeOrbit {
                yaw_rad: 1.57,
                pitch_rad: 0.16,
                distance: 6.8,
            }),
            AppScreen::InMatch { .. } => None,
        }
    }

    pub fn enter_screen(&mut self, next: AppScreen) {
        self.screen = next;
        self.screen_enter_t = 0.0;
        self.stat_bar_anim = 0.0;
    }

    pub fn open_character_select(&mut self, pack: &BaseModPack, p1_id: &str, p2_id: &str, mode: PendingLaunchMode) {
        let ids = pack.fighter_ids();
        let p1_idx = ids.iter().position(|id| *id == p1_id).unwrap_or(0);
        let p2_idx = ids.iter().position(|id| *id == p2_id).unwrap_or(ids.len().saturating_sub(1));
        self.launch_mode = mode;
        self.enter_screen(AppScreen::CharacterSelect {
            p1_idx,
            p2_idx,
            p1_ready: false,
            p2_ready: false,
            active_slot: 0,
        });
    }

    pub fn update_visuals(&mut self, dt: f32, state: &GameState, p1_max_hp: f32, p2_max_hp: f32) {
        self.screen_enter_t = (self.screen_enter_t + dt * 4.2).min(1.0);
        self.stat_bar_anim = (self.stat_bar_anim + dt * 3.6).min(1.0);
        self.orbit_yaw = (self.orbit_yaw + dt * 0.14) % std::f32::consts::TAU;

        for i in 0..6 {
            let target_main = if i == self.main_cursor { 1.0 } else { 0.0 };
            self.main_hover_anim[i] = approach_exp(self.main_hover_anim[i], target_main, 16.0, dt);

            let pause_cursor = match self.screen {
                AppScreen::InMatch { pause_cursor, .. } => pause_cursor,
                _ => 0,
            };
            let target_pause = if i == pause_cursor { 1.0 } else { 0.0 };
            self.pause_hover_anim[i] = approach_exp(self.pause_hover_anim[i], target_pause, 16.0, dt);
        }

        let p1_ratio = ((state.fighters[0].hp as f32) / p1_max_hp.max(1.0)).clamp(0.0, 1.0);
        let p2_ratio = ((state.fighters[1].hp as f32) / p2_max_hp.max(1.0)).clamp(0.0, 1.0);
        if p1_ratio > self.p1_hp_trail {
            self.p1_hp_trail = p1_ratio;
        } else {
            self.p1_hp_trail = approach_exp(self.p1_hp_trail, p1_ratio, 3.8, dt);
        }
        if p2_ratio > self.p2_hp_trail {
            self.p2_hp_trail = p2_ratio;
        } else {
            self.p2_hp_trail = approach_exp(self.p2_hp_trail, p2_ratio, 3.8, dt);
        }
    }

    /// Consumes queued keyboard/gamepad [`NavAction`]s deterministically.
    pub fn apply_nav_actions(
        &mut self,
        actions: &[NavAction],
        pack: &BaseModPack,
        current_p1: &str,
        current_p2: &str,
    ) {
        for &act in actions {
            match act {
                NavAction::CycleLanguage => {
                    self.pending_actions.push(UiScreenAction::CycleLocale);
                }
                _ => self.handle_single_nav(act, pack, current_p1, current_p2),
            }
        }
    }

    fn handle_single_nav(
        &mut self,
        act: NavAction,
        pack: &BaseModPack,
        current_p1: &str,
        current_p2: &str,
    ) {
        let fighter_ids = pack.fighter_ids();
        let fighter_count = fighter_ids.len().max(1);

        match &mut self.screen {
            AppScreen::MainMenu => match act {
                NavAction::Up => self.main_cursor = (self.main_cursor + 5) % 6,
                NavAction::Down => self.main_cursor = (self.main_cursor + 1) % 6,
                NavAction::Confirm => {
                    self.trigger_main_menu_item(self.main_cursor, pack, current_p1, current_p2);
                }
                _ => {}
            },
            AppScreen::CharacterSelect {
                p1_idx,
                p2_idx,
                p1_ready,
                p2_ready,
                active_slot,
            } => match act {
                NavAction::Left => {
                    if *active_slot == 0 {
                        *p1_idx = (*p1_idx + fighter_count - 1) % fighter_count;
                        *p1_ready = false;
                    } else {
                        *p2_idx = (*p2_idx + fighter_count - 1) % fighter_count;
                        *p2_ready = false;
                    }
                    let next_p1 = fighter_ids[*p1_idx].to_owned();
                    let next_p2 = fighter_ids[*p2_idx].to_owned();
                    self.stat_bar_anim = 0.0;
                    self.pending_actions.push(UiScreenAction::PreviewMatchup {
                        p1_id: next_p1,
                        p2_id: next_p2,
                    });
                }
                NavAction::Right => {
                    if *active_slot == 0 {
                        *p1_idx = (*p1_idx + 1) % fighter_count;
                        *p1_ready = false;
                    } else {
                        *p2_idx = (*p2_idx + 1) % fighter_count;
                        *p2_ready = false;
                    }
                    let next_p1 = fighter_ids[*p1_idx].to_owned();
                    let next_p2 = fighter_ids[*p2_idx].to_owned();
                    self.stat_bar_anim = 0.0;
                    self.pending_actions.push(UiScreenAction::PreviewMatchup {
                        p1_id: next_p1,
                        p2_id: next_p2,
                    });
                }
                NavAction::Up | NavAction::Down | NavAction::Secondary => {
                    *active_slot = 1 - *active_slot;
                }
                NavAction::Confirm => {
                    if !*p1_ready {
                        *p1_ready = true;
                        *active_slot = 1;
                    } else if !*p2_ready {
                        *p2_ready = true;
                    } else {
                        let sel_p1 = fighter_ids[*p1_idx].to_owned();
                        let sel_p2 = fighter_ids[*p2_idx].to_owned();
                        let training = self.launch_mode == PendingLaunchMode::Training;
                        self.enter_screen(AppScreen::InMatch {
                            paused: false,
                            show_move_list: false,
                            move_list_player: 0,
                            pause_cursor: 0,
                        });
                        self.pending_actions.push(UiScreenAction::EnterMatch {
                            p1_id: sel_p1,
                            p2_id: sel_p2,
                            training,
                        });
                    }
                }
                NavAction::Back => {
                    if *p2_ready {
                        *p2_ready = false;
                        *active_slot = 1;
                    } else if *p1_ready {
                        *p1_ready = false;
                        *active_slot = 0;
                    } else {
                        self.enter_screen(AppScreen::MainMenu);
                    }
                }
                _ => {}
            },
            AppScreen::InMatch {
                paused,
                show_move_list,
                move_list_player,
                pause_cursor,
            } => match act {
                NavAction::Pause => {
                    if *show_move_list {
                        *show_move_list = false;
                    } else {
                        *paused = !*paused;
                        *pause_cursor = 0;
                    }
                }
                NavAction::Back if *paused => {
                    if *show_move_list {
                        *show_move_list = false;
                    } else {
                        *paused = false;
                    }
                }
                NavAction::Up if *paused && !*show_move_list => {
                    *pause_cursor = (*pause_cursor + 5) % 6;
                }
                NavAction::Down if *paused && !*show_move_list => {
                    *pause_cursor = (*pause_cursor + 1) % 6;
                }
                NavAction::Left | NavAction::Right | NavAction::Secondary
                    if *paused && *show_move_list =>
                {
                    *move_list_player = 1 - *move_list_player;
                }
                NavAction::Confirm if *paused && !*show_move_list => {
                    let chosen = *pause_cursor;
                    self.trigger_pause_item(chosen, pack, current_p1, current_p2);
                }
                _ => {}
            },
        }
    }

    fn trigger_main_menu_item(
        &mut self,
        idx: usize,
        pack: &BaseModPack,
        current_p1: &str,
        current_p2: &str,
    ) {
        match idx {
            0 => self.open_character_select(pack, current_p1, current_p2, PendingLaunchMode::LocalVersus),
            1 => self.open_character_select(pack, current_p1, current_p2, PendingLaunchMode::Training),
            2 => {
                self.enter_screen(AppScreen::InMatch {
                    paused: false,
                    show_move_list: false,
                    move_list_player: 0,
                    pause_cursor: 0,
                });
                self.pending_actions.push(UiScreenAction::OpenOnlineLobby);
            }
            3 => {
                self.enter_screen(AppScreen::InMatch {
                    paused: false,
                    show_move_list: false,
                    move_list_player: 0,
                    pause_cursor: 0,
                });
                self.pending_actions.push(UiScreenAction::OpenReplays);
            }
            4 => self.pending_actions.push(UiScreenAction::CycleLocale),
            _ => self.pending_actions.push(UiScreenAction::ExitApp),
        }
    }

    fn trigger_pause_item(
        &mut self,
        idx: usize,
        pack: &BaseModPack,
        current_p1: &str,
        current_p2: &str,
    ) {
        match idx {
            0 => {
                if let AppScreen::InMatch { paused, show_move_list, .. } = &mut self.screen {
                    *paused = false;
                    *show_move_list = false;
                }
            }
            1 => {
                if let AppScreen::InMatch { show_move_list, .. } = &mut self.screen {
                    *show_move_list = true;
                }
            }
            2 => self.open_character_select(pack, current_p1, current_p2, self.launch_mode),
            3 => self.pending_actions.push(UiScreenAction::CycleLocale),
            4 => self.enter_screen(AppScreen::MainMenu),
            _ => self.pending_actions.push(UiScreenAction::ExitApp),
        }
    }

    pub fn drain_actions(&mut self) -> Vec<UiScreenAction> {
        std::mem::take(&mut self.pending_actions)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        state: &GameState,
        p1_id: &str,
        p2_id: &str,
        active_mode: SessionMode,
        gamepad_count: usize,
        technical_overlay_open: bool,
    ) {
        match self.screen {
            AppScreen::MainMenu => {
                self.draw_main_menu(ctx, locale, i18n, pack, p1_id, p2_id, gamepad_count);
            }
            AppScreen::CharacterSelect { .. } => {
                self.draw_character_select(ctx, locale, i18n, pack);
            }
            AppScreen::InMatch { paused, show_move_list, .. } => {
                if !technical_overlay_open {
                    self.draw_combat_hud(ctx, locale, i18n, pack, state, p1_id, p2_id, active_mode);
                }
                if paused {
                    if show_move_list {
                        self.draw_move_list_overlay(ctx, locale, i18n, pack, p1_id, p2_id);
                    } else {
                        self.draw_pause_overlay(ctx, locale, i18n, pack, p1_id, p2_id);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_main_menu(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        p1_id: &str,
        p2_id: &str,
        gamepad_count: usize,
    ) {
        let screen = ctx.content_rect();
        let lang = locale.as_code();
        let enter_slide = (1.0 - ease_out_expo(self.screen_enter_t)) * -36.0;
        let p1_accent = color_from_rgb(pack.fighter_profile(p1_id).accent_rgb());

        fullscreen_overlay_area("kairos_main_menu", egui::Order::Middle).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let painter = ui.painter();
            draw_vignette_scrim(painter, screen, true, 0.88);

            let left_x = screen.min.x + 56.0 + enter_slide;
            let header_y = screen.min.y + 44.0;

            painter.text(
                Pos2::new(left_x, header_y),
                Align2::LEFT_TOP,
                "KAIROS",
                font_display(64.0),
                TEXT_PRIMARY,
            );
            painter.line_segment(
                [
                    Pos2::new(left_x, header_y + 72.0),
                    Pos2::new(left_x + 310.0, header_y + 72.0),
                ],
                Stroke::new(2.0, p1_accent),
            );
            painter.text(
                Pos2::new(left_x, header_y + 82.0),
                Align2::LEFT_TOP,
                i18n.get(locale, "menu.tagline"),
                font_mono(11.0),
                TEXT_MUTED,
            );

            // Active mod & controller badge top-right
            let badge_txt = i18n.format(
                locale,
                "menu.mod_badge",
                &[
                    ("mod_name", pack.mod_name(lang)),
                    ("lang", &lang.to_uppercase()),
                ],
            );
            let pad_txt = i18n.format(
                locale,
                "menu.controller_hint",
                &[("count", &gamepad_count.to_string())],
            );
            let badge_rect = Rect::from_min_size(
                Pos2::new(screen.max.x - 380.0, screen.min.y + 28.0),
                Vec2::new(344.0, 52.0),
            );
            draw_chamfered_rect(
                painter,
                badge_rect,
                8.0,
                BG_PANEL,
                Stroke::new(1.0, HAIRLINE),
            );
            painter.text(
                Pos2::new(badge_rect.max.x - 16.0, badge_rect.min.y + 16.0),
                Align2::RIGHT_CENTER,
                badge_txt,
                font_mono(11.0),
                p1_accent,
            );
            painter.text(
                Pos2::new(badge_rect.max.x - 16.0, badge_rect.min.y + 36.0),
                Align2::RIGHT_CENTER,
                pad_txt,
                font_mono(10.5),
                TEXT_MUTED,
            );

            let items: [(&str, Option<String>, Color32); 6] = [
                (i18n.get(locale, "menu.play_local"), None, p1_accent),
                (i18n.get(locale, "menu.training_mode"), None, STAMINA_CYAN),
                (i18n.get(locale, "menu.online_p2p"), None, P1_DEFAULT_ACCENT),
                (i18n.get(locale, "menu.replays"), None, TEXT_PRIMARY),
                (
                    i18n.get(locale, "menu.language"),
                    Some(lang.to_uppercase()),
                    GUARD_AMBER,
                ),
                (i18n.get(locale, "menu.quit"), None, DANGER_RED),
            ];

            let btn_w = 340.0_f32.min(screen.width() * 0.36);
            let btn_h = 50.0;
            let start_y = (screen.min.y + 185.0).min(screen.center().y - 160.0);
            let mut clicked_idx = None;
            let mut hovered_idx = None;

            for (i, (label, sub, accent)) in items.iter().enumerate() {
                let rect = Rect::from_min_size(
                    Pos2::new(left_x, start_y + (i as f32) * (btn_h + 10.0)),
                    Vec2::new(btn_w, btn_h),
                );
                let (clicked, hovered) = draw_menu_button(
                    ui,
                    &format!("main_btn_{i}"),
                    rect,
                    label,
                    sub.as_deref(),
                    self.main_cursor == i,
                    self.main_hover_anim[i],
                    *accent,
                );
                if hovered {
                    hovered_idx = Some(i);
                }
                if clicked {
                    clicked_idx = Some(i);
                }
            }
            if let Some(h) = hovered_idx {
                self.main_cursor = h;
            }
            if let Some(c) = clicked_idx {
                self.main_cursor = c;
                self.trigger_main_menu_item(c, pack, p1_id, p2_id);
            }

            let footer = Rect::from_min_max(Pos2::new(screen.min.x, screen.max.y - 46.0), screen.max);
            draw_footer_hints(
                ui.painter(),
                footer,
                &[
                    ("WASD / DPAD", i18n.get(locale, "nav.move_cursor")),
                    ("ENTER / A", i18n.get(locale, "nav.confirm")),
                    ("F9", i18n.get(locale, "nav.cycle_lang")),
                ],
            );
        });
    }

    fn draw_character_select(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
    ) {
        let fighter_ids: Vec<String> = pack.fighter_ids().into_iter().map(str::to_owned).collect();
        if fighter_ids.is_empty() {
            return;
        }
        let (mut p1_idx, mut p2_idx, mut p1_ready, mut p2_ready, mut active_slot) = match self.screen {
            AppScreen::CharacterSelect {
                p1_idx,
                p2_idx,
                p1_ready,
                p2_ready,
                active_slot,
            } => (
                p1_idx % fighter_ids.len(),
                p2_idx % fighter_ids.len(),
                p1_ready,
                p2_ready,
                active_slot.min(1),
            ),
            _ => return,
        };

        let screen = ctx.content_rect();
        let lang = locale.as_code();
        let slide = (1.0 - ease_out_expo(self.screen_enter_t)) * 32.0;
        let bar_anim = ease_out_expo(self.stat_bar_anim);

        let mut preview_dirty = false;
        let mut trigger_enter_match = false;
        let mut go_back = false;

        fullscreen_overlay_area("kairos_char_select", egui::Order::Middle).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let painter = ui.painter();
            draw_vignette_scrim(painter, screen, false, 0.52);

            // Top editorial header
            let top_bar = Rect::from_min_size(screen.min, Vec2::new(screen.width(), 64.0));
            painter.rect_filled(top_bar, 0.0, BG_PANEL);
            painter.line_segment(
                [Pos2::new(top_bar.min.x, top_bar.max.y), top_bar.max],
                Stroke::new(1.0, HAIRLINE),
            );
            painter.text(
                Pos2::new(screen.min.x + 32.0, top_bar.center().y),
                Align2::LEFT_CENTER,
                i18n.get(locale, "char_select.title"),
                font_display(28.0),
                TEXT_PRIMARY,
            );
            let stage_txt = i18n.format(
                locale,
                "char_select.stage_label",
                &[("arena", &pack.arena_display_name(lang).to_uppercase())],
            );
            painter.text(
                Pos2::new(screen.max.x - 32.0, top_bar.center().y),
                Align2::RIGHT_CENTER,
                stage_txt,
                font_mono(12.0),
                TEXT_MUTED,
            );

            let card_w = (screen.width() * 0.30).clamp(270.0, 390.0);
            let card_top = screen.min.y + 84.0;
            let card_h = (screen.height() - 166.0).max(340.0);

            for side in 0..2usize {
                let fid = if side == 0 {
                    &fighter_ids[p1_idx]
                } else {
                    &fighter_ids[p2_idx]
                };
                let profile = pack.fighter_profile(fid);
                let accent = color_from_rgb(profile.accent_rgb());
                let is_ready = if side == 0 { p1_ready } else { p2_ready };
                let is_focused = active_slot == side;
                let card_x = if side == 0 {
                    screen.min.x + 28.0 - slide
                } else {
                    screen.max.x - 28.0 - card_w + slide
                };
                let card_rect = Rect::from_min_size(Pos2::new(card_x, card_top), Vec2::new(card_w, card_h));

                let border_color = if is_ready {
                    accent
                } else if is_focused {
                    HAIRLINE_BRIGHT
                } else {
                    HAIRLINE
                };
                {
                    let painter = ui.painter();
                    draw_chamfered_rect(
                        painter,
                        card_rect,
                        14.0,
                        BG_PANEL,
                        Stroke::new(if is_focused || is_ready { 2.0 } else { 1.0 }, border_color),
                    );

                    // Player side header & READY pill
                    let tag_key = if side == 0 { "char_select.p1_tag" } else { "char_select.p2_tag" };
                    painter.text(
                        Pos2::new(card_rect.min.x + 18.0, card_rect.min.y + 18.0),
                        Align2::LEFT_CENTER,
                        i18n.get(locale, tag_key),
                        font_mono(12.0),
                        accent,
                    );
                    let status_txt = if is_ready {
                        i18n.get(locale, "char_select.ready")
                    } else {
                        i18n.get(locale, "char_select.not_ready")
                    };
                    let status_rect = Rect::from_min_size(
                        Pos2::new(card_rect.max.x - 116.0, card_rect.min.y + 8.0),
                        Vec2::new(98.0, 22.0),
                    );
                    painter.rect_filled(
                        status_rect,
                        0.0,
                        if is_ready { accent } else { BG_PANEL_ELEVATED },
                    );
                    painter.text(
                        status_rect.center(),
                        Align2::CENTER_CENTER,
                        status_txt,
                        font_mono(10.5),
                        if is_ready { TEXT_DARK } else { TEXT_MUTED },
                    );

                    // Emblem + Name + Title + Archetype
                    let f_name = pack.fighter_display_name_for(fid, lang);
                    let arch_key = format!("archetype.{}", profile.archetype);
                    let arch_label = i18n.get(locale, &arch_key);
                    let emblem_rect = Rect::from_min_size(
                        Pos2::new(card_rect.min.x + 18.0, card_rect.min.y + 42.0),
                        Vec2::new(78.0, 78.0),
                    );
                    draw_fighter_emblem(painter, emblem_rect, f_name, arch_label, accent);

                    let text_left = emblem_rect.max.x + 14.0;
                    painter.text(
                        Pos2::new(text_left, emblem_rect.min.y + 6.0),
                        Align2::LEFT_TOP,
                        f_name.to_uppercase(),
                        font_display(30.0),
                        TEXT_PRIMARY,
                    );
                    if let Some(title) = pack.fighter_title_for(fid, lang) {
                        painter.text(
                            Pos2::new(text_left, emblem_rect.min.y + 42.0),
                            Align2::LEFT_TOP,
                            title,
                            font_mono(12.0),
                            accent,
                        );
                    }

                    // Bio paragraph
                    let bio_y = emblem_rect.max.y + 14.0;
                    if let Some(bio) = pack.fighter_bio_for(fid, lang) {
                        let galley = painter.layout(
                            bio.to_owned(),
                            font_body(13.0),
                            TEXT_MUTED,
                            card_w - 36.0,
                        );
                        painter.galley(Pos2::new(card_rect.min.x + 18.0, bio_y), galley, TEXT_MUTED);
                    }

                    // Attribute rating bars
                    let ratings_y = (bio_y + 72.0).min(card_rect.max.y - 168.0);
                    let bars = [
                        (i18n.get(locale, "char_select.stat_speed"), profile.ratings.speed),
                        (i18n.get(locale, "char_select.stat_range"), profile.ratings.range),
                        (i18n.get(locale, "char_select.stat_damage"), profile.ratings.damage),
                        (i18n.get(locale, "char_select.stat_defense"), profile.ratings.defense),
                    ];
                    for (bi, (lbl, val)) in bars.iter().enumerate() {
                        draw_rating_bar(
                            painter,
                            Pos2::new(card_rect.min.x + 18.0, ratings_y + (bi as f32) * 22.0),
                            card_w - 36.0,
                            lbl,
                            *val,
                            bar_anim,
                            accent,
                        );
                    }
                }

                // Roster selection chips at bottom of card
                let chip_y = card_rect.max.y - 54.0;
                let chip_gap = 8.0;
                let chip_w = ((card_w - 36.0 - chip_gap * ((fighter_ids.len().saturating_sub(1)) as f32))
                    / (fighter_ids.len() as f32))
                    .max(70.0);

                for (ri, r_id) in fighter_ids.iter().enumerate() {
                    let chip_rect = Rect::from_min_size(
                        Pos2::new(card_rect.min.x + 18.0 + (ri as f32) * (chip_w + chip_gap), chip_y),
                        Vec2::new(chip_w, 36.0),
                    );
                    let selected = if side == 0 { ri == p1_idx } else { ri == p2_idx };
                    let r_acc = color_from_rgb(pack.fighter_profile(r_id).accent_rgb());
                    let resp = ui.interact(
                        chip_rect,
                        ui.make_persistent_id(format!("cs_chip_{side}_{ri}")),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        active_slot = side;
                    }
                    let fill = if selected { r_acc } else { BG_PANEL_ELEVATED };
                    draw_chamfered_rect(
                        ui.painter(),
                        chip_rect,
                        6.0,
                        fill,
                        Stroke::new(1.0, if selected || resp.hovered() { r_acc } else { HAIRLINE }),
                    );
                    ui.painter().text(
                        chip_rect.center(),
                        Align2::CENTER_CENTER,
                        pack.fighter_display_name_for(r_id, lang).to_uppercase(),
                        font_display(15.0),
                        if selected { TEXT_DARK } else { TEXT_PRIMARY },
                    );
                    if resp.clicked() {
                        active_slot = side;
                        if side == 0 {
                            if p1_idx != ri {
                                p1_idx = ri;
                                preview_dirty = true;
                            }
                            p1_ready = true;
                        } else {
                            if p2_idx != ri {
                                p2_idx = ri;
                                preview_dirty = true;
                            }
                            p2_ready = true;
                        }
                    }
                }
            }

            // Center-bottom Start Fight / Back CTA buttons
            let center_x = screen.center().x;
            let cta_w = 240.0_f32.min(screen.width() * 0.24);
            let cta_rect = Rect::from_center_size(
                Pos2::new(center_x, screen.max.y - 102.0),
                Vec2::new(cta_w, 50.0),
            );
            let (cta_click, _) = draw_menu_button(
                ui,
                "cs_enter_arena",
                cta_rect,
                i18n.get(locale, "char_select.start_fight"),
                None,
                p1_ready && p2_ready,
                if p1_ready && p2_ready { 1.0 } else { 0.45 },
                P1_DEFAULT_ACCENT,
            );
            if cta_click {
                trigger_enter_match = true;
            }

            let back_rect = Rect::from_center_size(
                Pos2::new(center_x, screen.max.y - 156.0),
                Vec2::new(cta_w * 0.72, 34.0),
            );
            let (back_click, _) = draw_menu_button(
                ui,
                "cs_back_btn",
                back_rect,
                i18n.get(locale, "nav.back_short"),
                None,
                false,
                0.0,
                TEXT_MUTED,
            );
            if back_click {
                go_back = true;
            }

            let footer = Rect::from_min_max(Pos2::new(screen.min.x, screen.max.y - 46.0), screen.max);
            draw_footer_hints(
                ui.painter(),
                footer,
                &[
                    ("A / D", i18n.get(locale, "nav.move_cursor")),
                    ("W / S", i18n.get(locale, "nav.switch_side")),
                    ("ENTER / J", i18n.get(locale, "nav.confirm")),
                    ("ESC / L", i18n.get(locale, "nav.back")),
                ],
            );
        });

        if preview_dirty {
            self.stat_bar_anim = 0.0;
            self.pending_actions.push(UiScreenAction::PreviewMatchup {
                p1_id: fighter_ids[p1_idx].clone(),
                p2_id: fighter_ids[p2_idx].clone(),
            });
        }
        if go_back {
            self.enter_screen(AppScreen::MainMenu);
            return;
        }
        if trigger_enter_match {
            let training = self.launch_mode == PendingLaunchMode::Training;
            self.enter_screen(AppScreen::InMatch {
                paused: false,
                show_move_list: false,
                move_list_player: 0,
                pause_cursor: 0,
            });
            self.pending_actions.push(UiScreenAction::EnterMatch {
                p1_id: fighter_ids[p1_idx].clone(),
                p2_id: fighter_ids[p2_idx].clone(),
                training,
            });
        } else {
            self.screen = AppScreen::CharacterSelect {
                p1_idx,
                p2_idx,
                p1_ready,
                p2_ready,
                active_slot,
            };
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_combat_hud(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        state: &GameState,
        p1_id: &str,
        p2_id: &str,
        active_mode: SessionMode,
    ) {
        let screen = ctx.content_rect();
        let lang = locale.as_code();
        let p1_max_hp = pack
            .fighter_pack(p1_id)
            .map(|fp| fp.stats.max_hp as f32)
            .unwrap_or(1000.0);
        let p2_max_hp = pack
            .fighter_pack(p2_id)
            .map(|fp| fp.stats.max_hp as f32)
            .unwrap_or(1000.0);
        let p1_max_stm = pack
            .fighter_pack(p1_id)
            .map(|fp| fp.stats.max_stamina as f32)
            .unwrap_or(100.0);
        let p2_max_stm = pack
            .fighter_pack(p2_id)
            .map(|fp| fp.stats.max_stamina as f32)
            .unwrap_or(100.0);
        let p1_max_grd = pack
            .fighter_pack(p1_id)
            .map(|fp| fp.stats.max_guard_gauge as f32)
            .unwrap_or(100.0);
        let p2_max_grd = pack
            .fighter_pack(p2_id)
            .map(|fp| fp.stats.max_guard_gauge as f32)
            .unwrap_or(100.0);

        let p1_hp = ((state.fighters[0].hp as f32) / p1_max_hp.max(1.0)).clamp(0.0, 1.0);
        let p2_hp = ((state.fighters[1].hp as f32) / p2_max_hp.max(1.0)).clamp(0.0, 1.0);
        let p1_stm = ((state.fighters[0].stamina as f32) / p1_max_stm.max(1.0)).clamp(0.0, 1.0);
        let p2_stm = ((state.fighters[1].stamina as f32) / p2_max_stm.max(1.0)).clamp(0.0, 1.0);
        let p1_grd = ((state.fighters[0].guard_gauge as f32) / p1_max_grd.max(1.0)).clamp(0.0, 1.0);
        let p2_grd = ((state.fighters[1].guard_gauge as f32) / p2_max_grd.max(1.0)).clamp(0.0, 1.0);

        let p1_accent = color_from_rgb(pack.fighter_profile(p1_id).accent_rgb());
        let p2_accent = color_from_rgb(pack.fighter_profile(p2_id).accent_rgb());
        let p1_trail = self.p1_hp_trail;
        let p2_trail = self.p2_hp_trail;

        fullscreen_overlay_area("kairos_combat_hud", egui::Order::Background)
            .interactable(false)
            .show(ctx, |ui| {
                let painter = ui.painter();
                let center_x = screen.center().x;
                let top_y = screen.min.y + 18.0;

                // Center match timer / mode box
                let clock_w = 108.0;
                let clock_rect = Rect::from_center_size(
                    Pos2::new(center_x, top_y + 22.0),
                    Vec2::new(clock_w, 50.0),
                );
                draw_chamfered_rect(
                    painter,
                    clock_rect,
                    8.0,
                    BG_PANEL,
                    Stroke::new(1.5, HAIRLINE_BRIGHT),
                );
                let secs = (state.frame / 60).min(999);
                painter.text(
                    Pos2::new(clock_rect.center().x, clock_rect.min.y + 20.0),
                    Align2::CENTER_CENTER,
                    format!("{secs:02}"),
                    font_display(26.0),
                    TEXT_PRIMARY,
                );
                let mode_tag = match active_mode {
                    SessionMode::Online => i18n.get(locale, "hud.online_tag"),
                    SessionMode::Replay | SessionMode::ReplayTakeover => i18n.get(locale, "hud.replay_tag"),
                    SessionMode::Local if self.launch_mode == PendingLaunchMode::Training => {
                        i18n.get(locale, "hud.training_tag")
                    }
                    SessionMode::Local => i18n.get(locale, "hud.round_label"),
                };
                painter.text(
                    Pos2::new(clock_rect.center().x, clock_rect.max.y - 10.0),
                    Align2::CENTER_CENTER,
                    mode_tag,
                    font_mono(9.0),
                    TEXT_MUTED,
                );

                let bar_w = ((screen.width() - clock_w - 110.0) * 0.5).clamp(180.0, 460.0);
                // P1 left side
                let p1_x = center_x - clock_w * 0.5 - 16.0 - bar_w;
                painter.text(
                    Pos2::new(p1_x, top_y),
                    Align2::LEFT_TOP,
                    pack.fighter_display_name_for(p1_id, lang).to_uppercase(),
                    font_display(18.0),
                    p1_accent,
                );
                draw_health_bar(
                    painter,
                    Rect::from_min_size(Pos2::new(p1_x, top_y + 24.0), Vec2::new(bar_w, 22.0)),
                    p1_hp,
                    p1_trail,
                    p1_accent,
                    false,
                );
                draw_resource_bar(
                    painter,
                    Rect::from_min_size(Pos2::new(p1_x, top_y + 52.0), Vec2::new(bar_w * 0.68, 12.0)),
                    p1_stm,
                    STAMINA_CYAN,
                    Some(i18n.get(locale, "hud.stamina_label")),
                    false,
                );
                draw_resource_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p1_x + bar_w * 0.70, top_y + 52.0),
                        Vec2::new(bar_w * 0.30, 12.0),
                    ),
                    p1_grd,
                    GUARD_AMBER,
                    Some(i18n.get(locale, "hud.guard_label")),
                    false,
                );

                // P2 right side
                let p2_x = center_x + clock_w * 0.5 + 16.0;
                painter.text(
                    Pos2::new(p2_x + bar_w, top_y),
                    Align2::RIGHT_TOP,
                    pack.fighter_display_name_for(p2_id, lang).to_uppercase(),
                    font_display(18.0),
                    p2_accent,
                );
                draw_health_bar(
                    painter,
                    Rect::from_min_size(Pos2::new(p2_x, top_y + 24.0), Vec2::new(bar_w, 22.0)),
                    p2_hp,
                    p2_trail,
                    p2_accent,
                    true,
                );
                draw_resource_bar(
                    painter,
                    Rect::from_min_size(Pos2::new(p2_x, top_y + 52.0), Vec2::new(bar_w * 0.30, 12.0)),
                    p2_grd,
                    GUARD_AMBER,
                    Some(i18n.get(locale, "hud.guard_label")),
                    true,
                );
                draw_resource_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p2_x + bar_w * 0.32, top_y + 52.0),
                        Vec2::new(bar_w * 0.68, 12.0),
                    ),
                    p2_stm,
                    STAMINA_CYAN,
                    Some(i18n.get(locale, "hud.stamina_label")),
                    true,
                );

                // Subtle bottom pause hint
                painter.text(
                    Pos2::new(screen.max.x - 24.0, screen.max.y - 16.0),
                    Align2::RIGHT_BOTTOM,
                    i18n.get(locale, "hud.pause_hint"),
                    font_mono(10.5),
                    with_alpha(TEXT_MUTED, 190),
                );
            });
    }

    fn draw_pause_overlay(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        p1_id: &str,
        p2_id: &str,
    ) {
        let mut cursor = match self.screen {
            AppScreen::InMatch { pause_cursor, .. } => pause_cursor,
            _ => return,
        };
        let screen = ctx.content_rect();
        let lang = locale.as_code();
        let accent = P1_DEFAULT_ACCENT;

        fullscreen_overlay_area("kairos_pause_overlay", egui::Order::Foreground).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let painter = ui.painter();
            draw_vignette_scrim(painter, screen, false, 0.85);

            let panel_w = 380.0_f32.min(screen.width() * 0.82);
            let panel_h = 446.0;
            let panel = Rect::from_center_size(screen.center(), Vec2::new(panel_w, panel_h));
            draw_chamfered_rect(
                painter,
                panel,
                14.0,
                BG_PANEL,
                Stroke::new(1.5, HAIRLINE_BRIGHT),
            );
            painter.text(
                Pos2::new(panel.center().x, panel.min.y + 34.0),
                Align2::CENTER_CENTER,
                i18n.get(locale, "pause.title"),
                font_display(28.0),
                TEXT_PRIMARY,
            );
            painter.line_segment(
                [
                    Pos2::new(panel.min.x + 24.0, panel.min.y + 62.0),
                    Pos2::new(panel.max.x - 24.0, panel.min.y + 62.0),
                ],
                Stroke::new(1.0, accent),
            );

            let items: [(&str, Option<String>, Color32); 6] = [
                (i18n.get(locale, "pause.resume"), None, accent),
                (i18n.get(locale, "pause.move_list"), None, STAMINA_CYAN),
                (i18n.get(locale, "pause.fighter_select"), None, P2_DEFAULT_ACCENT),
                (
                    i18n.get(locale, "pause.language"),
                    Some(lang.to_uppercase()),
                    GUARD_AMBER,
                ),
                (i18n.get(locale, "pause.main_menu"), None, TEXT_PRIMARY),
                (i18n.get(locale, "pause.quit"), None, DANGER_RED),
            ];

            let mut clicked = None;
            let mut hovered = None;
            for (i, (lbl, sub, col)) in items.iter().enumerate() {
                let rect = Rect::from_min_size(
                    Pos2::new(panel.min.x + 24.0, panel.min.y + 80.0 + (i as f32) * 56.0),
                    Vec2::new(panel_w - 48.0, 46.0),
                );
                let (c, h) = draw_menu_button(
                    ui,
                    &format!("pause_btn_{i}"),
                    rect,
                    lbl,
                    sub.as_deref(),
                    cursor == i,
                    self.pause_hover_anim[i],
                    *col,
                );
                if h {
                    hovered = Some(i);
                }
                if c {
                    clicked = Some(i);
                }
            }

            if let Some(h) = hovered {
                cursor = h;
            }
            if let AppScreen::InMatch { pause_cursor, .. } = &mut self.screen {
                *pause_cursor = cursor;
            }
            if let Some(c) = clicked {
                self.trigger_pause_item(c, pack, p1_id, p2_id);
            }
        });
    }

    fn draw_move_list_overlay(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        p1_id: &str,
        p2_id: &str,
    ) {
        let mut active_player = match self.screen {
            AppScreen::InMatch { move_list_player, .. } => move_list_player.min(1),
            _ => return,
        };
        let screen = ctx.content_rect();
        let lang = locale.as_code();
        let mut close_movelist = false;

        fullscreen_overlay_area("kairos_move_list", egui::Order::Foreground).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let painter = ui.painter();
            draw_vignette_scrim(painter, screen, false, 0.90);

            let modal_w = (screen.width() * 0.84).clamp(540.0, 960.0);
            let modal_h = (screen.height() * 0.82).clamp(380.0, 680.0);
            let modal = Rect::from_center_size(screen.center(), Vec2::new(modal_w, modal_h));
            draw_chamfered_rect(
                painter,
                modal,
                16.0,
                BG_PANEL,
                Stroke::new(1.5, HAIRLINE_BRIGHT),
            );

            painter.text(
                Pos2::new(modal.min.x + 28.0, modal.min.y + 24.0),
                Align2::LEFT_TOP,
                i18n.get(locale, "movelist.title"),
                font_display(28.0),
                TEXT_PRIMARY,
            );
            painter.text(
                Pos2::new(modal.min.x + 28.0, modal.min.y + 56.0),
                Align2::LEFT_TOP,
                i18n.get(locale, "movelist.subtitle"),
                font_mono(11.5),
                TEXT_MUTED,
            );

            // Player 1 / Player 2 tabs
            for slot in 0..2usize {
                let fid = if slot == 0 { p1_id } else { p2_id };
                let acc = color_from_rgb(pack.fighter_profile(fid).accent_rgb());
                let tab_rect = Rect::from_min_size(
                    Pos2::new(modal.max.x - 320.0 + (slot as f32) * 148.0, modal.min.y + 24.0),
                    Vec2::new(138.0, 38.0),
                );
                let selected = active_player == slot;
                let resp = ui.interact(
                    tab_rect,
                    ui.make_persistent_id(format!("ml_tab_{slot}")),
                    Sense::click(),
                );
                draw_chamfered_rect(
                    ui.painter(),
                    tab_rect,
                    6.0,
                    if selected { acc } else { BG_PANEL_ELEVATED },
                    Stroke::new(1.0, acc),
                );
                ui.painter().text(
                    tab_rect.center(),
                    Align2::CENTER_CENTER,
                    pack.fighter_display_name_for(fid, lang).to_uppercase(),
                    font_display(15.0),
                    if selected { TEXT_DARK } else { TEXT_PRIMARY },
                );
                if resp.clicked() {
                    active_player = slot;
                }
            }

            let fid = if active_player == 0 { p1_id } else { p2_id };
            let f_acc = color_from_rgb(pack.fighter_profile(fid).accent_rgb());

            let header_y = modal.min.y + 92.0;
            ui.painter().line_segment(
                [Pos2::new(modal.min.x + 24.0, header_y), Pos2::new(modal.max.x - 24.0, header_y)],
                Stroke::new(1.0, f_acc),
            );
            ui.painter().text(
                Pos2::new(modal.min.x + 32.0, header_y + 14.0),
                Align2::LEFT_CENTER,
                i18n.get(locale, "movelist.trigger_header"),
                font_mono(11.0),
                TEXT_MUTED,
            );
            ui.painter().text(
                Pos2::new(modal.max.x - 210.0, header_y + 14.0),
                Align2::LEFT_CENTER,
                i18n.get(locale, "movelist.frame_data_header"),
                font_mono(11.0),
                TEXT_MUTED,
            );
            ui.painter().text(
                Pos2::new(modal.max.x - 105.0, header_y + 14.0),
                Align2::LEFT_CENTER,
                i18n.get(locale, "movelist.damage_header"),
                font_mono(11.0),
                TEXT_MUTED,
            );
            ui.painter().text(
                Pos2::new(modal.max.x - 42.0, header_y + 14.0),
                Align2::RIGHT_CENTER,
                i18n.get(locale, "movelist.guard_dmg_header"),
                font_mono(11.0),
                TEXT_MUTED,
            );

            if let Some(fp) = pack.fighter_pack(fid) {
                let mut row_y = header_y + 34.0;
                let row_h = 62.0;
                for trig in &fp.triggers {
                    if row_y + row_h > modal.max.y - 68.0 {
                        break;
                    }
                    let Some(mv) = fp.moves.iter().find(|m| m.id == trig.move_id) else {
                        continue;
                    };
                    let row_rect = Rect::from_min_size(
                        Pos2::new(modal.min.x + 24.0, row_y),
                        Vec2::new(modal_w - 48.0, row_h - 6.0),
                    );
                    draw_chamfered_rect(
                        ui.painter(),
                        row_rect,
                        6.0,
                        BG_PANEL_ELEVATED,
                        Stroke::new(1.0, HAIRLINE),
                    );

                    let ctx_lbl = match trig.context {
                        TriggerContext::Ground => i18n.get(locale, "movelist.ctx_ground"),
                        TriggerContext::Air => i18n.get(locale, "movelist.ctx_air"),
                        TriggerContext::Dash => i18n.get(locale, "movelist.ctx_dash"),
                        TriggerContext::Combo => i18n.get(locale, "movelist.ctx_combo"),
                        TriggerContext::Any => i18n.get(locale, "movelist.ctx_any"),
                    };
                    let btn_lbl = match trig.button {
                        TriggerButton::Light => i18n.get(locale, "movelist.btn_light"),
                        TriggerButton::Projectile => i18n.get(locale, "movelist.btn_projectile"),
                        TriggerButton::GuardBreak => i18n.get(locale, "movelist.btn_guard_break"),
                    };
                    let trigger_badge = if let Some(ref from_id) = trig.from_move {
                        let from_name = pack.move_display_name_for(fid, from_id, lang);
                        format!(
                            "{} {} {}",
                            ctx_lbl,
                            i18n.format(locale, "movelist.from_prefix", &[("move", from_name)]),
                            btn_lbl
                        )
                    } else {
                        format!("{ctx_lbl} + {btn_lbl}")
                    };

                    ui.painter().text(
                        Pos2::new(row_rect.min.x + 14.0, row_rect.min.y + 15.0),
                        Align2::LEFT_CENTER,
                        pack.move_display_name_for(fid, &mv.id, lang),
                        font_display(16.0),
                        f_acc,
                    );
                    ui.painter().text(
                        Pos2::new(row_rect.min.x + 14.0, row_rect.min.y + 37.0),
                        Align2::LEFT_CENTER,
                        pack.move_description_for(fid, &mv.id, lang).unwrap_or(""),
                        font_body(12.0),
                        TEXT_MUTED,
                    );
                    ui.painter().text(
                        Pos2::new(row_rect.min.x + 250.0, row_rect.min.y + 15.0),
                        Align2::LEFT_CENTER,
                        trigger_badge,
                        font_mono(11.0),
                        TEXT_PRIMARY,
                    );
                    ui.painter().text(
                        Pos2::new(modal.max.x - 210.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        format!("{} / {} / {}", mv.startup_frames, mv.active_frames, mv.recovery_frames),
                        font_mono(13.0),
                        TEXT_PRIMARY,
                    );
                    ui.painter().text(
                        Pos2::new(modal.max.x - 105.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        format!("{}", mv.damage),
                        font_mono(13.0),
                        TEXT_PRIMARY,
                    );
                    ui.painter().text(
                        Pos2::new(modal.max.x - 42.0, row_rect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{}", mv.guard_damage),
                        font_mono(13.0),
                        GUARD_AMBER,
                    );
                    row_y += row_h;
                }
            }

            let back_rect = Rect::from_min_size(
                Pos2::new(modal.max.x - 172.0, modal.max.y - 52.0),
                Vec2::new(148.0, 36.0),
            );
            let (back_click, _) = draw_menu_button(
                ui,
                "ml_back",
                back_rect,
                i18n.get(locale, "nav.back"),
                None,
                true,
                1.0,
                f_acc,
            );
            if back_click {
                close_movelist = true;
            }
        });

        if let AppScreen::InMatch {
            move_list_player,
            show_move_list,
            ..
        } = &mut self.screen
        {
            *move_list_player = active_player;
            if close_movelist {
                *show_move_list = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_flow_transitions_and_deltas_never_panic() {
        let pack = BaseModPack::load_default().expect("mods/base");
        let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
        let state = GameState::new(&cfg);
        let i18n = I18n::load_default().expect("locales");

        let mut flow = UiFlowState::new();
        assert_eq!(flow.screen, AppScreen::MainMenu);

        // MainMenu -> CharacterSelect -> Confirm x3 -> InMatch -> Pause
        flow.apply_nav_actions(&[NavAction::Confirm], &pack, "kuro", "kaze");
        assert!(matches!(flow.screen, AppScreen::CharacterSelect { .. }));

        flow.apply_nav_actions(
            &[NavAction::Right, NavAction::Confirm, NavAction::Confirm, NavAction::Confirm],
            &pack,
            "kuro",
            "kaze",
        );
        assert!(matches!(
            flow.screen,
            AppScreen::InMatch { paused: false, .. }
        ));
        let actions = flow.drain_actions();
        assert!(actions.iter().any(|a| matches!(a, UiScreenAction::EnterMatch { .. })));

        flow.apply_nav_actions(&[NavAction::Pause], &pack, "kuro", "kaze");
        assert!(matches!(
            flow.screen,
            AppScreen::InMatch { paused: true, .. }
        ));

        // Render all 3 states through egui context and confirm clean TexturesDelta lifecycle.
        let ctx = egui::Context::default();
        crate::ui_theme::configure_theme_and_fonts(&ctx);
        for screen in [
            AppScreen::MainMenu,
            AppScreen::CharacterSelect {
                p1_idx: 0,
                p2_idx: 1,
                p1_ready: true,
                p2_ready: false,
                active_slot: 1,
            },
            AppScreen::InMatch {
                paused: true,
                show_move_list: true,
                move_list_player: 0,
                pause_cursor: 1,
            },
        ] {
            flow.screen = screen;
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0)));
            let mut out = ctx.run_pass(raw, |ctx| {
                flow.draw(
                    ctx,
                    Locale::PtBr,
                    &i18n,
                    &pack,
                    &state,
                    "kuro",
                    "kaze",
                    SessionMode::Local,
                    0,
                    false,
                );
            });
            out.textures_delta.clear();
        }
    }

    #[test]
    fn damage_trail_decays_smoothly_and_snaps_on_heal_reset() {
        let pack = BaseModPack::load_default().expect("mods/base");
        let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
        let mut state = GameState::new(&cfg);
        let mut flow = UiFlowState::new();

        state.fighters[0].hp = 500;
        flow.update_visuals(1.0 / 60.0, &state, 1000.0, 1000.0);
        assert!(flow.p1_hp_trail < 1.0 && flow.p1_hp_trail > 0.5);

        // Reset back to full HP snaps trail immediately to 1.0
        state.fighters[0].hp = 1000;
        flow.update_visuals(1.0 / 60.0, &state, 1000.0, 1000.0);
        assert!((flow.p1_hp_trail - 1.0).abs() < 1e-6);
    }
}
