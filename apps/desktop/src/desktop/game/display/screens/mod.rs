//! Menu screens dispatcher, state, equipment gun filter precaching, and
//! interactive click/hover/wheel/keyboard handlers for all 10 screens:
//! main menu, settings, difficulty, equipment, campaign, achievements,
//! custom map, name prompt, loading, and credits.
pub(crate) mod campaign;
pub(crate) mod menu;
pub(crate) mod other;
pub(crate) mod settings;

use crate::desktop::game::display::color::{ColorFunction, ColorMatrix};
use crate::desktop::game::display::screens::campaign::{
    CampaignHit, DifficultyHit, EquipmentHit, build_campaign_clip, build_difficulty_clip,
    build_equipment_clip, collect_campaign_texts, collect_difficulty_texts,
    collect_equipment_texts, hit_test_campaign, hit_test_difficulty, hit_test_equipment,
};
use crate::desktop::game::display::screens::menu::{
    canvas_clip as menu_canvas_clip, collect_texts as collect_menu_texts, draw_background,
    draw_menu_panel_3d, hit_test_menu_button,
};
use crate::desktop::game::display::screens::other::{
    build_achievements_clip, build_credits_clip, build_custom_map_clip, build_loading_clip,
    build_name_prompt_clip, collect_achievements_texts, collect_credits_texts,
    collect_custom_map_texts, collect_loading_texts, collect_name_prompt_texts,
};
use crate::desktop::game::display::screens::settings::{
    SettingsHit, build_clip as build_settings_clip, collect_texts as collect_settings_texts,
    hit_test as hit_test_settings,
};
use crate::desktop::game::display::sheets::SpriteSheets;
use crate::desktop::game::display::text::shadow::{Layer, drop_shadow};
use crate::desktop::game::display::ui_widgets::UiText;
use crate::desktop::game::display::{Clip, DrawImage};
use num_traits::ToPrimitive;
use pb2_game::contact::Events;
use pb2_game::main_timeline::menu_screens::{
    DifficultyChoice, apply_setting_toggle, campaign_click_level, campaign_dismiss_score,
    campaign_next_level, campaign_step_skin, cancel_name_prompt, credits_back, custom_map_play,
    equipment_click_item, equipment_set_battlesuit_heavy, equipment_set_time_warp,
    menu_click_button, menu_scroll_hue, select_difficulty, submit_name_prompt,
};
use pb2_game::main_timeline::{FrameLabel, go_to_and_stop};
use pb2_game::page::settings::PageSettings;
use pb2_game::page::{Game, Page, PageHost};
use std::collections::BTreeMap;
use tiny_skia::{Pixmap, PremultipliedColorU8};

/// Padding around a 2x-stage equipment gun sprite (`outline = 9`, `9 * 2 = 18`).
const GUN_FILTER_PAD: usize = 18;

/// Target scale factor (`RENDER_RESOLUTION = 2.0`) for filtering equipment icons.
const GUN_FILTER_SCALE: f64 = 2.0;

/// Brightness divisor of `AdjustColorFilter` (`1 + brightness / 110`).
const BRIGHTNESS_DIVISOR: f32 = 110.0;

/// Contrast / saturation divisor of `AdjustColorFilter` (`1 + value / 100`).
const PERCENT_DIVISOR: f32 = 100.0;

/// Channel maximum in floating-point color conversion.
const CHANNEL_MAX: f32 = 255.0;

