use egui::{Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};

use crate::ui_theme::{
    BG_BAR_TRACK, BG_PANEL_ELEVATED, BG_SCRIM, HAIRLINE, TEXT_DARK, TEXT_MUTED, TEXT_PRIMARY,
    font_body, font_display, font_mono, mix_color, with_alpha,
};

/// Creates a transparent full-screen [`egui::Area`] anchored at `(0, 0)` without window chrome.
pub fn fullscreen_overlay_area(id_str: &'static str, order: egui::Order) -> egui::Area {
    egui::Area::new(egui::Id::unique(id_str))
        .order(order)
        .fixed_pos(Pos2::ZERO)
        .interactable(true)
}

/// Paints a smooth two-tone editorial gradient scrim over the live 3D arena without hiding it.
pub fn draw_vignette_scrim(painter: &egui::Painter, screen: Rect, left_heavy: bool, alpha: f32) {
    let a_strong = (alpha * 225.0).clamp(0.0, 255.0) as u8;
    let a_mid = (alpha * 115.0).clamp(0.0, 255.0) as u8;
    let a_edge = (alpha * 50.0).clamp(0.0, 255.0) as u8;

    let top_strip = Rect::from_min_max(screen.min, Pos2::new(screen.max.x, screen.min.y + 88.0));
    painter.rect_filled(top_strip, 0.0, Color32::from_rgba_unmultiplied(8, 10, 14, a_mid));

    let bot_strip = Rect::from_min_max(Pos2::new(screen.min.x, screen.max.y - 54.0), screen.max);
    painter.rect_filled(bot_strip, 0.0, Color32::from_rgba_unmultiplied(8, 10, 14, a_strong));

    if left_heavy {
        let left_panel = Rect::from_min_max(
            screen.min,
            Pos2::new(screen.min.x + (screen.width() * 0.42).min(520.0), screen.max.y),
        );
        painter.rect_filled(left_panel, 0.0, Color32::from_rgba_unmultiplied(8, 10, 14, a_strong));
        let mid_fade = Rect::from_min_max(
            Pos2::new(left_panel.max.x, screen.min.y),
            Pos2::new(screen.max.x, screen.max.y),
        );
        painter.rect_filled(mid_fade, 0.0, Color32::from_rgba_unmultiplied(8, 10, 14, a_edge));
    } else {
        painter.rect_filled(screen, 0.0, with_alpha(BG_SCRIM, a_mid));
    }
}

/// Draws a sharp Swiss-Brutalist panel with optional chamfered top-right / bottom-left corners.
pub fn draw_chamfered_rect(
    painter: &egui::Painter,
    rect: Rect,
    bevel: f32,
    fill: Color32,
    stroke: Stroke,
) {
    let b = bevel.min(rect.width() * 0.25).min(rect.height() * 0.4).max(0.0);
    if b < 0.5 {
        painter.rect(rect, 0.0, fill, stroke, StrokeKind::Inside);
        return;
    }
    let pts = vec![
        Pos2::new(rect.min.x, rect.min.y),
        Pos2::new(rect.max.x - b, rect.min.y),
        Pos2::new(rect.max.x, rect.min.y + b),
        Pos2::new(rect.max.x, rect.max.y),
        Pos2::new(rect.min.x + b, rect.max.y),
        Pos2::new(rect.min.x, rect.max.y - b),
    ];
    painter.add(Shape::convex_polygon(pts, fill, stroke));
}

/// Draws a slanted fighting-game bar with background track, fill, and crisp border.
pub fn draw_skewed_bar(
    painter: &egui::Painter,
    rect: Rect,
    skew: f32,
    fill_ratio: f32,
    bg: Color32,
    fill: Color32,
    border: Color32,
    right_aligned: bool,
) {
    let skew = skew.clamp(-rect.height(), rect.height());
    let track = skewed_quad(rect, skew);
    painter.add(Shape::convex_polygon(track.clone(), bg, Stroke::NONE));

    let ratio = fill_ratio.clamp(0.0, 1.0);
    if ratio > 0.002 {
        let w = rect.width() * ratio;
        let fill_rect = if right_aligned {
            Rect::from_min_max(Pos2::new(rect.max.x - w, rect.min.y), rect.max)
        } else {
            Rect::from_min_max(rect.min, Pos2::new(rect.min.x + w, rect.max.y))
        };
        painter.add(Shape::convex_polygon(skewed_quad(fill_rect, skew), fill, Stroke::NONE));
    }
    painter.add(Shape::closed_line(track, Stroke::new(1.0, border)));
}

fn skewed_quad(rect: Rect, skew: f32) -> Vec<Pos2> {
    vec![
        Pos2::new(rect.min.x + skew.max(0.0), rect.min.y),
        Pos2::new(rect.max.x + skew.max(0.0), rect.min.y),
        Pos2::new(rect.max.x - (-skew).max(0.0), rect.max.y),
        Pos2::new(rect.min.x - (-skew).max(0.0), rect.max.y),
    ]
}

