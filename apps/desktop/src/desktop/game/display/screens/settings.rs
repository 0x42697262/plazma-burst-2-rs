//! Settings & Performance screen renderer and hit-testing: all five tabs
//! (`GRAPHICS & PERFORMANCE`, `AUDIO`, `GAMEPLAY & MULTIPLAYER`,
//! `CONTROLS OVERVIEW`, `EXPORT GAME STATE`), option toggles, bar-graph
//! sliders, and Done button.
use crate::desktop::game::display::text::field::Align;
use crate::desktop::game::display::ui_widgets::{
    ButtonState, ButtonStyle, COLOR_BLUE_TEXT, COLOR_WHITE, UiFont, UiText, button_box_clip,
    captioned_button_clip, label_baseline, solid_rect, text_clip, title_bar_clip,
};
use crate::desktop::game::display::{Clip, DrawImage, Operation, ShapePolygon};
use pb2_game::main_timeline::menu_screens::encode_game_state;
use pb2_game::page::Game;
use pb2_game::page::settings::PageSettings;
use std::collections::BTreeMap;

/// Settings screen title bar caption.
const TITLE_TEXT: &str = "Settings & Performance";

/// Five tab headers in source order.
pub(crate) const SETTINGS_TABS: [&str; 5] = [
    "GRAPHICS & PERFORMANCE",
    "AUDIO",
    "GAMEPLAY & MULTIPLAYER",
    "CONTROLS OVERVIEW",
    "EXPORT GAME STATE",
];

/// Screen-mode tab header vertical position (`60`), scroll container origin
/// `(0, 100)` and size `(765, 255)`, and line height (`23`).
const TAB_HEADER_X: f64 = 24.0;
const TAB_HEADER_Y: f64 = 60.0;
const TAB_HEADER_GAP: f64 = 30.0;
const TAB_HEADER_COLOR: [u8; 4] = [0x99, 0x99, 0x99, 0xFF];
const TAB_INACTIVE_ALPHA: f64 = 0.25;
const SCROLL_ORIGIN: (f64, f64) = (0.0, 100.0);
const SCROLL_SIZE: (f64, f64) = (765.0, 255.0);
const ROW_BASE_Y: f64 = -15.0;
const ROW_OFFSET_Y: f64 = 28.0;
const LINE_HEIGHT: f64 = 23.0;
const OPTION_LABEL_OFFSET_X: f64 = 170.0;
const OPTION_SPACING: f64 = 3.0;
const OPTION_BASE_WIDTH: f64 = 53.0;
const OPTION_HEIGHT: f64 = 18.0;
const OPTION_GAP_X: f64 = 6.0;
const MONO_SIZE: f64 = 12.0;
const SMALL_SIZE: f64 = 9.0;
const HALF: f64 = 2.0;

/// Done button rectangle `(17, 365, 180, 20)`.
pub(crate) const DONE_BUTTON_RECT: (f64, f64, f64, f64) = (17.0, 365.0, 180.0, 20.0);

/// Colors for muted controls headers, descriptions, slider bars, and warnings.
const CONTROLS_HEADER_COLOR: [u8; 4] = [0xFF, 0xFF, 0xFF, 0x33];
const CONTROLS_DESC_COLOR: [u8; 4] = [0xFF, 0xFF, 0xFF, 0x99];
const SLIDER_BG_COLOR: [u8; 4] = [0x1E, 0x1E, 0x1E, 0xFF];
const SLIDER_VOLUME_COLOR: [u8; 4] = [0xCC, 0x00, 0x00, 0xFF];
const SLIDER_SENS_COLOR: [u8; 4] = [0x66, 0xAA, 0xCC, 0xFF];
const EXPORT_WARNING_COLOR: [u8; 4] = [0xFF, 0xFF, 0x00, 0xFF];
const EXPORT_BOX_FILL: [u8; 4] = [0x1E, 0x1E, 0x1E, 0xFF];

/// Character width divisor and offset used by option button width formula.
const WIDTH_FORMULA: (f64, f64) = (3.5, 1.5);

/// Monospace character advance at size 12 (`~7.225px`) for estimating tab header widths
/// when precise font metrics are not yet measured.
const MONO_CHAR_WIDTH: f64 = 7.225;

