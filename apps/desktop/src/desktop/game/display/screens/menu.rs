//! Main menu screen renderer: parallax planet background (`mmenu.jpg`) with
//! optional hue rotation, CSS 3D-projected holographic menu panel with
//! additive blending (`plus-lighter`), logo, and copyright notice.
use crate::desktop::game::display::color::ColorFunction;
use crate::desktop::game::display::screens::MenuScreenState;
use crate::desktop::game::display::text::field::{Align, Field, precache};
use crate::desktop::game::display::ui_widgets::{
    TEXT_QUALITY_SCALE, UiFont, UiText, label_baseline, text_clip,
};
use crate::desktop::game::display::{Clip, DrawImage, Operation};
use num_traits::ToPrimitive;
use pb2_game::page::Game;
use std::collections::BTreeMap;
use tiny_skia::{BlendMode, FilterQuality, Pixmap, PixmapPaint, PremultipliedColorU8, Transform};

/// Stage dimensions in logical units.
const STAGE_SIZE: (f64, f64) = (800.0, 400.0);

/// Background image CSS display dimensions (`1162 x 591`) and center offset.
const BG_DISPLAY_SIZE: (f64, f64) = (1162.0, 591.0);
const BG_OFFSET: (f64, f64) = (-581.0, -296.0);

/// Logo placement `(434, 45)` and uniform scale `288 / 611`.
const LOGO_PLACE: (f64, f64) = (434.0, 45.0);
const LOGO_SCALE: f64 = 288.0 / 611.0;

/// Copyright notice position `(790, 373)`, size `6`, and color `#ffffff33`.
const COPYRIGHT_PLACE: (f64, f64) = (790.0, 373.0);
const COPYRIGHT_SIZE: f64 = 6.0;
const COPYRIGHT_COLOR: [u8; 4] = [0xFF, 0xFF, 0xFF, 0x33];
const COPYRIGHT_TEXT: &str = "Plazma Burst 2 (January 22, 2026 version)\n(C) 2010 - 2026 by .:Eric Gurt:.\nAll rights reserved";

/// CSS perspective depth (`445px`) and camera center (`(400, 200)`).
const PERSPECTIVE: f64 = 445.0;
const PERSPECTIVE_CENTER: (f64, f64) = (400.0, 200.0);

/// CSS panel 3D transform: `translate3d(-45px, 182px, -210px) rotateY(55deg) rotateX(-1.6deg)`.
const PANEL_TRANSLATE: (f64, f64, f64) = (-45.0, 182.0, -210.0);
const PANEL_ROTATE_DEG: (f64, f64) = (55.0, -1.6);
const PANEL_SIZE: (f64, f64) = (800.0, 200.0);
const HALF: f64 = 2.0;

/// Menu button dimensions `(200 x 20)`, left padding `17px`, font size `12px`,
/// and text color `#BBD7FF`.
const BUTTON_WIDTH: f64 = 200.0;
const BUTTON_HEIGHT: f64 = 20.0;
const BUTTON_PAD_LEFT: f64 = 17.0;
const MENU_TEXT_SIZE: f64 = 12.0;
const BUTTON_COLOR: [u8; 4] = [0xBB, 0xD7, 0xFF, 0xFF];
const GREETING_COLOR: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

/// Greeting line offset above the panel (`bottom: calc(100% + 20px)`).
const GREETING_OFFSET_Y: f64 = -20.0;
const GREETING_ALPHA_MULT: f64 = 1.3;

/// Button hover highlight tint (`#66CCFF47`) and border (`#3573B0`).
const HOVER_FILL: [u8; 4] = [0x66, 0xCC, 0xFF, 0x47];
const HOVER_BORDER: [u8; 4] = [0x35, 0x73, 0xB0, 0xFF];

