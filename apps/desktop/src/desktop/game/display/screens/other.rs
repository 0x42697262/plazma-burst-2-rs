//! Achievements, Custom Map, Name Prompt, Loading, and Credits screens.
use crate::desktop::game::display::screens::MenuScreenState;
use crate::desktop::game::display::sheets::SpriteSheets;
use crate::desktop::game::display::text::field::Align;
use crate::desktop::game::display::ui_widgets::{
    ButtonState, ButtonStyle, COLOR_BLUE_TEXT, COLOR_TITLE, COLOR_WHITE, PanelStyle,
    TEXT_QUALITY_SCALE, UiFont, UiText, captioned_button_clip, label_baseline, panel_clip,
    scroll_container_clips, solid_rect, text_clip, title_bar_clip,
};
use crate::desktop::game::display::{Blending, Clip, DrawImage, Operation, ShapeRectangle};
use pb2_game::number_text::number_to_string;
use pb2_game::page::Game;
use std::collections::BTreeMap;

/// Shared screen button size (`180 x 20`) and bottom-left origin `(17, 365)`.
const BUTTON_SIZE: (f64, f64) = (180.0, 20.0);
const BOTTOM_LEFT_BUTTON: (f64, f64) = (17.0, 365.0);
const STAGE_RECT: (f64, f64, f64, f64) = (0.0, 0.0, 800.0, 400.0);
const COLOR_BLACK: [u8; 4] = [0x00, 0x00, 0x00, 0xFF];
const COLOR_INPUT_BG: [u8; 4] = [0x33, 0x33, 0x33, 0xFF];
const COLOR_PROMPT_BUTTON: [u8; 4] = [0x89, 0xD0, 0xFF, 0xFF];
const COLOR_LOADING_TEXT: [u8; 4] = [0x6F, 0xA8, 0xDC, 0xFF];
const COLOR_CUSTOM_GREEN: [u8; 4] = [0x83, 0xEC, 0x7D, 0xFF];
const COLOR_YELLOW_TEXT: [u8; 4] = [0xFB, 0xFF, 0x46, 0xFF];
const COLOR_YELLOW_FILL: [u8; 4] = [0x00, 0x00, 0x00, 0xFF];
const COLOR_YELLOW_STROKE: [u8; 4] = [0x2E, 0x2E, 0x00, 0xFF];
const COLOR_ACH_COUNT: [u8; 4] = [0xCC, 0xCC, 0xCC, 0xFF];
const COLOR_ACH_UNLOCKED: [u8; 4] = [0x00, 0xFF, 0x00, 0xFF];
const COLOR_ACH_PROGRESS: [u8; 4] = [0xFF, 0xFF, 0x00, 0xFF];
const COLOR_ACH_LOCKED: [u8; 4] = [0xFF, 0x00, 0x00, 0xFF];
const ACH_FILLS: [[u8; 4]; 3] = [
    [0x00, 0xFF, 0x00, 0x1A],
    [0xFF, 0x00, 0x00, 0x1A],
    [0xFF, 0xFF, 0x00, 0x1A],
];
const ACH_STROKES: [[u8; 4]; 3] = [
    [0x00, 0x66, 0x00, 0xFF],
    [0x99, 0x00, 0x00, 0xFF],
    [0x99, 0x95, 0x00, 0xFF],
];

const TEXT_OFFSET: f64 = 7.0;
const MONO_SIZE: f64 = 12.0;
const SMALL_SIZE: f64 = 9.0;
const HALF: f64 = 2.0;
const STROKE_WIDTH: f64 = 1.0;

/// Loading logo sprite sheet part name (`icons` sheet) and tint factor `1 - 0.66 = 0.34`.
pub(crate) const LOADING_LOGO_PART: &str = "loading logo";
const LOADING_TINT: f64 = 1.0 - 0.66;