/// One interactive hit target on the settings screen.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SettingsHit {
    /// Select tab `0..5`.
    Tab(usize),
    /// Click an option button `(setting_key, value)`.
    Option(&'static str, f64),
    /// Click Done button.
    Done,
}

/// Compute the option button width for caption `label`.
pub(crate) fn option_button_width(label: &str) -> f64 {
    let char_count = f64::from(u32::try_from(label.chars().count()).unwrap_or(0));
    let steps = (char_count / WIDTH_FORMULA.0 - WIDTH_FORMULA.1).ceil();
    let raw = OPTION_BASE_WIDTH.max(OPTION_BASE_WIDTH + (OPTION_BASE_WIDTH / HALF) * steps);
    raw - OPTION_SPACING
}

/// Build the option label key (`DejaVuSansMono` 12, `#ffffff`, right-aligned,
/// or tinted `/` and `-` in `#666666`).
pub(crate) fn option_label_key(title: &str) -> UiText {
    if title.contains('/') || title.contains('-') {
        let html = title
            .replace('/', "<font color=\"#666666\">/</font>")
            .replace('-', "<font color=\"#666666\">-</font>")
            + ":";
        UiText::html(html, UiFont::Mono, MONO_SIZE, Align::Right, COLOR_WHITE)
    } else {
        UiText::plain(
            format!("{title}:"),
            UiFont::Mono,
            MONO_SIZE,
            Align::Right,
            COLOR_WHITE,
        )
    }
}

/// Compute horizontal positions of the 5 tab headers from measured text widths
/// (falling back to character width estimates before measurement).
pub(crate) fn tab_positions(texts: &BTreeMap<UiText, DrawImage>) -> [f64; 5] {
    let mut positions = [TAB_HEADER_X; 5];
    let mut offset = 0.0;
    for (index, title) in SETTINGS_TABS.iter().enumerate() {
        if let Some(slot) = positions.get_mut(index) {
            *slot = TAB_HEADER_X + offset;
        }
        let key = UiText::plain(
            *title,
            UiFont::Mono,
            MONO_SIZE,
            Align::Left,
            TAB_HEADER_COLOR,
        );
        let width = texts.get(&key).map_or_else(
            || f64::from(u32::try_from(title.chars().count()).unwrap_or(0)) * MONO_CHAR_WIDTH,
            |image| {
                let right = image.destination.0 + image.destination.2;
                let left = image.destination.0;
                (right - left) / crate::desktop::game::display::ui_widgets::TEXT_QUALITY_SCALE
            },
        );
        offset += width + TAB_HEADER_GAP;
    }
    positions
}

/// One row of an option group `(title, setting_key, labels, values, current)`.
struct OptionRow<'text> {
    column_x: f64,
    row_index: f64,
    title: &'text str,
    key: &'static str,
    labels: &'text [&'text str],
    values: &'text [f64],
    current: f64,
}

