use kairos_mod::BaseModPack;

use crate::i18n::{I18n, Locale};

/// Localized character selection UI (`F10`) allowing players to switch P1 and P2 fighters
/// from the loaded modpack in Local and Training modes.
#[derive(Debug)]
pub struct FighterSelectUi {
    pub open: bool,
    pub p1_id: String,
    pub p2_id: String,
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
        Self {
            open: false,
            p1_id: p1,
            p2_id: p2,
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
            .default_width(380.0)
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
