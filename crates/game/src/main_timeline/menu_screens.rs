//! Screen entry handlers, state transitions, and click actions for the
//! game's menu screens: main menu, settings, difficulty selection,
//! equipment shop, campaign actions, achievements, custom map actions,
//! name prompt, and credits exit.
//!
//! Each handler executes the state updates and screen events in source
//! order while keeping display layout and rendering in the host app.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::esc_menu::SettingsKind;
use crate::gun_name::gun_model_to_gun_name;
use crate::integration::Gun;
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::{FrameLabel, PageTimeout, PageTimeoutCall, go_to_and_stop};
use crate::map_load::character::CharacterValue;
use crate::map_load::gun::GunRecord;
use crate::map_load::level::Level;
use crate::number_text::number_to_string;
use crate::page::settings::PageSettings;
use crate::script_value::ScriptValue;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::{js_floor, js_round};

/// Number of buttons in the main menu button stack.
const MENU_BUTTON_COUNT: f64 = 8.0;

/// Scale factor of the main menu background random initial rotation.
const MENU_ROTATION_RANGE: (f64, f64) = (0.5, 0.3);

/// Characters stripped when building the main menu terminal prompt.
const PROMPT_STRIPPED_CHARS: &str = "!@#$%^&*()+=|/\\№;%:?*[];',.<>{}~`\"";

/// Suffix appended to the sanitized main menu prompt.
const PROMPT_SUFFIX: &str = "@localhost:/# ";

/// Mouse wheel hue step multiplier and inclusive angle limits.
const MENU_HUE_STEP: f64 = 0.15;
const MENU_HUE_LIMIT: f64 = 180.0;

/// Campaign level count.
const CAMPAIGN_LEVEL_COUNT: f64 = 42.0;

/// Final assault level index triggered after beating the game.
const FINAL_ASSAULT_LEVEL: f64 = 41.0;

/// Final assault map identifier.
const FINAL_ASSAULT_MAP: &str = "c41a";

/// Maximum number of frag grenades a hero can carry in equipment.
const MAX_GRENADES: usize = 6;

/// Maximum weapon upgrade tier in the equipment shop.
const MAX_UPGRADE_TIER: f64 = 3.0;

/// Hero index for the marine.
const FIRST_HERO: f64 = 0.0;

/// Marine heavy and lite battlesuit model frames.
const MARINE_HEAVY_MODEL: f64 = 49.0;
const MARINE_LITE_MODEL: f64 = 40.0;

/// Skipped battlesuit model index when stepping models.
const SKIPPED_SKIN_MODEL: f64 = 5.0;

/// Second hero display name.
const PROXY_NAME: &str = "Proxy";

/// Grenade and excluded models in equipment upgrade checks.
const GRENADE_MODEL: &str = "item_grenade";
const EXCLUDED_UPGRADE_MODEL: &str = "gun_defecator";

/// Name prompt cycling messages before choosing a random fallback name.
const PROMPT_EMPTY: &str = "";
const PROMPT_STEP_ONE: &str = "Type Your Name Here";
const PROMPT_STEP_TWO: &str = "Type Your Name Here!";
const PROMPT_STEP_THREE: &str = "Type Your Name Here!!";
const PROMPT_STEP_FOUR: &str = "Type Your Name Here!!!";

/// Random fallback names offered after four empty name prompt submissions.
const RANDOM_NAMES: [&str; 23] = [
    "The Quantum Quokka",
    "Chromatic Chaos",
    "The Rubber Chicken Overlord",
    "The Digital Dandelion",
    "Agent Time Paradox",
    "The Echo Engineer",
    "The Phantom Protocol",
    "The Banana Scout",
    "The Cardboard Crusader",
    "The Magnetic Muffin",
    "Phase Shifter",
    "Dimensional Drifter",
    "The Chosen Twice",
    "The Recurrent Hero",
    "Teddy Bear of Destruction",
    "Mad Toaster",
    "Cuddles the Conqueror",
    "The Plush Punisher",
    "Agent Formal",
    "Pillow Puff Punisher",
    "The Gummy Guardian",
    "Coral Commander",
    "Super Butterfly",
];

/// Difficulty tiers selectable on the difficulty screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DifficultyChoice {
    /// Impossible (`easy_mode = false`, `pro_bots = true`, `low_hps = true`).
    Impossible,
    /// Hard (`easy_mode = false`, `pro_bots = true`, `low_hps = false`).
    Hard,
    /// Normal (`easy_mode = false`, `pro_bots = false`, `low_hps = false`).
    Normal,
    /// Easy (`easy_mode = true`, `pro_bots = false`, `low_hps = false`).
    Easy,
    /// Keyboard Space shortcut keeping the previously active difficulty.
    ContinueCurrent,
}