/// Interactive editorial button rendered strictly with `ui.painter()` + `ui.interact()`.
/// Returns `(clicked, hovered)`.
#[allow(clippy::too_many_arguments)]
pub fn draw_menu_button(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    label: &str,
    sublabel: Option<&str>,
    focused: bool,
    hover_anim: f32,
    accent: Color32,
) -> (bool, bool) {
    let response = ui.interact(rect, ui.make_persistent_id(id), Sense::click());
    let hovered = response.hovered();
    let anim = hover_anim.clamp(0.0, 1.0);
    let slide_x = 10.0 * anim;
    let shifted = rect.translate(Vec2::new(slide_x, 0.0));

    let fill = mix_color(
        Color32::from_rgba_unmultiplied(16, 20, 28, 205),
        accent,
        if focused { 0.88 * anim.max(0.55) } else { 0.14 * anim },
    );
    let border = if focused {
        accent
    } else {
        mix_color(HAIRLINE, with_alpha(accent, 180), anim)
    };
    draw_chamfered_rect(
        ui.painter(),
        shifted,
        8.0,
        fill,
        Stroke::new(1.0, border),
    );

    // Animated left accent strip
    let strip_w = 3.0 + 5.0 * anim;
    let strip = Rect::from_min_max(
        shifted.min,
        Pos2::new(shifted.min.x + strip_w, shifted.max.y),
    );
    ui.painter().rect_filled(strip, 0.0, accent);

    let text_color = if focused && anim > 0.45 {
        TEXT_DARK
    } else {
        TEXT_PRIMARY
    };
    let sub_color = if focused && anim > 0.45 {
        Color32::from_rgba_unmultiplied(12, 15, 20, 195)
    } else {
        TEXT_MUTED
    };

    let text_x = shifted.min.x + strip_w + 14.0;
    if let Some(sub) = sublabel {
        ui.painter().text(
            Pos2::new(text_x, shifted.center().y - 7.0),
            Align2::LEFT_CENTER,
            label,
            font_display(18.0),
            text_color,
        );
        ui.painter().text(
            Pos2::new(shifted.max.x - 18.0, shifted.center().y),
            Align2::RIGHT_CENTER,
            sub,
            font_mono(12.0),
            sub_color,
        );
    } else {
        ui.painter().text(
            Pos2::new(text_x, shifted.center().y),
            Align2::LEFT_CENTER,
            label,
            font_display(18.0),
            text_color,
        );
    }

    (response.clicked(), hovered)
}

/// Draws a 5-segment stat bar (`speed`, `range`, `damage`, `defense`) with animated fill.
pub fn draw_rating_bar(
    painter: &egui::Painter,
    pos: Pos2,
    width: f32,
    label: &str,
    value: u8,
    anim_progress: f32,
    accent: Color32,
) {
    let clamped = value.clamp(1, 5);
    let anim = anim_progress.clamp(0.0, 1.0);
    let label_w = (width * 0.34).min(96.0);
    painter.text(
        Pos2::new(pos.x, pos.y + 7.0),
        Align2::LEFT_CENTER,
        label,
        font_mono(11.0),
        TEXT_MUTED,
    );

    let seg_area_x = pos.x + label_w + 8.0;
    let seg_total_w = (width - label_w - 36.0).max(60.0);
    let gap = 4.0;
    let seg_w = (seg_total_w - gap * 4.0) / 5.0;
    let seg_h = 10.0;
    let target_lit = (clamped as f32) * anim;

    for i in 0..5 {
        let sx = seg_area_x + (i as f32) * (seg_w + gap);
        let seg_rect = Rect::from_min_size(Pos2::new(sx, pos.y + 2.0), Vec2::new(seg_w, seg_h));
        let seg_fill = (target_lit - (i as f32)).clamp(0.0, 1.0);
        draw_skewed_bar(
            painter,
            seg_rect,
            4.0,
            seg_fill,
            BG_BAR_TRACK,
            accent,
            HAIRLINE,
            false,
        );
    }

    painter.text(
        Pos2::new(pos.x + width, pos.y + 7.0),
        Align2::RIGHT_CENTER,
        format!("{clamped}/5"),
        font_mono(11.0),
        TEXT_PRIMARY,
    );
}

/// Authorial geometric monogram emblem rendered when a mod provides no PNG portrait.
pub fn draw_fighter_emblem(
    painter: &egui::Painter,
    rect: Rect,
    fighter_name: &str,
    archetype_label: &str,
    accent: Color32,
) {
    draw_chamfered_rect(
        painter,
        rect,
        12.0,
        BG_PANEL_ELEVATED,
        Stroke::new(1.5, accent),
    );

    // Architectural diagonal slash lines inside the emblem
    let inset = rect.shrink(6.0);
    painter.line_segment(
        [
            Pos2::new(inset.min.x, inset.max.y),
            Pos2::new(inset.max.x, inset.min.y),
        ],
        Stroke::new(1.0, with_alpha(accent, 90)),
    );
    painter.line_segment(
        [
            Pos2::new(inset.min.x + 14.0, inset.max.y),
            Pos2::new(inset.max.x, inset.min.y + 14.0),
        ],
        Stroke::new(1.0, with_alpha(accent, 45)),
    );

    let initials: String = fighter_name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let display = if initials.is_empty() {
        "?".to_owned()
    } else {
        initials
    };

    painter.text(
        inset.center() - Vec2::new(0.0, 6.0),
        Align2::CENTER_CENTER,
        display,
        font_display((inset.height() * 0.46).clamp(20.0, 42.0)),
        accent,
    );
    painter.text(
        Pos2::new(inset.center().x, inset.max.y - 10.0),
        Align2::CENTER_CENTER,
        archetype_label.to_uppercase(),
        font_mono(9.5),
        TEXT_PRIMARY,
    );
}

