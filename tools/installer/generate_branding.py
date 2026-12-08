"""Generate high-DPI KAIROS branding assets for the Windows Inno Setup wizard and Tauri icons."""

from __future__ import annotations

import struct
from pathlib import Path
from typing import Iterable

from PIL import Image, ImageDraw, ImageFont

REPO_ROOT = Path(__file__).resolve().parents[2]
FONTS_DIR = REPO_ROOT / "launcher" / "public" / "fonts"
INSTALLER_DIR = Path(__file__).resolve().parent
ICONS_DIR = REPO_ROOT / "launcher" / "src-tauri" / "icons"

# KAIROS Design System Palette
OBSIDIAN = (9, 10, 12)
SLATE = (17, 19, 24)
ELEVATED = (23, 26, 33)
HAIRLINE = (38, 43, 54)
BONE = (244, 243, 239)
MUTED = (138, 145, 158)
VERMILION = (255, 79, 23)
VERMILION_DARK = (178, 46, 8)
OK_GREEN = (24, 210, 110)

SCALE = 4


def load_font(filename: str, size_px: int) -> ImageFont.FreeTypeFont:
    font_path = FONTS_DIR / filename
    if font_path.is_file():
        return ImageFont.truetype(str(font_path), size=size_px)
    fallback = Path("C:/Windows/Fonts/segoeuib.ttf")
    return ImageFont.truetype(str(fallback), size=size_px)


def chamfer_poly(x0: float, y0: float, x1: float, y1: float, c: float) -> list[tuple[float, float]]:
    return [
        (x0, y0),
        (x1 - c, y0),
        (x1, y0 + c),
        (x1, y1),
        (x0 + c, y1),
        (x0, y1 - c),
    ]


def draw_k_monogram(
    draw: ImageDraw.ImageDraw,
    cx: float,
    cy: float,
    size: float,
    stem_color: tuple[int, int, int] = BONE,
    blade_color: tuple[int, int, int] = VERMILION,
) -> None:
    """Draw the geometric KAIROS K monogram centered at (cx, cy)."""
    half_h = size * 0.5
    left_x = cx - size * 0.36
    stem_w = size * 0.20

    # Vertical stem (Bone) with slight top-right bevel
    stem_poly = [
        (left_x, cy - half_h),
        (left_x + stem_w, cy - half_h),
        (left_x + stem_w, cy + half_h),
        (left_x, cy + half_h),
    ]
    draw.polygon(stem_poly, fill=stem_color)

    # Upper diagonal blade (Vermilion)
    right_x = cx + size * 0.40
    blade_x = left_x + stem_w
    upper_poly = [
        (blade_x, cy - size * 0.02),
        (right_x - size * 0.16, cy - half_h),
        (right_x, cy - half_h),
        (right_x, cy - half_h + size * 0.14),
        (blade_x + size * 0.06, cy + size * 0.08),
    ]
    draw.polygon(upper_poly, fill=blade_color)

    # Lower diagonal leg (Bone with vermilion slash tip)
    apex_x = blade_x + size * 0.06
    lower_poly = [
        (blade_x, cy + size * 0.02),
        (apex_x + size * 0.07, cy - size * 0.05),
        (right_x, cy + half_h - size * 0.12),
        (right_x, cy + half_h),
        (right_x - size * 0.17, cy + half_h),
    ]
    draw.polygon(lower_poly, fill=stem_color)

    # Signature accent slash along outer leg edge
    tip_poly = [
        (right_x - size * 0.07, cy + half_h - size * 0.20),
        (right_x, cy + half_h - size * 0.12),
        (right_x, cy + half_h),
        (right_x - size * 0.07, cy + half_h),
    ]
    draw.polygon(tip_poly, fill=blade_color)


def draw_tracked_text(
    draw: ImageDraw.ImageDraw,
    center_x: float,
    y: float,
    text: str,
    font: ImageFont.FreeTypeFont,
    fill: tuple[int, int, int],
    tracking: float = 0.0,
) -> float:
    """Draw centered uppercase/tracked text cleanly and return total bottom y."""
    char_widths = [draw.textlength(ch, font=font) for ch in text]
    total_w = sum(char_widths) + max(0, len(text) - 1) * tracking
    cursor_x = center_x - total_w * 0.5
    max_h = 0.0
    for ch, cw in zip(text, char_widths):
        bbox = draw.textbbox((cursor_x, y), ch, font=font)
        max_h = max(max_h, bbox[3] - y)
        draw.text((cursor_x, y), ch, font=font, fill=fill)
        cursor_x += cw + tracking
    return y + max_h