/// Which skin property a campaign arrow modifies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkinPart {
    /// Battlesuit model frame (`skin_model[hero]`).
    Model,
    /// Head color palette index.
    HeadColor,
    /// Body color palette index.
    BodyColor,
    /// Arms color palette index.
    ArmsColor,
    /// Legs color palette index.
    LegsColor,
}

/// Computed catalog row of one weapon in the equipment screen.
#[derive(Debug, Clone, PartialEq)]
pub struct EquipmentItem {
    /// Weapon model identifier.
    pub model: String,
    /// Human-readable display name.
    pub display_name: String,
    /// Base purchase cost (`0` if unpriced).
    pub cost: f64,
    /// Upgrade step cost (`0` if not upgradeable).
    pub upgrade_cost: f64,
    /// Weapon slot index used for slot-collision replacement refunds.
    pub weapon_slot: f64,
    /// Whether the active hero owns at least one copy.
    pub owned: bool,
    /// Owned upgrade level (`0..=3`), or `0` when unowned.
    pub upgrade_level: f64,
    /// Number of frag grenades owned (for `item_grenade`).
    pub grenade_count: usize,
    /// Index in the hero's owned inventory when owned.
    pub inventory_index: Option<usize>,
}

/// Build the sanitized terminal prompt string (`<clean>@localhost:/# `)
/// from the player's nickname.
#[must_use]
pub fn sanitize_menu_prompt(nickname: &str) -> String {
    let lowered = nickname.to_lowercase();
    let mut cleaned = String::new();
    for character in lowered.chars() {
        if !PROMPT_STRIPPED_CHARS.contains(character) {
            if character == ' ' {
                cleaned.push('_');
            } else {
                cleaned.push(character);
            }
        }
    }
    cleaned.push_str(PROMPT_SUFFIX);
    cleaned
}

/// Enter the main menu screen: hide the sky, reset stage settings and
/// volumes, hide the system mouse if custom cursor is active, clear
/// `game_beaten`, build the sanitized prompt, and apply the saved hue.
pub fn create_menu_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::SkyVisible(false)));
    events.push(Event::Screen(ScreenEvent::CreateMenuScreen));
    events.push(Event::Screen(ScreenEvent::StageScaleShowAll));
    events.push(Event::Screen(ScreenEvent::StageAlignDefault));
    state.darkness_visible = true;
    state.darkness_alpha = 1.0;
    events.push(Event::Screen(ScreenEvent::HideLevelTitle));
    events.push(Event::Screen(ScreenEvent::RewindLevelTitle));
    state.campaign.game_beaten = false;
    crate::main_timeline::screens::reset_vol(state);
    let _ = crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock);
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    state.fun_time_spend = 0.0;
    events.push(Event::Screen(ScreenEvent::HideMouse));
    let _initial_rotation = (state.random().unwrap_or(MENU_ROTATION_RANGE.0)
        - MENU_ROTATION_RANGE.0)
        * MENU_ROTATION_RANGE.1;
    state.main_timeline.menu_prompt_text =
        sanitize_menu_prompt(&state.main_timeline.load_input.nickname);
    events.push(Event::Screen(ScreenEvent::MenuHue(
        state.main_timeline.menu_hue,
    )));
    Some(())
}

/// Leave the main menu screen: remove menu clips and restore sky visibility.
pub fn dispose_menu_screen(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::DisposeMenuScreen));
    events.push(Event::Screen(ScreenEvent::SkyVisible(true)));
}

/// Handle a click on one of the main menu buttons (`0..8`).
pub fn menu_click_button(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    button_index: usize,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let total = crate::atom::slot(MENU_BUTTON_COUNT).unwrap_or(0);
    if button_index >= total {
        return Some(());
    }
    match button_index {
        0 => {
            go_to_and_stop(state, world, level, events, FrameLabel::Campaign, clock)?;
        }
        1 => {
            events.push(Event::Screen(ScreenEvent::OpenUrl(
                "https://www.plazmaburst2.com/index.php?s=3",
            )));
        }
        2 => {
            go_to_and_stop(state, world, level, events, FrameLabel::Options, clock)?;
        }
        5 => {
            go_to_and_stop(state, world, level, events, FrameLabel::Credits, clock)?;
        }
        6 => {
            events.push(Event::Screen(ScreenEvent::OpenUrl(
                "https://www.plazmaburst2.com",
            )));
        }
        7 => {
            events.push(Event::Screen(ScreenEvent::OpenUrl(
                "http://www.coolbuddy.com",
            )));
        }
        _ => {}
    }
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    Some(())
}