/// Visible main menu buttons `(original_index, caption)` in display order.
pub(crate) const VISIBLE_MENU_BUTTONS: [(usize, &str); 5] = [
    (0, "CAMPAIGN"),
    (1, "FAQ"),
    (2, "SETTINGS & PERFORMANCE"),
    (3, "MULTIPLAYER"),
    (5, "CREDITS"),
];

/// Offscreen panel bitmap resolution multiplier for crisp 3D warping.
const PANEL_RASTER_SCALE: f64 = 2.0;

/// Offscreen panel top margin to accommodate the greeting line above `y = 0`.
const PANEL_TOP_MARGIN: f64 = 48.0;

/// Offscreen panel logical width and height (`420 x 260`).
const PANEL_CANVAS_LOGICAL: (f64, f64) = (420.0, 260.0);

/// Degree to radian conversion factor.
const DEG_TO_RAD: f64 = std::f64::consts::PI / 180.0;

/// Full channel byte value.
const BYTE_MAX: f64 = 255.0;

/// Collect UI text keys needed by the canvas layer of the main menu.
pub(crate) fn collect_texts(keys: &mut Vec<UiText>) {
    keys.push(UiText::html(
        COPYRIGHT_TEXT,
        UiFont::Mono,
        COPYRIGHT_SIZE,
        Align::Right,
        COPYRIGHT_COLOR,
    ));
}

/// Build the canvas-layer clip of the main menu (`logo` and copyright text).
pub(crate) fn canvas_clip(logo: Option<DrawImage>, texts: &BTreeMap<UiText, DrawImage>) -> Clip {
    let mut children = Vec::new();
    if let Some(image) = logo {
        children.push(Clip {
            horizontal: LOGO_PLACE.0,
            vertical: LOGO_PLACE.1,
            scale_x: LOGO_SCALE,
            scale_y: LOGO_SCALE,
            graphics: Some(vec![Operation::Image(image)]),
            ..Clip::default()
        });
    }
    let copyright_key = UiText::html(
        COPYRIGHT_TEXT,
        UiFont::Mono,
        COPYRIGHT_SIZE,
        Align::Right,
        COPYRIGHT_COLOR,
    );
    children.push(text_clip(
        (
            COPYRIGHT_PLACE.0,
            label_baseline(COPYRIGHT_PLACE.1, COPYRIGHT_SIZE),
        ),
        1.0,
        &copyright_key,
        texts,
    ));
    Clip {
        children,
        ..Clip::default()
    }
}

/// Draw the parallax `mmenu.jpg` background onto `canvas` (at `render_scale`,
/// e.g. `2.0` for `1600x800`), applying `menu_hue` rotation when non-zero.
pub(crate) fn draw_background(
    canvas: &mut Pixmap,
    render_scale: f64,
    mmenu: &Pixmap,
    game: &Game,
    screen: &MenuScreenState,
) {
    let source_ref;
    let source_pixmap = if game.state.main_timeline.menu_hue == 0.0 {
        mmenu
    } else {
        let degrees = game.state.main_timeline.menu_hue.to_f32().unwrap_or(0.0);
        source_ref = ColorFunction::HueRotate(degrees).apply(mmenu);
        &source_ref
    };
    let scale_x =
        BG_DISPLAY_SIZE.0 / f64::from(source_pixmap.width()) * screen.menu_bg_scale * render_scale;
    let scale_y =
        BG_DISPLAY_SIZE.1 / f64::from(source_pixmap.height()) * screen.menu_bg_scale * render_scale;
    let translate_x = (screen.menu_bg_pos.0 + BG_OFFSET.0 * screen.menu_bg_scale) * render_scale;
    let translate_y = (screen.menu_bg_pos.1 + BG_OFFSET.1 * screen.menu_bg_scale) * render_scale;
    let (Some(sx), Some(sy), Some(tx), Some(ty)) = (
        scale_x.to_f32(),
        scale_y.to_f32(),
        translate_x.to_f32(),
        translate_y.to_f32(),
    ) else {
        return;
    };
    let transform = Transform::from_row(sx, 0.0, 0.0, sy, tx, ty);
    let paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Bilinear,
    };
    canvas.draw_pixmap(0, 0, source_pixmap.as_ref(), &paint, transform, None);
}