/// Draws a slanted health bar with delayed damage trail (`trail_ratio >= fill_ratio`).
pub fn draw_health_bar(
    painter: &egui::Painter,
    rect: Rect,
    fill_ratio: f32,
    trail_ratio: f32,
    accent: Color32,
    right_aligned: bool,
) {
    let skew = if right_aligned { -10.0 } else { 10.0 };
    let track = skewed_quad(rect, skew);
    painter.add(Shape::convex_polygon(track.clone(), BG_BAR_TRACK, Stroke::NONE));

    let trail = trail_ratio.clamp(0.0, 1.0);
    let fill = fill_ratio.clamp(0.0, 1.0);

    if trail > fill + 0.002 {
        let tw = rect.width() * trail;
        let trail_rect = if right_aligned {
            Rect::from_min_max(Pos2::new(rect.max.x - tw, rect.min.y), rect.max)
        } else {
            Rect::from_min_max(rect.min, Pos2::new(rect.min.x + tw, rect.max.y))
        };
        painter.add(Shape::convex_polygon(
            skewed_quad(trail_rect, skew),
            crate::ui_theme::HP_TRAIL,
            Stroke::NONE,
        ));
    }

    if fill > 0.002 {
        let fw = rect.width() * fill;
        let fill_rect = if right_aligned {
            Rect::from_min_max(Pos2::new(rect.max.x - fw, rect.min.y), rect.max)
        } else {
            Rect::from_min_max(rect.min, Pos2::new(rect.min.x + fw, rect.max.y))
        };
        let bar_color = if fill < 0.25 {
            crate::ui_theme::HP_CRITICAL
        } else {
            mix_color(accent, crate::ui_theme::HP_GOLD, 0.22)
        };
        painter.add(Shape::convex_polygon(
            skewed_quad(fill_rect, skew),
            bar_color,
            Stroke::NONE,
        ));
    }

    painter.add(Shape::closed_line(track, Stroke::new(1.2, HAIRLINE)));
}

/// Draws stamina/guard resource gauge in the HUD.
pub fn draw_resource_bar(
    painter: &egui::Painter,
    rect: Rect,
    fill_ratio: f32,
    fill_color: Color32,
    label: Option<&str>,
    right_aligned: bool,
) {
    let skew = if right_aligned { -6.0 } else { 6.0 };
    draw_skewed_bar(
        painter,
        rect,
        skew,
        fill_ratio,
        BG_BAR_TRACK,
        fill_color,
        HAIRLINE,
        right_aligned,
    );
    if let Some(txt) = label {
        let pos = if right_aligned {
            Pos2::new(rect.max.x - 8.0, rect.center().y)
        } else {
            Pos2::new(rect.min.x + 8.0, rect.center().y)
        };
        let align = if right_aligned {
            Align2::RIGHT_CENTER
        } else {
            Align2::LEFT_CENTER
        };
        painter.text(pos, align, txt, font_mono(10.0), TEXT_PRIMARY);
    }
}

/// Draws bottom-edge keyboard/gamepad shortcut pills cleanly aligned along the footer bar.
pub fn draw_footer_hints(painter: &egui::Painter, bar: Rect, hints: &[(&str, &str)]) {
    painter.line_segment(
        [
            Pos2::new(bar.min.x + 28.0, bar.min.y),
            Pos2::new(bar.max.x - 28.0, bar.min.y),
        ],
        Stroke::new(1.0, HAIRLINE),
    );
    let mut x = bar.min.x + 32.0;
    let cy = bar.center().y;
    for (key, desc) in hints {
        let key_w = ((key.chars().count() as f32) * 7.2 + 14.0).max(28.0);
        let pill = Rect::from_min_size(Pos2::new(x, cy - 10.0), Vec2::new(key_w, 20.0));
        painter.rect(
            pill,
            0.0,
            BG_PANEL_ELEVATED,
            Stroke::new(1.0, HAIRLINE),
            StrokeKind::Inside,
        );
        painter.text(
            pill.center(),
            Align2::CENTER_CENTER,
            *key,
            font_mono(10.5),
            TEXT_PRIMARY,
        );
        x = pill.max.x + 8.0;
        painter.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            *desc,
            font_body(12.5),
            TEXT_MUTED,
        );
        x += (desc.chars().count() as f32) * 6.5 + 24.0;
        if x > bar.max.x - 60.0 {
            break;
        }
    }
}