/// Adjust the main menu background hue rotation from mouse wheel `delta_y`.
pub fn menu_scroll_hue(state: &mut State, events: &mut Events, delta_y: f64) {
    let delta = -delta_y;
    let current = state.main_timeline.menu_hue;
    let next =
        if (current < 0.0 && current + delta > 0.0) || (current > 0.0 && current + delta < 0.0) {
            0.0
        } else {
            current + js_round(delta * MENU_HUE_STEP)
        };
    let mut wrapped = next;
    if wrapped > MENU_HUE_LIMIT {
        wrapped = -MENU_HUE_LIMIT;
    } else if wrapped < -MENU_HUE_LIMIT {
        wrapped = MENU_HUE_LIMIT;
    }
    state.main_timeline.menu_hue = wrapped;
    events.push(Event::Screen(ScreenEvent::MenuHue(wrapped)));
}

/// Enter the full-screen settings screen.
pub fn create_settings_screen(state: &mut State, events: &mut Events) -> Option<()> {
    if state.respawn.settings_shown {
        return None;
    }
    state.esc_menu.settings_kind = Some(SettingsKind::Screen);
    state.respawn.settings_shown = true;
    events.push(Event::Screen(ScreenEvent::CreateSettingsScreen));
    Some(())
}

/// Encode serialized save text by shifting each UTF-16 code unit by `+1`.
#[must_use]
pub fn encode_game_state(text: &str) -> String {
    text.chars()
        .filter_map(|character| char::from_u32(u32::from(character).saturating_add(1)))
        .collect()
}

/// Decode serialized save text by shifting each UTF-16 code unit by `-1`.
#[must_use]
pub fn decode_game_state(text: &str) -> String {
    text.chars()
        .filter_map(|character| char::from_u32(u32::from(character).saturating_sub(1)))
        .collect()
}

/// Enter the difficulty selection screen.
pub fn create_difficulty_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::CreateDifficultyScreen));
    if state.campaign.cmpg_this_level >= 0.0 {
        state.campaign.level_pointer = state.campaign.cmpg_this_level;
    }
    state.darkness_visible = false;
    state.darkness_alpha = 0.0;
    crate::main_timeline::screens::reset_vol(state);
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    events.push(Event::Screen(ScreenEvent::StageFocus));
    state.fun_time_spend = 0.0;
    state.mp_spectator = false;
    let title = if state.force_custom_map {
        let mut caption = String::from("MAP ");
        caption.push_str(&state.main_timeline.custom_map_name);
        caption
    } else {
        let mut caption = String::from("LEVEL ");
        caption.push_str(&number_to_string(state.campaign.cmpg_this_level + 1.0));
        caption
    };
    events.push(Event::Screen(ScreenEvent::DifficultyTitle(title)));
    let hint = difficulty_hint_text(state);
    events.push(Event::Screen(ScreenEvent::DifficultyHint(hint)));
    Some(())
}

/// Build the Space-bar shortcut hint text for the current difficulty flags.
#[must_use]
pub fn difficulty_hint_text(state: &State) -> String {
    let mut label = "\"NORMAL\"";
    if state.low_hps {
        label = "\"IMPOSSIBLE\"";
    } else if state.easy_mode {
        label = "\"EASY\"";
    } else if state.pro_bots {
        label = "\"HARD\"";
    }
    let mut text = String::from("PRESS \"SPACE\" BUTTON TO CONTINUE WITH ");
    text.push_str(label);
    text.push_str(" LEVEL OF DIFFICULTY");
    text
}

/// Hover description shown beneath the level title on the difficulty screen.
#[must_use]
pub fn difficulty_description(choice: DifficultyChoice) -> &'static str {
    match choice {
        DifficultyChoice::Impossible => "IMPOSSIBLE - JUST LIKE OLD TIMES.",
        DifficultyChoice::Hard => {
            "HARD - ENEMIES HAVE A REGENERATION MODULE, MORE HEALTH AT THE FIRST\nMISSIONS, THEY ARE MUCH SMARTER, THEY CAN SEE YOU THROUGH WALLS AND THEY\nNEVER FIGHT THEIR OWN TEAMMATES."
        }
        DifficultyChoice::Normal => {
            "NORMAL - ENEMIES ACT LIKE REAL HUMANS, WHICH DO NOT HAVE DEVICES WHICH\nLET THEM SEE THEIR ENEMIES THROUGH WALLS."
        }
        DifficultyChoice::Easy => {
            "EASY - ENOUGH TO TEST YOUR SKILLS! CHOOSE THIS DIFFICULTY IF IT'S FIRST\nTIME YOU PLAYING A SHOOTER GAME."
        }
        DifficultyChoice::ContinueCurrent => "",
    }
}