/// Menu screen visual & interaction state kept by the desktop host.
#[derive(Debug, Clone)]
pub(crate) struct MenuScreenState {
    /// Parallax background center `(x, y)` on the main menu.
    pub(crate) menu_bg_pos: (f64, f64),
    /// Parallax background uniform scale on the main menu.
    pub(crate) menu_bg_scale: f64,
    /// Currently hovered main menu button id (`0..8`), if any.
    pub(crate) menu_hover: Option<usize>,
    /// Main menu panel opacity (`0.5` idle, `1.0` hovered).
    pub(crate) menu_alpha: f64,
    /// Main menu greeting / terminal prompt line override (empty uses default greeting).
    pub(crate) menu_greeting: String,
    /// Currently hovered difficulty choice, if any.
    pub(crate) difficulty_hover: Option<DifficultyChoice>,
    /// Scroll offset (`<= 0`) of the achievements list.
    pub(crate) achievements_scroll: f64,
    /// Vertical position of the scrolling credits container (starts at `380.0`).
    pub(crate) credits_scroll: f64,
    /// Whether the custom cursor sprite draws on top of menu screens.
    pub(crate) show_cursor: bool,
    /// Current animation frame (`1..=6`) of the menu cursor sprite.
    pub(crate) cursor_frame: f64,
}

impl Default for MenuScreenState {
    fn default() -> Self {
        Self {
            menu_bg_pos: (400.0, 200.0),
            menu_bg_scale: 1.0,
            menu_hover: None,
            menu_alpha: 0.5,
            menu_greeting: String::new(),
            difficulty_hover: None,
            achievements_scroll: 0.0,
            credits_scroll: 380.0,
            show_cursor: true,
            cursor_frame: 1.0,
        }
    }
}

/// Collect every `UiText` key required for the active menu screen.
pub(crate) fn collect_screen_texts(
    game: &Game,
    settings: &PageSettings,
    screen: &MenuScreenState,
) -> Vec<UiText> {
    let mut keys = Vec::new();
    match FrameLabel::from_frame(game.state.main_timeline_frame) {
        Some(FrameLabel::Menu) => collect_menu_texts(&mut keys),
        Some(FrameLabel::Options) => collect_settings_texts(game, settings, &mut keys),
        Some(FrameLabel::Difficulty) => collect_difficulty_texts(game, screen, &mut keys),
        Some(FrameLabel::Equipment | FrameLabel::SecondEquipment) => {
            collect_equipment_texts(game, &mut keys);
        }
        Some(FrameLabel::Campaign) => collect_campaign_texts(game, &mut keys),
        Some(FrameLabel::Achievements) => collect_achievements_texts(game, &mut keys),
        Some(FrameLabel::Custom) => collect_custom_map_texts(game, &mut keys),
        Some(FrameLabel::NamePrompt) => collect_name_prompt_texts(game, &mut keys),
        Some(FrameLabel::Loading) => collect_loading_texts(&mut keys),
        Some(FrameLabel::Credits) => collect_credits_texts(game, &mut keys),
        _ => {}
    }
    keys
}

/// Loaded textures needed when building a menu screen clip.
pub(crate) struct ScreenAssets<'assets> {
    /// `mmenu_blur.jpg`.
    pub(crate) mmenu_blur: Option<DrawImage>,
    /// `bitmap_overrides/logo.png`.
    pub(crate) logo: Option<DrawImage>,
    /// Precached UI text fields.
    pub(crate) texts: &'assets BTreeMap<UiText, DrawImage>,
    /// Sprite sheets (`skins`, `icons`, `guns`, `cursor_and_barrels`).
    pub(crate) sheets: &'assets SpriteSheets,
    /// Precached filtered equipment gun sprites keyed by `(class_name, owned)`.
    pub(crate) gun_icons: &'assets BTreeMap<(String, bool), DrawImage>,
}

