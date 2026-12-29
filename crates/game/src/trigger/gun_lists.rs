//! Actions that make guns with the gun constructor `make_gun_by_class`:
//! the guns a list of `model^upgrade^team` entries names, at a
//! character, and a copy of a gun at a region's middle. The global `mc3`
//! takes each gun made, or `null` for a model no class has.
use crate::atom::slot;
use crate::contact::{Event, Subject, ThirdClip};
use crate::level_variables::VariableValue;
use crate::map_load::LoadError;
use crate::map_load::gun::{GunParams, make_gun_by_class};
use crate::map_load::level::MapText;
use crate::number_text::number_to_string;
use crate::script_text::parse_float;
use crate::script_value::ScriptValue;
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue, read};
use crate::trigger::variables::{name_of, variable, variable_of};
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_floor;

/// The separator of the entries.
const ENTRY_SEPARATOR: &str = ";";

/// The separator of an entry's model, upgrade and team.
const PART_SEPARATOR: &str = "^";

/// `Math.floor(undefined)`: the builtin's `ToNumber` gives the canonical
/// NaN, which it keeps (target/custom-trigger90).
const FLOOR_OF_UNDEFINED: f64 = f64::NAN;

/// The gun the constructor made, as `mc3` holds it.
fn made_clip(made: Option<usize>) -> ThirdClip {
    made.map_or(ThirdClip::Null, |at| ThirdClip::Subject(Subject::Gun(at)))
}

/// A stop of the gun constructor as the runner's: a throw where it
/// throws, else where the translation ends.
fn constructor_stop(error: LoadError, line: Site) -> Stop {
    match error {
        LoadError::Thrown(site) => Stop::Thrown(site),
        LoadError::Xml(_)
        | LoadError::Untranslated(_)
        | LoadError::Trigger(_, _)
        | LoadError::Unrepresentable(_) => Stop::Untranslated(line),
    }
}

/// `make_gun_by_class(model,{x,y,upg,command})`, the gun going to `mc3`.
fn make_gun(
    game: &mut Game,
    model: &MapText,
    (place, upg, command): ((f64, f64), ScriptValue, ScriptValue),
    line: Site,
) -> Result<(), Stop> {
    let params = GunParams {
        position_horizontal: place.0,
        position_vertical: place.1,
        upg,
        command,
        onshot: None,
        speed_multiplier: None,
        recoil_multiplier: None,
        knockback_multiplier: crate::level_variables::VariableValue::Undefined,
        projectile_scale: None,
        start: None,
    };
    let mut made = Vec::new();
    let result = make_gun_by_class(
        game.state, game.world, game.level, model, &params, &mut made,
    );
    game.events.push(Event::LoadMap(made));
    let gun = result.map_err(|error| constructor_stop(error, line))?;
    game.state.mc3 = made_clip(gun);
    Ok(())
}

/// The place of character `index`, its `x` and `y`; a character that
/// does not exist throws at `line`.
fn character_place(game: &Game, index: f64, line: Site) -> Result<(f64, f64), Stop> {
    slot(index)
        .and_then(|at| game.world.mens.get(at))
        .map(|found| (found.position_horizontal, found.position_vertical))
        .ok_or(Stop::Thrown(line))
}

/// The entries of a list text, each split into its parts.
fn entries(text: &str) -> Vec<Vec<String>> {
    text.split(ENTRY_SEPARATOR)
        .map(|entry| entry.split(PART_SEPARATOR).map(String::from).collect())
        .collect()
}

/// Case 179: for each entry of the list variable A holds, a gun of its
/// model, upgrade and team (`parse_integer` of each) is made where
/// character `parse_integer(B)` stands. The list is read unless it is
/// strictly the empty text; a value that is no text has no `split` and
/// throws. A and B are read from the trigger again; the list, the place
/// and the loop index are locals of the case's function. An entry without
/// an upgrade or a team gives the constructor `undefined` there
/// (`parse_integer` keeps it), which the gun keeps.
pub(crate) fn make_guns_at(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::MakeGunsAt1)?;
    let name = name_of(&first, Site::MakeGunsAt1)?;
    let list = variable(game, &name, Site::MakeGunsAt1)?;
    let holder = read(game.level, action, Side::Second, Site::MakeGunsAt2)?.parse_integer();
    if list == VariableValue::Text(String::new()) {
        return Ok(());
    }
    let VariableValue::Text(text) = list else {
        return Err(Stop::Thrown(Site::MakeGunsAt3));
    };
    let parts_list = entries(&text);
    let place = holder
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .map(|found| (found.position_horizontal, found.position_vertical))
        .ok_or(Stop::Thrown(Site::MakeGunsAt4))?;
    for parts in parts_list {
        let part = |index: usize| match parts.get(index) {
            Some(text) => {
                ScriptValue::Number(TargetValue::Text(text.clone()).parse_integer().to_number())
            }
            None => ScriptValue::Undefined,
        };
        let model = parts
            .first()
            .map_or(MapText::Undefined, |text| MapText::Text(text.clone()));
        let (upgrade, command) = (part(1), part(2));
        make_gun(game, &model, (place, upgrade, command), Site::MakeGunsAt5)?;
    }
    Ok(())
}