/// Select a difficulty tier and transition into the loading screen for the
/// selected campaign or custom map.
pub fn select_difficulty(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    choice: DifficultyChoice,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    match choice {
        DifficultyChoice::Impossible => {
            state.easy_mode = false;
            state.pro_bots = true;
            state.low_hps = true;
        }
        DifficultyChoice::Hard => {
            state.easy_mode = false;
            state.pro_bots = true;
            state.low_hps = false;
        }
        DifficultyChoice::Normal => {
            state.easy_mode = false;
            state.pro_bots = false;
            state.low_hps = false;
        }
        DifficultyChoice::Easy => {
            state.easy_mode = true;
            state.pro_bots = false;
            state.low_hps = false;
        }
        DifficultyChoice::ContinueCurrent => {}
    }
    if state.force_custom_map {
        let map_name = state.main_timeline.custom_map_name.clone();
        goto_map_for_screen(state, world, level, events, &map_name, clock)
    } else {
        if choice != DifficultyChoice::ContinueCurrent {
            events.push(Event::SaveGame);
        }
        let mut map_name = String::from("c");
        map_name.push_str(&number_to_string(state.campaign.cmpg_this_level));
        map_name.push('a');
        goto_map_for_screen(state, world, level, events, &map_name, clock)
    }
}

/// Resolve `map_name` from `state.cached_maps` when present, store it on
/// `load_input`, and transition to `Loading`.
pub fn goto_map_for_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    map_name: &str,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    state.map_id = String::from(map_name);
    if let Some((_, text)) = state
        .cached_maps
        .iter()
        .find(|(cached_name, _)| cached_name == map_name)
    {
        state.main_timeline.load_input.map_text = text.clone();
    }
    go_to_and_stop(state, world, level, events, FrameLabel::Loading, clock)
}

/// Enter the equipment screen for hero `0` (marine) or `1` (Proxy).
pub fn create_equipment_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    hero: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    state.main_timeline.active_equipment_hero = hero;
    events.push(Event::Screen(ScreenEvent::CreateEquipmentScreen(hero)));
    state.darkness_visible = false;
    state.darkness_alpha = 0.0;
    events.push(Event::Screen(ScreenEvent::HideLevelTitle));
    events.push(Event::Screen(ScreenEvent::RewindLevelTitle));
    crate::main_timeline::screens::reset_vol(state);
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    state.fun_time_spend = 0.0;
    let mut header = if hero == FIRST_HERO {
        state.main_timeline.load_input.nickname.clone()
    } else {
        String::from(PROXY_NAME)
    };
    header.push_str("'s equipment");
    events.push(Event::Screen(ScreenEvent::EquipmentHeader(header)));
    events.push(Event::Screen(ScreenEvent::EquipmentCredits(
        state.campaign.cmpg_money,
    )));
    Some(())
}

/// Build the full list of equipment shop rows for hero `hero` (`0` or `1`)
/// using the exact gun scripts for cost, upgrade cost, and weapon slot.
#[must_use]
pub fn equipment_catalog(state: &State, hero: f64) -> Vec<EquipmentItem> {
    let (owned_list, full_list) = if hero == FIRST_HERO {
        (&state.campaign.inventory_a, &state.campaign.inventory_c)
    } else {
        (&state.campaign.inventory_b, &state.campaign.inventory_d)
    };
    let mut items = Vec::with_capacity(full_list.len());
    for entry in full_list {
        let mut owned = false;
        let mut inventory_index = None;
        for (index, held) in owned_list.iter().enumerate() {
            if held.model == entry.model {
                owned = true;
                inventory_index = Some(index);
                break;
            }
        }
        let mut grenade_count = 0;
        if entry.model == GRENADE_MODEL {
            for held in owned_list {
                if held.model == entry.model {
                    grenade_count += 1;
                }
            }
        }
        let upgrade_level = if owned {
            inventory_index
                .and_then(|index| owned_list.get(index))
                .map_or(0.0, |held| held.upg.to_number())
        } else {
            0.0
        };
        let (cost, upgrade_cost, weapon_slot) =
            weapon_shop_stats(state, &entry.model, upgrade_level);
        items.push(EquipmentItem {
            model: entry.model.clone(),
            display_name: String::from(gun_model_to_gun_name(&entry.model)),
            cost,
            upgrade_cost,
            weapon_slot,
            owned,
            upgrade_level,
            grenade_count,
            inventory_index,
        });
    }
    items
}

/// Resolve a weapon model name to its clip class name as `make_gun_by_class`
/// selects it (`gun_raygun` -> `gun_plasmacannon`, etc.).
#[must_use]
pub fn gun_class_for_model(model: &str) -> &'static str {
    let mut matched = "";
    for (models, class, _) in crate::map_load::gun_class::CLASS_TESTS {
        if models.contains(&model) {
            matched = class;
        }
    }
    matched
}

/// Evaluate a gun class's `onmade` script on a temporary unlisted clip to
/// obtain `(cost, costupg, wep)`.
fn weapon_shop_stats(state: &State, model: &str, upgrade_level: f64) -> (f64, f64, f64) {
    let class = gun_class_for_model(model);
    let mut gun = Gun {
        model: String::from(model),
        ..Gun::default()
    };
    gun.clip.upg = ScriptValue::Number(upgrade_level);
    let mut record = GunRecord {
        class,
        ..GunRecord::default()
    };
    let _ = crate::map_load::gun_onmade::onmade_unlisted(state, &mut gun, &mut record);
    (record.cost, record.costupg, gun.wep)
}