/// Credits logo scale (`288 / 611`) and original pixel dimensions (`735 x 171`).
const CREDITS_LOGO_SCALE: f64 = 288.0 / 611.0;
const CREDITS_LOGO_WIDTH: f64 = 735.0;
const CREDITS_LOGO_HEIGHT: f64 = 171.0;
const CREDITS_ROLE_COLOR: [u8; 4] = [0x99, 0x99, 0x99, 0xFF];
const CREDITS_NOTE_COLOR: [u8; 4] = [0x33, 0x33, 0x33, 0xFF];
const CREDITS_SUBTITLE_COLOR: [u8; 4] = [0x4C, 0x63, 0x7E, 0xFF];
const CREDITS_SKIP_COLOR: [u8; 4] = [0xFF, 0xFF, 0xFF, 0x7F];

/// Full credits table in source order.
const CREDITS_LINES: [&str; 133] = [
    "Director & Development: | Eric Gurt",
    " | [link]www.gevanni.com",
    " | ",
    " | ",
    "Concept Art: | Scott Jones",
    " | [link]deviantart.com/the-danzor",
    " | ",
    " | Talros",
    " | [link]x.com/talrosarts",
    " | ",
    " | burncomics",
    " | [link]www.burncomics.com",
    " | ",
    " | slipgatecentral",
    " | [link]artstation.com/slipgatecentral",
    " | ",
    " | Diva Lustmond",
    " | [link]artstation.com/divalustmond",
    " | ",
    " | GBH",
    " | ",
    " | _tresk_",
    " | ",
    " | ",
    "Music: | NPhonix & Logical - Antigravity",
    " | [link]ffm.bio/nphonix",
    " | ",
    " | Katharsys - Erges",
    " | [link]facebook.com/KatharsysDNB",
    " | ",
    " | ",
    "Sound FX: | Eric Gurt",
    " | [link]www.gevanni.com",
    " | ",
    " | Ruslan Chertenkov",
    " | [link]www.alinttis.3dn.ru",
    " | ",
    " | ",
    "Community art contribution: | [profile]darkstar 1",
    "used in Custom Maps & Multiplayer | [link]twitter.com/25Darkstar",
    " | ",
    " | [profile]lostmydollar",
    " | ",
    " | A Coniferous Chair",
    " | [link]deviantart.com/aconiferouschair",
    " | ",
    " | [profile]Roxxar",
    " | ",
    " | [profile]LazyRain",
    " | [link]twitter.com/4110_LazyRain",
    " | ",
    " | Steve Zerker / [profile]Doomzerker",
    " | twitter.com/doomzerker",
    " | [link]www.valkyrianthunder.com",
    " | ",
    " | [profile]Kryptos",
    " | ",
    " | [profile]Ditzy",
    " | [link]ditybean.tumblr.com",
    " | ",
    " | Mr. Darks",
    " | [link]twitter.com/MrDarks2",
    " | ",
    " | [profile]Mr jaks nes",
    " | ",
    " | [profile]thetoppestkek[/profile] / kekified",
    " | [link]bliniman.newgrounds.com",
    " | ",
    " | [profile]Incompetence",
    " | ",
    " | [profile]phsc",
    " | ",
    " | [profile]CakeSpider",
    " | [link]twitter.com/inthefogofpast",
    " | ",
    " | [profile]eru_",
    " | [link]youtube.com/channel/UC1shMx4-CdvdFBO3Y7mDjzQ",
    " | [link]twitter.com/PROeru_tn",
    " | ",
    " | [profile]mrnat444",
    " | ",
    " | [profile]boom5[/profile] / Rashard101",
    " | [link]youtube.com/c/RashardGivens",
    " | ",
    " | [profile]bot8995android",
    " | ",
    " | [profile]broforce1",
    " | ",
    " | ",
    "Custom Map features contribution: | [profile]Lin",
    " | ",
    " | [profile]Nyove",
    " | ",
    " | [profile]Molis",
    " | ",
    " | [profile]wanted2001[/profile] / prosu",
    " | ",
    " | Kaname Shiro",
    " | ",
    " | [profile]pb dman",
    " | ",
    " | ",
    "Community art adaptation: | Eric Gurt",
    " | [link]www.gevanni.com",
    " | ",
    " | [profile]Ditzy",
    " | [link]ditybean.tumblr.com",
    " | ",
    " | [profile]Tempus",
    " | ",
    " | ",
    "Voice acting: | andreacvd",
    " | voice of Proxy",
    " | [link]fiverr.com/andreacvd",
    " | ",
    " | ProVoiceActor1",
    " | voice of Crossfire Sentinel, Vulture, male civilians",
    " | [link]youtube.com/channel/UCjjHNnPGzyE4lu2JneP4WHg",
    " | ",
    " | Fiona Reid",
    " | voice of Silk",
    " | [link]fiverr.com/fionareid312",
    " | ",
    " | ",
    "Special thanks: | [profile]Matityahu",
    " | for fan art update ideas",
    " | ",
    " | [profile]TheEmeraldMaster[/profile]",
    " | for unintentional voice acting",
    " | ",
    " | [profile]Xx-Den4ikKiller-xX",
    " | for unintentional voice acting",
    " | ",
];

