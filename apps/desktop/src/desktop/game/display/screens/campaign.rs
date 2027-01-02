//! Difficulty selection, Equipment shop, and Campaign level-picker screens.
use crate::desktop::game::display::characters::CHARACTER_PARTS;
use crate::desktop::game::display::screens::MenuScreenState;
use crate::desktop::game::display::screens::settings::{
    option_button_width, option_group_clips, option_label_key,
};
use crate::desktop::game::display::sheets::SpriteSheets;
use crate::desktop::game::display::text::field::Align;
use crate::desktop::game::display::ui_widgets::{
    ButtonState, ButtonStyle, COLOR_BLUE_TEXT, COLOR_TITLE, COLOR_WHITE, TEXT_QUALITY_SCALE,
    UiFont, UiText, captioned_button_clip, label_baseline, text_clip, title_bar_clip,
};
use crate::desktop::game::display::{
    Blending, Clip, DrawImage, Operation, ShapePolygon, ShapeRectangle,
};
use pb2_game::main_timeline::menu_screens::{
    DifficultyChoice, EquipmentItem, SkinPart, difficulty_description, difficulty_hint_text,
    equipment_catalog, gun_class_for_model,
};
use pb2_game::number_text::number_to_string;
use pb2_game::page::Game;
use pb2_game::trigger::filters::{ColorFilter, FilterMatrix};
use std::collections::BTreeMap;

/// Shared standard screen button size (`180 x 20`) and bottom-left origin `(17, 365)`.
const BUTTON_SIZE: (f64, f64) = (180.0, 20.0);
const BOTTOM_LEFT_BUTTON: (f64, f64) = (17.0, 365.0);
const TEXT_OFFSET: f64 = 7.0;
const MONO_SIZE: f64 = 12.0;
const SMALL_SIZE: f64 = 9.0;
const LEVEL_BUTTON_TEXT_SIZE: f64 = 10.0;
const HALF: f64 = 2.0;
const STROKE_WIDTH: f64 = 1.0;

/// Difficulty screen constants.
const DIFF_TITLE_BAR: &str = "Campaign > Choose difficulty";
const DIFF_BUTTON_X: f64 = 310.0;
const DIFF_BUTTONS: [(DifficultyChoice, &str, f64, [u8; 4]); 4] = [
    (
        DifficultyChoice::Impossible,
        "Impossible",
        150.0,
        [0x5A, 0x7D, 0xAC, 0xFF],
    ),
    (
        DifficultyChoice::Hard,
        "Hard",
        180.0,
        [0xE0, 0x41, 0x41, 0xFF],
    ),
    (
        DifficultyChoice::Normal,
        "Normal",
        210.0,
        [0x88, 0xD0, 0xFF, 0xFF],
    ),
    (
        DifficultyChoice::Easy,
        "Easy",
        240.0,
        [0x4D, 0xAA, 0x55, 0xFF],
    ),
];
const COLOR_MUTED_DESC: [u8; 4] = [0x99, 0x99, 0x99, 0xFF];
const COLOR_DARK_HINT: [u8; 4] = [0x33, 0x33, 0x33, 0xFF];
const COLOR_MID_GRAY: [u8; 4] = [0x66, 0x66, 0x66, 0xFF];
const COLOR_LABEL_LIGHT: [u8; 4] = [0xCC, 0xCC, 0xCC, 0xFF];

/// Equipment screen constants.
const EQ_TITLE_BAR: &str = "Equipment";
const EQ_CONTAINER_ORIGIN: (f64, f64) = (18.0, 43.0);
const EQ_SPRITE_X: f64 = 186.0;
const EQ_START_Y: f64 = 33.0;
const EQ_ROW_STEP: f64 = 17.0;
const EQ_LABEL_OFFSET_X: f64 = -28.0;
const EQ_BUY_AFFORDABLE: &str = "#83EC7D";
const EQ_BUY_EXPENSIVE: &str = "#E63D40";
const EQ_UNOWNED_ALPHA: f64 = 0.6;
const MARINE_HEAVY_MODEL: f64 = 49.0;

/// Campaign screen constants.
const CAMP_TITLE_BAR: &str = "Campaign";
const CAMP_LEVEL_GRID_ORIGIN: (f64, f64) = (30.0, 75.0);
const CAMP_LEVEL_SIZE: f64 = 25.0;
const CAMP_LEVEL_STEP: f64 = 35.0;
const CAMP_LEVEL_ROW_END: f64 = 730.0;
const CAMP_LEVEL_TOTAL: usize = 42;
const CAMP_SECOND_HERO_LEVELS: f64 = 30.0;

/// Campaign arrow triangle vertices (`scale 0.5` of `(-12.5, 0) -> (12.5, +-12.5)`).
const LEFT_ARROW_POINTS: [(f64, f64); 3] = [(-6.25, 0.0), (6.25, 6.25), (6.25, -6.25)];
const RIGHT_ARROW_POINTS: [(f64, f64); 3] = [(6.25, 0.0), (-6.25, 6.25), (-6.25, -6.25)];
const ARROW_IDLE_COLOR: [u8; 4] = [0x70, 0x70, 0x70, 0xFF];
const ARROW_COLOR_ALPHA: f64 = 0.45;

/// Campaign hero customization labels.
const SKIN_ROW_LABELS: [(SkinPart, &str); 5] = [
    (SkinPart::Model, "Battlesuit"),
    (SkinPart::HeadColor, "Head Color"),
    (SkinPart::BodyColor, "Body Color"),
    (SkinPart::ArmsColor, "Arms Color"),
    (SkinPart::LegsColor, "Legs Color"),
];

