//! The settings the page keeps in its save: the table of saved settings,
//! their load at page start, their store when the game is saved, and the
//! buttons of the settings screen that change the frame rate, the physics
//! quality and the unlimited screen refresh rate.
//!
//! The save is the browser's stored item of the game, a JSON object whose
//! `data` member holds one value per saved setting. The host parses it
//! into a [`SaveData`] and writes it back after [`store_settings`]; keys
//! this crate does not read stay as they were.
use crate::atom::{World, element, slot};
use crate::contact::State;
use crate::script_text::parse_float;
use crate::script_value::{ScriptValue, string_to_number};
use alloc::collections::BTreeMap;
use alloc::string::String;

/// A value of the save's `data` object as `JSON.parse` gives it.
#[derive(Debug, Clone, PartialEq)]
pub enum SaveValue {
    /// A number.
    Number(f64),
    /// `true` or `false`.
    Boolean(bool),
    /// A string.
    Text(String),
    /// `null`.
    Null,
    /// An array or an object, with the text `String(value)` gives it
    /// (`"1,2"` for an array, `"[object Object]"` for an object).
    Object(String),
}

impl SaveValue {
    /// `Number(value)`.
    #[must_use]
    pub fn to_number(&self) -> f64 {
        match self {
            Self::Number(value) => *value,
            Self::Boolean(value) => f64::from(u8::from(*value)),
            Self::Text(text) | Self::Object(text) => string_to_number(text),
            Self::Null => 0.0,
        }
    }

    /// `parseFloat(value)`: the number at the start of `String(value)`.
    fn parse_float(&self) -> f64 {
        match self {
            Self::Number(value) => *value,
            Self::Boolean(value) => parse_float(boolean_text(*value)),
            Self::Text(text) | Self::Object(text) => parse_float(text),
            Self::Null => parse_float(NULL_TEXT),
        }
    }
}

/// `String(true)` and `String(false)`.
fn boolean_text(value: bool) -> &'static str {
    if value {
        return TRUE_TEXT;
    }
    FALSE_TEXT
}

/// The text of `true`, which a stored text compares with when the setting
/// is a boolean.
const TRUE_TEXT: &str = "true";

/// The text of `false`.
const FALSE_TEXT: &str = "false";

/// The text of `null`.
const NULL_TEXT: &str = "null";

/// The save's `data` object: one value per key.
pub type SaveData = BTreeMap<String, SaveValue>;

/// The settings the page itself holds, outside the game's [`State`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageSettings {
    /// `framerate`: 1 runs 20 ticks a second, 2 runs 30, anything else 60;
    /// 1 where it is declared.
    pub framerate: f64,
    /// `LOCK_CURSOR`: 0 where it is declared; anything else locks the
    /// pointer on a click.
    pub lock_cursor: f64,
    /// `CURSOR_SENSITIVITY`: 1 where it is declared.
    pub cursor_sensitivity: f64,
    /// Whether the save was new when the settings were loaded: `true`
    /// where it is declared.
    pub is_new_save: bool,
    /// The game's own cursor clip follows the mouse: `true` where it is
    /// declared.
    pub custom_cursor: bool,
}

impl Default for PageSettings {
    fn default() -> Self {
        Self {
            framerate: DECLARED_FRAMERATE,
            lock_cursor: 0.0,
            cursor_sensitivity: 1.0,
            is_new_save: true,
            custom_cursor: true,
        }
    }
}

/// `framerate` where it is declared.
const DECLARED_FRAMERATE: f64 = 1.0;

/// `RENDER_RESOLUTION` where it is declared.
const DECLARED_RENDER_RESOLUTION: f64 = 2.0;

/// `RENDER_RESOLUTION`: 1 and 2 draw the stage at that scale, anything
/// else at the window's width, and 1 draws the text fields at their
/// size (any other at three times it, `text_quality_scale`); 2 where it
/// is declared.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderResolution(pub f64);

impl Default for RenderResolution {
    fn default() -> Self {
        Self(DECLARED_RENDER_RESOLUTION)
    }
}

/// The resolution at which a text field draws at its size.
const FIELD_RESOLUTION: f64 = 1.0;

/// The scale the text fields draw at otherwise.
const FIELD_QUALITY: f64 = 3.0;

impl RenderResolution {
    /// `SpriteSheets.text_quality_scale`: 1 where the resolution is 1,
    /// else 3.
    #[must_use]
    pub fn text_quality_scale(self) -> f64 {
        if self.0 == FIELD_RESOLUTION {
            return FIELD_RESOLUTION;
        }
        FIELD_QUALITY
    }
}