/// Collect the rows displayed on the active tab (`0..=2`).
fn tab_option_rows<'text>(
    tab: usize,
    game: &Game,
    settings: &PageSettings,
) -> Vec<OptionRow<'text>> {
    let state = &game.state;
    let bool_val = |flag: bool| f64::from(u8::from(flag));
    match tab {
        0 => vec![
            OptionRow {
                column_x: 0.0,
                row_index: 0.0,
                title: "SCREEN FLASH EFFECT",
                key: "screen_effects",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.screen_effects),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 1.0,
                title: "DISPLAY QUALITY",
                key: "hq",
                labels: &["LOW", "HIGH"],
                values: &[0.0, 1.0],
                current: bool_val(state.hq),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 2.0,
                title: "EFFECTS QUALITY",
                key: "effects_quality",
                labels: &["LOW", "HIGH"],
                values: &[0.0, 1.0],
                current: bool_val(state.super_computer),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 3.0,
                title: "SCREEN FADE EFFECT",
                key: "SCREEN_FADE_EFFECTS",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.hud.screen_fade_effects),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 4.0,
                title: "TRACK MULTIPLAYER LOGS",
                key: "TRACK_MP_LOGS",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: state.track_mp_logs,
            },
            OptionRow {
                column_x: 0.0,
                row_index: 7.0,
                title: "PERFORMANCE INFORMATION",
                key: "SHOW_PERFORMANCE_INFORMATION",
                labels: &["NO", "ONLY IN DEMO", "YES"],
                values: &[1.0, 2.0, 3.0],
                current: state.main_timeline.show_performance_information,
            },
            OptionRow {
                column_x: 0.0,
                row_index: 8.0,
                title: "FULLSCREEN",
                key: "FULLSCREEN",
                labels: &["F11", "NEVER", "ALWAYS"],
                values: &[0.0, 1.0, 2.0],
                current: state.main_timeline.fullscreen_mode,
            },
            OptionRow {
                column_x: 280.0,
                row_index: 0.0,
                title: "PHYSICS QUALITY",
                key: "lite_phys",
                labels: &["LOW", "HIGH"],
                values: &[1.0, 0.0],
                current: bool_val(state.lite_phys),
            },
            OptionRow {
                column_x: 280.0,
                row_index: 1.0,
                title: "GAME LOGIC RATE",
                key: "framerate",
                labels: &["20", "30", "60"],
                values: &[1.0, 2.0, 3.0],
                current: settings.framerate,
            },
            OptionRow {
                column_x: 280.0,
                row_index: 2.0,
                title: "SCREEN REFRESH RATE",
                key: "UNLIMITED_SCREEN_REFRESH_RATE",
                labels: &["MATCH LOGIC", "UNLIMITED"],
                values: &[0.0, 1.0],
                current: bool_val(state.unlimited_screen_refresh_rate),
            },
            OptionRow {
                column_x: 280.0,
                row_index: 4.0,
                title: "RENDER RESOLUTION",
                key: "RENDER_RESOLUTION",
                labels: &["800x400", "1600x800", "MATCH"],
                values: &[1.0, 2.0, 3.0],
                current: state.render_resolution.0,
            },
            OptionRow {
                column_x: 280.0,
                row_index: 5.0,
                title: "SPRITE DETAILS",
                key: "SPRITE_DETAILS",
                labels: &["25%", "100%", "200%", "400%"],
                values: &[0.0, 1.0, 2.0, 3.0],
                current: state.main_timeline.sprite_details,
            },
        ],
        1 => vec![
            OptionRow {
                column_x: 0.0,
                row_index: 3.0,
                title: "BEEP ON DEATH",
                key: "BEEP_ON_DEATH",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.main_timeline.beep_on_death),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 4.0,
                title: "BEEP ON LOW HEALTH",
                key: "BEEP_ON_LOW_HEALTH",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.main_timeline.beep_on_low_health),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 5.0,
                title: "HIT SOUND",
                key: "HIT_SOUNDS",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: state.main_timeline.hit_sounds,
            },
        ],
        2 => vec![
            OptionRow {
                column_x: 0.0,
                row_index: 0.0,
                title: "ALWAYS USE NEW WEAPON",
                key: "auto_pick_new_weps",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.auto_pick_new_weps),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 1.0,
                title: "CAMERA MOVEMENT",
                key: "soft_screen",
                labels: &["FAST", "SOFT"],
                values: &[0.0, 1.0],
                current: bool_val(state.soft_screen),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 2.0,
                title: "VIOLENCE",
                key: "VIOLENCE",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.violence),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 4.0,
                title: "MOUSE WHEEL",
                key: "MOUSE_WHEEL",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.main_timeline.mouse_wheel_enabled),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 5.0,
                title: "RATE-LIMIT MOUSE WHEEL",
                key: "OVERSCROLL",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.main_timeline.overscroll),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 6.0,
                title: "CONNECTION METHOD",
                key: "CONNECTION_SERVER_ID",
                labels: &["MAIN", "ALT"],
                values: &[1.0, 2.0],
                current: state.main_timeline.connection_server_id,
            },
            OptionRow {
                column_x: 0.0,
                row_index: 7.0,
                title: "CURSOR/CROSSHAIR",
                key: "altcur",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(settings.custom_cursor),
            },
            OptionRow {
                column_x: 0.0,
                row_index: 8.0,
                title: "ENABLE QUICK SAVING",
                key: "QUICK_SAVE_ENABLED",
                labels: &["NO", "YES"],
                values: &[1.0, 2.0],
                current: state.quick_save_enabled,
            },
            OptionRow {
                column_x: 0.0,
                row_index: 10.0,
                title: "LOCK CURSOR",
                key: "LOCK_CURSOR",
                labels: &["NO", "YES", "RAW MOUSE INPUT"],
                values: &[0.0, 1.0, 2.0],
                current: settings.lock_cursor,
            },
            OptionRow {
                column_x: 350.0,
                row_index: 0.0,
                title: "TOOLTIPS",
                key: "TOOLTIPS",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.tooltips),
            },
            OptionRow {
                column_x: 350.0,
                row_index: 1.0,
                title: "HINTS",
                key: "HINTS",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.hints),
            },
            OptionRow {
                column_x: 350.0,
                row_index: 2.0,
                title: "INCOMING DAMAGE",
                key: "psychoblood_mode",
                labels: &["BARS", "EDGES", "FULL"],
                values: &[1.0, 3.0, 2.0],
                current: state.hurt_feedback.psychoblood_mode,
            },
            OptionRow {
                column_x: 350.0,
                row_index: 4.0,
                title: "DISPLAY CHAT",
                key: "display_chat",
                labels: &["NO", "MIN", "FULL"],
                values: &[0.0, 1.0, 2.0],
                current: state.chat.display_chat,
            },
            OptionRow {
                column_x: 350.0,
                row_index: 5.0,
                title: "MULTIPLAYER CENSORSHIP",
                key: "censoreship",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.main_timeline.censorship),
            },
            OptionRow {
                column_x: 350.0,
                row_index: 6.0,
                title: "BEEP ON DEATH",
                key: "BEEP_ON_DEATH",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.main_timeline.beep_on_death),
            },
            OptionRow {
                column_x: 350.0,
                row_index: 7.0,
                title: "BEEP ON LOW HEALTH",
                key: "BEEP_ON_LOW_HEALTH",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: bool_val(state.main_timeline.beep_on_low_health),
            },
            OptionRow {
                column_x: 350.0,
                row_index: 8.0,
                title: "HIT SOUND",
                key: "HIT_SOUNDS",
                labels: &["NO", "YES"],
                values: &[0.0, 1.0],
                current: state.main_timeline.hit_sounds,
            },
        ],
        _ => Vec::new(),
    }
}

