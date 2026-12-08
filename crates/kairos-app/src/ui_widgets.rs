use egui::{Align2, Color32, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};

use crate::ui_theme::{
    BG_BAR_TRACK, BG_PANEL_ELEVATED, BG_SCRIM, HAIRLINE, TEXT_DARK, TEXT_MUTED, TEXT_PRIMARY,
    ease_out_expo, font_body, font_display, font_mono, mix_color, with_alpha,
};

/// Creates a transparent full-screen [`egui::Area`] anchored at `(0, 0)` without window chrome.
pub fn fullscreen_overlay_area(id_str: &'static str, order: egui::Order) -> egui::Area {
    egui::Area::new(egui::Id::unique(id_str))
        .order(order)
        .fixed_pos(Pos2::ZERO)
        .interactable(true)
}

/// Paints a true vertex-interpolated directional dark gradient scrim over the live 3D arena
/// so typography reads sharply on the left while leaving the 3D duel stage open on the right.
pub fn draw_vignette_scrim(painter: &egui::Painter, screen: Rect, left_heavy: bool, alpha: f32) {
    let alpha = alpha.clamp(0.0, 1.0);
    if left_heavy {
        let mut mesh = Mesh::default();
        let x0 = screen.min.x;
        let x1 = screen.min.x + (screen.width() * 0.34).min(450.0);
        let x2 = screen.min.x + (screen.width() * 0.58).min(780.0);
        let x3 = screen.max.x;
        let y0 = screen.min.y;
        let y1 = screen.max.y;
        let c0 = Color32::from_rgba_unmultiplied(9, 10, 12, (242.0 * alpha) as u8);
        let c1 = Color32::from_rgba_unmultiplied(9, 10, 12, (192.0 * alpha) as u8);
        let c2 = Color32::from_rgba_unmultiplied(9, 10, 12, (28.0 * alpha) as u8);
        let c3 = Color32::from_rgba_unmultiplied(9, 10, 12, 0);

        let cols = [(x0, c0), (x1, c1), (x2, c2), (x3, c3)];
        for (x, c) in cols {
            mesh.colored_vertex(Pos2::new(x, y0), c);
            mesh.colored_vertex(Pos2::new(x, y1), c);
        }
        for seg in 0..3u32 {
            let b = seg * 2;
            mesh.add_triangle(b, b + 2, b + 3);
            mesh.add_triangle(b, b + 3, b + 1);
        }
        painter.add(Shape::mesh(mesh));

        let bot_strip = Rect::from_min_max(Pos2::new(screen.min.x, screen.max.y - 44.0), screen.max);
        painter.rect_filled(
            bot_strip,
            0.0,
            Color32::from_rgba_unmultiplied(9, 10, 12, (190.0 * alpha) as u8),
        );
    } else {
        let scrim_a = (alpha * 176.0).clamp(0.0, 255.0) as u8;
        painter.rect_filled(screen, 0.0, with_alpha(BG_SCRIM, scrim_a));
    }

    // Minimalist architectural corner registration ticks
    let tick = 14.0;
    let m = 16.0;
    let tick_stroke = Stroke::new(1.0, with_alpha(HAIRLINE, 190));
    for (cx, cy, dx, dy) in [
        (screen.min.x + m, screen.min.y + m, 1.0, 1.0),
        (screen.max.x - m, screen.min.y + m, -1.0, 1.0),
        (screen.min.x + m, screen.max.y - m, 1.0, -1.0),
        (screen.max.x - m, screen.max.y - m, -1.0, -1.0),
    ] {
        painter.line_segment(
            [Pos2::new(cx, cy), Pos2::new(cx + tick * dx, cy)],
            tick_stroke,
        );
        painter.line_segment(
            [Pos2::new(cx, cy), Pos2::new(cx, cy + tick * dy)],
            tick_stroke,
        );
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

/// Frameless kinetic poster navigation row: slides gently right on focus/hover, lights a `#FF4F17`
/// vertical rail, and sweeps a chamfered left-to-right solid fill wipe. Returns `(clicked, hovered)`.
#[allow(clippy::too_many_arguments)]
pub fn draw_poster_nav_item(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    ui_scale: f32,
    label: &str,
    sublabel: Option<&str>,
    focused: bool,
    hover_anim: f32,
    accent: Color32,
) -> (bool, bool) {
    let response = ui.interact(rect, ui.make_persistent_id(id), Sense::click());
    let hovered = response.hovered();
    let anim = hover_anim.clamp(0.0, 1.0);
    let eased = ease_out_expo(anim);
    let slide_x = 10.0 * ui_scale * eased;
    let shifted = rect.translate(Vec2::new(slide_x, 0.0));
    let p = ui.painter();

    // Subtle 1px baseline divider across the frameless row
    p.line_segment(
        [
            Pos2::new(shifted.min.x, shifted.max.y),
            Pos2::new(shifted.max.x, shifted.max.y),
        ],
        Stroke::new(1.0, with_alpha(HAIRLINE, if focused { 210 } else { 110 })),
    );

    // Left-to-right chamfered wipe fill driven by exponential hover/focus curve
    let wipe_w = shifted.width() * if focused { eased.max(0.08) } else { eased * 0.25 };
    if wipe_w > 1.0 {
        let wipe_rect = Rect::from_min_size(shifted.min, Vec2::new(wipe_w, shifted.height()));
        let fill_col = if focused {
            accent
        } else {
            with_alpha(accent, (52.0 * eased) as u8)
        };
        draw_chamfered_rect(p, wipe_rect, 6.0 * ui_scale, fill_col, Stroke::NONE);
    }

    // Active left vertical signal bar
    let bar_h = shifted.height() * (0.28 + 0.72 * eased);
    let bar_rect = Rect::from_min_size(
        Pos2::new(shifted.min.x, shifted.center().y - bar_h * 0.5),
        Vec2::new(if focused { 4.0 } else { 2.0 }, bar_h),
    );
    p.rect_filled(bar_rect, 0.0, if focused || eased > 0.1 { accent } else { HAIRLINE });

    let inverted = focused && eased > 0.36;
    let text_color = if inverted {
        TEXT_DARK
    } else if focused {
        TEXT_PRIMARY
    } else {
        mix_color(TEXT_MUTED, TEXT_PRIMARY, 0.65 + 0.35 * eased)
    };

    p.text(
        Pos2::new(shifted.min.x + 16.0 * ui_scale, shifted.center().y),
        Align2::LEFT_CENTER,
        label,
        font_body((18.0 * ui_scale).clamp(13.0, 22.0)),
        text_color,
    );
    if let Some(sub) = sublabel {
        p.text(
            Pos2::new(shifted.max.x - 14.0 * ui_scale, shifted.center().y),
            Align2::RIGHT_CENTER,
            sub,
            font_body((12.0 * ui_scale).clamp(10.0, 15.0)),
            if inverted { TEXT_DARK } else { accent },
        );
    }

    (response.clicked(), hovered)
}

/// Interactive chamfered action button with left-to-right wipe rendered strictly via `ui.painter()`.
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
    let eased = ease_out_expo(anim);
    let slide_x = 6.0 * eased;
    let shifted = rect.translate(Vec2::new(slide_x, 0.0));

    let base_fill = Color32::from_rgba_unmultiplied(17, 19, 24, 232);
    let border = if focused {
        accent
    } else {
        mix_color(HAIRLINE, with_alpha(accent, 195), eased)
    };
    draw_chamfered_rect(
        ui.painter(),
        shifted,
        7.0,
        base_fill,
        Stroke::new(1.0, border),
    );

    let wipe_w = shifted.width() * if focused { eased.max(0.10) } else { eased * 0.22 };
    if wipe_w > 1.0 {
        let wipe_rect = Rect::from_min_size(shifted.min, Vec2::new(wipe_w, shifted.height()));
        let fill_col = if focused {
            accent
        } else {
            with_alpha(accent, (48.0 * eased) as u8)
        };
        draw_chamfered_rect(ui.painter(), wipe_rect, 7.0, fill_col, Stroke::NONE);
    }

    let strip_w = 3.0 + 3.0 * eased;
    let strip = Rect::from_min_max(
        shifted.min,
        Pos2::new(shifted.min.x + strip_w, shifted.max.y),
    );
    ui.painter().rect_filled(strip, 0.0, accent);

    let inverted = focused && eased > 0.42;
    let text_color = if inverted { TEXT_DARK } else { TEXT_PRIMARY };
    let sub_color = if inverted {
        Color32::from_rgba_unmultiplied(9, 10, 12, 210)
    } else {
        TEXT_MUTED
    };

    let text_x = shifted.min.x + strip_w + 14.0;
    if let Some(sub) = sublabel {
        ui.painter().text(
            Pos2::new(text_x, shifted.center().y - 7.0),
            Align2::LEFT_CENTER,
            label,
            font_display(19.0),
            text_color,
        );
        ui.painter().text(
            Pos2::new(shifted.max.x - 16.0, shifted.center().y),
            Align2::RIGHT_CENTER,
            sub,
            font_mono(11.5),
            sub_color,
        );
    } else {
        ui.painter().text(
            Pos2::new(text_x, shifted.center().y),
            Align2::LEFT_CENTER,
            label,
            font_display(19.0),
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

    if fill > 0.0 {
        let fw = (rect.width() * fill).max(3.0).min(rect.width());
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
    let scale = (bar.height() / 44.0).clamp(0.76, 1.10);
    painter.line_segment(
        [
            Pos2::new(bar.min.x + 20.0 * scale, bar.min.y),
            Pos2::new(bar.max.x - 16.0 * scale, bar.min.y),
        ],
        Stroke::new(1.0, HAIRLINE),
    );
    let mut x = bar.min.x + 24.0 * scale;
    let cy = bar.center().y;
    for (key, desc) in hints {
        let key_w = ((key.chars().count() as f32) * 6.8 * scale + 12.0 * scale).max(24.0);
        let desc_w = (desc.chars().count() as f32) * 6.8 * scale + 16.0 * scale;
        if x + key_w + desc_w > bar.max.x - 12.0 {
            break;
        }
        let pill_h = (20.0 * scale).clamp(16.0, 24.0);
        let pill = Rect::from_min_size(Pos2::new(x, cy - pill_h * 0.5), Vec2::new(key_w, pill_h));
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
            font_mono((10.5 * scale).clamp(9.0, 12.0)),
            TEXT_PRIMARY,
        );
        x = pill.max.x + 7.0 * scale;
        painter.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            *desc,
            font_body((12.5 * scale).clamp(10.5, 14.0)),
            TEXT_MUTED,
        );
        x += desc_w;
    }
}

/// Interactive Swiss-Brutalist settings row with `< value >` stepper controls.
/// Returns `-1` (prev), `1` (next), or `0` (unchanged), plus `hovered`.
pub fn draw_stepper_row(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    label: &str,
    value_label: &str,
    focused: bool,
    accent: Color32,
) -> (i8, bool) {
    let row_resp = ui.interact(rect, ui.make_persistent_id(format!("{id}_row")), Sense::hover());
    draw_row_bg(ui.painter(), rect, focused, accent);
    let compact = rect.width() < 340.0;
    let pad_x = if compact { 10.0 } else { 16.0 };
    let label_font = if compact { 12.5 } else { 14.5 };
    let value_font = if compact { 10.5 } else { 12.5 };
    let btn_w = if compact { 24.0 } else { 32.0 };
    ui.painter().text(
        Pos2::new(rect.min.x + pad_x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font_body(label_font),
        TEXT_PRIMARY,
    );

    let ctrl_w = if compact {
        (rect.width() * 0.64).clamp(112.0, 210.0)
    } else {
        210.0_f32.min(rect.width() * 0.44)
    };
    let ctrl_rect = Rect::from_min_size(
        Pos2::new(rect.max.x - ctrl_w - pad_x, rect.min.y + 6.0),
        Vec2::new(ctrl_w, rect.height() - 12.0),
    );
    let left_rect = Rect::from_min_size(ctrl_rect.min, Vec2::new(btn_w, ctrl_rect.height()));
    let right_rect = Rect::from_min_size(
        Pos2::new(ctrl_rect.max.x - btn_w, ctrl_rect.min.y),
        Vec2::new(btn_w, ctrl_rect.height()),
    );
    let mid_rect = Rect::from_min_max(
        Pos2::new(left_rect.max.x + 4.0, ctrl_rect.min.y),
        Pos2::new(right_rect.min.x - 4.0, ctrl_rect.max.y),
    );

    let l_resp = ui.interact(left_rect, ui.make_persistent_id(format!("{id}_prev")), Sense::click());
    let r_resp = ui.interact(right_rect, ui.make_persistent_id(format!("{id}_next")), Sense::click());
    let m_resp = ui.interact(mid_rect, ui.make_persistent_id(format!("{id}_mid")), Sense::click());

    for (box_r, txt, hot) in [
        (left_rect, "<", l_resp.hovered()),
        (right_rect, ">", r_resp.hovered()),
    ] {
        draw_chamfered_rect(
            ui.painter(),
            box_r,
            4.0,
            if hot { accent } else { BG_PANEL_ELEVATED },
            Stroke::new(1.0, if hot { accent } else { HAIRLINE }),
        );
        ui.painter().text(
            box_r.center(),
            Align2::CENTER_CENTER,
            txt,
            font_mono(13.0),
            if hot { TEXT_DARK } else { TEXT_PRIMARY },
        );
    }

    draw_chamfered_rect(
        ui.painter(),
        mid_rect,
        4.0,
        BG_BAR_TRACK,
        Stroke::new(1.0, if focused { accent } else { HAIRLINE }),
    );
    ui.painter()
        .with_clip_rect(mid_rect.shrink2(Vec2::new(3.0, 0.0)))
        .text(
            mid_rect.center(),
            Align2::CENTER_CENTER,
            value_label,
            font_mono(value_font),
            TEXT_PRIMARY,
        );

    let delta = if l_resp.clicked() {
        -1
    } else if r_resp.clicked() || m_resp.clicked() {
        1
    } else {
        0
    };
    let hovered = row_resp.hovered() || l_resp.hovered() || r_resp.hovered() || m_resp.hovered();
    (delta, hovered)
}

/// Interactive Swiss-Brutalist toggle row (`ON` / `OFF`). Returns `(toggled, hovered)`.
pub fn draw_toggle_row(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    label: &str,
    enabled: bool,
    on_label: &str,
    off_label: &str,
    focused: bool,
    accent: Color32,
) -> (bool, bool) {
    let resp = ui.interact(rect, ui.make_persistent_id(id), Sense::click());
    draw_row_bg(ui.painter(), rect, focused, accent);
    ui.painter().text(
        Pos2::new(rect.min.x + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font_body(14.5),
        TEXT_PRIMARY,
    );

    let pill = Rect::from_min_size(
        Pos2::new(rect.max.x - 114.0, rect.min.y + 6.0),
        Vec2::new(102.0, rect.height() - 12.0),
    );
    draw_chamfered_rect(
        ui.painter(),
        pill,
        5.0,
        if enabled { accent } else { BG_PANEL_ELEVATED },
        Stroke::new(1.0, if enabled { accent } else { HAIRLINE }),
    );
    ui.painter().text(
        pill.center(),
        Align2::CENTER_CENTER,
        if enabled { on_label } else { off_label },
        font_mono(12.0),
        if enabled { TEXT_DARK } else { TEXT_MUTED },
    );

    (resp.clicked(), resp.hovered())
}

/// Interactive horizontal slider row for `0.0..=1.0` normalized value.
/// Returns `(Option<new_norm>, hovered)`.
#[allow(clippy::too_many_arguments)]
pub fn draw_slider_row(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    label: &str,
    norm: f32,
    value_label: &str,
    focused: bool,
    accent: Color32,
) -> (Option<f32>, bool) {
    let row_resp = ui.interact(rect, ui.make_persistent_id(format!("{id}_row")), Sense::hover());
    draw_row_bg(ui.painter(), rect, focused, accent);
    ui.painter().text(
        Pos2::new(rect.min.x + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font_body(14.5),
        TEXT_PRIMARY,
    );

    let bar_w = 190.0_f32.min(rect.width() * 0.36);
    let track = Rect::from_min_size(
        Pos2::new(rect.max.x - bar_w - 76.0, rect.center().y - 6.0),
        Vec2::new(bar_w, 12.0),
    );
    let drag_rect = track.expand2(Vec2::new(0.0, 8.0));
    let drag_resp = ui.interact(
        drag_rect,
        ui.make_persistent_id(format!("{id}_drag")),
        Sense::click_and_drag(),
    );

    draw_skewed_bar(
        ui.painter(),
        track,
        4.0,
        norm,
        BG_BAR_TRACK,
        accent,
        if focused { accent } else { HAIRLINE },
        false,
    );
    ui.painter().text(
        Pos2::new(rect.max.x - 14.0, rect.center().y),
        Align2::RIGHT_CENTER,
        value_label,
        font_mono(12.5),
        TEXT_PRIMARY,
    );

    let updated = if (drag_resp.dragged() || drag_resp.clicked())
        && let Some(ptr) = drag_resp.interact_pointer_pos()
    {
        Some(((ptr.x - track.min.x) / track.width().max(1.0)).clamp(0.0, 1.0))
    } else {
        None
    };

    (updated, row_resp.hovered() || drag_resp.hovered())
}

/// Interactive keybind pill row (`[W]` / `[LMB]` / `[PRESS KEY...]`). Returns `(clicked, hovered)`.
pub fn draw_keybind_row(
    ui: &mut egui::Ui,
    id: &str,
    rect: Rect,
    label: &str,
    binding_label: &str,
    awaiting: bool,
    focused: bool,
    accent: Color32,
) -> (bool, bool) {
    let resp = ui.interact(rect, ui.make_persistent_id(id), Sense::click());
    draw_row_bg(ui.painter(), rect, focused || awaiting, accent);
    ui.painter().text(
        Pos2::new(rect.min.x + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font_body(14.0),
        TEXT_PRIMARY,
    );

    let pill = Rect::from_min_size(
        Pos2::new(rect.max.x - 166.0, rect.min.y + 4.0),
        Vec2::new(154.0, rect.height() - 8.0),
    );
    draw_chamfered_rect(
        ui.painter(),
        pill,
        5.0,
        if awaiting { accent } else { BG_PANEL_ELEVATED },
        Stroke::new(1.0, if awaiting || focused { accent } else { HAIRLINE }),
    );
    ui.painter().text(
        pill.center(),
        Align2::CENTER_CENTER,
        binding_label,
        font_mono(11.5),
        if awaiting { TEXT_DARK } else { TEXT_PRIMARY },
    );

    (resp.clicked(), resp.hovered())
}

fn draw_row_bg(painter: &egui::Painter, rect: Rect, focused: bool, accent: Color32) {
    draw_chamfered_rect(
        painter,
        rect,
        6.0,
        if focused {
            mix_color(BG_PANEL_ELEVATED, accent, 0.14)
        } else {
            Color32::from_rgba_unmultiplied(16, 20, 28, 195)
        },
        Stroke::new(1.0, if focused { accent } else { HAIRLINE }),
    );
}