/// Project a point `(local_x, local_y)` in the `pb2MenuPanel` coordinate
/// space to stage coordinates `(stage_x, stage_y)` using CSS 3D transform math.
pub(crate) fn project_panel_point(local_x: f64, local_y: f64) -> Option<(f64, f64)> {
    let origin_x = PANEL_SIZE.0 / HALF;
    let origin_y = PANEL_SIZE.1 / HALF;
    let px = local_x - origin_x;
    let py = local_y - origin_y;
    let angle_x = PANEL_ROTATE_DEG.1 * DEG_TO_RAD;
    let angle_y = PANEL_ROTATE_DEG.0 * DEG_TO_RAD;
    let (sin_x, cos_x) = angle_x.sin_cos();
    let (sin_y, cos_y) = angle_y.sin_cos();
    let y1 = py * cos_x;
    let z1 = py * sin_x;
    let x2 = px * cos_y + z1 * sin_y;
    let y2 = y1;
    let z2 = -px * sin_y + z1 * cos_y;
    let world_x = x2 + origin_x + PANEL_TRANSLATE.0;
    let world_y = y2 + origin_y + PANEL_TRANSLATE.1;
    let world_z = z2 + PANEL_TRANSLATE.2;
    let depth = PERSPECTIVE - world_z;
    if depth <= 1.0 {
        return None;
    }
    let factor = PERSPECTIVE / depth;
    let stage_x = PERSPECTIVE_CENTER.0 + (world_x - PERSPECTIVE_CENTER.0) * factor;
    let stage_y = PERSPECTIVE_CENTER.1 + (world_y - PERSPECTIVE_CENTER.1) * factor;
    Some((stage_x, stage_y))
}

/// Inverse-project a stage coordinate `(stage_x, stage_y)` onto the
/// `pb2MenuPanel` plane (`z = 0` in panel coordinates).
pub(crate) fn unproject_stage_point(stage_x: f64, stage_y: f64) -> Option<(f64, f64)> {
    let origin_x = PANEL_SIZE.0 / HALF;
    let origin_y = PANEL_SIZE.1 / HALF;
    let angle_x = PANEL_ROTATE_DEG.1 * DEG_TO_RAD;
    let angle_y = PANEL_ROTATE_DEG.0 * DEG_TO_RAD;
    let (sin_x, cos_x) = angle_x.sin_cos();
    let (sin_y, cos_y) = angle_y.sin_cos();
    let ray_x = stage_x - PERSPECTIVE_CENTER.0;
    let ray_y = stage_y - PERSPECTIVE_CENTER.1;
    let ray_z = -PERSPECTIVE;
    let center_x = origin_x + PANEL_TRANSLATE.0 - PERSPECTIVE_CENTER.0;
    let center_y = origin_y + PANEL_TRANSLATE.1 - PERSPECTIVE_CENTER.1;
    let center_z = PANEL_TRANSLATE.2 - PERSPECTIVE;
    let normal_x = sin_y * cos_x;
    let normal_y = -sin_x;
    let normal_z = cos_y * cos_x;
    let denom = ray_x * normal_x + ray_y * normal_y + ray_z * normal_z;
    if denom.abs() < 1e-6 {
        return None;
    }
    let param = (center_x * normal_x + center_y * normal_y + center_z * normal_z) / denom;
    if param <= 0.0 {
        return None;
    }
    let hit_x = param * ray_x - center_x;
    let hit_y = param * ray_y - center_y;
    let hit_z = param * ray_z - center_z;
    let px = hit_x * cos_y - hit_z * sin_y;
    let z1 = hit_x * sin_y + hit_z * cos_y;
    let py = hit_y * cos_x + z1 * sin_x;
    Some((px + origin_x, py + origin_y))
}

