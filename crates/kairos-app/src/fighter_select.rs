use kairos_mod::BaseModPack;
use kairos_sim::MatchRules;

use crate::i18n::{I18n, Locale};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum RulesPreset {
    #[default]
    Standard,
    OneHitKo,
    LowGravity,
    InfiniteKairos,
    ModRules,
}

impl RulesPreset {
    pub const ALL: [Self; 5] = [
        Self::Standard,
        Self::OneHitKo,
        Self::LowGravity,
        Self::InfiniteKairos,
        Self::ModRules,
    ];

    pub fn next(self) -> Self {
        match self {
            Self::Standard => Self::OneHitKo,
            Self::OneHitKo => Self::LowGravity,
            Self::LowGravity => Self::InfiniteKairos,
            Self::InfiniteKairos => Self::ModRules,
            Self::ModRules => Self::Standard,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Standard => Self::ModRules,
            Self::OneHitKo => Self::Standard,
            Self::LowGravity => Self::OneHitKo,
            Self::InfiniteKairos => Self::LowGravity,
            Self::ModRules => Self::InfiniteKairos,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Standard => "char_select.rules_standard",
            Self::OneHitKo => "char_select.rules_one_hit",
            Self::LowGravity => "char_select.rules_low_grav",
            Self::InfiniteKairos => "char_select.rules_inf_kairos",
            Self::ModRules => "char_select.rules_mod",
        }
    }

    pub fn to_match_rules(self, pack: &BaseModPack) -> MatchRules {
        match self {
            Self::Standard => MatchRules::standard_bo3(),
            Self::OneHitKo => MatchRules::one_hit_ko(),
            Self::LowGravity => MatchRules::low_gravity(),
            Self::InfiniteKairos => MatchRules::infinite_kairos(),
            Self::ModRules => pack.effective_match_rules(),
        }
    }
}

/// Localized character, arena, and rules selection UI (`F10`) allowing players to switch
/// fighters, stages, and custom rulesets from the loaded modpack in Local and Training modes.
#[derive(Debug)]
pub struct FighterSelectUi {
    pub open: bool,
    pub p1_id: String,
    pub p2_id: String,
    pub arena_id: String,
    pub rules_preset: RulesPreset,
    pub status_msg: Option<String>,
}

impl FighterSelectUi {
    pub fn new(pack: &BaseModPack) -> Self {
        let ids = pack.fighter_ids();
        let p1 = ids
            .iter()
            .copied()
            .find(|&id| id == "kuro")
            .or_else(|| ids.first().copied())
            .unwrap_or("kuro")
            .to_owned();
        let p2 = ids
            .iter()
            .copied()
            .find(|&id| id == "kaze")
            .or_else(|| ids.get(1).copied())
            .unwrap_or(p1.as_str())
            .to_owned();
        let arena_id = pack
            .arena_ids()
            .into_iter()
            .next()
            .unwrap_or("octagon_dojo")
            .to_owned();
        let rules_preset = if pack.custom_rules.is_some() {
            RulesPreset::ModRules
        } else {
            RulesPreset::Standard
        };
        Self {
            open: false,
            p1_id: p1,
            p2_id: p2,
            arena_id,
            rules_preset,
            status_msg: None,
        }
    }

    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        online_locked: bool,
    ) -> bool {
        if !self.open {
            return false;
        }
        let mut apply_clicked = false;
        let lang = locale.as_code();
        let title = i18n.get(locale, "fighter_select.title").to_owned();

        egui::Window::new(title)
            .frame(crate::ui_theme::kairos_window_frame())
            .default_width(430.0)
            .show(ctx, |ui| {
                if online_locked {
                    ui.colored_label(
                        egui::Color32::from_rgb(245, 180, 70),
                        i18n.get(locale, "fighter_select.online_locked"),
                    );
                    return;
                }

                let ids = pack.fighter_ids();
                ui.columns(2, |cols| {
                    cols[0].heading(i18n.get(locale, "fighter_select.p1_slot"));
                    for &fid in &ids {
                        let name = pack.fighter_display_name_for(fid, lang);
                        if cols[0].selectable_label(self.p1_id == fid, name).clicked() {
                            self.p1_id = fid.to_owned();
                        }
                    }
                    if let Some(fp) = pack.fighter_pack(&self.p1_id) {
                        if let Some(desc) = pack.fighter_description_for(&self.p1_id, lang) {
                            cols[0].small(desc);
                        }
                        cols[0].small(i18n.format(
                            locale,
                            "fighter_select.stats_summary",
                            &[
                                ("hp", &fp.stats.max_hp.to_string()),
                                ("stamina", &fp.stats.max_stamina.to_string()),
                                ("run", &fp.stats.run_speed.to_string()),
                                ("dash", &fp.stats.dash_speed.to_string()),
                            ],
                        ));
                    }

                    cols[1].heading(i18n.get(locale, "fighter_select.p2_slot"));
                    for &fid in &ids {
                        let name = pack.fighter_display_name_for(fid, lang);
                        if cols[1].selectable_label(self.p2_id == fid, name).clicked() {
                            self.p2_id = fid.to_owned();
                        }
                    }
                    if let Some(fp) = pack.fighter_pack(&self.p2_id) {
                        if let Some(desc) = pack.fighter_description_for(&self.p2_id, lang) {
                            cols[1].small(desc);
                        }
                        cols[1].small(i18n.format(
                            locale,
                            "fighter_select.stats_summary",
                            &[
                                ("hp", &fp.stats.max_hp.to_string()),
                                ("stamina", &fp.stats.max_stamina.to_string()),
                                ("run", &fp.stats.run_speed.to_string()),
                                ("dash", &fp.stats.dash_speed.to_string()),
                            ],
                        ));
                    }
                });

                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(i18n.get(locale, "char_select.arena_label"));
                    for aid in pack.arena_ids() {
                        let aname = pack.arena_display_name_for(aid, lang);
                        if ui.selectable_label(self.arena_id == aid, aname).clicked() {
                            self.arena_id = aid.to_owned();
                        }
                    }
                });

                ui.horizontal_wrapped(|ui| {
                    ui.label(i18n.get(locale, "char_select.rules_label"));
                    for preset in RulesPreset::ALL {
                        if ui
                            .selectable_label(self.rules_preset == preset, i18n.get(locale, preset.i18n_key()))
                            .clicked()
                        {
                            self.rules_preset = preset;
                        }
                    }
                });

                ui.separator();
                if ui
                    .button(i18n.get(locale, "fighter_select.apply_matchup"))
                    .clicked()
                {
                    let p1_name = pack.fighter_display_name_for(&self.p1_id, lang);
                    let p2_name = pack.fighter_display_name_for(&self.p2_id, lang);
                    self.status_msg = Some(i18n.format(
                        locale,
                        "fighter_select.applied_status",
                        &[("p1", p1_name), ("p2", p2_name)],
                    ));
                    apply_clicked = true;
                }

                if let Some(msg) = &self.status_msg {
                    ui.label(msg);
                }
            });

        apply_clicked
    }
}