/// Build the canvas-layer clip for the active menu screen (plus cursor on top).
pub(crate) fn build_screen_clip(
    game: &Game,
    settings: &PageSettings,
    screen: &MenuScreenState,
    cursor_position: (f64, f64),
    assets: &ScreenAssets<'_>,
) -> Clip {
    let mut children = Vec::new();
    let content = match FrameLabel::from_frame(game.state.main_timeline_frame) {
        Some(FrameLabel::Menu) => menu_canvas_clip(assets.logo, assets.texts),
        Some(FrameLabel::Options) => {
            build_settings_clip(game, settings, assets.mmenu_blur, assets.texts)
        }
        Some(FrameLabel::Difficulty) => {
            build_difficulty_clip(game, screen, assets.mmenu_blur, assets.texts)
        }
        Some(FrameLabel::Equipment | FrameLabel::SecondEquipment) => {
            build_equipment_clip(game, assets.mmenu_blur, assets.texts, assets.gun_icons)
        }
        Some(FrameLabel::Campaign) => {
            build_campaign_clip(game, assets.mmenu_blur, assets.texts, assets.sheets)
        }
        Some(FrameLabel::Achievements) => {
            build_achievements_clip(game, screen, assets.mmenu_blur, assets.texts)
        }
        Some(FrameLabel::Custom) => build_custom_map_clip(game, assets.mmenu_blur, assets.texts),
        Some(FrameLabel::NamePrompt) => build_name_prompt_clip(game, assets.texts),
        Some(FrameLabel::Loading) => build_loading_clip(assets.sheets, assets.texts),
        Some(FrameLabel::Credits) => {
            build_credits_clip(game, screen, assets.mmenu_blur, assets.logo, assets.texts)
        }
        _ => Clip::default(),
    };
    children.push(content);
    if screen.show_cursor {
        children.push(menu_cursor_clip(
            game,
            screen,
            cursor_position,
            assets.sheets,
        ));
    }
    Clip {
        children,
        ..Clip::default()
    }
}

/// Build the menu cursor clip (`myCursor`) at `cursor_position`.
fn menu_cursor_clip(
    game: &Game,
    screen: &MenuScreenState,
    (horizontal, vertical): (f64, f64),
    sheets: &SpriteSheets,
) -> Clip {
    let frame =
        if FrameLabel::from_frame(game.state.main_timeline_frame) == Some(FrameLabel::Loading) {
            6.0
        } else {
            screen.cursor_frame
        };
    let graphics = sheets
        .loaded("myCursor")
        .and_then(|part| part.frame_graphics(frame, 1.0));
    Clip {
        horizontal,
        vertical,
        graphics,
        ..Clip::default()
    }
}

/// Draw the DOM layer of the main menu (`mmenu.jpg` parallax + 3D `pb2MenuPanel`)
/// behind the canvas layer when on `FrameLabel::Menu`.
pub(crate) fn draw_menu_dom_layer(
    canvas: &mut Pixmap,
    render_scale: f64,
    mmenu: &Pixmap,
    mono_font: &mut crate::desktop::game::display::text::Font,
    game: &Game,
    screen: &MenuScreenState,
) {
    draw_background(canvas, render_scale, mmenu, game, screen);
    draw_menu_panel_3d(canvas, render_scale, mono_font, game, screen);
}