/// Campaign hero color filter matrices (`clrs[0..9]`).
const SKIN_COLOR_MATRICES: [[f64; 20]; 9] = [
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.3, 0.2, 0.2, 0.0, 0.0, 0.2, 0.3, 0.2, 0.0, 0.0, 0.2, 0.2, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        1.1, 0.3, 0.3, 0.0, 0.0, 0.3, 1.1, 0.3, 0.0, 0.0, 0.3, 0.3, 1.1, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
    [
        0.3, 0.3, 0.3, 0.0, 0.0, 0.3, 0.3, 0.3, 0.0, 0.0, 0.3, 0.3, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0,
        1.0, 0.0,
    ],
];

/// Color palette for a campaign level button `(text, fill, stroke)`.
struct LevelPalette {
    text: [u8; 4],
    fill: [u8; 4],
    stroke: [u8; 4],
}

fn level_palette(index: usize) -> LevelPalette {
    if (29..=35).contains(&index) {
        return LevelPalette {
            text: [0xFF, 0xCE, 0xEE, 0xFF],
            fill: [0x00, 0x00, 0x00, 0xFF],
            stroke: [0x43, 0x20, 0x4D, 0xFF],
        };
    }
    if (36..=40).contains(&index) {
        return LevelPalette {
            text: [0xFF, 0xCA, 0x88, 0xFF],
            fill: [0x00, 0x00, 0x00, 0xFF],
            stroke: [0x43, 0x26, 0x09, 0xFF],
        };
    }
    if index == 41 {
        return LevelPalette {
            text: [0xD5, 0xFF, 0xD2, 0xFF],
            fill: [0x00, 0x00, 0x00, 0xFF],
            stroke: [0x09, 0x37, 0x11, 0xFF],
        };
    }
    if (13..=17).contains(&index) {
        return LevelPalette {
            text: [0xFF, 0xFF, 0x88, 0xFF],
            fill: [0x00, 0x00, 0x00, 0xFF],
            stroke: [0x2E, 0x2E, 0x00, 0xFF],
        };
    }
    LevelPalette {
        text: [0x88, 0xD0, 0xFF, 0xFF],
        fill: [0x00, 0x00, 0x00, 0xFF],
        stroke: [0x12, 0x2F, 0x4D, 0xFF],
    }
}

/// Interactive hit targets on the difficulty screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DifficultyHit {
    Choice(DifficultyChoice),
    Cancel,
}

/// Interactive hit targets on the equipment screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum EquipmentHit {
    Item(usize),
    Battlesuit(bool),
    TimeWarp(f64),
    Done,
}

/// Interactive hit targets on the campaign screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum CampaignHit {
    Level(f64),
    SkinStep(f64, SkinPart, f64),
    Equipment(f64),
    Achievements,
    CustomMap,
    NextLevel,
    Cancel,
    DismissScore,
}

fn difficulty_title(game: &Game) -> String {
    if game.state.force_custom_map {
        format!("MAP {}", game.state.main_timeline.custom_map_name)
    } else {
        let level_num = game.state.campaign.cmpg_this_level.max(0.0) + 1.0;
        format!("LEVEL {}", number_to_string(level_num))
    }
}

/// Collect UI text keys for the difficulty screen.
pub(crate) fn collect_difficulty_texts(
    game: &Game,
    screen: &MenuScreenState,
    keys: &mut Vec<UiText>,
) {
    keys.push(
        UiText::plain(
            DIFF_TITLE_BAR,
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Left,
            COLOR_TITLE,
        )
        .with_letter_spacing(2.0),
    );
    keys.push(UiText::html(
        difficulty_title(game),
        UiFont::Mono,
        MONO_SIZE,
        Align::Center,
        COLOR_WHITE,
    ));
    if let Some(choice) = screen.difficulty_hover {
        keys.push(UiText::html(
            difficulty_description(choice),
            UiFont::Mono,
            MONO_SIZE,
            Align::Center,
            COLOR_MUTED_DESC,
        ));
    }
    keys.push(UiText::html(
        difficulty_hint_text(&game.state),
        UiFont::Mono,
        MONO_SIZE,
        Align::Center,
        COLOR_DARK_HINT,
    ));
    for &(_, caption, _, color) in &DIFF_BUTTONS {
        keys.push(UiText::plain(
            caption,
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Center,
            color,
        ));
    }
    keys.push(UiText::plain(
        "Cancel",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    ));
}

/// Build the difficulty screen clip.
pub(crate) fn build_difficulty_clip(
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
    children.push(title_bar_clip(DIFF_TITLE_BAR, texts));
    let title_key = UiText::html(
        difficulty_title(game),
        UiFont::Mono,
        MONO_SIZE,
        Align::Center,
        COLOR_WHITE,
    );
    children.push(text_clip(
        (400.0, label_baseline(62.0 + TEXT_OFFSET, MONO_SIZE)),
        1.0,
        &title_key,
        texts,
    ));
    if let Some(choice) = screen.difficulty_hover {
        let desc_key = UiText::html(
            difficulty_description(choice),
            UiFont::Mono,
            MONO_SIZE,
            Align::Center,
            COLOR_MUTED_DESC,
        );
        children.push(text_clip(
            (400.0, label_baseline(94.0 + TEXT_OFFSET, MONO_SIZE)),
            1.0,
            &desc_key,
            texts,
        ));
    }
    let hint_key = UiText::html(
        difficulty_hint_text(&game.state),
        UiFont::Mono,
        MONO_SIZE,
        Align::Center,
        COLOR_DARK_HINT,
    );
    children.push(text_clip(
        (400.0, label_baseline(311.0 + TEXT_OFFSET, MONO_SIZE)),
        1.0,
        &hint_key,
        texts,
    ));
    for &(choice, caption, button_y, color) in &DIFF_BUTTONS {
        let state = if screen.difficulty_hover == Some(choice) {
            ButtonState::Hover
        } else {
            ButtonState::Idle
        };
        let cap_key = UiText::plain(caption, UiFont::EuropeExt, MONO_SIZE, Align::Center, color);
        children.push(captioned_button_clip(
            (DIFF_BUTTON_X, button_y),
            BUTTON_SIZE,
            ButtonStyle::Blue,
            state,
            &cap_key,
            texts,
        ));
    }
    let cancel_key = UiText::plain(
        "Cancel",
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
        &cancel_key,
        texts,
    ));
    Clip {
        children,
        ..Clip::default()
    }
}