/// Collect every UI text key used by the active settings tab.
pub(crate) fn collect_texts(game: &Game, settings: &PageSettings, keys: &mut Vec<UiText>) {
    keys.push(
        UiText::plain(
            TITLE_TEXT,
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Left,
            crate::desktop::game::display::ui_widgets::COLOR_TITLE,
        )
        .with_letter_spacing(2.0),
    );
    keys.push(UiText::plain(
        "Done",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    ));
    for title in SETTINGS_TABS {
        keys.push(UiText::plain(
            title,
            UiFont::Mono,
            MONO_SIZE,
            Align::Left,
            TAB_HEADER_COLOR,
        ));
    }
    let tab = game.state.main_timeline.settings_tab;
    for row in tab_option_rows(tab, game, settings) {
        keys.push(option_label_key(row.title));
        for caption in row.labels {
            keys.push(UiText::plain(
                *caption,
                UiFont::Mono,
                MONO_SIZE,
                Align::Center,
                COLOR_WHITE,
            ));
        }
    }
    if tab == 1 {
        for (title, value) in [
            ("SOUND FX VOLUME", game.state.sound_mix.fx_volume),
            ("MUSIC VOLUME", game.state.sound_mix.music_volume),
            (
                "CUSTOM MUSIC VOLUME",
                game.state.sound_mix.custom_music_volume,
            ),
        ] {
            keys.push(option_label_key(title));
            keys.push(UiText::plain(
                "MUTE",
                UiFont::Mono,
                MONO_SIZE,
                Align::Center,
                COLOR_WHITE,
            ));
            keys.push(UiText::plain(
                format!("{}%", (value * 100.0).round()),
                UiFont::Mono,
                MONO_SIZE,
                Align::Left,
                CONTROLS_HEADER_COLOR,
            ));
        }
    } else if tab == 2 {
        keys.push(option_label_key("SENSITIVITY"));
        keys.push(UiText::plain(
            "RESET",
            UiFont::Mono,
            MONO_SIZE,
            Align::Center,
            COLOR_WHITE,
        ));
        keys.push(UiText::plain(
            format!("{}%", (settings.cursor_sensitivity * 100.0).round()),
            UiFont::Mono,
            MONO_SIZE,
            Align::Left,
            CONTROLS_HEADER_COLOR,
        ));
    } else if tab == 3 {
        collect_controls_texts(keys);
    } else if tab == 4 {
        collect_export_texts(keys);
    }
}