/// Buy, replace (refunding colliding slot value), or upgrade item `row_index`
/// on the active hero's equipment screen.
#[expect(clippy::float_cmp, reason = "Exact slot and hero comparisons")]
pub fn equipment_click_item(state: &mut State, events: &mut Events, row_index: usize) {
    let hero = state.main_timeline.active_equipment_hero;
    let catalog = equipment_catalog(state, hero);
    let Some(clicked) = catalog.get(row_index) else {
        return;
    };
    if !clicked.owned || clicked.model == GRENADE_MODEL {
        let can_buy_grenade =
            clicked.model == GRENADE_MODEL && clicked.grenade_count < MAX_GRENADES;
        if can_buy_grenade || clicked.model != GRENADE_MODEL {
            let mut refund = 0.0;
            let mut collision_inventory_index = None;
            for (other_index, other) in catalog.iter().enumerate() {
                if other_index != row_index
                    && other.owned
                    && other.weapon_slot == clicked.weapon_slot
                {
                    refund = other.cost + other.upgrade_cost * other.upgrade_level;
                    collision_inventory_index = other.inventory_index;
                }
            }
            if state.campaign.cmpg_money >= clicked.cost - refund && clicked.cost > 0.0 {
                state.campaign.cmpg_money -= clicked.cost - refund;
                if hero == FIRST_HERO {
                    crate::campaign::add_item_to_hero1(
                        &mut state.campaign,
                        &clicked.model,
                        ScriptValue::Number(0.0),
                    );
                } else {
                    crate::campaign::add_item_to_hero2(
                        &mut state.campaign,
                        &clicked.model,
                        ScriptValue::Number(0.0),
                    );
                }
                if refund > 0.0
                    && let Some(remove_at) = collision_inventory_index
                {
                    let list = if hero == FIRST_HERO {
                        &mut state.campaign.inventory_a
                    } else {
                        &mut state.campaign.inventory_b
                    };
                    if remove_at < list.len() {
                        list.remove(remove_at);
                    }
                }
            }
        }
    } else if clicked.model != EXCLUDED_UPGRADE_MODEL
        && clicked.upgrade_level < MAX_UPGRADE_TIER
        && state.campaign.cmpg_money >= clicked.upgrade_cost
        && clicked.upgrade_cost > 0.0
    {
        state.campaign.cmpg_money -= clicked.upgrade_cost;
        let list = if hero == FIRST_HERO {
            &mut state.campaign.inventory_a
        } else {
            &mut state.campaign.inventory_b
        };
        for held in list.iter_mut() {
            if held.model == clicked.model {
                held.upg = ScriptValue::Number(held.upg.to_number() + 1.0);
            }
        }
    }
    events.push(Event::Screen(ScreenEvent::EquipmentCredits(
        state.campaign.cmpg_money,
    )));
}

/// Toggle the marine's battlesuit between Lite (`40`) and Heavy (`49`).
pub fn equipment_set_battlesuit_heavy(state: &mut State, events: &mut Events, is_heavy: bool) {
    let models = &mut state.main_timeline.load_input.skin_model;
    if models.is_empty() {
        models.push(CharacterValue::number(MARINE_LITE_MODEL));
    }
    let current = models
        .first()
        .map_or(MARINE_LITE_MODEL, CharacterValue::to_number);
    if is_heavy {
        if current != MARINE_HEAVY_MODEL {
            if let Some(slot) = models.first_mut() {
                *slot = CharacterValue::number(MARINE_HEAVY_MODEL);
            }
            events.push(Event::SaveGame);
        }
    } else if current == MARINE_HEAVY_MODEL {
        if let Some(slot) = models.first_mut() {
            *slot = CharacterValue::number(MARINE_LITE_MODEL);
        }
        events.push(Event::SaveGame);
    }
}

/// Set the campaign time warp timescale (`1.0` = 50%, `2.0` = 100%).
pub fn equipment_set_time_warp(state: &mut State, events: &mut Events, value: f64) {
    state.frame_rate.campaign_ability = value;
    events.push(Event::SaveGame);
}

/// Click an open level button on the campaign screen.
#[expect(clippy::float_cmp, reason = "Exact level index comparison")]
pub fn campaign_click_level(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    level_index: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.main_timeline.camp_score_shown == Some(true) {
        return Some(());
    }
    if level_index > state.campaign.levels_passed {
        return Some(());
    }
    state.campaign.cmpg_this_level = level_index;
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    if level_index == state.campaign.levels_passed {
        state.campaign.award = true;
    }
    go_to_and_stop(state, world, level, events, FrameLabel::Difficulty, clock)
}

