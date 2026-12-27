//! The tooltip of the cursor clip `myCursor`: while the cursor rests
//! within 10 pixels of where it stopped, the text global `str` is built
//! once for the water, vehicle, character or gun under it and shown in
//! the cursor's text field `txt`; moving the cursor further marks where
//! it stopped anew. The loops leave the frame's locals `i2` and `i` and
//! the global `ok` as they end, which later code reads.
use crate::atom::{ElementKey, World, element, slot};
use crate::contact::{State, StrValue};
use crate::frame::FrameLocals;
use crate::gun_name::gun_model_to_gun_name;
use crate::map_load::level::Level;
use crate::number_text::number_to_string;
use crate::physics::{dist2_d, math_abs};
use crate::script_value::read;
use alloc::string::String;
use pb2_js_number::js_floor;

/// Distance in pixels, summed over both axes, within which the cursor
/// counts as resting.
const REST_DISTANCE: f64 = 10.0;

/// Ticks per second of a water's damage, and the tenths its time to die
/// is rounded to.
const DAMAGE_TICKS: (f64, f64) = (30.0, 10.0);

/// Pixels from a vehicle, a character's body and a gun within which the
/// cursor names it.
const REACH: (f64, f64, f64) = (150.0, 50.0, 40.0);

/// Opacity above which a character or a gun is named.
const SHOWN_ALPHA: f64 = 0.5;

/// `-1`: a vehicle without a driver, a character in no vehicle, a
/// character hunting no one, a gun of no team.
const NONE: f64 = -1.0;

/// `empty`, the empty string.
const EMPTY: &str = "";

/// `red`, red text.
const RED: &str = "<font color='#FF0000'>";

/// `end_line`, the end of the acid's name.
const END_LINE: &str = "</font>\n";

/// `damage_per_second`.
const DAMAGE_PER_SECOND: &str = " damage per second\n";

/// `yellow`, yellow text.
const YELLOW: &str = "<font color='#FFFF00'>";

/// `seconds_to_die`.
const SECONDS_TO_DIE: &str = " seconds to die</font>\n";

/// `destroyed`.
const DESTROYED: &str = "Destroyed ";

/// `new_line`, a line break.
const NEW_LINE: &str = "\n";

/// `green`, green text.
const GREEN: &str = "<font color='#00FF00'>";

/// `dark_red`, dark red text.
const DARK_RED: &str = "<font color='#AA3333'>";

/// `you`.
const YOU: &str = "You";

/// `ally`.
const ALLY: &str = "Ally";

/// `enemy`.
const ENEMY: &str = "Enemy";

/// `end_font`, the end of a color.
const END_FONT: &str = "</font>";

/// `neutral`.
const NEUTRAL: &str = "Neutral";

/// `dead`.
const DEAD: &str = "Dead ";

/// `dying`.
const DYING: &str = "Dying ";

/// `inactive`.
const INACTIVE: &str = "Inactive ";

/// `player`.
const PLAYER: &str = " Player";

/// `no_upgrades`.
const NO_UPGRADES: &str = "<font color='#AAAAAA'>No upgrades</font>";

/// `upgrade_level`.
const UPGRADE_LEVEL: &str = "<font color='#AAAAAA'>Upgrade Level: ";

/// `slot`.
const SLOT: &str = "<font color='#FFFF00'>Slot: ";

/// `unknown_technology`.
const UNKNOWN_TECHNOLOGY: &str = "<font color='#FF0000'>Unknown technology</font>";

/// `undefined` as a concatenation writes it.
const UNDEFINED: &str = "undefined";