def render_wizard_sidebar(out_path: Path) -> None:
    """Render 328x628 (2x HiDPI Inno Setup 164x314) 24-bit BMP sidebar artwork."""
    w, h = 328, 628
    sw, sh = w * SCALE, h * SCALE
    img = Image.new("RGB", (sw, sh), OBSIDIAN)
    draw = ImageDraw.Draw(img)

    # Architectural diagonal slate backdrop polygon
    draw.polygon(
        [
            (0, int(sh * 0.14)),
            (sw, int(sh * 0.04)),
            (sw, int(sh * 0.72)),
            (0, int(sh * 0.84)),
        ],
        fill=(13, 15, 20),
    )

    # Subtle diagonal tactical lines
    step = 24 * SCALE
    for offset in range(-sh, sw + sh, step):
        draw.line([(offset, 0), (offset + int(sh * 0.35), sh)], fill=(20, 24, 31), width=SCALE)

    # Framing hairline rectangle inset
    pad = 16 * SCALE
    draw.rectangle([pad, pad, sw - pad, sh - pad], outline=HAIRLINE, width=SCALE)

    # Bold vertical Vermilion anchor stripe on the left edge
    draw.rectangle([0, 0, 5 * SCALE, sh], fill=VERMILION)

    # Top header strip inside frame
    mono_sm = load_font("JetBrainsMono-Bold.ttf", 11 * SCALE)
    mono_xs = load_font("JetBrainsMono-Medium.ttf", 9 * SCALE)
    sans_sub = load_font("ChakraPetch-SemiBold.ttf", 13 * SCALE)
    display_lg = load_font("BigShouldersDisplay-Black.ttf", 64 * SCALE)

    draw.rectangle([28 * SCALE, 30 * SCALE, 34 * SCALE, 36 * SCALE], fill=VERMILION)
    draw.text((42 * SCALE, 26 * SCALE), "KAIROS // SETUP", font=mono_sm, fill=MUTED)
    draw.line([(28 * SCALE, 52 * SCALE), (sw - 28 * SCALE, 52 * SCALE)], fill=HAIRLINE, width=SCALE)

    # Central chamfered crest holding the K monogram
    crest_cx = sw * 0.5
    crest_cy = sh * 0.33
    crest_r = 74 * SCALE
    crest = chamfer_poly(
        crest_cx - crest_r,
        crest_cy - crest_r,
        crest_cx + crest_r,
        crest_cy + crest_r,
        20 * SCALE,
    )
    draw.polygon(crest, fill=SLATE, outline=HAIRLINE)

    # Inner glowing vermilion accent corners on crest
    draw.line(
        [
            (crest_cx - crest_r, crest_cy - crest_r + 22 * SCALE),
            (crest_cx - crest_r, crest_cy - crest_r),
            (crest_cx - crest_r + 22 * SCALE, crest_cy - crest_r),
        ],
        fill=VERMILION,
        width=3 * SCALE,
    )
    draw.line(
        [
            (crest_cx + crest_r - 22 * SCALE, crest_cy + crest_r),
            (crest_cx + crest_r, crest_cy + crest_r),
            (crest_cx + crest_r, crest_cy + crest_r - 22 * SCALE),
        ],
        fill=VERMILION,
        width=3 * SCALE,
    )

    draw_k_monogram(draw, crest_cx, crest_cy, size=84 * SCALE)

    # Display title
    title_y = crest_cy + crest_r + 24 * SCALE
    draw_tracked_text(draw, crest_cx, title_y, "KAIROS", display_lg, BONE, tracking=5 * SCALE)

    # Vermilion rule under title
    rule_y = title_y + 70 * SCALE
    draw.rectangle(
        [int(crest_cx - 42 * SCALE), int(rule_y), int(crest_cx + 42 * SCALE), int(rule_y + 3 * SCALE)],
        fill=VERMILION,
    )

    # Subtitle
    sub_y = rule_y + 16 * SCALE
    draw_tracked_text(draw, crest_cx, sub_y, "3D ARENA FIGHTER", sans_sub, BONE, tracking=2.5 * SCALE)

    # Bottom technical spec telemetry card
    card_x0 = 28 * SCALE
    card_x1 = sw - 28 * SCALE
    card_y0 = sh - 122 * SCALE
    card_y1 = sh - 28 * SCALE
    draw.polygon(
        chamfer_poly(card_x0, card_y0, card_x1, card_y1, 10 * SCALE),
        fill=SLATE,
        outline=HAIRLINE,
    )
    draw.rectangle([card_x0, card_y0, card_x0 + 3 * SCALE, card_y1 - 10 * SCALE], fill=VERMILION)

    specs = [
        ("ENGINE", "60 HZ ROLLBACK", OK_GREEN),
        ("PACKAGE", "LAUNCHER + STUDIO", BONE),
        ("MODS", ".KPACK SANDBOX", MUTED),
    ]
    row_y = card_y0 + 16 * SCALE
    for k, v, col in specs:
        draw.text((card_x0 + 14 * SCALE, row_y), k, font=mono_xs, fill=MUTED)
        vw = draw.textlength(v, font=mono_xs)
        draw.text((card_x1 - 14 * SCALE - vw, row_y), v, font=mono_xs, fill=col)
        row_y += 26 * SCALE

    out = img.resize((w, h), Image.Resampling.LANCZOS).convert("RGB")
    out.save(out_path, format="BMP")