/// Hit-test a stage point on the difficulty screen.
pub(crate) fn hit_test_difficulty((stage_x, stage_y): (f64, f64)) -> Option<DifficultyHit> {
    for &(choice, _, button_y, _) in &DIFF_BUTTONS {
        if stage_x >= DIFF_BUTTON_X
            && stage_x <= DIFF_BUTTON_X + BUTTON_SIZE.0
            && stage_y >= button_y
            && stage_y <= button_y + BUTTON_SIZE.1
        {
            return Some(DifficultyHit::Choice(choice));
        }
    }
    if stage_x >= BOTTOM_LEFT_BUTTON.0
        && stage_x <= BOTTOM_LEFT_BUTTON.0 + BUTTON_SIZE.0
        && stage_y >= BOTTOM_LEFT_BUTTON.1
        && stage_y <= BOTTOM_LEFT_BUTTON.1 + BUTTON_SIZE.1
    {
        return Some(DifficultyHit::Cancel);
    }
    None
}

fn equipment_header_text(game: &Game) -> String {
    let hero = game.state.main_timeline.active_equipment_hero;
    let name = if hero == 0.0 {
        game.state.main_timeline.load_input.nickname.as_str()
    } else {
        "Proxy"
    };
    format!("{name}'s equipment")
}

fn equipment_row_texts(
    item: &EquipmentItem,
    money: f64,
) -> (String, String, String, String, String) {
    let mut name_text = item.display_name.clone();
    let status_text;
    let action_html;
    let price_color = |price: f64| -> &'static str {
        if money >= price {
            return EQ_BUY_AFFORDABLE;
        }
        EQ_BUY_EXPENSIVE
    };
    if item.owned && item.model != "item_grenade" && item.model != "gun_defecator" {
        if item.upgrade_cost > 0.0 {
            status_text = format!("Upgrade Level: {}/3", number_to_string(item.upgrade_level));
        } else {
            status_text = String::new();
        }
        if item.upgrade_level < 3.0 && item.upgrade_cost > 0.0 {
            action_html = format!(
                "<font color='{}'>Upgrade for $ {}</font>",
                price_color(item.upgrade_cost),
                number_to_string(item.upgrade_cost)
            );
        } else {
            action_html = String::new();
        }
    } else {
        if item.cost > 0.0 {
            action_html = format!(
                "<font color='{}'>Buy for $ {}</font>",
                price_color(item.cost),
                number_to_string(item.cost)
            );
        } else {
            action_html = String::new();
        }
        if item.model == "item_grenade" && item.grenade_count > 0 {
            let suffix = if item.grenade_count > 1 {
                "s"
            } else {
                ""
            };
            name_text = format!("{}x {}{}", item.grenade_count, name_text, suffix);
            status_text = name_text.clone();
        } else {
            status_text = String::new();
        }
    }
    let item_price = if item.cost > 0.0 {
        format!("Item price: $ {}", number_to_string(item.cost))
    } else {
        String::new()
    };
    let upg_price = if item.upgrade_cost > 0.0 {
        format!("Upgrade price: $ {}", number_to_string(item.upgrade_cost))
    } else {
        String::new()
    };
    (name_text, status_text, action_html, item_price, upg_price)
}

/// Collect UI text keys for the equipment screen.
pub(crate) fn collect_equipment_texts(game: &Game, keys: &mut Vec<UiText>) {
    keys.push(
        UiText::plain(
            EQ_TITLE_BAR,
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Left,
            COLOR_TITLE,
        )
        .with_letter_spacing(2.0),
    );
    keys.push(UiText::plain(
        equipment_header_text(game),
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        COLOR_WHITE,
    ));
    keys.push(UiText::html(
        "CREDITS: ",
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        COLOR_WHITE,
    ));
    keys.push(UiText::plain(
        format!("$ {}", number_to_string(game.state.campaign.cmpg_money)),
        UiFont::Mono,
        MONO_SIZE,
        Align::Right,
        COLOR_WHITE,
    ));
    keys.push(UiText::plain(
        "Done",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    ));
    let hero = game.state.main_timeline.active_equipment_hero;
    if hero == 0.0 {
        keys.push(option_label_key("BATTLESUIT MODE"));
        keys.push(option_label_key("TIME WARP TIMESCALE"));
        for caption in ["LITE", "HEAVY", "50%", "100%"] {
            keys.push(UiText::plain(
                caption,
                UiFont::Mono,
                MONO_SIZE,
                Align::Center,
                COLOR_WHITE,
            ));
        }
    }
    let catalog = equipment_catalog(&game.state, hero);
    for item in &catalog {
        let (name_text, status_text, action_html, item_price, upg_price) =
            equipment_row_texts(item, game.state.campaign.cmpg_money);
        keys.push(UiText::plain(
            name_text,
            UiFont::Mono,
            SMALL_SIZE,
            Align::Right,
            COLOR_WHITE,
        ));
        if !status_text.is_empty() {
            keys.push(UiText::html(
                status_text,
                UiFont::Mono,
                SMALL_SIZE,
                Align::Left,
                COLOR_WHITE,
            ));
        }
        if !action_html.is_empty() {
            keys.push(UiText::html(
                action_html,
                UiFont::Mono,
                SMALL_SIZE,
                Align::Left,
                COLOR_WHITE,
            ));
        }
        if !item_price.is_empty() {
            keys.push(UiText::plain(
                item_price,
                UiFont::Mono,
                SMALL_SIZE,
                Align::Left,
                COLOR_MID_GRAY,
            ));
        }
        if !upg_price.is_empty() {
            keys.push(UiText::plain(
                upg_price,
                UiFont::Mono,
                SMALL_SIZE,
                Align::Left,
                COLOR_MID_GRAY,
            ));
        }
    }
}