/// Build the full settings screen clip.
pub(crate) fn build_clip(
    game: &Game,
    settings: &PageSettings,
    mmenu_blur: Option<DrawImage>,
    texts: &BTreeMap<UiText, DrawImage>,
) -> Clip {
    let mut children = Vec::new();
    if let Some(background) = mmenu_blur {
        children.push(Clip {
            graphics: Some(vec![Operation::Image(background)]),
            ..Clip::default()
        });
    }
    children.push(title_bar_clip(TITLE_TEXT, texts));
    let active_tab = game.state.main_timeline.settings_tab;
    let tab_x = tab_positions(texts);
    for (index, title) in SETTINGS_TABS.iter().enumerate() {
        let key = UiText::plain(
            *title,
            UiFont::Mono,
            MONO_SIZE,
            Align::Left,
            TAB_HEADER_COLOR,
        );
        let alpha = if index == active_tab {
            1.0
        } else {
            TAB_INACTIVE_ALPHA
        };
        let x_pos = tab_x.get(index).copied().unwrap_or(TAB_HEADER_X);
        children.push(text_clip(
            (x_pos, label_baseline(TAB_HEADER_Y, MONO_SIZE)),
            alpha,
            &key,
            texts,
        ));
    }
    let mut content = Vec::new();
    for row in tab_option_rows(active_tab, game, settings) {
        let anchor_x = TAB_HEADER_X + row.column_x + OPTION_LABEL_OFFSET_X;
        let anchor_y = ROW_BASE_Y + row.row_index * LINE_HEIGHT + ROW_OFFSET_Y;
        content.extend(option_group_clips(
            (anchor_x, anchor_y),
            row.title,
            row.labels,
            row.values,
            row.current,
            texts,
        ));
    }
    if active_tab == 1 {
        for (row_idx, (title, value)) in [
            ("SOUND FX VOLUME", game.state.sound_mix.fx_volume),
            ("MUSIC VOLUME", game.state.sound_mix.music_volume),
            (
                "CUSTOM MUSIC VOLUME",
                game.state.sound_mix.custom_music_volume,
            ),
        ]
        .iter()
        .enumerate()
        {
            let anchor_x = TAB_HEADER_X + OPTION_LABEL_OFFSET_X;
            let anchor_y = ROW_BASE_Y
                + f64::from(u32::try_from(row_idx).unwrap_or(0)) * LINE_HEIGHT
                + ROW_OFFSET_Y;
            content.extend(slider_row_clips(
                (anchor_x, anchor_y),
                title,
                *value,
                false,
                texts,
            ));
        }
    } else if active_tab == 2 {
        let anchor_x = TAB_HEADER_X + 350.0 + OPTION_LABEL_OFFSET_X;
        let anchor_y = ROW_BASE_Y + 10.0 * LINE_HEIGHT + ROW_OFFSET_Y;
        content.extend(slider_row_clips(
            (anchor_x, anchor_y),
            "SENSITIVITY",
            settings.cursor_sensitivity,
            true,
            texts,
        ));
    } else if active_tab == 3 {
        content.extend(build_controls_clips(texts));
    } else if active_tab == 4 {
        content.extend(build_export_clips(texts));
    }
    children.push(Clip {
        horizontal: SCROLL_ORIGIN.0,
        vertical: SCROLL_ORIGIN.1,
        mask_rect: Some((-5.0, 0.0, SCROLL_SIZE.0 + 5.0, SCROLL_SIZE.1)),
        children: content,
        ..Clip::default()
    });
    let done_key = UiText::plain(
        "Done",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    );
    children.push(captioned_button_clip(
        (DONE_BUTTON_RECT.0, DONE_BUTTON_RECT.1),
        (DONE_BUTTON_RECT.2, DONE_BUTTON_RECT.3),
        ButtonStyle::Blue,
        ButtonState::Idle,
        &done_key,
        texts,
    ));
    Clip {
        children,
        ..Clip::default()
    }
}