/// Click "Next Level" on the campaign screen.
pub fn campaign_next_level(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.main_timeline.camp_score_shown == Some(true) {
        return Some(());
    }
    events.push(Event::SaveGame);
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    if state.campaign.level_pointer < 0.0 {
        state.campaign.level_pointer = 0.0;
    }
    if state.campaign.level_pointer > state.campaign.levels_passed {
        state.campaign.level_pointer = state.campaign.levels_passed;
    }
    if state.campaign.level_pointer < CAMPAIGN_LEVEL_COUNT {
        state.campaign.award = true;
        state.campaign.cmpg_this_level = state.campaign.level_pointer;
        go_to_and_stop(state, world, level, events, FrameLabel::Difficulty, clock)
    } else {
        go_to_and_stop(state, world, level, events, FrameLabel::Credits, clock)
    }
}

/// Step a hero's battlesuit model or skin color index on the campaign screen
/// by `delta` (`-1.0` or `+1.0`) and wrap through `update_skin`.
pub fn campaign_step_skin(
    state: &mut State,
    events: &mut Events,
    hero: f64,
    part: SkinPart,
    delta: f64,
) -> Option<()> {
    let index = crate::atom::slot(hero)?;
    match part {
        SkinPart::Model => {
            let models = &mut state.main_timeline.load_input.skin_model;
            if index >= models.len() {
                models.resize(index.checked_add(1)?, CharacterValue::default());
            }
            let mut next = models.get(index)?.to_number() + delta;
            if next == SKIPPED_SKIN_MODEL {
                next += delta;
            }
            *models.get_mut(index)? = CharacterValue::number(next);
            crate::script_value::write(
                &mut state.main_timeline.skin_color_head,
                hero,
                ScriptValue::Number(0.0),
            )?;
            crate::script_value::write(
                &mut state.main_timeline.skin_color_body,
                hero,
                ScriptValue::Number(0.0),
            )?;
            crate::script_value::write(
                &mut state.main_timeline.skin_color_arms,
                hero,
                ScriptValue::Number(0.0),
            )?;
            crate::script_value::write(
                &mut state.main_timeline.skin_color_legs,
                hero,
                ScriptValue::Number(0.0),
            )?;
        }
        SkinPart::HeadColor => {
            let next = crate::script_value::read(&state.main_timeline.skin_color_head, hero)
                .to_number()
                + delta;
            crate::script_value::write(
                &mut state.main_timeline.skin_color_head,
                hero,
                ScriptValue::Number(next),
            )?;
        }
        SkinPart::BodyColor => {
            let next = crate::script_value::read(&state.main_timeline.skin_color_body, hero)
                .to_number()
                + delta;
            crate::script_value::write(
                &mut state.main_timeline.skin_color_body,
                hero,
                ScriptValue::Number(next),
            )?;
        }
        SkinPart::ArmsColor => {
            let next = crate::script_value::read(&state.main_timeline.skin_color_arms, hero)
                .to_number()
                + delta;
            crate::script_value::write(
                &mut state.main_timeline.skin_color_arms,
                hero,
                ScriptValue::Number(next),
            )?;
        }
        SkinPart::LegsColor => {
            let next = crate::script_value::read(&state.main_timeline.skin_color_legs, hero)
                .to_number()
                + delta;
            crate::script_value::write(
                &mut state.main_timeline.skin_color_legs,
                hero,
                ScriptValue::Number(next),
            )?;
        }
    }
    crate::main_timeline::campaign_screen::update_skin(state, events, hero)
}

/// Dismiss the campaign score overlay ("Continue").
pub fn campaign_dismiss_score(state: &mut State, events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    events.push(Event::SaveGame);
    state.main_timeline.camp_score_shown = Some(false);
}

/// Enter the achievements screen and count unlocked achievements into `i4`.
pub fn create_achievements_screen(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::CreateAchievementsScreen));
    state.darkness_visible = false;
    state.darkness_alpha = 0.0;
    crate::main_timeline::screens::reset_vol(state);
    crate::gravitator_sound::update_gravitator_vol(state, world, level, events, clock)?;
    events.push(Event::Screen(ScreenEvent::StageQualityHigh));
    state.fun_time_spend = 0.0;
    state.i4 = 0.0;
    let total = crate::atom::slot(state.badges.badges_total).unwrap_or(0);
    for index in 0..total {
        if state
            .badges
            .badge_reached
            .get(index)
            .copied()
            .unwrap_or(false)
        {
            state.i4 += 1.0;
        }
    }
    events.push(Event::Screen(ScreenEvent::AchievementsHeader(
        state.i4,
        state.badges.badges_total,
    )));
    Some(())
}

/// Click "Play" on the custom map screen.
pub fn custom_map_play(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let entered = state
        .main_timeline
        .custom_map_input
        .clone()
        .unwrap_or_default();
    if entered.is_empty() {
        return Some(());
    }
    events.push(Event::Screen(ScreenEvent::InfoActSound));
    state.main_timeline.custom_map_name = entered;
    go_to_and_stop(state, world, level, events, FrameLabel::Difficulty, clock)
}