/// The global a saved setting is loaded into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingTarget {
    /// None: the setting is only counted.
    Nothing,
    /// `CAMPAIGN_ABILITY`.
    CampaignAbility,
    /// `framerate`.
    Framerate,
    /// `LOCK_CURSOR`.
    LockCursor,
    /// `CURSOR_SENSITIVITY`.
    CursorSensitivity,
    /// `SCREEN_FADE_EFFECTS`.
    ScreenFadeEffects,
    /// `SHOW_EXP_BAR`.
    ShowExpBar,
    /// `super_computer`.
    SuperComputer,
    /// `lite_phys`.
    LitePhys,
    /// `UNLIMITED_SCREEN_REFRESH_RATE`.
    UnlimitedScreenRefreshRate,
    /// `VIOLENCE`.
    Violence,
    /// The custom cursor.
    CustomCursor,
    /// `LOW_HPS`.
    LowHps,
    /// `HINTS`.
    Hints,
    /// `TOOLTIPS`.
    Tooltips,
    /// `RENDER_RESOLUTION`.
    RenderResolution,
    /// `ENTER_KEY_ACTION`.
    EnterKeyAction,
    /// `T_KEY_ACTION`.
    TKeyAction,
    /// `Q_KEY_ACTION`.
    QKeyAction,
    /// An item of one of the heroes' skin color lists.
    SkinColor(SkinColors, usize),
    /// `ragdoll_collide`.
    RagdollCollide,
}

/// The heroes' skin color lists, each an index of the palette `clrs` per
/// hero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkinColors {
    /// `skin_color_head`.
    Head,
    /// `skin_color_body`.
    Body,
    /// `skin_color_arms`.
    Arms,
    /// `skin_color_legs`.
    Legs,
}

/// The list `colors` of the main timeline.
fn skin_colors(state: &State, colors: SkinColors) -> &[ScriptValue] {
    let timeline = &state.main_timeline;
    match colors {
        SkinColors::Head => &timeline.skin_color_head,
        SkinColors::Body => &timeline.skin_color_body,
        SkinColors::Arms => &timeline.skin_color_arms,
        SkinColors::Legs => &timeline.skin_color_legs,
    }
}

/// The list `colors` of the main timeline, to write.
fn skin_colors_mut(state: &mut State, colors: SkinColors) -> &mut alloc::vec::Vec<ScriptValue> {
    let timeline = &mut state.main_timeline;
    match colors {
        SkinColors::Head => &mut timeline.skin_color_head,
        SkinColors::Body => &mut timeline.skin_color_body,
        SkinColors::Arms => &mut timeline.skin_color_arms,
        SkinColors::Legs => &mut timeline.skin_color_legs,
    }
}

/// What runs after a setting is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterLoad {
    /// Nothing.
    Nothing,
    /// The save's `plays` counts one more page start.
    CountPlay,
}

/// One saved setting: its key in the save, its default and its global.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    /// The key in the save's `data`.
    pub key: &'static str,
    /// The value without a save, which also gives the setting's type.
    pub default: SettingDefault,
    /// The global it is loaded into.
    pub target: SettingTarget,
    /// What runs after it is loaded.
    pub after_load: AfterLoad,
}

/// A default value of a setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingDefault {
    /// A number.
    Number(f64),
    /// A boolean.
    Boolean(bool),
}

impl SettingDefault {
    /// The value as the save holds it.
    fn to_save(self) -> SaveValue {
        match self {
            Self::Number(value) => SaveValue::Number(value),
            Self::Boolean(value) => SaveValue::Boolean(value),
        }
    }
}

