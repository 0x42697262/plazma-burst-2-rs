//! The second pass's `inf` element: a map setting named by its `mark`,
//! with its value in `forteam`, and the starting guns of the heroes.
#![expect(
    clippy::collapsible_if,
    clippy::if_not_else,
    reason = "Keep the original's nested tests as written"
)]
use crate::atom::{World, slot};
use crate::contact::{Events, State, js_max, js_min};
use crate::level_variables::VariableValue;
use crate::map_load::attributes::Attributes;
use crate::map_load::events::MapEvent;
use crate::map_load::gun::{GunParams, make_gun_by_class};
use crate::map_load::level::{ClipRef, Level, MapText};
use crate::map_load::stop_address;
use crate::map_load::{LoadError, LoadInput};
use crate::number_text::number_to_string;
use crate::respawn::Respawn;
use crate::script_text::utf16_length;
use crate::script_value::ScriptValue;
use crate::site::Site;
use crate::weapon::changed_gun;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::{js_pow, parse_int_of_number};

/// An item of a hero's inventory, `inventoryA[i]` or `inventoryB[i]`
/// (loaded from the save).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InventoryItem {
    /// `mdl`: the gun's model.
    pub mdl: MapText,
    /// `upg`: the gun's upgrade.
    pub upg: ScriptValue,
}

/// The loader's locals `water` and `acid_color`: the color texts of
/// water and acid a `watercolor` or `acidcolor` setting gives, read
/// when the water is drawn.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MapColors {
    /// `water`: the water's color.
    pub water: String,
    /// `acid_color`: the acid's color.
    pub acid: String,
}

/// `no_model`: the model `-1`, which `hero2_guns_nonades` leaves out and
/// `hero2_guns_nades` keeps; it is compared loosely with the model text.
const NO_MODEL: f64 = -1.0;

/// The largest value `number_limited` returns.
const LIMIT: f64 = 1_000_000_000.0;

/// The base of the power `number_limited` returns for a text that is
/// not a number's own text.
const DECIMAL_BASE: f64 = 10.0;

/// The divisor of `gamescale`, a percentage.
const PERCENT: f64 = 100.0;

/// The bounds of `game_scale`.
const GAME_SCALE_BOUNDS: (f64, f64) = (0.01, 15.0);

/// `multiplayer.team_mode`, the game mode in which a hero's gun keeps
/// its team in multiplayer.
const GAME_MODE_TWO: f64 = 2.0;

/// The separators of `dm_slots_on_spawn`: spaces are removed, commas
/// split.
const SLOT_SEPARATORS: (&str, &str) = (" ", ",");

/// An `inf` element, after the stop address 4003 and its
/// `mark`.
///
/// # Errors
/// [`LoadError::Thrown`] where the original throws: a `mark` whose
/// setting reads a method of an `undefined` value, or a character that
/// does not exist; as [`make_gun_by_class`] for a hero's gun.
pub(crate) fn add_info(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    attributes: &Attributes,
    colors: &mut MapColors,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    stop_address::set(&mut level.stop_address, 4003.0);
    let mark = attributes.get("mark");
    stop_address::append_attribute(&mut level.stop_address, ";mrk=", &mark, Site::AddInfo1)?;
    let value = attributes.get("forteam");
    if mark.is("watercolor") {
        colors.water = concatenated(&value, Site::AddInfo2)?;
    }
    if mark.is("acidcolor") {
        colors.acid = concatenated(&value, Site::AddInfo3)?;
    }
    if mark.is("watertitle") {
        state.tooltip.water_name = Some(concatenated(&value, Site::AddInfo4)?);
    }
    if mark.is("acidtitle") {
        state.tooltip.acid_name = Some(concatenated(&value, Site::AddInfo5)?);
    }
    if mark.is("sky") {
        level.sky_frame = sky_frame(value.parse_int());
        events.push(MapEvent::SkyFrame(value.parse_int()));
    }
    if mark.is("shadowmap_size") {
        level.step_size = value.parse_int();
    }
    if mark.is("gravity") {
        state.gravity = value.parse_float();
    }
    apply_modes(state, world, (&mark, &value), events)?;
    apply_counts(&mut state.respawn, level, (&mark, &value))?;
    apply_switches(state, level, &mark);
    if !state.mp_mode {
        add_hero_guns(state, world, level, input, attributes, events)?;
    } else {
        if mark.is("dm_slots_on_spawn") {
            level.dm_slots_on_spawn = spawn_slots(&value)?;
        }
        if mark.is("dm_max_guns_on_spawn") {
            level.dm_max_guns_on_spawn = value.parse_int();
        }
    }
    Ok(())
}

/// The frame `sky.gotoAndStop(frame)` leaves the sky at: the frame
/// within 1 and the sky's frame count (`MovieClip.gotoAndStop` with a
/// number).
pub(crate) fn sky_frame(frame: f64) -> f64 {
    js_max(1.0, js_min(sky_frames(), frame))
}