/// The tooltip's globals and the cursor's text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tooltip {
    /// Where the cursor stopped in the world, horizontal, `lastcurx`: 0
    /// where it is declared and at a level start.
    pub lastcurx: f64,
    /// Where the cursor stopped, vertical, `lastcury`.
    pub lastcury: f64,
    /// `rest_time`, set to 0 where the cursor moves and read nowhere: 0
    /// where it is declared.
    pub rest_time: f64,
    /// The text was built since the cursor stopped,
    /// `tooltip_updated`: `false` where it is declared.
    pub tooltip_updated: bool,
    /// `water_name`, the name of a harmless water: `undefined` where it
    /// is declared, set at a level start and by the map.
    pub water_name: Option<String>,
    /// `acid_name`, the name of a damaging water: `undefined` where it
    /// is declared, set at a level start and by the map.
    pub acid_name: Option<String>,
    /// `myCursor.txt.htmlText`, as its data field `_htmlText` holds it:
    /// `null` (`None`) until set.
    pub text: Option<String>,
}

/// `str+=part`: a `str` that is `undefined` reads `"undefined"`.
fn append(value: &mut Option<StrValue>, part: &str) {
    let mut text = value
        .as_ref()
        .map_or_else(|| String::from(UNDEFINED), StrValue::to_text);
    text.push_str(part);
    *value = Some(StrValue::Text(text));
}

/// `name` as a concatenation writes it: a record this crate does not hold
/// is the original's `undefined` property.
fn name_text(name: Option<&String>) -> &str {
    name.map_or(UNDEFINED, String::as_str)
}

/// A number of an array as arithmetic reads it: an element missing from
/// the array is `undefined`, which arithmetic turns into NaN.
fn arithmetic_element(list: &[f64], key: impl ElementKey) -> f64 {
    element(list, key).unwrap_or(crate::script_value::UNDEFINED_NUMBER)
}

/// Build the tooltip while the cursor rests, or mark where it stopped.
/// `None` where the original throws: a character or vehicle slot the
/// loops name is missing.
pub fn update_tooltip(
    state: &mut State,
    world: &World,
    level: &Level,
    locals: &mut FrameLocals,
) -> Option<()> {
    let is_shown = state.tooltips && !state.anonymous_mode;
    if !is_shown {
        return Some(());
    }
    let (cursor_horizontal, cursor_vertical) = state.cursor_position;
    let moved = math_abs(state.tooltip.lastcurx - cursor_horizontal - state.game_horizontal)
        + math_abs(state.tooltip.lastcury - cursor_vertical - state.game_vertical);
    if moved < REST_DISTANCE {
        if !state.tooltip.tooltip_updated {
            state.tooltip.tooltip_updated = true;
            state.str_value = Some(StrValue::Text(String::from(EMPTY)));
            state.ok = true;
            name_water(state, world, locals)?;
            name_vehicles(state, world, level, locals)?;
            name_characters(state, world, level, locals)?;
            if state.ok {
                name_guns(state, world, locals)?;
            }
            state.tooltip.text = state.str_value.as_ref().map(StrValue::to_text);
        }
    } else {
        state.tooltip.rest_time = 0.0;
        state.tooltip.lastcurx = cursor_horizontal + state.game_horizontal;
        state.tooltip.lastcury = cursor_vertical + state.game_vertical;
        state.tooltip.tooltip_updated = false;
    }
    Some(())
}

/// The water under the cursor: a damaging one tells its damage and the
/// time it takes to kill the local player.
fn name_water(state: &mut State, world: &World, locals: &mut FrameLocals) -> Option<()> {
    let mut shape = 0.0;
    locals.second_loop_index = Some(shape);
    while shape < state.watertotal {
        if under_cursor_water(state, world, shape) {
            let damage = arithmetic_element(&world.water.wadamage, shape);
            if damage > 0.0 {
                let (ticks, tenths) = DAMAGE_TICKS;
                let mut text = String::from(RED);
                text.push_str(name_text(state.tooltip.acid_name.as_ref()));
                text.push_str(END_LINE);
                state.str_value = Some(StrValue::Text(text));
                let mut part = number_to_string(damage * ticks);
                part.push_str(DAMAGE_PER_SECOND);
                append(&mut state.str_value, &part);
                let hmax = world.mens.get(slot(state.mp_myid)?)?.hmax;
                let seconds = js_floor(hmax / damage / ticks * tenths) / tenths;
                let mut part = String::from(YELLOW);
                part.push_str(&number_to_string(seconds));
                part.push_str(SECONDS_TO_DIE);
                append(&mut state.str_value, &part);
            } else {
                state.str_value = state.tooltip.water_name.clone().map(StrValue::Text);
            }
        }
        shape += 1.0;
        locals.second_loop_index = Some(shape);
    }
    Some(())
}