/// The saved settings this crate reads, in the order the page registers
/// them.
pub const SETTINGS: [Setting; 32] = [
    Setting {
        key: "plays",
        default: SettingDefault::Number(1.0),
        target: SettingTarget::Nothing,
        after_load: AfterLoad::CountPlay,
    },
    Setting {
        key: "CAMPAIGN_ABILITY",
        default: SettingDefault::Number(1.0),
        target: SettingTarget::CampaignAbility,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "framerate",
        default: SettingDefault::Number(3.0),
        target: SettingTarget::Framerate,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "LOCK_CURSOR",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::LockCursor,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "CURSOR_SENSITIVITY",
        default: SettingDefault::Number(1.0),
        target: SettingTarget::CursorSensitivity,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_head0",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Head, 0),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_body0",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Body, 0),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_arms0",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Arms, 0),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_legs0",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Legs, 0),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_head1",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Head, 1),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_body1",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Body, 1),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_arms1",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Arms, 1),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_legs1",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Legs, 1),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_head2",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Head, 2),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_body2",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Body, 2),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_arms2",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Arms, 2),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "skin_color_legs2",
        default: SettingDefault::Number(0.0),
        target: SettingTarget::SkinColor(SkinColors::Legs, 2),
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "SCREEN_FADE_EFFECTS",
        default: SettingDefault::Boolean(true),
        target: SettingTarget::ScreenFadeEffects,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "SHOW_EXP_BAR",
        default: SettingDefault::Number(2.0),
        target: SettingTarget::ShowExpBar,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "ragdoll_collide",
        default: SettingDefault::Boolean(true),
        target: SettingTarget::RagdollCollide,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "super_computer",
        default: SettingDefault::Boolean(true),
        target: SettingTarget::SuperComputer,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "lite_phys",
        default: SettingDefault::Boolean(false),
        target: SettingTarget::LitePhys,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "UNLIMITED_SCREEN_REFRESH_RATE",
        default: SettingDefault::Boolean(true),
        target: SettingTarget::UnlimitedScreenRefreshRate,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "violence",
        default: SettingDefault::Boolean(true),
        target: SettingTarget::Violence,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "altcur",
        default: SettingDefault::Boolean(true),
        target: SettingTarget::CustomCursor,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "LOW_HPS",
        default: SettingDefault::Boolean(false),
        target: SettingTarget::LowHps,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "hints",
        default: SettingDefault::Boolean(true),
        target: SettingTarget::Hints,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "tooltips",
        default: SettingDefault::Boolean(true),
        target: SettingTarget::Tooltips,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "RENDER_RESOLUTION",
        default: SettingDefault::Number(2.0),
        target: SettingTarget::RenderResolution,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "ENTER_KEY_ACTION",
        default: SettingDefault::Number(3.0),
        target: SettingTarget::EnterKeyAction,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "T_KEY_ACTION",
        default: SettingDefault::Number(2.0),
        target: SettingTarget::TKeyAction,
        after_load: AfterLoad::Nothing,
    },
    Setting {
        key: "Q_KEY_ACTION",
        default: SettingDefault::Number(1.0),
        target: SettingTarget::QKeyAction,
        after_load: AfterLoad::Nothing,
    },
];

/// The key of the page start count.
const PLAYS: &str = "plays";

/// The key the store deletes from the save after each setting.
const EMPTY_KEY: &str = "";

/// Load the saved settings into their globals, as the page does at its
/// start. A save that has not counted a page start yet (`plays` missing,
/// 0 or not a number) is new: every setting is first written into it with
/// its default. Then each setting takes the saved value, or its default
/// where the save has none; a value of another type than the default is
/// read as a number (`parseFloat`) or as a boolean (the text `true`).
///
/// # Incomplete
/// The settings this crate holds no global of are not in [`SETTINGS`]:
/// their keys stay in the save as they are. The array guard the load
/// ends with (an anti-tamper check of the call stack) is not translated.
pub fn load_settings(save: &mut SaveData, state: &mut State, page: &mut PageSettings) {
    let plays = save.get(PLAYS);
    let is_new =
        plays.is_none_or(|value| *value == SaveValue::Number(0.0) || value.to_number().is_nan());
    if is_new {
        page.is_new_save = true;
        for setting in &SETTINGS {
            save.insert(String::from(setting.key), setting.default.to_save());
            if setting.target == SettingTarget::CursorSensitivity {
                for index in 0..state.badges.badge_stat.len() {
                    save.insert(badge_key(index), BADGE_STAT_DEFAULT.to_save());
                }
            }
        }
    } else {
        page.is_new_save = false;
    }
    for setting in &SETTINGS {
        if setting.target != SettingTarget::Nothing {
            let value = match save.get(setting.key) {
                None => setting.default.to_save(),
                Some(value) => coerce(value, setting.default),
            };
            assign(setting.target, &value, state, page);
        }
        match setting.after_load {
            AfterLoad::Nothing => {}
            AfterLoad::CountPlay => count_play(save),
        }
        if setting.target == SettingTarget::CursorSensitivity {
            load_badge_stats(save, state);
        }
    }
}