/// Precache a filtered equipment weapon sprite: crop `source_rect` from the
/// sprite sheet, resample to 2x stage resolution, and apply
/// `AdjustColorFilter` followed by the four `DropShadowFilter` passes
/// matching the original owned/unowned styles.
pub(crate) fn build_filtered_gun_icon(
    sheet: &Pixmap,
    (src_x, src_y, src_width, src_height): (f64, f64, f64, f64),
    (dest_x, dest_y, dest_w, dest_h): (f64, f64, f64, f64),
    owned: bool,
) -> Option<(Pixmap, (f64, f64, f64, f64))> {
    use crate::desktop::game::display::Matrix;
    use crate::desktop::game::display::sampling::{Coverage, Mixing, draw_filtered};
    let first_col = (src_x.floor() - 1.0).max(0.0);
    let first_row = (src_y.floor() - 1.0).max(0.0);
    let end_col = ((src_x + src_width).ceil() + 1.0).min(f64::from(sheet.width()));
    let end_row = ((src_y + src_height).ceil() + 1.0).min(f64::from(sheet.height()));
    let part_rect = tiny_skia::IntRect::from_ltrb(
        first_col.to_i32()?,
        first_row.to_i32()?,
        end_col.to_i32()?,
        end_row.to_i32()?,
    )?;
    let part = sheet.clone_rect(part_rect)?;
    let x1 = dest_x.floor();
    let y1 = dest_y.floor();
    let x2 = (dest_x + dest_w).ceil();
    let y2 = (dest_y + dest_h).ceil();
    let scaled_w = ((x2 - x1) * GUN_FILTER_SCALE).max(1.0).trunc().to_u32()?;
    let scaled_h = ((y2 - y1) * GUN_FILTER_SCALE).max(1.0).trunc().to_u32()?;
    let mut resampled = Pixmap::new(scaled_w, scaled_h)?;
    let placed = Matrix::IDENTITY
        .scale(GUN_FILTER_SCALE, GUN_FILTER_SCALE)
        .translate(dest_x - x1, dest_y - y1)
        .scale(dest_w / src_width, dest_h / src_height)
        .translate(first_col - src_x, first_row - src_y);
    let snap = |edge: f64| (edge + 0.5).floor();
    let snapped = (
        snap((dest_x - x1) * GUN_FILTER_SCALE),
        snap((dest_y - y1) * GUN_FILTER_SCALE),
        snap((dest_x + dest_w - x1) * GUN_FILTER_SCALE),
        snap((dest_y + dest_h - y1) * GUN_FILTER_SCALE),
    );
    let mixing = Mixing {
        opacity: 1.0,
        blend_mode: tiny_skia::BlendMode::SourceOver,
    };
    let _ = draw_filtered(
        &mut resampled,
        &part,
        (placed, Coverage::Snapped(snapped)),
        mixing,
    );
    let src_w = usize::try_from(scaled_w).ok()?;
    let src_h = usize::try_from(scaled_h).ok()?;
    let (brightness, contrast, saturation, glow_color): (f32, f32, f32, [f32; 4]) = if owned {
        let alpha = f32::from(0x7F_u8) / CHANNEL_MAX;
        (
            15.0,
            0.0,
            17.0,
            [
                f32::from(0x3E_u8) / CHANNEL_MAX * alpha,
                f32::from(0x91_u8) / CHANNEL_MAX * alpha,
                f32::from(0xC1_u8) / CHANNEL_MAX * alpha,
                alpha,
            ],
        )
    } else {
        let alpha = f32::from(0x4D_u8) / CHANNEL_MAX;
        (-100.0, -38.0, -100.0, [alpha, 0.0, 0.0, alpha])
    };
    let adjusted = apply_adjust_color(&resampled, brightness, contrast, saturation);
    let pad = GUN_FILTER_PAD;
    let out_w = src_w + pad * 2;
    let out_h = src_h + pad * 2;
    let mut layer = Layer::new(out_w, out_h);
    let src_pixels = adjusted.pixels();
    for row in 0..src_h {
        for col in 0..src_w {
            let pixel = src_pixels
                .get(row * src_w + col)
                .copied()
                .unwrap_or(PremultipliedColorU8::TRANSPARENT);
            if let Some(slot) = layer.pixels.get_mut((row + pad) * out_w + (col + pad)) {
                *slot = [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()];
            }
        }
    }
    let black = [0.0_f32, 0.0, 0.0, 1.0];
    let layer = drop_shadow(&layer, (0.0, 0.0), 1.0, black);
    let layer = zero_sigma_black_shadow(&layer);
    let layer = zero_sigma_black_shadow(&layer);
    let layer = drop_shadow(&layer, (0.0, 0.0), 8.0, glow_color);
    let mut pixmap = Pixmap::new(u32::try_from(out_w).ok()?, u32::try_from(out_h).ok()?)?;
    for (dst, &[red, green, blue, alpha]) in pixmap.pixels_mut().iter_mut().zip(&layer.pixels) {
        if let Some(color) = PremultipliedColorU8::from_rgba(red, green, blue, alpha) {
            *dst = color;
        }
    }
    let pad_stage = f64::from(u32::try_from(pad).ok()?) / GUN_FILTER_SCALE;
    let out_stage_w = f64::from(u32::try_from(out_w).ok()?) / GUN_FILTER_SCALE;
    let out_stage_h = f64::from(u32::try_from(out_h).ok()?) / GUN_FILTER_SCALE;
    Some((
        pixmap,
        (x1 - pad_stage, y1 - pad_stage, out_stage_w, out_stage_h),
    ))
}