/// Build an option label + horizontal row of dark option buttons.
#[expect(clippy::float_cmp, reason = "Exact option value comparison")]
pub(crate) fn option_group_clips(
    (anchor_x, anchor_y): (f64, f64),
    title: &str,
    labels: &[&str],
    values: &[f64],
    current: f64,
    texts: &BTreeMap<UiText, DrawImage>,
) -> Vec<Clip> {
    let mut clips = Vec::new();
    if !title.is_empty() {
        let label_key = option_label_key(title);
        clips.push(text_clip(
            (anchor_x, label_baseline(anchor_y, MONO_SIZE)),
            1.0,
            &label_key,
            texts,
        ));
    }
    let mut offset = 0.0;
    for (caption, value) in labels.iter().zip(values.iter()) {
        let width = option_button_width(caption);
        let state = if *value == current {
            ButtonState::Hover
        } else {
            ButtonState::Idle
        };
        let caption_key = UiText::plain(
            *caption,
            UiFont::Mono,
            MONO_SIZE,
            Align::Center,
            COLOR_WHITE,
        );
        let caption_clip = text_clip(
            (
                (width / HALF).round(),
                label_baseline((OPTION_HEIGHT / HALF).round(), MONO_SIZE),
            ),
            1.0,
            &caption_key,
            texts,
        );
        clips.push(button_box_clip(
            (
                anchor_x + offset + OPTION_GAP_X,
                anchor_y - OPTION_HEIGHT / HALF,
            ),
            (width, OPTION_HEIGHT),
            ButtonStyle::OptionDark,
            state,
            vec![caption_clip],
        ));
        offset += width + OPTION_SPACING;
    }
    clips
}

/// Build one audio volume or sensitivity slider row.
fn slider_row_clips(
    (anchor_x, anchor_y): (f64, f64),
    title: &str,
    value: f64,
    is_sensitivity: bool,
    texts: &BTreeMap<UiText, DrawImage>,
) -> Vec<Clip> {
    let mut clips = Vec::new();
    let label_key = option_label_key(title);
    clips.push(text_clip(
        (anchor_x, label_baseline(anchor_y, MONO_SIZE)),
        1.0,
        &label_key,
        texts,
    ));
    let bar_width = 50.0 + OPTION_SPACING + 50.0;
    let max_val = if is_sensitivity {
        4.0
    } else {
        1.0
    };
    let default_val = if is_sensitivity {
        1.0
    } else {
        0.0
    };
    let fill_ratio = (value / max_val).clamp(0.0, 1.0);
    let fill_color = if is_sensitivity {
        SLIDER_SENS_COLOR
    } else {
        SLIDER_VOLUME_COLOR
    };
    clips.push(solid_rect(
        (
            anchor_x + OPTION_GAP_X,
            anchor_y - OPTION_HEIGHT / HALF,
            bar_width,
            OPTION_HEIGHT,
        ),
        SLIDER_BG_COLOR,
    ));
    if fill_ratio > 0.0 {
        clips.push(solid_rect(
            (
                anchor_x + OPTION_GAP_X,
                anchor_y - OPTION_HEIGHT / HALF,
                bar_width * fill_ratio,
                OPTION_HEIGHT,
            ),
            fill_color,
        ));
    }
    let btn_caption = if is_sensitivity {
        "RESET"
    } else {
        "MUTE"
    };
    let btn_x = anchor_x + bar_width + OPTION_SPACING + OPTION_GAP_X;
    let btn_key = UiText::plain(
        btn_caption,
        UiFont::Mono,
        MONO_SIZE,
        Align::Center,
        COLOR_WHITE,
    );
    let btn_state = if (value - default_val).abs() < 1e-6 {
        ButtonState::Hover
    } else {
        ButtonState::Idle
    };
    clips.push(button_box_clip(
        (btn_x, anchor_y - OPTION_HEIGHT / HALF),
        (50.0, OPTION_HEIGHT),
        ButtonStyle::OptionDark,
        btn_state,
        vec![text_clip(
            (25.0, label_baseline(9.0, MONO_SIZE)),
            1.0,
            &btn_key,
            texts,
        )],
    ));
    let pct_key = UiText::plain(
        format!("{}%", (value * 100.0).round()),
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        CONTROLS_HEADER_COLOR,
    );
    clips.push(text_clip(
        (
            btn_x + 50.0 + OPTION_SPACING + 5.0,
            label_baseline(anchor_y, MONO_SIZE),
        ),
        1.0,
        &pct_key,
        texts,
    ));
    let _ = ShapePolygon {
        points: &[],
        fill: SLIDER_BG_COLOR,
    };
    clips
}