/// The saved setting `bdg<i>` of each badge, registered after
/// `CURSOR_SENSITIVITY`: the badge's count `badge_stat[i]`, 0 by default;
/// after it loads, the badge is reached where its count reaches its
/// `badge_stat_max`.
fn load_badge_stats(save: &SaveData, state: &mut State) {
    let badges = &mut state.badges;
    for index in 0..badges.badge_stat.len() {
        let value = match save.get(&badge_key(index)) {
            None => BADGE_STAT_DEFAULT.to_save(),
            Some(value) => coerce(value, BADGE_STAT_DEFAULT),
        };
        if let Some(stat) = badges.badge_stat.get_mut(index) {
            *stat = number_of(&value);
        }
        let reached = match (
            badges.badge_stat.get(index),
            badges.badge_stat_max.get(index),
        ) {
            (Some(stat), Some(most)) => *stat >= *most,
            _ => false,
        };
        if let Some(flag) = badges.badge_reached.get_mut(index) {
            *flag = reached;
        }
    }
}

/// The badges' counts written into the save, after `CURSOR_SENSITIVITY`.
fn store_badge_stats(save: &mut SaveData, state: &State) {
    for (index, stat) in state.badges.badge_stat.iter().enumerate() {
        save.insert(badge_key(index), SaveValue::Number(*stat));
        save.remove(EMPTY_KEY);
    }
}

/// The save's key of badge `index`: `bdg` and the index.
fn badge_key(index: usize) -> String {
    let mut key = String::from(BADGE_KEY_PREFIX);
    key.push_str(&crate::number_text::number_to_string(
        crate::atom::index_value(index).unwrap_or(f64::NAN),
    ));
    key
}

/// The start of a badge's key in the save.
const BADGE_KEY_PREFIX: &str = "bdg";

/// A badge count's default, which also gives its type.
const BADGE_STAT_DEFAULT: SettingDefault = SettingDefault::Number(0.0);

/// A saved value of another type than its default, converted: a number
/// setting takes `parseFloat(value)`, a boolean one whether the value is
/// the text `true`.
fn coerce(value: &SaveValue, default: SettingDefault) -> SaveValue {
    match (default, value) {
        (SettingDefault::Number(_), SaveValue::Number(_))
        | (SettingDefault::Boolean(_), SaveValue::Boolean(_)) => value.clone(),
        (SettingDefault::Number(_), _) => SaveValue::Number(value.parse_float()),
        (SettingDefault::Boolean(_), _) => {
            SaveValue::Boolean(matches!(value, SaveValue::Text(text) if text == TRUE_TEXT))
        }
    }
}

/// `data.plays++`.
fn count_play(save: &mut SaveData) {
    let counted = save.get(PLAYS).map_or(f64::NAN, SaveValue::to_number) + 1.0;
    save.insert(String::from(PLAYS), SaveValue::Number(counted));
}

/// The number a loaded value gives a number global.
fn number_of(value: &SaveValue) -> f64 {
    value.to_number()
}

/// The boolean a loaded value gives a boolean global.
fn boolean_of(value: &SaveValue) -> bool {
    matches!(value, SaveValue::Boolean(true))
}

/// Set the global `target` to `value`.
fn assign(target: SettingTarget, value: &SaveValue, state: &mut State, page: &mut PageSettings) {
    match target {
        SettingTarget::Nothing => {}
        SettingTarget::CampaignAbility => state.frame_rate.campaign_ability = number_of(value),
        SettingTarget::Framerate => page.framerate = number_of(value),
        SettingTarget::LockCursor => page.lock_cursor = number_of(value),
        SettingTarget::CursorSensitivity => page.cursor_sensitivity = number_of(value),
        SettingTarget::ScreenFadeEffects => state.hud.screen_fade_effects = boolean_of(value),
        SettingTarget::ShowExpBar => state.show_exp_bar = number_of(value),
        SettingTarget::SuperComputer => state.super_computer = boolean_of(value),
        SettingTarget::LitePhys => state.lite_phys = boolean_of(value),
        SettingTarget::UnlimitedScreenRefreshRate => {
            state.unlimited_screen_refresh_rate = boolean_of(value);
        }
        SettingTarget::Violence => state.violence = boolean_of(value),
        SettingTarget::CustomCursor => page.custom_cursor = boolean_of(value),
        SettingTarget::LowHps => state.low_hps = boolean_of(value),
        SettingTarget::Hints => state.hints = boolean_of(value),
        SettingTarget::Tooltips => state.tooltips = boolean_of(value),
        SettingTarget::RenderResolution => state.render_resolution.0 = number_of(value),
        SettingTarget::EnterKeyAction => state.chat_input.enter_key_action = number_of(value),
        SettingTarget::TKeyAction => state.chat_input.t_key_action = number_of(value),
        SettingTarget::QKeyAction => state.q_key_action = number_of(value),
        SettingTarget::RagdollCollide => state.ragdoll_collide = boolean_of(value),
        SettingTarget::SkinColor(colors, hero) => {
            let list = skin_colors_mut(state, colors);
            if list.len() <= hero {
                list.resize(hero + 1, ScriptValue::Undefined);
            }
            if let Some(item) = list.get_mut(hero) {
                *item = ScriptValue::Number(number_of(value));
            }
        }
    }
}