/// Hit-test a stage point against the 3D-projected visible main menu buttons.
pub(crate) fn hit_test_menu_button(stage_x: f64, stage_y: f64) -> Option<usize> {
    let (local_x, local_y) = unproject_stage_point(stage_x, stage_y)?;
    if !(0.0..=BUTTON_WIDTH).contains(&local_x) || local_y < 0.0 {
        return None;
    }
    for (row_index, (button_id, _)) in VISIBLE_MENU_BUTTONS.iter().enumerate() {
        let top = f64::from(u32::try_from(row_index).ok()?) * BUTTON_HEIGHT;
        if local_y >= top && local_y < top + BUTTON_HEIGHT {
            return Some(*button_id);
        }
    }
    None
}

/// Draw the 3D-projected `pb2MenuPanel` (greeting line + 5 visible buttons +
/// optional hover highlight) onto `canvas` with `plus-lighter` additive blend.
pub(crate) fn draw_menu_panel_3d(
    canvas: &mut Pixmap,
    render_scale: f64,
    mono_font: &mut crate::desktop::game::display::text::Font,
    game: &Game,
    screen: &MenuScreenState,
) {
    let panel_w = (PANEL_CANVAS_LOGICAL.0 * PANEL_RASTER_SCALE).round();
    let panel_h = (PANEL_CANVAS_LOGICAL.1 * PANEL_RASTER_SCALE).round();
    let (Some(pw), Some(ph)) = (panel_w.to_u32(), panel_h.to_u32()) else {
        return;
    };
    let Some(mut panel) = Pixmap::new(pw, ph) else {
        return;
    };
    let greeting = if screen.menu_greeting.is_empty() {
        format!(
            "Welcome back, {}!",
            game.state.main_timeline.load_input.nickname
        )
    } else {
        screen.menu_greeting.clone()
    };
    let greeting_alpha = (screen.menu_alpha * GREETING_ALPHA_MULT).clamp(0.0, 1.0);
    draw_flat_mono(
        &mut panel,
        mono_font,
        &greeting,
        (0.0, PANEL_TOP_MARGIN + GREETING_OFFSET_Y - 12.0),
        GREETING_COLOR,
        greeting_alpha,
    );
    for (row_index, (button_id, caption)) in VISIBLE_MENU_BUTTONS.iter().enumerate() {
        let row_y =
            PANEL_TOP_MARGIN + f64::from(u32::try_from(row_index).unwrap_or(0)) * BUTTON_HEIGHT;
        let is_hovered = screen.menu_hover == Some(*button_id);
        if is_hovered {
            fill_panel_rect(
                &mut panel,
                (0.0, row_y, BUTTON_WIDTH, BUTTON_HEIGHT),
                HOVER_FILL,
                Some(HOVER_BORDER),
            );
        }
        let button_alpha = if is_hovered {
            1.0
        } else {
            screen.menu_alpha.clamp(0.0, 1.0)
        };
        draw_flat_mono(
            &mut panel,
            mono_font,
            caption,
            (BUTTON_PAD_LEFT, row_y + 4.0),
            BUTTON_COLOR,
            button_alpha,
        );
    }
    warp_panel_additive(canvas, render_scale, &panel);
}