/// Bottom credits lines after the main table.
const CREDITS_BOTTOM: [&str; 10] = [
    "We really want to thank all our fans who love the series of our games, and to everyone who played this",
    "game once, and will forget soon:) We hope you enjoyed it!",
    "",
    "",
    "Everything we do would be impossible without our partner:",
    "http://www.coolbuddy.com|Coolbuddy.com",
    "",
    "",
    "Latest version of the game, game news, new maps and multiplayer are always available at official website:",
    "https://www.PlazmaBurst2.com|www.PlazmaBurst2.com",
];

fn achievement_row_style(reached: bool, stat: f64) -> (usize, &'static str, [u8; 4]) {
    if reached {
        return (0, "Unlocked", COLOR_ACH_UNLOCKED);
    }
    if stat > 0.0 {
        return (2, "In progress", COLOR_ACH_PROGRESS);
    }
    (1, "Locked", COLOR_ACH_LOCKED)
}

fn achievements_title(game: &Game) -> String {
    let unlocked = game
        .state
        .badges
        .badge_reached
        .iter()
        .filter(|flag| **flag)
        .count();
    format!(
        "Achievements (unlocked {} of {})",
        unlocked,
        number_to_string(game.state.badges.badges_total)
    )
}

/// Collect UI text keys for the achievements screen.
pub(crate) fn collect_achievements_texts(game: &Game, keys: &mut Vec<UiText>) {
    keys.push(
        UiText::plain(
            achievements_title(game),
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Left,
            COLOR_TITLE,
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
    let badges = &game.state.badges;
    let total = pb2_game::atom::slot(badges.badges_total).unwrap_or(0);
    for index in 0..total {
        let title = badges.badge_title.get(index).cloned().unwrap_or_default();
        let stat = badges.badge_stat.get(index).copied().unwrap_or(0.0);
        let max_val = badges.badge_stat_max.get(index).copied().unwrap_or(0.0);
        let reached = badges.badge_reached.get(index).copied().unwrap_or(false);
        keys.push(UiText::plain(
            title,
            UiFont::Mono,
            SMALL_SIZE,
            Align::Left,
            COLOR_WHITE,
        ));
        keys.push(UiText::plain(
            format!("{} / {}", number_to_string(stat), number_to_string(max_val)),
            UiFont::Mono,
            SMALL_SIZE,
            Align::Center,
            COLOR_ACH_COUNT,
        ));
        let (_, status_text, status_color) = achievement_row_style(reached, stat);
        keys.push(
            UiText::plain(
                status_text,
                UiFont::Mono,
                SMALL_SIZE,
                Align::Center,
                status_color,
            )
            .with_bold(),
        );
    }
}

/// Build the achievements screen clip.
pub(crate) fn build_achievements_clip(
    game: &Game,
    screen: &MenuScreenState,
    mmenu_blur: Option<DrawImage>,
    texts: &BTreeMap<UiText, DrawImage>,
) -> Clip {
    let mut children = Vec::new();
    if let Some(bg) = mmenu_blur {
        children.push(Clip {
            graphics: Some(vec![Operation::Image(bg)]),
            ..Clip::default()
        });
    }
    children.push(title_bar_clip(&achievements_title(game), texts));
    let badges = &game.state.badges;
    let total = pb2_game::atom::slot(badges.badges_total).unwrap_or(0);
    let mut rows = Vec::with_capacity(total);
    let text_y = label_baseline(8.0 + TEXT_OFFSET, SMALL_SIZE);
    for index in 0..total {
        let title = badges.badge_title.get(index).cloned().unwrap_or_default();
        let stat = badges.badge_stat.get(index).copied().unwrap_or(0.0);
        let max_val = badges.badge_stat_max.get(index).copied().unwrap_or(0.0);
        let reached = badges.badge_reached.get(index).copied().unwrap_or(false);
        let (style_idx, status_text, status_color) = achievement_row_style(reached, stat);
        let title_key = UiText::plain(title, UiFont::Mono, SMALL_SIZE, Align::Left, COLOR_WHITE);
        let count_key = UiText::plain(
            format!("{} / {}", number_to_string(stat), number_to_string(max_val)),
            UiFont::Mono,
            SMALL_SIZE,
            Align::Center,
            COLOR_ACH_COUNT,
        );
        let status_key = UiText::plain(
            status_text,
            UiFont::Mono,
            SMALL_SIZE,
            Align::Center,
            status_color,
        )
        .with_bold();
        let row_y = 32.0 * f64::from(u32::try_from(index).unwrap_or(0));
        rows.push(Clip {
            vertical: row_y,
            graphics: Some(vec![Operation::Shape(ShapeRectangle {
                rectangle: (0.0, 0.0, 735.0, 30.0),
                fill: ACH_FILLS.get(style_idx).copied().unwrap_or(ACH_FILLS[1]),
                stroke: Some((
                    STROKE_WIDTH,
                    ACH_STROKES
                        .get(style_idx)
                        .copied()
                        .unwrap_or(ACH_STROKES[1]),
                )),
            })]),
            children: vec![
                text_clip((11.0, text_y), 1.0, &title_key, texts),
                text_clip((607.0, text_y), 1.0, &count_key, texts),
                text_clip((687.0, text_y), 1.0, &status_key, texts),
            ],
            ..Clip::default()
        });
    }
    let content_height = if total > 0 {
        32.0 * f64::from(u32::try_from(total - 1).unwrap_or(0)) + 30.0 + STROKE_WIDTH
    } else {
        0.0
    };
    children.extend(scroll_container_clips(
        (22.0, 52.0),
        (738.0, 296.0),
        screen.achievements_scroll,
        content_height,
        rows,
    ));
    let done_key = UiText::plain(
        "Done",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    );
    children.push(captioned_button_clip(
        BOTTOM_LEFT_BUTTON,
        BUTTON_SIZE,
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

/// Custom map screen constants.
const CUSTOM_TITLE_BAR: &str = "Campaign > Custom Map";
const CUSTOM_PROMPT_TEXT: &str = "ENTER ID OF CUSTOM MAP YOU WISH TO PLAY\nVISIT \"CUSTOM MAPS\" SECTION AT OFFICIAL WEBSITE FOR MORE INFORMATION";

/// Collect UI text keys for the custom map screen.
pub(crate) fn collect_custom_map_texts(game: &Game, keys: &mut Vec<UiText>) {
    keys.push(
        UiText::plain(
            CUSTOM_TITLE_BAR,
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Left,
            COLOR_TITLE,
        )
        .with_letter_spacing(2.0),
    );
    keys.push(UiText::html(
        CUSTOM_PROMPT_TEXT,
        UiFont::Mono,
        MONO_SIZE,
        Align::Center,
        COLOR_CUSTOM_GREEN,
    ));
    keys.push(UiText::html(
        "www.PlazmaBurst2.com",
        UiFont::EuropeExt,
        24.0,
        Align::Center,
        COLOR_WHITE,
    ));
    keys.push(UiText::html(
        "CUSTOM MAP ID:",
        UiFont::Mono,
        MONO_SIZE,
        Align::Right,
        COLOR_WHITE,
    ));
    if let Some(input) = &game.state.main_timeline.custom_map_input
        && !input.is_empty()
    {
        keys.push(UiText::plain(
            input.clone(),
            UiFont::Mono,
            MONO_SIZE,
            Align::Left,
            COLOR_WHITE,
        ));
    }
    for caption in ["Play", "Cancel"] {
        keys.push(UiText::plain(
            caption,
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Center,
            COLOR_BLUE_TEXT,
        ));
    }
    keys.push(UiText::plain(
        "Get Map ID",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_YELLOW_TEXT,
    ));
}

/// Build the custom map screen clip.
pub(crate) fn build_custom_map_clip(
    game: &Game,
    mmenu_blur: Option<DrawImage>,
    texts: &BTreeMap<UiText, DrawImage>,
) -> Clip {
    let mut children = Vec::new();
    if let Some(bg) = mmenu_blur {
        children.push(Clip {
            graphics: Some(vec![Operation::Image(bg)]),
            ..Clip::default()
        });
    }
    children.push(title_bar_clip(CUSTOM_TITLE_BAR, texts));
    let prompt_key = UiText::html(
        CUSTOM_PROMPT_TEXT,
        UiFont::Mono,
        MONO_SIZE,
        Align::Center,
        COLOR_CUSTOM_GREEN,
    );
    children.push(text_clip(
        (400.0, label_baseline(106.0 + TEXT_OFFSET, MONO_SIZE)),
        1.0,
        &prompt_key,
        texts,
    ));
    let url_key = UiText::html(
        "www.PlazmaBurst2.com",
        UiFont::EuropeExt,
        24.0,
        Align::Center,
        COLOR_WHITE,
    );
    children.push(text_clip(
        (400.0, label_baseline(154.0, 24.0)),
        1.0,
        &url_key,
        texts,
    ));
    let id_label = UiText::html(
        "CUSTOM MAP ID:",
        UiFont::Mono,
        MONO_SIZE,
        Align::Right,
        COLOR_WHITE,
    );
    children.push(text_clip(
        (263.0, label_baseline(195.0, MONO_SIZE)),
        1.0,
        &id_label,
        texts,
    ));
    children.push(solid_rect((272.0, 187.0, 353.0, 18.0), COLOR_INPUT_BG));
    if let Some(input) = &game.state.main_timeline.custom_map_input
        && !input.is_empty()
    {
        let input_key = UiText::plain(
            input.clone(),
            UiFont::Mono,
            MONO_SIZE,
            Align::Left,
            COLOR_WHITE,
        );
        children.push(text_clip(
            (277.0, label_baseline(195.0, MONO_SIZE)),
            1.0,
            &input_key,
            texts,
        ));
    }
    let play_key = UiText::plain(
        "Play",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    );
    let cancel_key = UiText::plain(
        "Cancel",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    );
    children.push(captioned_button_clip(
        (215.0, 225.0),
        BUTTON_SIZE,
        ButtonStyle::Blue,
        ButtonState::Idle,
        &play_key,
        texts,
    ));
    children.push(captioned_button_clip(
        (405.0, 225.0),
        BUTTON_SIZE,
        ButtonStyle::Blue,
        ButtonState::Idle,
        &cancel_key,
        texts,
    ));
    let get_key = UiText::plain(
        "Get Map ID",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_YELLOW_TEXT,
    );
    let text_x = (BUTTON_SIZE.0 / HALF * TEXT_QUALITY_SCALE).round() / TEXT_QUALITY_SCALE;
    let text_y = ((BUTTON_SIZE.1 / HALF + 4.0) * TEXT_QUALITY_SCALE).round() / TEXT_QUALITY_SCALE;
    children.push(Clip {
        horizontal: 310.0,
        vertical: 255.0,
        blending: Blending::Additive,
        graphics: Some(vec![Operation::Shape(ShapeRectangle {
            rectangle: (0.0, 0.0, BUTTON_SIZE.0, BUTTON_SIZE.1),
            fill: COLOR_YELLOW_FILL,
            stroke: Some((STROKE_WIDTH, COLOR_YELLOW_STROKE)),
        })]),
        children: vec![text_clip((text_x, text_y), 1.0, &get_key, texts)],
        ..Clip::default()
    });
    Clip {
        children,
        ..Clip::default()
    }
}

/// Collect UI text keys for the name prompt screen dialog.
pub(crate) fn collect_name_prompt_texts(game: &Game, keys: &mut Vec<UiText>) {
    keys.push(UiText::html(
        "Enter your name:",
        UiFont::Mono,
        MONO_SIZE,
        Align::Right,
        COLOR_WHITE,
    ));
    if let Some(input) = &game.state.main_timeline.name_prompt_input
        && !input.is_empty()
    {
        keys.push(UiText::plain(
            input.clone(),
            UiFont::Mono,
            MONO_SIZE,
            Align::Left,
            COLOR_WHITE,
        ));
    }
    for caption in ["Accept", "Cancel"] {
        keys.push(UiText::plain(
            caption,
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Center,
            COLOR_PROMPT_BUTTON,
        ));
    }
}

/// Build the name prompt screen clip (`#000000` backdrop + prompt dialog).
pub(crate) fn build_name_prompt_clip(game: &Game, texts: &BTreeMap<UiText, DrawImage>) -> Clip {
    let mut children = vec![solid_rect(STAGE_RECT, COLOR_BLACK)];
    let panel_x = 100.0;
    let panel_y = 160.0;
    let panel_w = 600.0;
    let panel_h = 80.0;
    let label_x = 140.0;
    let input_x = label_x + 10.0;
    let input_w = panel_w - label_x - 30.0;
    let mut dialog_children = vec![
        panel_clip(
            (-panel_x, -panel_y),
            (800.0, 400.0),
            PanelStyle::Dark,
            Vec::new(),
        ),
        solid_rect((input_x, 12.0, input_w, 18.0), COLOR_INPUT_BG),
    ];
    if let Some(input) = &game.state.main_timeline.name_prompt_input
        && !input.is_empty()
    {
        let input_key = UiText::plain(
            input.clone(),
            UiFont::Mono,
            MONO_SIZE,
            Align::Left,
            COLOR_WHITE,
        );
        dialog_children.push(text_clip(
            (input_x + 5.0, label_baseline(20.0, MONO_SIZE)),
            1.0,
            &input_key,
            texts,
        ));
    }
    let prompt_key = UiText::html(
        "Enter your name:",
        UiFont::Mono,
        MONO_SIZE,
        Align::Right,
        COLOR_WHITE,
    );
    dialog_children.push(text_clip(
        (label_x, label_baseline(20.0, MONO_SIZE)),
        1.0,
        &prompt_key,
        texts,
    ));
    let accept_key = UiText::plain(
        "Accept",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_PROMPT_BUTTON,
    );
    let cancel_key = UiText::plain(
        "Cancel",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_PROMPT_BUTTON,
    );
    dialog_children.push(captioned_button_clip(
        (114.0, 50.0),
        BUTTON_SIZE,
        ButtonStyle::Blue,
        ButtonState::Idle,
        &accept_key,
        texts,
    ));
    dialog_children.push(captioned_button_clip(
        (306.0, 50.0),
        BUTTON_SIZE,
        ButtonStyle::Blue,
        ButtonState::Idle,
        &cancel_key,
        texts,
    ));
    children.push(panel_clip(
        (panel_x, panel_y),
        (panel_w, panel_h),
        PanelStyle::Dark,
        dialog_children,
    ));
    Clip {
        children,
        ..Clip::default()
    }
}

/// Collect UI text keys for the loading screen.
pub(crate) fn collect_loading_texts(keys: &mut Vec<UiText>) {
    keys.push(UiText::html(
        "Loading...",
        UiFont::Mono,
        MONO_SIZE,
        Align::Center,
        COLOR_LOADING_TEXT,
    ));
}

/// Build the loading screen clip (`#000000` bg, tinted `loading logo`, `"Loading..."`).
pub(crate) fn build_loading_clip(
    sheets: &SpriteSheets,
    texts: &BTreeMap<UiText, DrawImage>,
) -> Clip {
    let mut children = vec![solid_rect(STAGE_RECT, COLOR_BLACK)];
    if let Some(graphics) = sheets
        .loaded(LOADING_LOGO_PART)
        .and_then(|part| part.frame_graphics(1.0, 1.0))
    {
        children.push(Clip {
            horizontal: 400.0,
            vertical: 200.0,
            alpha: LOADING_TINT,
            graphics: Some(graphics),
            ..Clip::default()
        });
    }
    let loading_key = UiText::html(
        "Loading...",
        UiFont::Mono,
        MONO_SIZE,
        Align::Center,
        COLOR_LOADING_TEXT,
    );
    children.push(text_clip(
        (400.0, label_baseline(274.0, MONO_SIZE)),
        1.0,
        &loading_key,
        texts,
    ));
    Clip {
        children,
        ..Clip::default()
    }
}

/// Format a credit right-column entry's `[link]` / `[profile]` tags to `htmlText`
/// and report whether it contained a link or profile tag.
fn format_credit_right(raw: &str) -> (String, bool) {
    let mut text = String::from(raw);
    let mut has_link = false;
    for (tag_name, color) in [("link", "#666666"), ("profile", "#C1B27B")] {
        let open = format!("[{tag_name}]");
        let close = format!("[/{tag_name}]");
        if text.contains(&open) {
            has_link = true;
            if text.contains(&close) {
                text = text.replace(&close, "</font>");
            } else {
                text.push_str("</font>");
            }
            text = text.replace(&open, &format!("<font color=\"{color}\">"));
        }
    }
    (text, has_link)
}

/// Collect UI text keys for the credits screen.
pub(crate) fn collect_credits_texts(game: &Game, keys: &mut Vec<UiText>) {
    let mut was_plain = false;
    for line in CREDITS_LINES {
        if let Some((left_raw, right_raw)) = line.split_once('|') {
            let left = left_raw.trim();
            let right = right_raw.trim();
            if !left.is_empty() {
                let color = if left.ends_with(':') {
                    CREDITS_ROLE_COLOR
                } else {
                    CREDITS_NOTE_COLOR
                };
                keys.push(UiText::plain(
                    left,
                    UiFont::Mono,
                    MONO_SIZE,
                    Align::Right,
                    color,
                ));
            }
            if right.is_empty() {
                was_plain = false;
            } else {
                let (html, has_link) = format_credit_right(right);
                let color = if was_plain {
                    CREDITS_SUBTITLE_COLOR
                } else {
                    COLOR_WHITE
                };
                keys.push(UiText::html(
                    html,
                    UiFont::Mono,
                    MONO_SIZE,
                    Align::Left,
                    color,
                ));
                was_plain = !has_link;
            }
        }
    }
    for line in CREDITS_BOTTOM {
        if let Some((_, label)) = line.split_once('|') {
            keys.push(UiText::plain(
                label,
                UiFont::EuropeExt,
                28.0,
                Align::Center,
                COLOR_WHITE,
            ));
        } else if !line.is_empty() {
            keys.push(UiText::plain(
                line,
                UiFont::Mono,
                MONO_SIZE,
                Align::Center,
                CREDITS_ROLE_COLOR,
            ));
        }
    }
    if game.state.campaign.game_beaten {
        keys.push(UiText::plain(
            "Move to the Final Assault",
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Center,
            COLOR_BLUE_TEXT,
        ));
    }
    keys.push(UiText::plain(
        "Skip",
        UiFont::Mono,
        8.0,
        Align::Right,
        CREDITS_SKIP_COLOR,
    ));
}

/// Build the credits screen clip.
pub(crate) fn build_credits_clip(
    game: &Game,
    screen: &MenuScreenState,
    mmenu_blur: Option<DrawImage>,
    logo: Option<DrawImage>,
    texts: &BTreeMap<UiText, DrawImage>,
) -> Clip {
    let mut children = Vec::new();
    if let Some(bg) = mmenu_blur {
        children.push(Clip {
            graphics: Some(vec![Operation::Image(bg)]),
            ..Clip::default()
        });
    }
    let mut scroll_children = Vec::new();
    let logo_x = 400.0 - (CREDITS_LOGO_WIDTH * CREDITS_LOGO_SCALE / HALF).trunc();
    if let Some(image) = logo {
        scroll_children.push(Clip {
            horizontal: logo_x,
            vertical: 0.0,
            scale_x: CREDITS_LOGO_SCALE,
            scale_y: CREDITS_LOGO_SCALE,
            graphics: Some(vec![Operation::Image(image)]),
            ..Clip::default()
        });
    }
    let mut offset = (CREDITS_LOGO_HEIGHT * CREDITS_LOGO_SCALE).trunc() + 30.0;
    let mut was_plain = false;
    for line in CREDITS_LINES {
        if let Some((left_raw, right_raw)) = line.split_once('|') {
            let left = left_raw.trim();
            let right = right_raw.trim();
            if !left.is_empty() {
                let color = if left.ends_with(':') {
                    CREDITS_ROLE_COLOR
                } else {
                    CREDITS_NOTE_COLOR
                };
                let key = UiText::plain(left, UiFont::Mono, MONO_SIZE, Align::Right, color);
                scroll_children.push(text_clip(
                    (395.0, label_baseline(offset, MONO_SIZE)),
                    1.0,
                    &key,
                    texts,
                ));
            }
            if right.is_empty() {
                was_plain = false;
            } else {
                let (html, has_link) = format_credit_right(right);
                let color = if was_plain {
                    CREDITS_SUBTITLE_COLOR
                } else {
                    COLOR_WHITE
                };
                let key = UiText::html(html, UiFont::Mono, MONO_SIZE, Align::Left, color);
                scroll_children.push(text_clip(
                    (405.0, label_baseline(offset, MONO_SIZE)),
                    1.0,
                    &key,
                    texts,
                ));
                was_plain = !has_link;
            }
        }
        offset += MONO_SIZE;
    }
    offset += 200.0;
    for line in CREDITS_BOTTOM {
        let (size, key) = if let Some((_, label)) = line.split_once('|') {
            (
                28.0,
                UiText::plain(label, UiFont::EuropeExt, 28.0, Align::Center, COLOR_WHITE),
            )
        } else {
            (
                MONO_SIZE,
                UiText::plain(
                    line,
                    UiFont::Mono,
                    MONO_SIZE,
                    Align::Center,
                    CREDITS_ROLE_COLOR,
                ),
            )
        };
        if !line.is_empty() {
            scroll_children.push(text_clip(
                (405.0, label_baseline(offset + size / HALF, size)),
                1.0,
                &key,
                texts,
            ));
        }
        offset += size;
    }
    offset += 20.0;
    if game.state.campaign.game_beaten {
        let final_key = UiText::plain(
            "Move to the Final Assault",
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Center,
            COLOR_BLUE_TEXT,
        );
        scroll_children.push(captioned_button_clip(
            (400.0 - 123.0, offset),
            (246.0, 20.0),
            ButtonStyle::Blue,
            ButtonState::Idle,
            &final_key,
            texts,
        ));
    }
    children.push(Clip {
        vertical: screen.credits_scroll,
        children: scroll_children,
        ..Clip::default()
    });
    let skip_key = UiText::plain("Skip", UiFont::Mono, 8.0, Align::Right, CREDITS_SKIP_COLOR);
    children.push(text_clip(
        (790.0, label_baseline(385.0, 8.0)),
        1.0,
        &skip_key,
        texts,
    ));
    Clip {
        children,
        ..Clip::default()
    }
}