/// Controls overview entries `(column_x, split, row_y, key_label, description)`.
const CONTROLS_ROWS: [(f64, f64, f64, &str, &str); 18] = [
    (0.0, 27.0, 0.9, "A", "MOVE LEFT"),
    (0.0, 27.0, 1.6, "D", "MOVE RIGHT"),
    (0.0, 27.0, 2.3, "W", "JUMP"),
    (0.0, 27.0, 3.0, "S", "CROUCH"),
    (0.0, 27.0, 4.933, "ESC", "SHOW MENU"),
    (0.0, 27.0, 5.633, "SPACE", "PROCEED"),
    (0.0, 27.0, 6.333, "F11", "TOGGLE FULLSCREEN"),
    (170.0, 85.0, 0.9, "MOUSE WHEEL UP", "NEXT WEAPON"),
    (170.0, 85.0, 1.6, "MOUSE WHEEL DOWN", "PREVIOUS WEAPON"),
    (170.0, 85.0, 2.3, "~,0,1,2,3...", "CHANGE WEAPON"),
    (170.0, 85.0, 3.0, "V", "DROP CURRENT WEAPON"),
    (170.0, 85.0, 3.7, "Q", "LAST SLOT"),
    (170.0, 85.0, 4.4, "X", "FALL"),
    (170.0, 85.0, 5.1, "MOUSE CLICK", "SHOOT"),
    (170.0, 85.0, 5.8, "E", "USE"),
    (400.0, 25.0, 0.9, "TAB", "CHANGE ACTIVE HERO"),
    (400.0, 25.0, 1.6, "Z", "TIME WARP"),
    (400.0, 25.0, 2.3, "C", "KINETIC MODULE"),
];

fn collect_controls_texts(keys: &mut Vec<UiText>) {
    for &(_, _, _, key_name, desc) in &CONTROLS_ROWS {
        keys.push(UiText::plain(
            key_name,
            UiFont::Mono,
            SMALL_SIZE,
            Align::Center,
            COLOR_WHITE,
        ));
        keys.push(UiText::plain(
            format!(" - {desc}"),
            UiFont::Mono,
            SMALL_SIZE,
            Align::Left,
            CONTROLS_DESC_COLOR,
        ));
    }
}

fn build_controls_clips(texts: &BTreeMap<UiText, DrawImage>) -> Vec<Clip> {
    let mut clips = Vec::new();
    for &(col_x, split, row_idx, key_name, desc) in &CONTROLS_ROWS {
        let y_pos = ROW_BASE_Y + row_idx * LINE_HEIGHT + ROW_OFFSET_Y;
        let desc_key = UiText::plain(
            format!(" - {desc}"),
            UiFont::Mono,
            SMALL_SIZE,
            Align::Left,
            CONTROLS_DESC_COLOR,
        );
        clips.push(text_clip(
            (
                TAB_HEADER_X + col_x + split,
                label_baseline(y_pos, SMALL_SIZE),
            ),
            1.0,
            &desc_key,
            texts,
        ));
        let key_key = UiText::plain(
            key_name,
            UiFont::Mono,
            SMALL_SIZE,
            Align::Center,
            COLOR_WHITE,
        );
        clips.push(text_clip(
            (
                TAB_HEADER_X + col_x + split * 0.5,
                label_baseline(y_pos, SMALL_SIZE),
            ),
            1.0,
            &key_key,
            texts,
        ));
    }
    clips
}