/// Build the equipment screen clip, with precached filtered gun icons passed
/// via `gun_icons` keyed by `(model, owned)`.
pub(crate) fn build_equipment_clip(
    game: &Game,
    mmenu_blur: Option<DrawImage>,
    texts: &BTreeMap<UiText, DrawImage>,
    gun_icons: &BTreeMap<(String, bool), DrawImage>,
) -> Clip {
    let mut children = Vec::new();
    if let Some(bg) = mmenu_blur {
        children.push(Clip {
            graphics: Some(vec![Operation::Image(bg)]),
            ..Clip::default()
        });
    }
    children.push(title_bar_clip(EQ_TITLE_BAR, texts));
    let header_key = UiText::plain(
        equipment_header_text(game),
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        COLOR_WHITE,
    );
    children.push(text_clip(
        (23.0, label_baseline(44.0 + TEXT_OFFSET, MONO_SIZE)),
        1.0,
        &header_key,
        texts,
    ));
    let hero = game.state.main_timeline.active_equipment_hero;
    let catalog = equipment_catalog(&game.state, hero);
    let mut unowned_sprites = Vec::new();
    let mut owned_sprites = Vec::new();
    let mut label_clips = Vec::new();
    for (row_index, item) in catalog.iter().enumerate() {
        let row_y = EQ_START_Y + f64::from(u32::try_from(row_index).unwrap_or(0)) * EQ_ROW_STEP;
        let class_name = gun_class_for_model(&item.model);
        if let Some(icon) = gun_icons.get(&(String::from(class_name), item.owned)) {
            let sprite_clip = Clip {
                horizontal: EQ_SPRITE_X,
                vertical: row_y,
                graphics: Some(vec![Operation::Image(*icon)]),
                ..Clip::default()
            };
            if item.owned {
                owned_sprites.push(sprite_clip);
            } else {
                unowned_sprites.push(sprite_clip);
            }
        }
        let (name_text, status_text, action_html, item_price, upg_price) =
            equipment_row_texts(item, game.state.campaign.cmpg_money);
        let row_x = EQ_SPRITE_X + EQ_LABEL_OFFSET_X;
        let text_y = label_baseline(-9.0 + TEXT_OFFSET, SMALL_SIZE);
        let mut row_texts = Vec::new();
        let name_key = UiText::plain(
            name_text,
            UiFont::Mono,
            SMALL_SIZE,
            Align::Right,
            COLOR_WHITE,
        );
        let name_alpha = if item.owned {
            1.0
        } else {
            EQ_UNOWNED_ALPHA
        };
        row_texts.push(text_clip((6.0, text_y), name_alpha, &name_key, texts));
        if !status_text.is_empty() {
            let status_key = UiText::html(
                status_text,
                UiFont::Mono,
                SMALL_SIZE,
                Align::Left,
                COLOR_WHITE,
            );
            row_texts.push(text_clip((92.0, text_y), 1.0, &status_key, texts));
        }
        if !action_html.is_empty() {
            let action_key = UiText::html(
                action_html,
                UiFont::Mono,
                SMALL_SIZE,
                Align::Left,
                COLOR_WHITE,
            );
            row_texts.push(text_clip((219.0, text_y), 1.0, &action_key, texts));
        }
        if !item_price.is_empty() {
            let price_key = UiText::plain(
                item_price,
                UiFont::Mono,
                SMALL_SIZE,
                Align::Left,
                COLOR_MID_GRAY,
            );
            row_texts.push(text_clip((338.0, text_y), 1.0, &price_key, texts));
        }
        if !upg_price.is_empty() {
            let upg_key = UiText::plain(
                upg_price,
                UiFont::Mono,
                SMALL_SIZE,
                Align::Left,
                COLOR_MID_GRAY,
            );
            row_texts.push(text_clip((465.0, text_y), 1.0, &upg_key, texts));
        }
        label_clips.push(Clip {
            horizontal: row_x,
            vertical: row_y,
            children: row_texts,
            ..Clip::default()
        });
    }
    let mut eq_children = Vec::new();
    eq_children.extend(unowned_sprites.into_iter().rev());
    eq_children.extend(owned_sprites);
    eq_children.extend(label_clips);
    children.push(Clip {
        horizontal: EQ_CONTAINER_ORIGIN.0,
        vertical: EQ_CONTAINER_ORIGIN.1,
        children: eq_children,
        ..Clip::default()
    });
    let credits_label = UiText::html(
        "CREDITS: ",
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        COLOR_WHITE,
    );
    children.push(text_clip(
        (
            203.0 + TEXT_OFFSET,
            label_baseline(367.0 + TEXT_OFFSET, MONO_SIZE),
        ),
        1.0,
        &credits_label,
        texts,
    ));
    let credits_value = UiText::plain(
        format!("$ {}", number_to_string(game.state.campaign.cmpg_money)),
        UiFont::Mono,
        MONO_SIZE,
        Align::Right,
        COLOR_WHITE,
    );
    children.push(text_clip(
        (369.0, label_baseline(367.0 + TEXT_OFFSET, MONO_SIZE)),
        1.0,
        &credits_value,
        texts,
    ));
    if hero == 0.0 {
        let is_heavy = game
            .state
            .main_timeline
            .load_input
            .skin_model
            .first()
            .is_some_and(|model| model.to_number() == MARINE_HEAVY_MODEL);
        let heavy_val = if is_heavy {
            1.0
        } else {
            0.0
        };
        children.extend(option_group_clips(
            (161.0, 342.0),
            "BATTLESUIT MODE",
            &["LITE", "HEAVY"],
            &[0.0, 1.0],
            heavy_val,
            texts,
        ));
        children.extend(option_group_clips(
            (461.0, 342.0),
            "TIME WARP TIMESCALE",
            &["50%", "100%"],
            &[1.0, 2.0],
            game.state.frame_rate.campaign_ability,
            texts,
        ));
    }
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

/// Hit-test a stage point on the equipment screen.
pub(crate) fn hit_test_equipment(
    game: &Game,
    (stage_x, stage_y): (f64, f64),
) -> Option<EquipmentHit> {
    if stage_x >= BOTTOM_LEFT_BUTTON.0
        && stage_x <= BOTTOM_LEFT_BUTTON.0 + BUTTON_SIZE.0
        && stage_y >= BOTTOM_LEFT_BUTTON.1
        && stage_y <= BOTTOM_LEFT_BUTTON.1 + BUTTON_SIZE.1
    {
        return Some(EquipmentHit::Done);
    }
    let hero = game.state.main_timeline.active_equipment_hero;
    if hero == 0.0 && (333.0..=351.0).contains(&stage_y) {
        let w_lite = option_button_width("LITE");
        let w_heavy = option_button_width("HEAVY");
        if (167.0..=167.0 + w_lite).contains(&stage_x) {
            return Some(EquipmentHit::Battlesuit(false));
        }
        let heavy_left = 167.0 + w_lite + 3.0;
        if (heavy_left..=heavy_left + w_heavy).contains(&stage_x) {
            return Some(EquipmentHit::Battlesuit(true));
        }
        let w_50 = option_button_width("50%");
        let w_100 = option_button_width("100%");
        if (467.0..=467.0 + w_50).contains(&stage_x) {
            return Some(EquipmentHit::TimeWarp(1.0));
        }
        let hundred_left = 467.0 + w_50 + 3.0;
        if (hundred_left..=hundred_left + w_100).contains(&stage_x) {
            return Some(EquipmentHit::TimeWarp(2.0));
        }
    }
    let catalog = equipment_catalog(&game.state, hero);
    let local_x = stage_x - EQ_CONTAINER_ORIGIN.0;
    let local_y = stage_y - EQ_CONTAINER_ORIGIN.1;
    if (0.0..=760.0).contains(&local_x) {
        for row_index in 0..catalog.len() {
            let top =
                EQ_START_Y + f64::from(u32::try_from(row_index).unwrap_or(0)) * EQ_ROW_STEP - 9.5;
            if local_y >= top && local_y < top + EQ_ROW_STEP {
                return Some(EquipmentHit::Item(row_index));
            }
        }
    }
    None
}

/// Collect UI text keys for the campaign screen.
pub(crate) fn collect_campaign_texts(game: &Game, keys: &mut Vec<UiText>) {
    keys.push(
        UiText::plain(
            CAMP_TITLE_BAR,
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Left,
            COLOR_TITLE,
        )
        .with_letter_spacing(2.0),
    );
    keys.push(UiText::html(
        "CHOOSE LEVEL:",
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        COLOR_LABEL_LIGHT,
    ));
    keys.push(UiText::html(
        "CHARACTERS:",
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        COLOR_LABEL_LIGHT,
    ));
    keys.push(UiText::html(
        "CREDITS: ",
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        COLOR_DARK_HINT,
    ));
    keys.push(UiText::plain(
        format!("$ {}", number_to_string(game.state.campaign.cmpg_money)),
        UiFont::Mono,
        MONO_SIZE,
        Align::Right,
        COLOR_MID_GRAY,
    ));
    for index in 0..CAMP_LEVEL_TOTAL {
        let palette = level_palette(index);
        keys.push(UiText::plain(
            format!("{}", index + 1),
            UiFont::EuropeExt,
            LEVEL_BUTTON_TEXT_SIZE,
            Align::Center,
            palette.text,
        ));
    }
    keys.push(UiText::plain(
        game.state.main_timeline.load_input.nickname.clone(),
        UiFont::Mono,
        MONO_SIZE,
        Align::Center,
        COLOR_WHITE,
    ));
    if game.state.campaign.levels_passed >= CAMP_SECOND_HERO_LEVELS {
        keys.push(UiText::plain(
            "PROXY",
            UiFont::Mono,
            MONO_SIZE,
            Align::Center,
            COLOR_WHITE,
        ));
    }
    for &(_, label) in &SKIN_ROW_LABELS {
        keys.push(UiText::html(
            label,
            UiFont::Mono,
            MONO_SIZE,
            Align::Center,
            COLOR_WHITE,
        ));
    }
    for caption in [
        "Equipment",
        "Cancel",
        "Custom Map",
        "Next Level",
        "Achievements",
    ] {
        keys.push(UiText::plain(
            caption,
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Center,
            COLOR_BLUE_TEXT,
        ));
    }
}

/// Build the campaign screen clip.
pub(crate) fn build_campaign_clip(
    game: &Game,
    mmenu_blur: Option<DrawImage>,
    texts: &BTreeMap<UiText, DrawImage>,
    sheets: &SpriteSheets,
) -> Clip {
    let mut children = Vec::new();
    if let Some(bg) = mmenu_blur {
        children.push(Clip {
            graphics: Some(vec![Operation::Image(bg)]),
            ..Clip::default()
        });
    }
    children.push(title_bar_clip(CAMP_TITLE_BAR, texts));
    let choose_key = UiText::html(
        "CHOOSE LEVEL:",
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        COLOR_LABEL_LIGHT,
    );
    children.push(text_clip(
        (
            30.0 + TEXT_OFFSET,
            label_baseline(53.0 + TEXT_OFFSET, MONO_SIZE),
        ),
        1.0,
        &choose_key,
        texts,
    ));
    let mut level_clips = Vec::new();
    let mut column = 0.0;
    let mut row = 0.0;
    for index in 0..CAMP_LEVEL_TOTAL {
        let level_f = f64::from(u32::try_from(index).unwrap_or(0));
        let is_open = level_f <= game.state.campaign.levels_passed;
        let alpha = if is_open {
            1.0
        } else {
            let ahead = (level_f - game.state.campaign.levels_passed - 5.0).max(0.0);
            0.5 - ahead * 0.1
        };
        if alpha > 0.0 {
            let palette = level_palette(index);
            let cap_key = UiText::plain(
                format!("{}", index + 1),
                UiFont::EuropeExt,
                LEVEL_BUTTON_TEXT_SIZE,
                Align::Center,
                palette.text,
            );
            let text_x = (CAMP_LEVEL_SIZE / HALF * TEXT_QUALITY_SCALE).round() / TEXT_QUALITY_SCALE;
            let text_y =
                ((CAMP_LEVEL_SIZE / HALF + 4.0) * TEXT_QUALITY_SCALE).round() / TEXT_QUALITY_SCALE;
            let label = text_clip((text_x, text_y), 1.0, &cap_key, texts);
            level_clips.push(Clip {
                horizontal: column,
                vertical: row,
                alpha,
                blending: Blending::Additive,
                graphics: Some(vec![Operation::Shape(ShapeRectangle {
                    rectangle: (0.0, 0.0, CAMP_LEVEL_SIZE, CAMP_LEVEL_SIZE),
                    fill: palette.fill,
                    stroke: Some((STROKE_WIDTH, palette.stroke)),
                })]),
                children: vec![label],
                ..Clip::default()
            });
        }
        column += CAMP_LEVEL_STEP;
        if column > CAMP_LEVEL_ROW_END {
            column = 0.0;
            row += CAMP_LEVEL_STEP;
        }
    }
    children.push(Clip {
        horizontal: CAMP_LEVEL_GRID_ORIGIN.0,
        vertical: CAMP_LEVEL_GRID_ORIGIN.1,
        children: level_clips,
        ..Clip::default()
    });
    let chars_key = UiText::html(
        "CHARACTERS:",
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        COLOR_LABEL_LIGHT,
    );
    children.push(text_clip(
        (
            30.0 + TEXT_OFFSET,
            label_baseline(174.0 + TEXT_OFFSET, MONO_SIZE),
        ),
        1.0,
        &chars_key,
        texts,
    ));
    let credits_lbl = UiText::html(
        "CREDITS: ",
        UiFont::Mono,
        MONO_SIZE,
        Align::Left,
        COLOR_DARK_HINT,
    );
    children.push(text_clip(
        (
            203.0 + TEXT_OFFSET,
            label_baseline(367.0 + TEXT_OFFSET, MONO_SIZE),
        ),
        1.0,
        &credits_lbl,
        texts,
    ));
    let credits_val = UiText::plain(
        format!("$ {}", number_to_string(game.state.campaign.cmpg_money)),
        UiFont::Mono,
        MONO_SIZE,
        Align::Right,
        COLOR_MID_GRAY,
    );
    children.push(text_clip(
        (369.0, label_baseline(367.0 + TEXT_OFFSET, MONO_SIZE)),
        1.0,
        &credits_val,
        texts,
    ));
    children.push(build_hero_panel(game, 0, (97.0, 266.0), texts, sheets));
    if game.state.campaign.levels_passed >= CAMP_SECOND_HERO_LEVELS {
        children.push(build_hero_panel(game, 1, (486.0, 266.0), texts, sheets));
    }
    for (caption, place) in [
        ("Cancel", (17.0, 365.0)),
        ("Custom Map", (413.0, 365.0)),
        ("Next Level", (605.0, 365.0)),
        ("Achievements", (605.0, 143.0)),
    ] {
        let cap_key = UiText::plain(
            caption,
            UiFont::EuropeExt,
            MONO_SIZE,
            Align::Center,
            COLOR_BLUE_TEXT,
        );
        children.push(captioned_button_clip(
            place,
            BUTTON_SIZE,
            ButtonStyle::Blue,
            ButtonState::Idle,
            &cap_key,
            texts,
        ));
    }
    Clip {
        children,
        ..Clip::default()
    }
}

/// Build one hero customization panel (skin preview, name, 5 arrows, Equipment button).
fn build_hero_panel(
    game: &Game,
    hero: usize,
    (origin_x, origin_y): (f64, f64),
    texts: &BTreeMap<UiText, DrawImage>,
    sheets: &SpriteSheets,
) -> Clip {
    let mut children = Vec::new();
    children.push(build_hero_skin_clip(game, hero, sheets));
    let hero_name = if hero == 0 {
        game.state.main_timeline.load_input.nickname.clone()
    } else {
        String::from("PROXY")
    };
    let name_key = UiText::plain(
        hero_name,
        UiFont::Mono,
        MONO_SIZE,
        Align::Center,
        COLOR_WHITE,
    );
    children.push(text_clip(
        (0.0, label_baseline(334.0 + TEXT_OFFSET - 266.0, MONO_SIZE)),
        1.0,
        &name_key,
        texts,
    ));
    let col_x = 189.0 + TEXT_OFFSET + 53.0 - 97.0 - 7.0;
    let col_y = 206.0 + TEXT_OFFSET - 266.0 + 1.0;
    for (row_index, &(_, label)) in SKIN_ROW_LABELS.iter().enumerate() {
        let row_y = col_y + f64::from(u32::try_from(row_index).unwrap_or(0)) * 21.0;
        let half_span = if row_index == 0 {
            55.0
        } else {
            50.0
        };
        let arrow_alpha = if row_index > 0 {
            ARROW_COLOR_ALPHA
        } else {
            1.0
        };
        children.push(Clip {
            horizontal: col_x - half_span,
            vertical: row_y,
            alpha: arrow_alpha,
            graphics: Some(vec![Operation::Polygon(ShapePolygon {
                points: &LEFT_ARROW_POINTS,
                fill: ARROW_IDLE_COLOR,
            })]),
            ..Clip::default()
        });
        children.push(Clip {
            horizontal: col_x + half_span,
            vertical: row_y,
            alpha: arrow_alpha,
            graphics: Some(vec![Operation::Polygon(ShapePolygon {
                points: &RIGHT_ARROW_POINTS,
                fill: ARROW_IDLE_COLOR,
            })]),
            ..Clip::default()
        });
        let label_key = UiText::html(label, UiFont::Mono, MONO_SIZE, Align::Center, COLOR_WHITE);
        children.push(text_clip(
            (col_x, label_baseline(row_y, MONO_SIZE)),
            1.0,
            &label_key,
            texts,
        ));
    }
    let eq_key = UiText::plain(
        "Equipment",
        UiFont::EuropeExt,
        MONO_SIZE,
        Align::Center,
        COLOR_BLUE_TEXT,
    );
    children.push(captioned_button_clip(
        (55.0, 45.0),
        BUTTON_SIZE,
        ButtonStyle::Blue,
        ButtonState::Idle,
        &eq_key,
        texts,
    ));
    Clip {
        horizontal: origin_x,
        vertical: origin_y,
        children,
        ..Clip::default()
    }
}

/// Build the hero character skin preview clip at scale `1.5` with exact part
/// transforms and `clrs` color matrix filters.
fn build_hero_skin_clip(game: &Game, hero: usize, sheets: &SpriteSheets) -> Clip {
    let default_model = if hero == 0 {
        40.0
    } else {
        60.0
    };
    let head_frame = game
        .state
        .main_timeline
        .load_input
        .skin_model
        .get(hero)
        .map_or(
            default_model,
            pb2_game::map_load::character::CharacterValue::to_number,
        );
    let mut body_frame = head_frame;
    if hero == 1 {
        body_frame = 3.0;
    } else if hero == 0 && head_frame < MARINE_HEAVY_MODEL {
        body_frame = 1.0;
    }
    let color_filter = |list: &[pb2_game::script_value::ScriptValue]| -> Option<ColorFilter> {
        let idx = list
            .get(hero)
            .map_or(0, |val| pb2_game::atom::slot(val.to_number()).unwrap_or(0));
        if idx == 0 {
            return None;
        }
        SKIN_COLOR_MATRICES.get(idx).map(|matrix| ColorFilter {
            matrix: FilterMatrix::Numbers(matrix.to_vec()),
        })
    };
    let timeline = &game.state.main_timeline;
    let head_filter = color_filter(&timeline.skin_color_head);
    let body_filter = color_filter(&timeline.skin_color_body);
    let arms_filter = color_filter(&timeline.skin_color_arms);
    let legs_filter = color_filter(&timeline.skin_color_legs);
    let part_clip = |part_index: usize,
                     frame: f64,
                     (horizontal, vertical, rotation): (f64, f64, f64),
                     color_filter: Option<ColorFilter>,
                     blending: Blending|
     -> Clip {
        let graphics = CHARACTER_PARTS
            .get(part_index)
            .and_then(|name| sheets.loaded(name))
            .and_then(|part| part.frame_graphics(frame, 1.0));
        Clip {
            horizontal,
            vertical,
            rotation,
            blending,
            graphics,
            color_filter,
            ..Clip::default()
        }
    };
    let lower_arm = |(hx, hy, rot): (f64, f64, f64)| -> Clip {
        let psi = part_clip(5, body_frame, (0.0, 0.0, 0.0), None, Blending::Additive);
        let mut arm = part_clip(
            4,
            body_frame,
            (hx, hy, rot),
            arms_filter.clone(),
            Blending::Normal,
        );
        arm.children.push(psi);
        arm
    };
    let arm2 = Clip {
        children: vec![
            part_clip(
                3,
                body_frame,
                (0.55, -20.3, -19.9),
                arms_filter.clone(),
                Blending::Normal,
            ),
            lower_arm((2.6, -5.25, -18.6)),
        ],
        ..Clip::default()
    };
    let leg2 = Clip {
        children: vec![
            part_clip(
                0,
                body_frame,
                (0.4, 0.65, -9.7),
                legs_filter.clone(),
                Blending::Normal,
            ),
            part_clip(
                2,
                body_frame,
                (6.9, 33.2, -3.2),
                legs_filter.clone(),
                Blending::Normal,
            ),
            part_clip(
                1,
                body_frame,
                (5.55, 14.3, -11.9),
                legs_filter.clone(),
                Blending::Normal,
            ),
        ],
        ..Clip::default()
    };
    let toe = part_clip(
        6,
        body_frame,
        (-1.3, -0.2, 0.0),
        legs_filter.clone(),
        Blending::Normal,
    );
    let body = part_clip(
        7,
        body_frame,
        (-0.7, 1.5, 0.0),
        body_filter,
        Blending::Normal,
    );
    let head = part_clip(
        8,
        head_frame,
        (-1.7, -27.85, 0.0),
        head_filter,
        Blending::Normal,
    );
    let leg1 = Clip {
        children: vec![
            part_clip(
                0,
                body_frame,
                (-1.0, 1.1, 8.5),
                legs_filter.clone(),
                Blending::Normal,
            ),
            part_clip(
                2,
                body_frame,
                (-5.05, 33.35, 0.0),
                legs_filter.clone(),
                Blending::Normal,
            ),
            part_clip(
                1,
                body_frame,
                (-0.55, 15.75, 6.3),
                legs_filter.clone(),
                Blending::Normal,
            ),
        ],
        ..Clip::default()
    };
    let arm1 = Clip {
        children: vec![
            part_clip(
                3,
                body_frame,
                (-2.2, -20.55, -14.5),
                arms_filter.clone(),
                Blending::Normal,
            ),
            lower_arm((-2.65, -5.35, -14.5)),
        ],
        ..Clip::default()
    };
    Clip {
        scale_x: 1.5,
        scale_y: 1.5,
        children: vec![arm2, leg2, toe, body, head, leg1, arm1],
        ..Clip::default()
    }
}

/// Hit-test a stage point on the campaign screen.
pub(crate) fn hit_test_campaign(
    game: &Game,
    (stage_x, stage_y): (f64, f64),
) -> Option<CampaignHit> {
    if game.state.main_timeline.camp_score_shown == Some(true) {
        if (310.0..=490.0).contains(&stage_x) && (312.0..=332.0).contains(&stage_y) {
            return Some(CampaignHit::DismissScore);
        }
        return None;
    }
    let mut column = 0.0;
    let mut row = 0.0;
    for index in 0..CAMP_LEVEL_TOTAL {
        let bx = CAMP_LEVEL_GRID_ORIGIN.0 + column;
        let by = CAMP_LEVEL_GRID_ORIGIN.1 + row;
        if stage_x >= bx
            && stage_x <= bx + CAMP_LEVEL_SIZE
            && stage_y >= by
            && stage_y <= by + CAMP_LEVEL_SIZE
        {
            return Some(CampaignHit::Level(f64::from(
                u32::try_from(index).unwrap_or(0),
            )));
        }
        column += CAMP_LEVEL_STEP;
        if column > CAMP_LEVEL_ROW_END {
            column = 0.0;
            row += CAMP_LEVEL_STEP;
        }
    }
    let heroes: &[(f64, f64)] = if game.state.campaign.levels_passed >= CAMP_SECOND_HERO_LEVELS {
        &[(0.0, 97.0), (1.0, 486.0)]
    } else {
        &[(0.0, 97.0)]
    };
    for &(hero_id, origin_x) in heroes {
        let eq_x = origin_x + 55.0;
        if stage_x >= eq_x && stage_x <= eq_x + BUTTON_SIZE.0 && (311.0..=331.0).contains(&stage_y)
        {
            return Some(CampaignHit::Equipment(hero_id));
        }
        let col_x = origin_x + 145.0;
        for (row_index, &(part, _)) in SKIN_ROW_LABELS.iter().enumerate() {
            let row_y = 214.0 + f64::from(u32::try_from(row_index).unwrap_or(0)) * 21.0;
            let half_span = if row_index == 0 {
                55.0
            } else {
                50.0
            };
            if (row_y - 10.0..=row_y + 10.0).contains(&stage_y) {
                if (col_x - half_span - 10.0..=col_x - half_span + 10.0).contains(&stage_x) {
                    return Some(CampaignHit::SkinStep(hero_id, part, -1.0));
                }
                if (col_x + half_span - 10.0..=col_x + half_span + 10.0).contains(&stage_x) {
                    return Some(CampaignHit::SkinStep(hero_id, part, 1.0));
                }
            }
        }
    }
    let buttons = [
        ((17.0, 365.0), CampaignHit::Cancel),
        ((413.0, 365.0), CampaignHit::CustomMap),
        ((605.0, 365.0), CampaignHit::NextLevel),
        ((605.0, 143.0), CampaignHit::Achievements),
    ];
    for ((bx, by), hit) in buttons {
        if stage_x >= bx
            && stage_x <= bx + BUTTON_SIZE.0
            && stage_y >= by
            && stage_y <= by + BUTTON_SIZE.1
        {
            return Some(hit);
        }
    }
    None
}