def render_wizard_small(out_path: Path) -> None:
    """Render 110x116 (2x HiDPI Inno Setup 55x58) 24-bit BMP small header icon."""
    w, h = 110, 116
    sw, sh = w * SCALE, h * SCALE
    img = Image.new("RGB", (sw, sh), OBSIDIAN)
    draw = ImageDraw.Draw(img)

    pad = 8 * SCALE
    tile = chamfer_poly(pad, pad, sw - pad, sh - pad, 14 * SCALE)
    draw.polygon(tile, fill=SLATE, outline=HAIRLINE)
    # Top accent bar inside tile
    draw.rectangle([pad + 1, pad + 1, sw - pad - 15 * SCALE, pad + 5 * SCALE], fill=VERMILION)

    draw_k_monogram(draw, sw * 0.5, sh * 0.52, size=64 * SCALE)

    out = img.resize((w, h), Image.Resampling.LANCZOS).convert("RGB")
    out.save(out_path, format="BMP")


def render_app_icons(icons_dir: Path) -> None:
    """Render crisp RGBA master icon and export 128x128.png, 32x32.png, and multi-size icon.ico."""
    icons_dir.mkdir(parents=True, exist_ok=True)
    master_size = 512
    img = Image.new("RGBA", (master_size, master_size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    margin = 20
    plate = chamfer_poly(margin, margin, master_size - margin, master_size - margin, 64)
    draw.polygon(plate, fill=OBSIDIAN + (255,), outline=VERMILION + (255,))

    # Crisp thick border frame via inset polygon
    inset = 32
    inner = chamfer_poly(inset, inset, master_size - inset, master_size - inset, 54)
    draw.polygon(inner, fill=SLATE + (255,), outline=HAIRLINE + (255,))

    # Bold vermilion left accent bar clipped cleanly inside frame height
    draw.rectangle([margin + 6, margin + 20, margin + 22, master_size - margin - 68], fill=VERMILION + (255,))

    draw_k_monogram(
        draw,
        master_size * 0.51,
        master_size * 0.50,
        size=master_size * 0.56,
        stem_color=BONE + (255,),
        blade_color=VERMILION + (255,),
    )

    icon_128 = img.resize((128, 128), Image.Resampling.LANCZOS)
    icon_32 = img.resize((32, 32), Image.Resampling.LANCZOS)
    icon_128.save(icons_dir / "128x128.png", format="PNG")
    icon_32.save(icons_dir / "32x32.png", format="PNG")

    ico_sizes: list[tuple[int, int]] = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    img.save(icons_dir / "icon.ico", format="ICO", sizes=ico_sizes)


def verify_bmp_24bit(path: Path, expected_w: int, expected_h: int) -> None:
    data = path.read_bytes()
    assert data[:2] == b"BM", f"{path} missing BM signature"
    width, height, _planes, bpp, compression = struct.unpack("<iiHHI", data[18:34])
    assert (width, height) == (expected_w, expected_h), f"{path} size {(width, height)} != {(expected_w, expected_h)}"
    assert bpp == 24, f"{path} bpp {bpp} != 24"
    assert compression == 0, f"{path} compression {compression} != 0 (must be BI_RGB)"


def main() -> None:
    sidebar_bmp = INSTALLER_DIR / "wizard_sidebar.bmp"
    small_bmp = INSTALLER_DIR / "wizard_small.bmp"

    render_wizard_sidebar(sidebar_bmp)
    render_wizard_small(small_bmp)
    render_app_icons(ICONS_DIR)

    verify_bmp_24bit(sidebar_bmp, 328, 628)
    verify_bmp_24bit(small_bmp, 110, 116)

    ico_size = (ICONS_DIR / "icon.ico").stat().st_size
    assert ico_size > 10_000, f"icon.ico unexpectedly small ({ico_size} bytes)"
    print(
        f"Generated OK: {sidebar_bmp.name} ({sidebar_bmp.stat().st_size} B), "
        f"{small_bmp.name} ({small_bmp.stat().st_size} B), icon.ico ({ico_size} B)"
    )


if __name__ == "__main__":
    main()