const EXPORT_WARNING: &str = "WARNING: \"Apply game state\" will override any settings as well as game progress and achievements.\n         This can not be reverted unless you save current game state somewhere.\n         Press Ctrl+C / Ctrl+V to copy and paste game state text between game instances.";

fn collect_export_texts(keys: &mut Vec<UiText>) {
    keys.push(UiText::html(
        EXPORT_WARNING,
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        EXPORT_WARNING_COLOR,
    ));
    keys.push(UiText::plain(
        "Clear all saved data",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    ));
    keys.push(UiText::plain(
        "Apply game state",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    ));
    let _ = encode_game_state("{}");
}

fn build_export_clips(texts: &BTreeMap<UiText, DrawImage>) -> Vec<Clip> {
    let x_pos = TAB_HEADER_X;
    let y_pos = ROW_BASE_Y + ROW_OFFSET_Y;
    let warn_key = UiText::html(
        EXPORT_WARNING,
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        EXPORT_WARNING_COLOR,
    );
    let clear_key = UiText::plain(
        "Clear all saved data",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    );
    let apply_key = UiText::plain(
        "Apply game state",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    );
    vec![
        text_clip(
            (x_pos, label_baseline(y_pos, MONO_SIZE)),
            1.0,
            &warn_key,
            texts,
        ),
        solid_rect(
            (x_pos, y_pos + 50.0, 780.0 - x_pos * 2.0, 100.0),
            EXPORT_BOX_FILL,
        ),
        captioned_button_clip(
            (390.0 - 183.0, y_pos + 180.0),
            (180.0, 20.0),
            ButtonStyle::Red,
            ButtonState::Idle,
            &clear_key,
            texts,
        ),
        captioned_button_clip(
            (393.0, y_pos + 180.0),
            (180.0, 20.0),
            ButtonStyle::Blue,
            ButtonState::Idle,
            &apply_key,
            texts,
        ),
    ]
}

/// Hit-test a stage point against the settings screen tabs, option buttons,
/// and Done button.
pub(crate) fn hit_test(
    game: &Game,
    settings: &PageSettings,
    texts: &BTreeMap<UiText, DrawImage>,
    (stage_x, stage_y): (f64, f64),
) -> Option<SettingsHit> {
    if stage_x >= DONE_BUTTON_RECT.0
        && stage_x <= DONE_BUTTON_RECT.0 + DONE_BUTTON_RECT.2
        && stage_y >= DONE_BUTTON_RECT.1
        && stage_y <= DONE_BUTTON_RECT.1 + DONE_BUTTON_RECT.3
    {
        return Some(SettingsHit::Done);
    }
    if (TAB_HEADER_Y - 12.0..=TAB_HEADER_Y + 14.0).contains(&stage_y) {
        let positions = tab_positions(texts);
        for (index, start_x) in positions.iter().enumerate() {
            let end_x = positions.get(index + 1).copied().unwrap_or(780.0) - 10.0;
            if stage_x >= *start_x - 8.0 && stage_x <= end_x {
                return Some(SettingsHit::Tab(index));
            }
        }
    }
    let active_tab = game.state.main_timeline.settings_tab;
    let local_y = stage_y - SCROLL_ORIGIN.1;
    for row in tab_option_rows(active_tab, game, settings) {
        let anchor_x = TAB_HEADER_X + row.column_x + OPTION_LABEL_OFFSET_X;
        let anchor_y = ROW_BASE_Y + row.row_index * LINE_HEIGHT + ROW_OFFSET_Y;
        let top = anchor_y - OPTION_HEIGHT / HALF;
        if local_y >= top && local_y <= top + OPTION_HEIGHT {
            let mut offset = 0.0;
            for (caption, value) in row.labels.iter().zip(row.values.iter()) {
                let width = option_button_width(caption);
                let left = anchor_x + offset + OPTION_GAP_X;
                if stage_x >= left && stage_x <= left + width {
                    return Some(SettingsHit::Option(row.key, *value));
                }
                offset += width + OPTION_SPACING;
            }
        }
    }
    None
}