/// Rasterize one line of `DejaVuSansMono` size 12 onto the offscreen 2x panel.
fn draw_flat_mono(
    panel: &mut Pixmap,
    mono_font: &mut crate::desktop::game::display::text::Font,
    text: &str,
    (logical_x, logical_y): (f64, f64),
    color: [u8; 4],
    alpha: f64,
) {
    let field = Field {
        text,
        is_truthy: !text.is_empty(),
        size: MENU_TEXT_SIZE * TEXT_QUALITY_SCALE,
        align: Align::Left,
        color,
        shadows: &[],
        letter_spacing: 0.0,
    };
    let Some((glyph_pixmap, (origin_x, origin_y))) = precache(mono_font, &field) else {
        return;
    };
    let scale = PANEL_RASTER_SCALE / TEXT_QUALITY_SCALE;
    let baseline_y = logical_y + MENU_TEXT_SIZE * 0.85;
    let tx = logical_x * PANEL_RASTER_SCALE + origin_x * scale;
    let ty = baseline_y * PANEL_RASTER_SCALE + origin_y * scale;
    let (Some(sc), Some(dx), Some(dy), Some(opacity)) =
        (scale.to_f32(), tx.to_f32(), ty.to_f32(), alpha.to_f32())
    else {
        return;
    };
    let paint = PixmapPaint {
        opacity,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Bilinear,
    };
    panel.draw_pixmap(
        0,
        0,
        glyph_pixmap.as_ref(),
        &paint,
        Transform::from_row(sc, 0.0, 0.0, sc, dx, dy),
        None,
    );
}

/// Fill a rectangle (with optional 1px border) on the offscreen 2x panel.
fn fill_panel_rect(
    panel: &mut Pixmap,
    (left, top, width, height): (f64, f64, f64, f64),
    fill: [u8; 4],
    border: Option<[u8; 4]>,
) {
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(fill[0], fill[1], fill[2], fill[3]);
    let scale = PANEL_RASTER_SCALE;
    let (Some(rx), Some(ry), Some(rw), Some(rh)) = (
        (left * scale).to_f32(),
        (top * scale).to_f32(),
        (width * scale).to_f32(),
        (height * scale).to_f32(),
    ) else {
        return;
    };
    if let Some(rect) = tiny_skia::Rect::from_xywh(rx, ry, rw, rh) {
        panel.fill_rect(rect, &paint, Transform::identity(), None);
        if let Some(stroke_color) = border {
            let mut stroke_paint = tiny_skia::Paint::default();
            stroke_paint.set_color_rgba8(
                stroke_color[0],
                stroke_color[1],
                stroke_color[2],
                stroke_color[3],
            );
            let stroke = tiny_skia::Stroke {
                width: scale.to_f32().unwrap_or(2.0),
                ..tiny_skia::Stroke::default()
            };
            let mut builder = tiny_skia::PathBuilder::new();
            builder.push_rect(rect);
            if let Some(path) = builder.finish() {
                panel.stroke_path(&path, &stroke_paint, &stroke, Transform::identity(), None);
            }
        }
    }
}