/// The water's friction flag and its rectangle around the cursor, tested
/// in the original's nested order.
fn under_cursor_water(state: &State, world: &World, shape: f64) -> bool {
    let water = &world.water;
    let (cursor_horizontal, cursor_vertical) = state.cursor_position;
    let scale = state.game_scale;
    let left = arithmetic_element(&water.wax, shape);
    let top = arithmetic_element(&water.way, shape);
    read(&water.wa_friction, shape).is_truthy()
        && cursor_horizontal > left * scale + state.game_horizontal
        && cursor_horizontal
            < (left + arithmetic_element(&water.waw, shape)) * scale + state.game_horizontal
        && cursor_vertical > top * scale + state.game_vertical
        && cursor_vertical
            < (top + arithmetic_element(&water.wah, shape)) * scale + state.game_vertical
}

/// The color of a character or a vehicle's driver `character` as the
/// local player sees it.
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn side_color(state: &mut State, world: &World, character: f64) -> Option<()> {
    let team = world.mens.get(slot(character)?)?.team;
    let own_team = world.mens.get(slot(state.mp_myid)?)?.team;
    if team == own_team {
        if character == state.mp_myid {
            append(&mut state.str_value, GREEN);
        } else {
            append(&mut state.str_value, YELLOW);
        }
    } else if world.mens.get(slot(character)?)?.dead {
        append(&mut state.str_value, DARK_RED);
    } else {
        append(&mut state.str_value, RED);
    }
    Some(())
}

/// Whose side a character or a vehicle's driver `character` is on.
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn side_name(state: &mut State, world: &World, character: f64) -> Option<()> {
    let team = world.mens.get(slot(character)?)?.team;
    let own_team = world.mens.get(slot(state.mp_myid)?)?.team;
    if team == own_team {
        if character == state.mp_myid {
            append(&mut state.str_value, YOU);
        } else {
            append(&mut state.str_value, ALLY);
        }
    } else {
        append(&mut state.str_value, ENEMY);
    }
    Some(())
}

/// The named vehicles near the cursor, with their driver's side; a
/// working one stops the guns from being named.
fn name_vehicles(
    state: &mut State,
    world: &World,
    level: &Level,
    locals: &mut FrameLocals,
) -> Option<()> {
    let mut index = 0.0;
    locals.second_loop_index = Some(index);
    while index < state.vehiclestotal {
        let at = slot(index)?;
        let vehicle = world.vehicles.get(at)?;
        let nickname = level.vehicles.get(at).map(|record| &record.nickname);
        let is_named = name_text(nickname) != EMPTY;
        if is_named
            && dist2_d(
                vehicle.position_horizontal * state.game_scale + state.game_horizontal,
                vehicle.position_vertical * state.game_scale + state.game_vertical,
                state.cursor_position.0,
                state.cursor_position.1,
            ) < REACH.0
        {
            if vehicle.dead {
                state.str_value = Some(StrValue::Text(String::from(DESTROYED)));
            } else {
                state.str_value = Some(StrValue::Text(String::from(EMPTY)));
                state.ok = false;
            }
            let mut part = String::from(name_text(nickname));
            part.push_str(NEW_LINE);
            append(&mut state.str_value, &part);
            let driver = vehicle.master;
            locals.loop_index = Some(driver);
            if driver != NONE {
                side_color(state, world, driver)?;
                side_name(state, world, driver)?;
                append(&mut state.str_value, END_FONT);
            } else if !vehicle.dead {
                append(&mut state.str_value, NEUTRAL);
            }
        }
        index += 1.0;
        locals.second_loop_index = Some(index);
    }
    Some(())
}