/// The value of the global `target`, as the save stores it.
fn read_target(target: SettingTarget, state: &State, page: &PageSettings) -> Option<SaveValue> {
    let value = match target {
        SettingTarget::Nothing => return None,
        SettingTarget::CampaignAbility => SaveValue::Number(state.frame_rate.campaign_ability),
        SettingTarget::Framerate => SaveValue::Number(page.framerate),
        SettingTarget::LockCursor => SaveValue::Number(page.lock_cursor),
        SettingTarget::CursorSensitivity => SaveValue::Number(page.cursor_sensitivity),
        SettingTarget::ScreenFadeEffects => SaveValue::Boolean(state.hud.screen_fade_effects),
        SettingTarget::ShowExpBar => SaveValue::Number(state.show_exp_bar),
        SettingTarget::SuperComputer => SaveValue::Boolean(state.super_computer),
        SettingTarget::LitePhys => SaveValue::Boolean(state.lite_phys),
        SettingTarget::UnlimitedScreenRefreshRate => {
            SaveValue::Boolean(state.unlimited_screen_refresh_rate)
        }
        SettingTarget::Violence => SaveValue::Boolean(state.violence),
        SettingTarget::CustomCursor => SaveValue::Boolean(page.custom_cursor),
        SettingTarget::LowHps => SaveValue::Boolean(state.low_hps),
        SettingTarget::Hints => SaveValue::Boolean(state.hints),
        SettingTarget::Tooltips => SaveValue::Boolean(state.tooltips),
        SettingTarget::RenderResolution => SaveValue::Number(state.render_resolution.0),
        SettingTarget::EnterKeyAction => SaveValue::Number(state.chat_input.enter_key_action),
        SettingTarget::TKeyAction => SaveValue::Number(state.chat_input.t_key_action),
        SettingTarget::QKeyAction => SaveValue::Number(state.q_key_action),
        SettingTarget::RagdollCollide => SaveValue::Boolean(state.ragdoll_collide),
        SettingTarget::SkinColor(colors, hero) => {
            match skin_colors(state, colors).get(hero).copied() {
                Some(ScriptValue::Number(color)) => SaveValue::Number(color),
                _ => return None,
            }
        }
    };
    Some(value)
}

/// Write each setting's global into the save, as the game does when it
/// saves; the host then writes the save out (`flush`).
///
/// # Incomplete
/// Only the settings of [`SETTINGS`]: the rest of the save (the campaign,
/// the guns, the other settings) is not written here. The checks the save
/// ends with (the debug report of the save page) are not translated.
pub fn store_settings(save: &mut SaveData, state: &State, page: &PageSettings) {
    for setting in &SETTINGS {
        if let Some(value) = read_target(setting.target, state, page) {
            save.insert(String::from(setting.key), value);
        }
        save.remove(EMPTY_KEY);
        if setting.target == SettingTarget::CursorSensitivity {
            store_badge_stats(save, state);
        }
    }
}

/// The physics quality button of the settings screen: `lite_phys`
/// becomes `is_low`, then each atom's last position is set to its
/// position, so the next step starts from rest.
pub fn choose_lite_phys(state: &mut State, world: &mut World, is_low: bool) -> Option<()> {
    state.lite_phys = is_low;
    copy_positions_to_last(state, world)
}

/// Each atom up to `atotal` takes its position as its last position.
fn copy_positions_to_last(state: &State, world: &mut World) -> Option<()> {
    let mut index = 0.0;
    while index < state.atotal {
        let horizontal = element(&world.atoms.ax, index)?;
        let vertical = element(&world.atoms.ay, index)?;
        let atom = slot(index)?;
        *world.atoms.lax.get_mut(atom)? = horizontal;
        *world.atoms.lay.get_mut(atom)? = vertical;
        index += 1.0;
    }
    Some(())
}

/// The frame rate button of the settings screen: 1, 2 or 3.
pub fn choose_framerate(page: &mut PageSettings, framerate: f64) {
    page.framerate = framerate;
}

/// The screen refresh button of the settings screen.
pub fn choose_unlimited_screen_refresh_rate(state: &mut State, is_unlimited: bool) {
    state.unlimited_screen_refresh_rate = is_unlimited;
}