/// Exact zero-sigma opaque black drop shadow (`input over black_silhouette(input)`).
fn zero_sigma_black_shadow(input: &Layer) -> Layer {
    let mut out = Layer::new(input.width, input.height);
    for (dst, &[red, green, blue, alpha]) in out.pixels.iter_mut().zip(&input.pixels) {
        if alpha == 0 {
            continue;
        }
        let inv = u16::from(u8::MAX - alpha);
        let merged_alpha = u16::from(alpha) + ((u16::from(alpha) * inv) >> 8);
        *dst = [
            red,
            green,
            blue,
            u8::try_from(merged_alpha.min(255)).unwrap_or(u8::MAX),
        ];
    }
    out
}

/// Apply `contrast(1 + c/100) brightness(1 + b/110) saturate(1 + s/100)`.
fn apply_adjust_color(source: &Pixmap, brightness: f32, contrast: f32, saturation: f32) -> Pixmap {
    let mut current = source.clone();
    if contrast != 0.0 {
        let factor = 1.0 + contrast / PERCENT_DIVISOR;
        let offset = 0.5 * (1.0 - factor);
        let matrix = ColorMatrix::from_rows([
            factor, 0.0, 0.0, 0.0, offset, 0.0, factor, 0.0, 0.0, offset, 0.0, 0.0, factor, 0.0,
            offset, 0.0, 0.0, 0.0, 1.0, 0.0,
        ]);
        current = matrix.apply(&current);
    }
    if brightness != 0.0 {
        let factor = (1.0 + brightness / BRIGHTNESS_DIVISOR).max(0.0);
        let matrix = ColorMatrix::from_rows([
            factor, 0.0, 0.0, 0.0, 0.0, 0.0, factor, 0.0, 0.0, 0.0, 0.0, 0.0, factor, 0.0, 0.0,
            0.0, 0.0, 0.0, 1.0, 0.0,
        ]);
        current = matrix.apply(&current);
    }
    if saturation != 0.0 {
        let factor = (1.0 + saturation / PERCENT_DIVISOR).max(0.0);
        current = ColorFunction::Saturate(factor).apply(&current);
    }
    current
}

/// Update hover state on menu screens when the cursor moves.
pub(crate) fn handle_hover(
    page: &Page,
    screen: &mut MenuScreenState,
    (stage_x, stage_y): (f64, f64),
) {
    match FrameLabel::from_frame(page.game.state.main_timeline_frame) {
        Some(FrameLabel::Menu) => {
            screen.menu_hover = hit_test_menu_button(stage_x, stage_y);
            let alpha = match screen.menu_hover {
                Some(_) => 1.0,
                None => 0.5,
            };
            screen.menu_alpha = alpha;
        }
        Some(FrameLabel::Difficulty) => {
            screen.difficulty_hover = match hit_test_difficulty((stage_x, stage_y)) {
                Some(DifficultyHit::Choice(choice)) => Some(choice),
                _ => None,
            };
        }
        _ => {}
    }
}

