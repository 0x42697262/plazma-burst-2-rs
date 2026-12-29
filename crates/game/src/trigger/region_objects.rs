//! Actions that put an object where another is: a new barrel like
//! another at a region's middle, and a decoration on a vehicle.
use crate::atom::slot;
use crate::contact::Event;
use crate::level_variables::VariableValue;
use crate::map_load::LoadError;
use crate::number_text::number_to_string;
use crate::physics::math_abs;
use crate::script_text::parse_float;
use crate::site::Site;
use crate::trigger::target::TargetValue;
use crate::trigger::{Game, RunnerClip, Stop};
use alloc::vec::Vec;
use pb2_js_number::js_floor;

/// The barrel models, each a clip class.
const BARREL_MODELS: [&str; 3] = ["bar_orange", "bar_blue", "bar_red"];

/// `decors[index]`, which throws at `line` where it does not exist.
fn decor<'world>(
    game: &'world mut Game,
    index: f64,
    line: Site,
) -> Result<&'world mut crate::map_load::decor::DecorRecord, Stop> {
    slot(index)
        .and_then(|at| game.level.decors.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// `Number(v)`, the runner's `parseFloat`, of a number.
fn parse_number(number: f64) -> f64 {
    parse_float(&number_to_string(number))
}

/// A stop of the loader's barrel functions as the runner's.
fn loader_stop(error: LoadError, line: Site) -> Stop {
    match error {
        LoadError::Thrown(site) => Stop::Thrown(site),
        LoadError::Xml(_)
        | LoadError::Untranslated(_)
        | LoadError::Trigger(_, _)
        | LoadError::Unrepresentable(_) => Stop::Untranslated(line),
    }
}

/// Case 461: barrel A's model picks a new barrel clip of that model, added
/// to the stage, into the runner's `var` local `mc`; a model no class
/// names leaves `mc` as an earlier action left it, which only a barrel of
/// a match's new round can have. `mc` takes barrel A's model and the
/// middle of region B (`x+Number(w)/2`, `y+Number(h)/2`), at rest and
/// driven by nobody, and is made a barrel
/// ([`crate::map_load::barrel::create_barrel_from_clip`]): a clip an
/// earlier action made is the same object in two elements of `barrels`.
/// A and B are the values the runner read before the `switch`, not
/// converted: a barrel or region they do not name throws.
///
/// # Errors
/// [`Stop::Thrown`] where the original throws: barrel A does not exist,
/// `mc` holds no clip (`no_mouse` of `undefined` or `null`), region B
/// does not exist. [`Stop::Untranslated`] where `mc` holds a character or
/// a gun, which the barrels' list does not hold, or the clip's atoms
/// cannot be made.
pub(crate) fn copy_barrel_to_region(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    mc: &mut RunnerClip,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let model_of = |game: &Game| {
        first
            .slot()
            .and_then(|at| game.world.barrels.get(at))
            .map(|found| found.mdl.clone())
            .ok_or(Stop::Thrown(Site::CopyBarrelToRegion1))
    };
    for name in BARREL_MODELS {
        if model_of(game)? == name {
            let index = game.state.barrelstotal;
            let at = slot(index).ok_or(Stop::Untranslated(Site::CopyBarrelToRegion1))?;
            let mut made = Vec::from([crate::map_load::events::MapEvent::ClipMade(
                crate::map_load::level::ClipRef::Barrel(at),
            )]);
            let glass = crate::map_load::barrel::make_barrel_clip(game.state, index, &mut made)
                .map_err(|error| loader_stop(error, Site::CopyBarrelToRegion1));
            game.events.push(Event::LoadMap(made));
            let glass = glass?;
            let object = crate::map_load::barrel::make_new_clip(game.world, game.level, &glass)
                .map_err(|error| loader_stop(error, Site::CopyBarrelToRegion1))?;
            *mc = RunnerClip::Barrel(object);
        }
    }
    let clip = match *mc {
        RunnerClip::Barrel(clip) => clip,
        RunnerClip::Undefined | RunnerClip::Null => {
            return Err(Stop::Thrown(Site::CopyBarrelToRegion4));
        }
        RunnerClip::Character | RunnerClip::Gun => {
            return Err(Stop::Untranslated(Site::CopyBarrelToRegion4));
        }
    };
    let model = model_of(game)?;
    let missing = Stop::Untranslated(Site::CopyBarrelToRegion4);
    game.world.barrels.object_mut(clip).ok_or(missing)?.mdl = model;
    let place = crate::trigger::characters::region(game, second, Site::CopyBarrelToRegion2)?;
    let horizontal = place.position_horizontal + parse_number(place.width) / 2.0;
    game.world
        .barrels
        .object_mut(clip)
        .ok_or(missing)?
        .position_horizontal = horizontal;
    let place = crate::trigger::characters::region(game, second, Site::CopyBarrelToRegion2)?;
    let vertical = place.position_vertical + parse_number(place.height) / 2.0;
    game.world
        .barrels
        .object_mut(clip)
        .ok_or(missing)?
        .position_vertical = vertical;
    let record = game.level.barrels.object_mut(clip).ok_or(missing)?;
    record.tox = 0.0;
    record.toy = 0.0;
    game.world.barrels.object_mut(clip).ok_or(missing)?.master = NOBODY;
    crate::map_load::barrel::create_barrel_from_object(game.state, game.world, game.level, clip)
        .map_err(|error| loader_stop(error, Site::CopyBarrelToRegion3))
}

/// `master` of a barrel driven by nobody.
const NOBODY: f64 = -1.0;

/// The box's kind, whose clip turns a decoration in case 437.
const BOX_KIND: f64 = 3.0;

/// What case 437 adds to the box clip's rotation, in degrees.
const BOX_TURN: f64 = 90.0;

/// The capsule's kind, whose top cap turns a decoration in case 437.
const CAPSULE_KIND: f64 = 2.0;

/// What case 437 adds to the top cap's rotation, in degrees.
const CAPSULE_TURN: f64 = 180.0;

/// Case 437: decoration `to_int(A)` takes the place `x` and `y` of
/// vehicle `to_int(B)`, and its `scaleY` the sign of vehicle B's facing
/// `side` (`Math.abs`, negated where `side` is not above 0), B read as the
/// runner read it before the `switch`, not floored. Between them the
/// decoration turns as the vehicle's clip: kinds 0, 1, 4 and 7 to their
/// `carbody`'s rotation, the box (kind 3) to its clip's plus 90 degrees,
/// the capsule (kind 2) to its top cap's plus 180; other kinds leave it.
/// A vehicle or decoration that does not exist throws.
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
pub(crate) fn move_to_vehicle(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = js_floor(first.to_number());
    let vehicle_index = js_floor(second.to_number());
    let vehicle = slot(vehicle_index)
        .and_then(|at| game.world.vehicles.get(at))
        .cloned()
        .ok_or(Stop::Thrown(Site::MoveToVehicle1))?;
    decor(game, index, Site::MoveToVehicle1)?.position_horizontal = vehicle.position_horizontal;
    decor(game, index, Site::MoveToVehicle2)?.position_vertical = vehicle.position_vertical;
    let kind = vehicle.typ;
    let has_body = kind == 0.0 || kind == 1.0 || kind == 4.0 || kind == 7.0;
    if has_body {
        decor(game, index, Site::MoveToVehicle3)?.rotation =
            VariableValue::Number(vehicle.carbody_rotation);
    } else if kind == BOX_KIND {
        decor(game, index, Site::MoveToVehicle3)?.rotation =
            VariableValue::Number(vehicle.rotation + BOX_TURN);
    } else if kind == CAPSULE_KIND {
        decor(game, index, Site::MoveToVehicle3)?.rotation =
            VariableValue::Number(vehicle.cap_t_rotation + CAPSULE_TURN);
    }
    let side = second
        .slot()
        .and_then(|at| game.world.vehicles.get(at))
        .ok_or(Stop::Thrown(Site::MoveToVehicle4))?
        .side;
    let scale = decor(game, index, Site::MoveToVehicle4)?.scale_y.clone();
    let magnitude = math_abs(scale.to_number(&game.state.level_variables.arrays));
    let turned = if side > 0.0 {
        VariableValue::Number(magnitude)
    } else {
        VariableValue::Number(-magnitude)
    };
    decor(game, index, Site::MoveToVehicle4)?.scale_y = turned;
    Ok(())
}