/// Enter the name prompt screen: if a nickname is already set, schedule the
/// immediate transition to `menu`; otherwise open the name prompt dialog.
pub fn create_name_prompt_screen(state: &mut State, events: &mut Events) -> Option<()> {
    events.push(Event::Screen(ScreenEvent::CreateNamePromptScreen));
    if state.main_timeline.load_input.nickname.is_empty() {
        state.main_timeline.name_prompt_input = Some(String::new());
        state.esc_menu.confirm_shown = true;
        events.push(Event::Screen(ScreenEvent::ShowNamePrompt(String::new())));
    } else {
        schedule_name_prompt_continue(state);
    }
    Some(())
}

/// Submit a name in the name prompt dialog, cycling through the reminder
/// strings and random fallback names when empty or unchanged.
pub fn submit_name_prompt(state: &mut State, events: &mut Events, response: &str) -> Option<()> {
    let next = match response {
        PROMPT_EMPTY => Some(String::from(PROMPT_STEP_ONE)),
        PROMPT_STEP_ONE => Some(String::from(PROMPT_STEP_TWO)),
        PROMPT_STEP_TWO => Some(String::from(PROMPT_STEP_THREE)),
        PROMPT_STEP_THREE => Some(String::from(PROMPT_STEP_FOUR)),
        PROMPT_STEP_FOUR => {
            let count = crate::atom::index_value(RANDOM_NAMES.len()).unwrap_or(1.0);
            let draw = state.random()?;
            let chosen = crate::atom::slot(js_floor(draw * count)).unwrap_or(0);
            let fallback = RANDOM_NAMES.get(chosen).copied().unwrap_or(RANDOM_NAMES[0]);
            Some(String::from(fallback))
        }
        _ => None,
    };
    if let Some(prompt_text) = next {
        state.main_timeline.name_prompt_input = Some(prompt_text.clone());
        state.esc_menu.confirm_shown = true;
        events.push(Event::Screen(ScreenEvent::ShowNamePrompt(prompt_text)));
    } else {
        state.esc_menu.confirm_shown = false;
        state.main_timeline.name_prompt_input = None;
        if state.main_timeline.load_input.nickname != response {
            state.main_timeline.load_input.nickname = String::from(response);
            events.push(Event::SaveGame);
        }
        schedule_name_prompt_continue(state);
    }
    Some(())
}

/// Cancel the name prompt dialog and continue to the main menu.
pub fn cancel_name_prompt(state: &mut State) {
    state.esc_menu.confirm_shown = false;
    state.main_timeline.name_prompt_input = None;
    schedule_name_prompt_continue(state);
}

/// Queue the 0 ms timeout that moves from `name_prompt` to `menu`.
fn schedule_name_prompt_continue(state: &mut State) {
    state.main_timeline.page_timeouts.push(PageTimeout {
        call: PageTimeoutCall::NamePromptContinue,
        delay: 0.0,
    });
}

/// The name prompt's 0 ms timeout: verify protected globals, move to `menu`,
/// and re-store them.
pub fn continue_after_name_prompt(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    crate::frame::var_change_prevent_start(state, world, level)?;
    go_to_and_stop(state, world, level, events, FrameLabel::Menu, clock)?;
    crate::frame::var_change_prevent_end(state, world, level, events)
}

/// Leave the credits screen: if the campaign was just beaten, jump to final
/// assault level 42 (`c41a`), else return to the main menu.
pub fn credits_back(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.campaign.game_beaten {
        state.campaign.cmpg_this_level = FINAL_ASSAULT_LEVEL;
        state.campaign.level_pointer = FINAL_ASSAULT_LEVEL;
        goto_map_for_screen(state, world, level, events, FINAL_ASSAULT_MAP, clock)
    } else {
        go_to_and_stop(state, world, level, events, FrameLabel::Menu, clock)
    }
}