/// Handle a left-button click on the active menu screen. Returns `true` if
/// the click was consumed by a menu screen.
pub(crate) fn handle_click(
    page: &mut Page,
    host: &mut impl PageHost,
    texts: &BTreeMap<UiText, DrawImage>,
    (stage_x, stage_y): (f64, f64),
) -> bool {
    let Some(label) = FrameLabel::from_frame(page.game.state.main_timeline_frame) else {
        return false;
    };
    if label == FrameLabel::Gaming {
        return false;
    }
    let mut events = Events::default();
    host.supply(&mut page.game.state);
    let game = &mut page.game;
    let mut clock = || host.date_now();
    match label {
        FrameLabel::Menu => {
            if let Some(button_id) = hit_test_menu_button(stage_x, stage_y) {
                let _ = menu_click_button(
                    &mut game.state,
                    &mut game.world,
                    &mut game.level,
                    &mut events,
                    button_id,
                    &mut clock,
                );
            }
        }
        FrameLabel::Options => {
            if let Some(hit) = hit_test_settings(game, &page.settings, texts, (stage_x, stage_y)) {
                match hit {
                    SettingsHit::Tab(tab) => game.state.main_timeline.settings_tab = tab,
                    SettingsHit::Option(key, value) => apply_setting_toggle(
                        &mut game.state,
                        &mut game.world,
                        &mut page.settings,
                        &mut events,
                        key,
                        value,
                    ),
                    SettingsHit::Done => {
                        let _ = go_to_and_stop(
                            &mut game.state,
                            &mut game.world,
                            &mut game.level,
                            &mut events,
                            FrameLabel::Menu,
                            &mut clock,
                        );
                    }
                }
            }
        }
        FrameLabel::Difficulty => {
            if let Some(hit) = hit_test_difficulty((stage_x, stage_y)) {
                match hit {
                    DifficultyHit::Choice(choice) => {
                        let _ = select_difficulty(
                            &mut game.state,
                            &mut game.world,
                            &mut game.level,
                            &mut events,
                            choice,
                            &mut clock,
                        );
                    }
                    DifficultyHit::Cancel => {
                        let _ = go_to_and_stop(
                            &mut game.state,
                            &mut game.world,
                            &mut game.level,
                            &mut events,
                            FrameLabel::Campaign,
                            &mut clock,
                        );
                    }
                }
            }
        }
        FrameLabel::Equipment | FrameLabel::SecondEquipment => {
            if let Some(hit) = hit_test_equipment(game, (stage_x, stage_y)) {
                match hit {
                    EquipmentHit::Item(row) => {
                        equipment_click_item(&mut game.state, &mut events, row);
                    }
                    EquipmentHit::Battlesuit(heavy) => {
                        equipment_set_battlesuit_heavy(&mut game.state, &mut events, heavy);
                    }
                    EquipmentHit::TimeWarp(val) => {
                        equipment_set_time_warp(&mut game.state, &mut events, val);
                    }
                    EquipmentHit::Done => {
                        let _ = go_to_and_stop(
                            &mut game.state,
                            &mut game.world,
                            &mut game.level,
                            &mut events,
                            FrameLabel::Campaign,
                            &mut clock,
                        );
                    }
                }
            }
        }
        FrameLabel::Campaign => {
            if let Some(hit) = hit_test_campaign(game, (stage_x, stage_y)) {
                match hit {
                    CampaignHit::Level(level_idx) => {
                        let _ = campaign_click_level(
                            &mut game.state,
                            &mut game.world,
                            &mut game.level,
                            &mut events,
                            level_idx,
                            &mut clock,
                        );
                    }
                    CampaignHit::SkinStep(hero, part, delta) => {
                        let _ = campaign_step_skin(&mut game.state, &mut events, hero, part, delta);
                    }
                    CampaignHit::Equipment(hero) => {
                        let target = if hero == 0.0 {
                            FrameLabel::Equipment
                        } else {
                            FrameLabel::SecondEquipment
                        };
                        let _ = go_to_and_stop(
                            &mut game.state,
                            &mut game.world,
                            &mut game.level,
                            &mut events,
                            target,
                            &mut clock,
                        );
                    }
                    CampaignHit::Achievements => {
                        let _ = go_to_and_stop(
                            &mut game.state,
                            &mut game.world,
                            &mut game.level,
                            &mut events,
                            FrameLabel::Achievements,
                            &mut clock,
                        );
                    }
                    CampaignHit::CustomMap => {
                        let _ = go_to_and_stop(
                            &mut game.state,
                            &mut game.world,
                            &mut game.level,
                            &mut events,
                            FrameLabel::Custom,
                            &mut clock,
                        );
                    }
                    CampaignHit::NextLevel => {
                        let _ = campaign_next_level(
                            &mut game.state,
                            &mut game.world,
                            &mut game.level,
                            &mut events,
                            &mut clock,
                        );
                    }
                    CampaignHit::Cancel => {
                        let _ = go_to_and_stop(
                            &mut game.state,
                            &mut game.world,
                            &mut game.level,
                            &mut events,
                            FrameLabel::Menu,
                            &mut clock,
                        );
                    }
                    CampaignHit::DismissScore => {
                        campaign_dismiss_score(&mut game.state, &mut events);
                    }
                }
            }
        }
        FrameLabel::Achievements => {
            if (17.0..=197.0).contains(&stage_x) && (365.0..=385.0).contains(&stage_y) {
                let _ = go_to_and_stop(
                    &mut game.state,
                    &mut game.world,
                    &mut game.level,
                    &mut events,
                    FrameLabel::Campaign,
                    &mut clock,
                );
            }
        }
        FrameLabel::Custom => {
            if (215.0..=395.0).contains(&stage_x) && (225.0..=245.0).contains(&stage_y) {
                let _ = custom_map_play(
                    &mut game.state,
                    &mut game.world,
                    &mut game.level,
                    &mut events,
                    &mut clock,
                );
            } else if (405.0..=585.0).contains(&stage_x) && (225.0..=245.0).contains(&stage_y) {
                let _ = go_to_and_stop(
                    &mut game.state,
                    &mut game.world,
                    &mut game.level,
                    &mut events,
                    FrameLabel::Campaign,
                    &mut clock,
                );
            }
        }
        FrameLabel::NamePrompt => {
            if (214.0..=394.0).contains(&stage_x) && (210.0..=230.0).contains(&stage_y) {
                let current = game
                    .state
                    .main_timeline
                    .name_prompt_input
                    .clone()
                    .unwrap_or_default();
                let _ = submit_name_prompt(&mut game.state, &mut events, &current);
            } else if (406.0..=586.0).contains(&stage_x) && (210.0..=230.0).contains(&stage_y) {
                cancel_name_prompt(&mut game.state);
            }
        }
        FrameLabel::Credits if stage_x >= 730.0 && stage_y >= 360.0 => {
            let _ = credits_back(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                &mut events,
                &mut clock,
            );
        }
        _ => {}
    }
    host.frame_change_ended(events);
    page.game.take_timeouts(host);
    true
}