/// The shown characters out of vehicles near the cursor, with their state
/// and side; a living one stops the guns from being named.
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn name_characters(
    state: &mut State,
    world: &World,
    level: &Level,
    locals: &mut FrameLocals,
) -> Option<()> {
    let mut index = 0.0;
    locals.loop_index = Some(index);
    while index < state.playerstotal {
        let character = world.mens.get(slot(index)?)?;
        if character.io
            && character.incar == NONE
            && character.alpha > SHOWN_ALPHA
            && dist2_d(
                arithmetic_element(&world.atoms.ax, character.b_body) * state.game_scale
                    + state.game_horizontal,
                arithmetic_element(&world.atoms.ay, character.b_body) * state.game_scale
                    + state.game_vertical,
                state.cursor_position.0,
                state.cursor_position.1,
            ) < REACH.1
        {
            let nickname = level
                .characters
                .get(slot(index)?)
                .map(|record| &record.nickname);
            let mut text = String::from(name_text(nickname));
            text.push_str(NEW_LINE);
            state.str_value = Some(StrValue::Text(text));
            side_color(state, world, index)?;
            describe_condition(state, world, index)?;
            side_name(state, world, index)?;
            let character = world.mens.get(slot(index)?)?;
            if character.isplayer && index != state.mp_myid {
                append(&mut state.str_value, PLAYER);
            }
            append(&mut state.str_value, END_FONT);
            if !character.dead {
                state.ok = false;
            }
        }
        index += 1.0;
        locals.loop_index = Some(index);
    }
    Some(())
}

/// Dead, dying, or an enemy bot that hunts no one.
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn describe_condition(state: &mut State, world: &World, index: f64) -> Option<()> {
    let character = world.mens.get(slot(index)?)?;
    if character.dead {
        append(&mut state.str_value, DEAD);
    } else if character.dying {
        append(&mut state.str_value, DYING);
    } else if character.hunt == NONE
        && character.team != world.mens.get(slot(state.mp_myid)?)?.team
        && !character.isplayer
    {
        append(&mut state.str_value, INACTIVE);
    }
    Some(())
}

/// The shown guns on the ground near the cursor: their name, upgrade
/// level and slot, or that the local player's team cannot use them. A
/// gun made with no upgrade (`undefined`, case 179) shows no upgrade
/// line.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn name_guns(state: &mut State, world: &World, locals: &mut FrameLocals) -> Option<()> {
    let mut index = 0.0;
    locals.loop_index = Some(index);
    while index < state.gunstotal {
        let gun = world.guns.get(slot(index)?)?;
        if gun.io
            && gun.clip.alpha > SHOWN_ALPHA
            && gun.clip.visible
            && !gun.forcars
            && dist2_d(
                gun.position_horizontal * state.game_scale + state.game_horizontal,
                gun.position_vertical * state.game_scale + state.game_vertical,
                state.cursor_position.0,
                state.cursor_position.1,
            ) < REACH.2
        {
            let mut text = String::from(gun_model_to_gun_name(&gun.model));
            text.push_str(NEW_LINE);
            state.str_value = Some(StrValue::Text(text));
            if !gun.clip.upg.is_loosely_null() {
                if gun.wep > 0.0 {
                    if gun.clip.upg.loosely_equals_number(0.0) {
                        append(&mut state.str_value, NO_UPGRADES);
                    } else {
                        let mut part = String::from(UPGRADE_LEVEL);
                        part.push_str(&gun.clip.upg.to_text());
                        part.push_str(END_FONT);
                        append(&mut state.str_value, &part);
                    }
                }
            }
            append(&mut state.str_value, NEW_LINE);
            if gun.wep > 0.0 {
                let is_usable = gun.command.loosely_equals_number(NONE)
                    || gun
                        .command
                        .loosely_equals_number(world.mens.get(slot(state.mp_myid)?)?.team);
                if is_usable {
                    let mut part = String::from(SLOT);
                    part.push_str(&number_to_string(gun.wep));
                    part.push_str(END_FONT);
                    append(&mut state.str_value, &part);
                } else {
                    append(&mut state.str_value, UNKNOWN_TECHNOLOGY);
                }
            }
        }
        index += 1.0;
        locals.loop_index = Some(index);
    }
    Some(())
}