/// Apply a settings-screen toggle value and synchronize dependent settings
/// (`altcur` <-> `LOCK_CURSOR`, `super_computer` & `ragdoll_collide`,
/// `lite_phys` atom velocity reset).
pub fn apply_setting_toggle(
    state: &mut State,
    world: &mut World,
    page: &mut PageSettings,
    events: &mut Events,
    key: &str,
    value: f64,
) {
    let flag = value != 0.0;
    match key {
        "screen_effects" => state.screen_effects = flag,
        "hq" => state.hq = flag,
        "effects_quality" => {
            state.super_computer = flag;
            state.ragdoll_collide = flag;
        }
        "SCREEN_FADE_EFFECTS" => state.hud.screen_fade_effects = flag,
        "TRACK_MP_LOGS" => state.track_mp_logs = value,
        "SHOW_PERFORMANCE_INFORMATION" => state.main_timeline.show_performance_information = value,
        "FULLSCREEN" => state.main_timeline.fullscreen_mode = value,
        "lite_phys" => {
            let _ = crate::page::settings::choose_lite_phys(state, world, flag);
        }
        "framerate" => crate::page::settings::choose_framerate(page, value),
        "UNLIMITED_SCREEN_REFRESH_RATE" => {
            crate::page::settings::choose_unlimited_screen_refresh_rate(state, flag);
        }
        "RENDER_RESOLUTION" => state.render_resolution.0 = value,
        "SPRITE_DETAILS" => state.main_timeline.sprite_details = value,
        "BEEP_ON_DEATH" => state.main_timeline.beep_on_death = flag,
        "BEEP_ON_LOW_HEALTH" => state.main_timeline.beep_on_low_health = flag,
        "HIT_SOUNDS" => state.main_timeline.hit_sounds = value,
        "auto_pick_new_weps" => state.auto_pick_new_weps = flag,
        "soft_screen" => state.soft_screen = flag,
        "VIOLENCE" => state.violence = flag,
        "MOUSE_WHEEL" => state.main_timeline.mouse_wheel_enabled = flag,
        "OVERSCROLL" => state.main_timeline.overscroll = flag,
        "CONNECTION_SERVER_ID" => state.main_timeline.connection_server_id = value,
        "altcur" => {
            page.custom_cursor = flag;
            if page.lock_cursor > 0.0 && !flag {
                page.lock_cursor = 0.0;
                state.main_timeline.lock_cursor = 0.0;
            }
        }
        "QUICK_SAVE_ENABLED" => state.quick_save_enabled = value,
        "LOCK_CURSOR" => {
            page.lock_cursor = value;
            state.main_timeline.lock_cursor = value;
            if value > 0.0 && !page.custom_cursor {
                page.custom_cursor = true;
            }
        }
        "TOOLTIPS" => state.tooltips = flag,
        "HINTS" => state.hints = flag,
        "psychoblood_mode" => state.hurt_feedback.psychoblood_mode = value,
        "display_chat" => state.chat.display_chat = value,
        "censoreship" => state.main_timeline.censorship = flag,
        "ENTER_KEY_ACTION" => state.chat_input.enter_key_action = value,
        "T_KEY_ACTION" => state.chat_input.t_key_action = value,
        "Q_KEY_ACTION" => state.q_key_action = value,
        _ => {}
    }
    let _ = events;
}

/// Apply campaign & menu defaults for a fresh save when starting in the
/// menu flow (`$200` credits, default hero 1 and hero 2 inventories, and
/// saved menu audio volumes).
pub fn apply_menu_save_defaults(state: &mut State, save: &crate::page::settings::SaveData) {
    if state.campaign.inventory_a.is_empty() {
        for model in ["gun_pistol", "gun_rifle", "gun_shotgun"] {
            crate::campaign::add_item_to_hero1(
                &mut state.campaign,
                model,
                ScriptValue::Number(0.0),
            );
        }
    }
    if state.campaign.inventory_b.is_empty() {
        crate::campaign::add_item_to_hero2(
            &mut state.campaign,
            "gun_real_shotgun",
            ScriptValue::Number(0.0),
        );
    }
    state.campaign.cmpg_money = save.get("money").map_or(
        DEFAULT_CAMPAIGN_MONEY,
        crate::page::settings::SaveValue::to_number,
    );
    state.campaign.levels_passed = save
        .get("lvls_passed")
        .map_or(0.0, crate::page::settings::SaveValue::to_number);
    state.campaign.level_pointer = save
        .get("LEVEL_POINTER")
        .map_or(0.0, crate::page::settings::SaveValue::to_number);
    state.sound_mix.fx_volume = save.get("fx_vol").map_or(
        DEFAULT_MENU_VOLUME,
        crate::page::settings::SaveValue::to_number,
    );
    state.sound_mix.music_volume = save.get("music_vol").map_or(
        DEFAULT_MENU_VOLUME,
        crate::page::settings::SaveValue::to_number,
    );
    state.sound_mix.custom_music_volume = save.get("CUSTOM_MUSIC_VOLUME").map_or(
        DEFAULT_MENU_VOLUME,
        crate::page::settings::SaveValue::to_number,
    );
    state.main_timeline.menu_hue = save
        .get("menu_hue")
        .map_or(0.0, crate::page::settings::SaveValue::to_number);
    if let Some(crate::page::settings::SaveValue::Text(nick)) = save.get("cmpg_nick") {
        state.main_timeline.load_input.nickname.clone_from(nick);
    }
}

/// Default starting credits on a fresh campaign save.
const DEFAULT_CAMPAIGN_MONEY: f64 = 200.0;

/// Default saved audio volume level (`0.2`).
const DEFAULT_MENU_VOLUME: f64 = 0.2;