/// Handle mouse wheel on menu screens (menu hue, achievements scroll, credits scroll).
pub(crate) fn handle_wheel(page: &mut Page, screen: &mut MenuScreenState, delta_y: f64) -> bool {
    let Some(label) = FrameLabel::from_frame(page.game.state.main_timeline_frame) else {
        return false;
    };
    let mut events = Events::default();
    match label {
        FrameLabel::Menu => {
            menu_scroll_hue(&mut page.game.state, &mut events, delta_y);
            true
        }
        FrameLabel::Achievements => {
            let max_scroll = (25.0_f64 * 32.0 - 296.0).max(0.0);
            screen.achievements_scroll =
                (screen.achievements_scroll - delta_y * 0.5).clamp(-max_scroll, 0.0);
            true
        }
        FrameLabel::Credits => {
            screen.credits_scroll = (screen.credits_scroll - delta_y * 0.5).clamp(-2000.0, 388.8);
            true
        }
        _ => false,
    }
}

/// Handle keyboard input on menu screens (Escape, Enter, Space, Backspace,
/// and text entry on `NamePrompt` / `CustomMap`).
pub(crate) fn handle_key(page: &mut Page, host: &mut impl PageHost, code: u32, text: &str) -> bool {
    let Some(label) = FrameLabel::from_frame(page.game.state.main_timeline_frame) else {
        return false;
    };
    if label == FrameLabel::Gaming {
        return false;
    }
    let mut events = Events::default();
    host.supply(&mut page.game.state);
    let game = &mut page.game;
    let mut clock = || host.date_now();
    match label {
        FrameLabel::NamePrompt => {
            handle_text_prompt_key(game, &mut events, code, text, true, &mut clock);
        }
        FrameLabel::Custom => {
            handle_text_prompt_key(game, &mut events, code, text, false, &mut clock);
        }
        FrameLabel::Difficulty => {
            if code == 27 {
                let _ = go_to_and_stop(
                    &mut game.state,
                    &mut game.world,
                    &mut game.level,
                    &mut events,
                    FrameLabel::Campaign,
                    &mut clock,
                );
            } else if code == 32 || code == 13 {
                let _ = select_difficulty(
                    &mut game.state,
                    &mut game.world,
                    &mut game.level,
                    &mut events,
                    DifficultyChoice::ContinueCurrent,
                    &mut clock,
                );
            }
        }
        FrameLabel::Options => {
            if code == 27 {
                let _ = go_to_and_stop(
                    &mut game.state,
                    &mut game.world,
                    &mut game.level,
                    &mut events,
                    FrameLabel::Menu,
                    &mut clock,
                );
            }
        }
        FrameLabel::Equipment | FrameLabel::SecondEquipment | FrameLabel::Achievements => {
            if code == 27 {
                let _ = go_to_and_stop(
                    &mut game.state,
                    &mut game.world,
                    &mut game.level,
                    &mut events,
                    FrameLabel::Campaign,
                    &mut clock,
                );
            }
        }
        FrameLabel::Campaign => {
            handle_campaign_key(game, &mut events, code, &mut clock);
        }
        FrameLabel::Credits if code == 27 || code == 32 || code == 13 => {
            let _ = credits_back(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                &mut events,
                &mut clock,
            );
        }
        _ => {}
    }
    host.frame_change_ended(events);
    page.game.take_timeouts(host);
    true
}