/// Case 532: as case 179, with the list variable A holds (A the value the
/// runner read before the `switch`) and character `to_int` of variable B;
/// the list is read unless it loosely equals the empty text (0 and an
/// empty array do), and the upgrade and team are `to_int` of the parts,
/// NaN where one is missing. Its function's `var` locals hold the steps.
pub(crate) fn make_guns_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let list = variable_of(game, first, Site::MakeGunsByVariable1)?;
    let holder_value = variable_of(game, second, Site::MakeGunsByVariable1)?;
    let holder = js_floor(holder_value.to_number(&game.state.level_variables.arrays));
    let is_empty = match &list {
        VariableValue::Undefined => false,
        VariableValue::Number(number) => *number == 0.0,
        VariableValue::Text(text) => text.is_empty(),
        VariableValue::Array(_) | VariableValue::Object(_) | VariableValue::Inherited(_) => {
            list.to_text(&game.state.level_variables.arrays).is_empty()
        }
    };
    if is_empty {
        return Ok(());
    }
    let VariableValue::Text(text) = list else {
        return Err(Stop::Thrown(Site::MakeGunsByVariable2));
    };
    let parts_list = entries(&text);
    let place = character_place(game, holder, Site::MakeGunsByVariable3)?;
    for parts in parts_list {
        let number = |index: usize| {
            parts.get(index).map_or(FLOOR_OF_UNDEFINED, |text| {
                js_floor(crate::script_value::string_to_number(text))
            })
        };
        let model = parts
            .first()
            .map_or(MapText::Undefined, |text| MapText::Text(text.clone()));
        let (upgrade, command) = (number(1), number(2));
        make_gun(
            game,
            &model,
            (
                place,
                ScriptValue::Number(upgrade),
                ScriptValue::Number(command),
            ),
            Site::MakeGunsByVariable4,
        )?;
    }
    Ok(())
}

/// `Number(v)`, the runner's `parseFloat`, of a number.
fn parse_number(number: f64) -> f64 {
    parse_float(&number_to_string(number))
}

/// Case 494: a gun of the model of gun A is made at the middle of region
/// B (`Number((x+(x+w))/2)`, `Number((y+(y+h))/2)`), with `to_int` of the
/// gun's upgrade and team; the new gun goes to the runner's `var` local
/// `mc`, not to `mc3`. A and B are the values the runner read before the
/// `switch`, not converted: a gun or region they do not name throws. The
/// plain object a thrown grenade leaves has no `model` and no `command`,
/// `undefined`, and an `upg` only where case 377 added one: the gun is
/// made of `undefined` with an upgrade and command of NaN where they are
/// missing.
pub(crate) fn copy_gun_to_region(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let gun = first
        .slot()
        .and_then(|at| game.world.guns.get(at))
        .cloned()
        .ok_or(Stop::Thrown(Site::CopyGunToRegion1))?;
    let model = match gun.plain_object {
        Some(_) => MapText::Undefined,
        None => MapText::Text(gun.model.clone()),
    };
    let place = crate::trigger::characters::region(game, second, Site::CopyGunToRegion2)?;
    let horizontal =
        parse_number((place.position_horizontal + (place.position_horizontal + place.width)) / 2.0);
    let vertical =
        parse_number((place.position_vertical + (place.position_vertical + place.height)) / 2.0);
    let (upgrade, command) = match gun.plain_object {
        Some(plain) => (
            js_floor(plain.upg.unwrap_or(crate::script_value::UNDEFINED_NUMBER)),
            js_floor(crate::script_value::UNDEFINED_NUMBER),
        ),
        None => (
            js_floor(gun.clip.upg.to_number()),
            js_floor(gun.command.to_number()),
        ),
    };
    let params = GunParams {
        position_horizontal: horizontal,
        position_vertical: vertical,
        upg: ScriptValue::Number(upgrade),
        command: ScriptValue::Number(command),
        onshot: None,
        speed_multiplier: None,
        recoil_multiplier: None,
        knockback_multiplier: crate::level_variables::VariableValue::Undefined,
        projectile_scale: None,
        start: None,
    };
    let mut made = Vec::new();
    let result = make_gun_by_class(
        game.state, game.world, game.level, &model, &params, &mut made,
    );
    game.events.push(Event::LoadMap(made));
    let made = result.map_err(|error| constructor_stop(error, Site::CopyGunToRegion3))?;
    *mc = match made {
        Some(_) => crate::trigger::RunnerClip::Gun,
        None => crate::trigger::RunnerClip::Null,
    };
    Ok(())
}