/// Perspective-warp the offscreen `panel` onto `canvas` with `plus-lighter`
/// additive channel clamping (`min(255, dst + src)`).
fn warp_panel_additive(canvas: &mut Pixmap, render_scale: f64, panel: &Pixmap) {
    let corners = [
        project_panel_point(0.0, -PANEL_TOP_MARGIN),
        project_panel_point(PANEL_CANVAS_LOGICAL.0, -PANEL_TOP_MARGIN),
        project_panel_point(0.0, PANEL_CANVAS_LOGICAL.1 - PANEL_TOP_MARGIN),
        project_panel_point(
            PANEL_CANVAS_LOGICAL.0,
            PANEL_CANVAS_LOGICAL.1 - PANEL_TOP_MARGIN,
        ),
    ];
    let mut min_x = STAGE_SIZE.0;
    let mut min_y = STAGE_SIZE.1;
    let mut max_x = 0.0_f64;
    let mut max_y = 0.0_f64;
    for corner in corners.into_iter().flatten() {
        min_x = min_x.min(corner.0);
        min_y = min_y.min(corner.1);
        max_x = max_x.max(corner.0);
        max_y = max_y.max(corner.1);
    }
    let canvas_w = canvas.width();
    let canvas_h = canvas.height();
    let x_start = (min_x * render_scale)
        .floor()
        .max(0.0)
        .to_u32()
        .unwrap_or(0);
    let y_start = (min_y * render_scale)
        .floor()
        .max(0.0)
        .to_u32()
        .unwrap_or(0);
    let x_end = (max_x * render_scale)
        .ceil()
        .min(f64::from(canvas_w))
        .to_u32()
        .unwrap_or(canvas_w);
    let y_end = (max_y * render_scale)
        .ceil()
        .min(f64::from(canvas_h))
        .to_u32()
        .unwrap_or(canvas_h);
    let panel_w = panel.width();
    let panel_h = panel.height();
    let panel_pixels = panel.pixels();
    let dst_pixels = canvas.pixels_mut();
    let width_usize = usize::try_from(canvas_w).unwrap_or(0);
    for py in y_start..y_end {
        let stage_y = (f64::from(py) + 0.5) / render_scale;
        let row_offset = usize::try_from(py).unwrap_or(0) * width_usize;
        for px in x_start..x_end {
            let stage_x = (f64::from(px) + 0.5) / render_scale;
            let Some((local_x, local_y)) = unproject_stage_point(stage_x, stage_y) else {
                continue;
            };
            let sample_x = local_x * PANEL_RASTER_SCALE;
            let sample_y = (local_y + PANEL_TOP_MARGIN) * PANEL_RASTER_SCALE;
            if sample_x < 0.0
                || sample_y < 0.0
                || sample_x >= f64::from(panel_w) - 1.0
                || sample_y >= f64::from(panel_h) - 1.0
            {
                continue;
            }
            let src = bilinear_sample(panel_pixels, panel_w, sample_x, sample_y);
            if src[3] == 0 {
                continue;
            }
            let index = row_offset + usize::try_from(px).unwrap_or(0);
            let Some(dst) = dst_pixels.get_mut(index) else {
                continue;
            };
            let red = dst.red().saturating_add(src[0]);
            let green = dst.green().saturating_add(src[1]);
            let blue = dst.blue().saturating_add(src[2]);
            let alpha = dst.alpha().saturating_add(src[3]);
            if let Some(mixed) = PremultipliedColorU8::from_rgba(red, green, blue, alpha) {
                *dst = mixed;
            }
        }
    }
}

/// Bilinearly sample a premultiplied RGBA pixel at `(sx, sy)`.
fn bilinear_sample(pixels: &[PremultipliedColorU8], width: u32, sx: f64, sy: f64) -> [u8; 4] {
    let x0 = sx.floor().to_u32().unwrap_or(0);
    let y0 = sy.floor().to_u32().unwrap_or(0);
    let fx = sx - f64::from(x0);
    let fy = sy - f64::from(y0);
    let row0 = usize::try_from(y0).unwrap_or(0) * usize::try_from(width).unwrap_or(0);
    let row1 = row0 + usize::try_from(width).unwrap_or(0);
    let col0 = usize::try_from(x0).unwrap_or(0);
    let col1 = col0 + 1;
    let p00 = pixels
        .get(row0 + col0)
        .copied()
        .unwrap_or(PremultipliedColorU8::TRANSPARENT);
    let p10 = pixels
        .get(row0 + col1)
        .copied()
        .unwrap_or(PremultipliedColorU8::TRANSPARENT);
    let p01 = pixels
        .get(row1 + col0)
        .copied()
        .unwrap_or(PremultipliedColorU8::TRANSPARENT);
    let p11 = pixels
        .get(row1 + col1)
        .copied()
        .unwrap_or(PremultipliedColorU8::TRANSPARENT);
    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;
    let blend = |c00: u8, c10: u8, c01: u8, c11: u8| -> u8 {
        let sum = f64::from(c00) * w00
            + f64::from(c10) * w10
            + f64::from(c01) * w01
            + f64::from(c11) * w11;
        sum.round().clamp(0.0, BYTE_MAX).to_u8().unwrap_or(0)
    };
    [
        blend(p00.red(), p10.red(), p01.red(), p11.red()),
        blend(p00.green(), p10.green(), p01.green(), p11.green()),
        blend(p00.blue(), p10.blue(), p01.blue(), p11.blue()),
        blend(p00.alpha(), p10.alpha(), p01.alpha(), p11.alpha()),
    ]
}