/// The sky clip's frame count: `AssembleFrameBasedMovieClip(sky,"sky")`
/// installs the frame logic of the part `sky` when it is loaded with
/// frames, which sets `totalFrames` to its frame count; otherwise the
/// clip keeps a new clip's 30.
fn sky_frames() -> f64 {
    crate::sprite_sheet::part_frames(SKY_PART).unwrap_or(crate::sprite_sheet::DEFAULT_TOTAL_FRAMES)
}

/// The sky's resource and part.
const SKY_PART: &str = "sky";

/// `"" + value`: the text, `"undefined"`, or a method's source, which
/// this crate does not hold.
fn concatenated(value: &MapText, line: Site) -> Result<String, LoadError> {
    match value {
        MapText::Text(text) => Ok(text.clone()),
        MapText::Undefined => Ok(String::from("undefined")),
        MapText::Method => Err(LoadError::Unrepresentable(line)),
    }
}

/// The settings `casual` to `gamescale`.
fn apply_modes(
    state: &mut State,
    world: &mut World,
    (mark, value): (&MapText, &MapText),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    if mark.is("casual") {
        state.casual_mode = true;
        events.push(MapEvent::CasualShown);
    }
    if mark.is("nobase") {
        state.sound_mix.no_wind = true;
    }
    if mark.is("game2") {
        state.plazma_game = false;
    }
    if mark.is("strict_casual") {
        state.casual_mode = true;
        state.strict_mode = true;
        events.push(MapEvent::CasualShown);
    }
    if mark.is("no_auto_revive") {
        state.auto_revive = false;
    }
    if mark.is("meat") {
        state.meat_mode = true;
    }
    if mark.is("nopsi") {
        state.no_psi = true;
        let mut index = 0.0;
        while index < state.playerstotal {
            let character = slot(index)
                .and_then(|at| world.mens.get(at))
                .ok_or(LoadError::Thrown(Site::ApplyModes1))?;
            if character.io {
                if !character.dead {
                    let mut called = Events(Vec::new());
                    changed_gun(state, world, &mut called, index)
                        .ok_or(LoadError::Unrepresentable(Site::ApplyModes2))?;
                    events.extend(called.0.into_iter().map(MapEvent::Simulation));
                }
            }
            index += 1.0;
        }
    }
    if mark.is("gamescale") {
        state.game_scale = game_scale(value);
    }
    Ok(())
}

/// `game_scale` of a `gamescale` setting, a percentage: 1 for a value
/// that is not a number, otherwise within [`GAME_SCALE_BOUNDS`].
fn game_scale(value: &MapText) -> f64 {
    let (lowest, highest) = GAME_SCALE_BOUNDS;
    let mut scale = value.parse_float() / PERCENT;
    if scale.is_nan() {
        scale = 1.0;
    }
    if scale < lowest {
        scale = lowest;
    }
    if scale > highest {
        scale = highest;
    }
    scale
}

/// The grenade counts a multiplayer match starts with, each added to the
/// count of its kind on the map.
///
/// # Errors
/// As [`number_limited`].
fn apply_counts(
    respawn: &mut Respawn,
    level: &mut Level,
    (mark, value): (&MapText, &MapText),
) -> Result<(), LoadError> {
    if mark.is("he_nades_count") {
        respawn.mp_start_grenades_count = js_max(0.0, number_limited(value)?);
        level.mxnds1 += respawn.mp_start_grenades_count;
    }
    if mark.is("port_nades_count") {
        respawn.mp_start_grenades_port_count = js_max(0.0, number_limited(value)?);
        level.mxnds2 += respawn.mp_start_grenades_port_count;
    }
    if mark.is("sh_nades_count") {
        respawn.mp_start_grenades_sh_count = js_max(0.0, number_limited(value)?);
        level.mxnds3 += respawn.mp_start_grenades_sh_count;
    }
    Ok(())
}

/// `number_limited(str)`: the number of the text, at most
/// [`LIMIT`]; a text that is not the number's own text gives the
/// largest number of as many digits as the text has characters.
///
/// # Errors
/// [`LoadError::Thrown`] where `str` is `undefined`, whose `length` the
/// original reads; [`LoadError::Unrepresentable`] for a method, whose
/// `length` this crate does not hold.
fn number_limited(value: &MapText) -> Result<f64, LoadError> {
    let number = value.parse_float();
    if number > LIMIT {
        return Ok(LIMIT);
    }
    let own_text = number_to_string(number);
    let is_own_text = value.is(&own_text);
    if !is_own_text {
        let length = match value {
            MapText::Text(text) => utf16_length(text),
            MapText::Undefined => return Err(LoadError::Thrown(Site::NumberLimited)),
            MapText::Method => return Err(LoadError::Unrepresentable(Site::NumberLimited)),
        };
        let length =
            u32::try_from(length).map_err(|_| LoadError::Unrepresentable(Site::NumberLimited))?;
        return Ok(js_pow(DECIMAL_BASE, f64::from(length)) - 1.0);
    }
    Ok(number)
}