/// Handle keyboard input for text-input screens (`NamePrompt` when `is_name_prompt`
/// is true, else `CustomMap`).
fn handle_text_prompt_key(
    game: &mut Game,
    events: &mut Events,
    code: u32,
    text: &str,
    is_name_prompt: bool,
    clock: &mut impl FnMut() -> f64,
) {
    if code == 27 {
        if is_name_prompt {
            cancel_name_prompt(&mut game.state);
        } else {
            let _ = go_to_and_stop(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                events,
                FrameLabel::Campaign,
                clock,
            );
        }
        return;
    }
    if code == 13 {
        if is_name_prompt {
            let value = game
                .state
                .main_timeline
                .name_prompt_input
                .clone()
                .unwrap_or_default();
            let _ = submit_name_prompt(&mut game.state, events, &value);
        } else {
            let _ = custom_map_play(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                events,
                clock,
            );
        }
        return;
    }
    let target = if is_name_prompt {
        &mut game.state.main_timeline.name_prompt_input
    } else {
        &mut game.state.main_timeline.custom_map_input
    };
    let Some(buffer) = target else {
        return;
    };
    if code == 8 {
        buffer.pop();
    } else if !text.is_empty() && !text.chars().any(char::is_control) {
        buffer.push_str(text);
    }
}

/// Handle Escape, Space, and Enter on the campaign screen.
fn handle_campaign_key(
    game: &mut Game,
    events: &mut Events,
    code: u32,
    clock: &mut impl FnMut() -> f64,
) {
    let score_shown = game.state.main_timeline.camp_score_shown == Some(true);
    if code == 27 {
        if score_shown {
            campaign_dismiss_score(&mut game.state, events);
        } else {
            let _ = go_to_and_stop(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                events,
                FrameLabel::Menu,
                clock,
            );
        }
    } else if code == 32 || code == 13 {
        if score_shown {
            campaign_dismiss_score(&mut game.state, events);
        } else {
            let _ = campaign_next_level(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                events,
                clock,
            );
        }
    }
}