/// The settings `snow` to `no_unstable_weapon_drop`.
fn apply_switches(state: &mut State, level: &mut Level, mark: &MapText) {
    if mark.is("snow") {
        level.force_snow = true;
    }
    if mark.is("level_errors") {
        level.enable_level_logic_errors = true;
    }
    if mark.is("var_sync") {
        level.allow_var_sync = true;
    }
    if mark.is("no_light_break") {
        state.allow_light_break = false;
    }
    if mark.is("naive_hit_confirmation") {
        state.naive_hit_confirmation = true;
    }
    if mark.is("no_quick_save") {
        level.quick_save = false;
    }
    if mark.is("no_dying_weapon_drop") {
        state.dying_weapon_drop = false;
    }
    if mark.is("no_unstable_weapon_drop") {
        state.unstable_weapon_drop = false;
    }
}

/// Which items of an inventory a hero setting makes guns of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ItemFilter {
    /// Every item.
    Every,
    /// Items whose model is not loosely `-1` ([`NO_MODEL`]).
    NotNoModel,
    /// Items whose model is loosely `-1`.
    NoModel,
}

/// In single player, `hero1_guns` makes a gun of every item of the first
/// hero's inventory at the element, `hero2_guns` of the second's, and
/// `hero2_guns_nonades` and `hero2_guns_nades` of the second's filtered
/// by model; the last gun made is `inventory_gun`.
///
/// # Errors
/// As [`make_gun_by_class`].
fn add_hero_guns(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    attributes: &Attributes,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let mark = attributes.get("mark");
    let lists = [
        ("hero1_guns", &input.inventory_a, ItemFilter::Every),
        ("hero2_guns", &input.inventory_b, ItemFilter::Every),
        (
            "hero2_guns_nonades",
            &input.inventory_b,
            ItemFilter::NotNoModel,
        ),
        ("hero2_guns_nades", &input.inventory_b, ItemFilter::NoModel),
    ];
    for (name, inventory, filter) in lists {
        if mark.is(name) {
            for item in inventory {
                let is_no_model = loosely_equals_number(&item.mdl, NO_MODEL);
                let is_made = match filter {
                    ItemFilter::Every => true,
                    ItemFilter::NotNoModel => !is_no_model,
                    ItemFilter::NoModel => is_no_model,
                };
                if is_made {
                    let params = hero_gun_params(state, attributes, item);
                    let made = make_gun_by_class(state, world, level, &item.mdl, &params, events)?;
                    level.inventory_gun = match made {
                        Some(at) => ClipRef::Gun(at),
                        None => ClipRef::Null,
                    };
                }
            }
        }
    }
    Ok(())
}

/// The object a hero's gun is made with: the element's place, the item's
/// upgrade, and the element's team, or -1 in a multiplayer match of a
/// game mode other than 2.
fn hero_gun_params(state: &State, attributes: &Attributes, item: &InventoryItem) -> GunParams {
    let is_teamless = state.mp_mode && state.game_mode != GAME_MODE_TWO;
    let command = if is_teamless {
        -1.0
    } else {
        attributes.int("forteam")
    };
    GunParams {
        position_horizontal: attributes.float("x"),
        position_vertical: attributes.float("y"),
        upg: ScriptValue::Number(script_parse_int(item.upg)),
        command: ScriptValue::Number(command),
        onshot: None,
        speed_multiplier: None,
        recoil_multiplier: None,
        knockback_multiplier: crate::level_variables::VariableValue::Undefined,
        projectile_scale: None,
        start: None,
    }
}

/// `parseInt(value)` of a value of the save: a number's own text read
/// back; `undefined`, `null` and booleans are NaN.
fn script_parse_int(value: ScriptValue) -> f64 {
    match value {
        ScriptValue::Number(number) => parse_int_of_number(number),
        ScriptValue::Undefined | ScriptValue::Null | ScriptValue::Boolean(_) => f64::NAN,
    }
}

/// `value == number` for a model: a text is read as a number; `undefined`
/// equals no number, and a method's source text reads as NaN.
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
fn loosely_equals_number(value: &MapText, number: f64) -> bool {
    match value {
        MapText::Text(text) => crate::script_value::string_to_number(text) == number,
        MapText::Undefined | MapText::Method => false,
    }
}

/// `value.split(" ").join("").split(",")`, each read with `parseInt`.
///
/// # Errors
/// [`LoadError::Thrown`] where the value has no `split`.
fn spawn_slots(value: &MapText) -> Result<Vec<VariableValue>, LoadError> {
    let MapText::Text(text) = value else {
        return Err(LoadError::Thrown(Site::SpawnSlots));
    };
    let (spaces, commas) = SLOT_SEPARATORS;
    let joined = text.split(spaces).collect::<Vec<_>>().concat();
    Ok(joined
        .split(commas)
        .map(|part| VariableValue::Number(crate::script_text::parse_int(part)))
        .collect())
}
