//! Actions that set a gun's properties: its bullets, spread, power,
//! reload and recoil multipliers, hand reach, attachment, shot trigger,
//! firing sound and projectile scale. A gun that does not exist throws
//! where its property is written.
use crate::contact::{Event, Subject};
use crate::firing_sound::FiringSound;
use crate::integration::Gun;
use crate::level_variables::{VariableValue, read_variable};
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, parse_number, read};
use crate::trigger::{Action, Game, Stop};

/// The bullets of a gun case 65 makes a plain one.
const PLAIN_BULLETS: f64 = 1.0;

/// The class of a gun case 65 makes a plain one.
const PLAIN_CLASS: f64 = 0.0;

/// Degrees in half a turn, which case 63 divides by.
const HALF_TURN_DEGREES: f64 = 180.0;

/// The sound name case 260 reads as no sound.
const NO_SOUND: &str = "null";

/// `guns[v]`. A key `undefined` names `guns.undefined`, the clip a
/// rebuild of a thrown grenade's plain object leaves there
/// ([`crate::atom::World::gun_at_undefined`]), whose properties are not
/// all kept: where it exists, that stops at `line`.
fn gun_mut<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: Site,
) -> Result<&'world mut Gun, Stop> {
    let names_undefined = match value {
        TargetValue::Undefined => true,
        TargetValue::Text(text) => text == UNDEFINED_KEY,
        TargetValue::Number(_) | TargetValue::Method => false,
    };
    if names_undefined && game.world.gun_at_undefined.is_some() {
        return Err(Stop::Untranslated(line));
    }
    value
        .slot()
        .and_then(|at| game.world.guns.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// The property key `undefined` and the text `"undefined"` give.
///
/// Original: ECMA-262 `ToPropertyKey(undefined)`
const UNDEFINED_KEY: &str = "undefined";

/// `level_variables[v]` ([`read_variable`]); a lookup through a
/// prototype that is not modeled stops at `line`.
fn variable(game: &Game, name: &TargetValue, line: Site) -> Result<VariableValue, Stop> {
    let key = name.to_text().ok_or(Stop::Untranslated(line))?;
    read_variable(&game.state.level_variables, &key).ok_or(Stop::Untranslated(line))
}

/// A target as the value a property takes: `undefined` or a number as
/// it is, a text as a text. A method, which no target is, stops at
/// `line`.
fn target_value(target: &TargetValue, line: Site) -> Result<VariableValue, Stop> {
    match target {
        TargetValue::Undefined => Ok(VariableValue::Undefined),
        TargetValue::Number(number) => Ok(VariableValue::Number(*number)),
        TargetValue::Text(text) => Ok(VariableValue::Text(text.clone())),
        TargetValue::Method => Err(Stop::Untranslated(line)),
    }
}

/// The number a numeric property of a gun takes from a variable; a gun
/// property cannot hold `undefined`, a text, an array or a plain object,
/// which stop at `line`.
fn held_number(value: &VariableValue, line: Site) -> Result<f64, Stop> {
    match value {
        VariableValue::Number(number) => Ok(*number),
        VariableValue::Undefined
        | VariableValue::Text(_)
        | VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(_) => Err(Stop::Untranslated(line)),
    }
}

/// Case 62: gun A fires B bullets a shot. `mcc` is a local of the case.
pub(crate) fn set_bullet_count(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetBulletCount1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetBulletCount2)?;
    gun_mut(game, &first, Site::SetBulletCount3)?;
    let count = second.to_held_number(Site::SetBulletCount3)?;
    gun_mut(game, &first, Site::SetBulletCount3)?.stat_count = count;
    Ok(())
}

/// Case 63: gun A's spread becomes B degrees, in radians.
pub(crate) fn set_spread(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetSpread1)?;
    let degrees = parse_number(game.level, action, Side::Second, Site::SetSpread2)?;
    gun_mut(game, &first, Site::SetSpread3)?.stat_averange =
        degrees / HALF_TURN_DEGREES * core::f64::consts::PI;
    Ok(())
}

/// Case 64: gun A's damage per bullet becomes B.
pub(crate) fn set_power(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetPower1)?;
    let power = parse_number(game.level, action, Side::Second, Site::SetPower2)?;
    gun_mut(game, &first, Site::SetPower3)?.stat_power = power;
    Ok(())
}

/// Case 65: gun A fires plain bullets of class 0. B is converted and not
/// read.
pub(crate) fn make_plain(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::MakePlain1)?;
    parse_number(game.level, action, Side::Second, Site::MakePlain2)?;
    let gun = gun_mut(game, &first, Site::MakePlain3)?;
    gun.stat_bullets = VariableValue::Number(PLAIN_BULLETS);
    gun.stat_class = PLAIN_CLASS;
    Ok(())
}

/// What one of cases 66, 67 and 68 gives a gun, and where.
#[derive(Debug, Clone, Copy)]
struct ShotKind {
    /// The case label.
    case: u32,
    /// `stat_bullets`, the projectile frame.
    bullets: f64,
    /// `stat_class`, the projectile class.
    class: f64,
    /// The lines that convert A and B and write the frame.
    lines: (Site, Site, Site),
}

/// What cases 66, 67 and 68 give: plasma (1, 2), grenades (8, 4) and the
/// last kind (10, 5).
const SHOT_KINDS: [ShotKind; 3] = [
    ShotKind {
        case: 66,
        bullets: 1.0,
        class: 2.0,
        lines: (Site::ShotKinds1, Site::ShotKinds2, Site::ShotKinds3),
    },
    ShotKind {
        case: 67,
        bullets: 8.0,
        class: 4.0,
        lines: (Site::ShotKinds4, Site::ShotKinds5, Site::ShotKinds6),
    },
    ShotKind {
        case: 68,
        bullets: 10.0,
        class: 5.0,
        lines: (Site::ShotKinds7, Site::ShotKinds8, Site::ShotKinds9),
    },
];

/// Cases 66, 67 and 68: gun A fires the projectile frame `stat_bullets`
/// of the class `stat_class` the case gives ([`SHOT_KINDS`]), as cases 65
/// and 69 do. A and B are converted and written back, B not read again;
/// the gun is a `let` local; a gun that does not exist throws.
pub(crate) fn set_shot_kind(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let kind = SHOT_KINDS
        .iter()
        .find(|kind| kind.case == case)
        .copied()
        .ok_or(Stop::Untranslated(Site::SetShotKind))?;
    let (first_line, second_line, write_line) = kind.lines;
    let first = parse_integer(game.level, action, Side::First, first_line)?;
    parse_number(game.level, action, Side::Second, second_line)?;
    let gun = gun_mut(game, &first, write_line)?;
    gun.stat_bullets = VariableValue::Number(kind.bullets);
    gun.stat_class = kind.class;
    Ok(())
}

/// The projectile frame case 69 gives, a rocket.
const ROCKET_BULLETS: f64 = 7.0;

/// The class case 69 gives, rockets.
const ROCKET_CLASS: f64 = 1.0;

/// Case 69: gun A fires rockets of class 1. B is converted and not read;
/// the gun is a `let` local; a gun that does not exist throws.
pub(crate) fn make_rocket(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::MakeRocket1)?;
    parse_number(game.level, action, Side::Second, Site::MakeRocket2)?;
    let gun = gun_mut(game, &first, Site::MakeRocket3)?;
    gun.stat_bullets = VariableValue::Number(ROCKET_BULLETS);
    gun.stat_class = ROCKET_CLASS;
    Ok(())
}

/// `Math.floor(replace_with_variables(B))` of cases 355 and 377: B, the
/// runner's local, as text with each level variable written in, read by
/// `Number`.
fn floored_replaced(game: &Game, target: &TargetValue, line: Site) -> Result<f64, Stop> {
    let text = target.to_text().ok_or(Stop::Untranslated(line))?;
    let replaced =
        crate::level_variables::replace_with_variables(&game.state.level_variables, &text);
    Ok(pb2_js_number::js_floor(
        crate::script_value::string_to_number(&replaced),
    ))
}

/// Case 355: gun `Math.floor(A)`'s cursor `stat_cursor` becomes
/// `Math.floor` of the text B with the level's variables written in. The
/// gun goes into `mc`, the runner's `var` local, not the global; a gun
/// that does not exist leaves it `undefined`, which throws at the write.
/// The plain object a thrown grenade leaves takes the property as a new
/// one ([`crate::integration::PlainObject::stat_cursor`]).
pub(crate) fn set_gun_cursor(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    mc: &mut crate::trigger::RunnerClip,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(first.to_number());
    *mc = crate::trigger::RunnerClip::gun(game.world, crate::atom::slot(index));
    let at = crate::atom::slot(index).filter(|at| game.world.guns.get(*at).is_some());
    let cursor = floored_replaced(game, second, Site::SetGunCursor)?;
    let gun = at
        .and_then(|at| game.world.guns.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetGunCursor))?;
    match gun.plain_object.as_mut() {
        Some(plain) => plain.stat_cursor = Some(cursor),
        None => gun.clip.stat_cursor = cursor,
    }
    Ok(())
}

/// Case 377: gun `Math.floor(A)`'s upgrade `upg` becomes `Math.floor` of
/// the text B with the level's variables written in; a gun that does not
/// exist throws at the write. The plain object a thrown grenade leaves
/// takes the property as a new one
/// ([`crate::integration::PlainObject::upg`]).
pub(crate) fn set_gun_upgrade(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(first.to_number());
    let at = crate::atom::slot(index).filter(|at| game.world.guns.get(*at).is_some());
    let upgrade = floored_replaced(game, second, Site::SetGunUpgrade)?;
    let gun = at
        .and_then(|at| game.world.guns.get_mut(at))
        .ok_or(Stop::Thrown(Site::SetGunUpgrade))?;
    match gun.plain_object.as_mut() {
        Some(plain) => plain.upg = Some(upgrade),
        None => gun.clip.upg = crate::script_value::ScriptValue::Number(upgrade),
    }
    Ok(())
}

/// Case 237: gun A's largest spread `stat_averange_max` becomes
/// `parseFloat(B)`, the runner's `var` local `accuracy`; A is converted
/// and written back, B is not; a gun that does not exist throws.
pub(crate) fn set_largest_spread(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetLargestSpread1)?;
    let accuracy = read(game.level, action, Side::Second, Site::SetLargestSpread2)?.parse_float();
    gun_mut(game, &first, Site::SetLargestSpread3)?
        .clip
        .stat_averange_max = accuracy;
    Ok(())
}

/// Cases 444 and 486: gun A's projectiles live (444, `custom_life`) or
/// fly (486, `custom_speed`) `parseFloat` of variable B times as long or
/// fast. A and B are the values the runner read before the `switch`, A
/// not converted, so a text that is not an index names no gun and
/// throws; case 444 reaches the guns through `this`, the global object.
pub(crate) fn set_custom_flight(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    case: u32,
) -> Result<(), Stop> {
    let line = if case == CUSTOM_LIFE {
        Site::SetCustomFlight1
    } else {
        Site::SetCustomFlight2
    };
    let (first, second) = targets;
    let value = crate::trigger::variables::variable_of(game, second, line)?
        .parse_float(&game.state.level_variables.arrays);
    let gun = gun_mut(game, first, line)?;
    if case == CUSTOM_LIFE {
        gun.custom_life = value;
    } else {
        gun.custom_speed = value;
    }
    Ok(())
}

/// The case that sets `custom_life`; 486 sets `custom_speed`.
const CUSTOM_LIFE: u32 = 444;

/// Case 81: a shot of gun A calls trigger B.
pub(crate) fn set_shot_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetShotTrigger4)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetShotTrigger5)?;
    gun_mut(game, &first, Site::SetShotTrigger6)?;
    let target = second
        .to_use_target()
        .ok_or(Stop::Untranslated(Site::SetShotTrigger6))?;
    gun_mut(game, &first, Site::SetShotTrigger6)?.onshot = target;
    Ok(())
}

/// Case 170: gun A reloads B times as fast.
pub(crate) fn set_speed_multiplier(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetSpeedMultiplier1)?;
    let multiplier = parse_number(game.level, action, Side::Second, Site::SetSpeedMultiplier2)?;
    gun_mut(game, &first, Site::SetSpeedMultiplier3)?.speed_multiplier = multiplier;
    Ok(())
}

/// Cases 76 and 77: gun A becomes a gun for people (76) or for vehicles
/// (77), `forcars`; a gun that changes kind is first let go,
/// `picken_by=-1`, through its setter
/// ([`crate::gun_pickup::set_picken_by`]). A is converted and written
/// back; the gun is a `let` local; a gun that does not exist throws.
pub(crate) fn set_for_vehicles(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let is_for_vehicles = case == FOR_VEHICLES;
    let lines = if is_for_vehicles {
        (
            Site::SetForVehicles1,
            Site::SetForVehicles2,
            Site::SetForVehicles3,
            Site::SetForVehicles4,
        )
    } else {
        (
            Site::SetForVehicles5,
            Site::SetForVehicles6,
            Site::SetForVehicles7,
            Site::SetForVehicles8,
        )
    };
    let first = parse_integer(game.level, action, Side::First, lines.0)?;
    let forcars = gun_mut(game, &first, lines.1)?.forcars;
    if forcars != is_for_vehicles {
        let at = first.slot().ok_or(Stop::Thrown(lines.2))?;
        crate::gun_pickup::set_picken_by(
            game.state,
            game.world,
            game.events,
            at,
            crate::gun_pickup::NOBODY,
        )
        .ok_or(Stop::Untranslated(lines.2))?;
    }
    gun_mut(game, &first, lines.3)?.forcars = is_for_vehicles;
    Ok(())
}

/// The case that makes a gun one for vehicles; 76 makes it one for
/// people.
const FOR_VEHICLES: u32 = 77;

/// Case 238: gun A's added spread `stat_averange_add` becomes
/// `parseFloat(B)`, the runner's `var` local `accuracy`; A is converted
/// and written back, B is not; a gun that does not exist throws.
pub(crate) fn set_added_spread(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetAddedSpread1)?;
    let accuracy = read(game.level, action, Side::Second, Site::SetAddedSpread2)?.parse_float();
    gun_mut(game, &first, Site::SetAddedSpread3)?.stat_averange_add = accuracy;
    Ok(())
}

/// Case 171: gun A reloads as fast as variable B says.
/// `alpha_numerator` is a local of the runner; the gun goes to the
/// global `mcc` first.
pub(crate) fn set_speed_multiplier_from_variable(
    game: &mut Game,
    action: Action,
) -> Result<(), Stop> {
    let first = parse_integer(
        game.level,
        action,
        Side::First,
        Site::SetSpeedMultiplierFromVariable1,
    )?;
    let second = read(
        game.level,
        action,
        Side::Second,
        Site::SetSpeedMultiplierFromVariable2,
    )?;
    let value = variable(game, &second, Site::SetSpeedMultiplierFromVariable2)?;
    game.state.mcc = first
        .slot()
        .filter(|at| game.world.guns.get(*at).is_some())
        .map(Subject::Gun);
    gun_mut(game, &first, Site::SetSpeedMultiplierFromVariable3)?;
    let multiplier = held_number(&value, Site::SetSpeedMultiplierFromVariable3)?;
    gun_mut(game, &first, Site::SetSpeedMultiplierFromVariable3)?.speed_multiplier = multiplier;
    Ok(())
}

/// Case 172: gun A's recoil is multiplied by B.
pub(crate) fn set_recoil_multiplier(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetRecoilMultiplier1)?;
    let multiplier = parse_number(game.level, action, Side::Second, Site::SetRecoilMultiplier2)?;
    gun_mut(game, &first, Site::SetRecoilMultiplier3)?.recoil_multiplier = multiplier;
    Ok(())
}

/// Case 173: gun A's recoil is multiplied by variable B.
/// `alpha_numerator` and `mcc` are locals of the case.
pub(crate) fn set_recoil_multiplier_from_variable(
    game: &mut Game,
    action: Action,
) -> Result<(), Stop> {
    let first = parse_integer(
        game.level,
        action,
        Side::First,
        Site::SetRecoilMultiplierFromVariable1,
    )?;
    let second = read(
        game.level,
        action,
        Side::Second,
        Site::SetRecoilMultiplierFromVariable2,
    )?;
    let value = variable(game, &second, Site::SetRecoilMultiplierFromVariable2)?;
    gun_mut(game, &first, Site::SetRecoilMultiplierFromVariable3)?;
    let multiplier = held_number(&value, Site::SetRecoilMultiplierFromVariable3)?;
    gun_mut(game, &first, Site::SetRecoilMultiplierFromVariable3)?.recoil_multiplier = multiplier;
    Ok(())
}

/// Case 175: gun A's projectile becomes B as `parse_integer` leaves it,
/// a number or `undefined` where the map gives no B. The gun goes to the
/// global `mcc` first.
pub(crate) fn set_projectile(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetProjectile1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetProjectile2)?;
    game.state.mcc = first
        .slot()
        .filter(|at| game.world.guns.get(*at).is_some())
        .map(Subject::Gun);
    gun_mut(game, &first, Site::SetProjectile3)?;
    let bullets = target_value(&second, Site::SetProjectile3)?;
    gun_mut(game, &first, Site::SetProjectile3)?.stat_bullets = bullets;
    Ok(())
}

/// Case 303: gun A's front hand reaches `parseFloat(B)`. A is converted
/// and not written back.
pub(crate) fn set_front_reach(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetFrontReach)?.parse_integer();
    let reach = read(game.level, action, Side::Second, Site::SetFrontReach)?.parse_float();
    gun_mut(game, &first, Site::SetFrontReach)?.xpos1 = reach;
    Ok(())
}

/// Case 304: gun A's back hand reaches `parseFloat(B)`.
pub(crate) fn set_back_reach(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetBackReach)?.parse_integer();
    let reach = read(game.level, action, Side::Second, Site::SetBackReach)?.parse_float();
    gun_mut(game, &first, Site::SetBackReach)?.xpos2 = reach;
    Ok(())
}

/// Case 305: gun A hangs at attachment B. Neither target is written
/// back.
pub(crate) fn set_attachment(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetAttachment)?.parse_integer();
    gun_mut(game, &first, Site::SetAttachment)?;
    let second = read(game.level, action, Side::Second, Site::SetAttachment)?.parse_integer();
    let attachment = second.to_held_number(Site::SetAttachment)?;
    gun_mut(game, &first, Site::SetAttachment)?.clip.attachment = attachment;
    Ok(())
}

/// Case 260: gun A fires with no sound, `null`, where B is the text
/// `null`, else with a new source of the sound named B,
/// `DefineSoundSource(B)` ([`FiringSound::Defined`]), which its shot plays
/// ([`crate::integration::Gun::sou`]); the sound hears of it as
/// [`TriggerEvent::GunSound`]. A is converted and not written back.
pub(crate) fn set_sound(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, Site::SetSound1)?;
    let is_silent = matches!(&second, TargetValue::Text(text) if text == NO_SOUND);
    if is_silent {
        let first = read(game.level, action, Side::First, Site::SetSound2)?.parse_integer();
        gun_mut(game, &first, Site::SetSound2)?.sou = FiringSound::Null;
        game.events.push(Event::Trigger(TriggerEvent::GunSound(
            first.to_number(),
            None,
        )));
    } else {
        let first = read(game.level, action, Side::First, Site::SetSound3)?.parse_integer();
        gun_mut(game, &first, Site::SetSound3)?;
        let name = second
            .to_text()
            .ok_or(Stop::Untranslated(Site::SetSound3))?;
        gun_mut(game, &first, Site::SetSound3)?.sou = FiringSound::defined(name.clone());
        game.events.push(Event::Trigger(TriggerEvent::GunSound(
            first.to_number(),
            Some(name),
        )));
    }
    Ok(())
}

/// Case 301: gun A's projectiles are drawn `parseFloat(B)` times as
/// large. A is converted and not written back.
pub(crate) fn set_projectile_scale(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetProjectileScale)?.parse_integer();
    let scale = read(game.level, action, Side::Second, Site::SetProjectileScale)?.parse_float();
    gun_mut(game, &first, Site::SetProjectileScale)?.projectile_scale = scale;
    Ok(())
}

/// Case 302: gun A's projectiles are drawn `parseFloat` of variable B
/// times as large.
pub(crate) fn set_projectile_scale_from_variable(
    game: &mut Game,
    action: Action,
) -> Result<(), Stop> {
    let first = read(
        game.level,
        action,
        Side::First,
        Site::SetProjectileScaleFromVariable,
    )?
    .parse_integer();
    let name = read(
        game.level,
        action,
        Side::Second,
        Site::SetProjectileScaleFromVariable,
    )?;
    let scale = variable(game, &name, Site::SetProjectileScaleFromVariable)?
        .parse_float(&game.state.level_variables.arrays);
    gun_mut(game, &first, Site::SetProjectileScaleFromVariable)?.projectile_scale = scale;
    Ok(())
}

/// Case 130: gun A's power `stat_power` becomes `parseFloat` of variable
/// B, the runner's `var` local `power`; A is converted and written back
/// and the gun goes to the global `mcc` first; a gun that does not exist
/// throws.
pub(crate) fn set_power_from_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetPowerFromVariable1)?;
    let second = read(
        game.level,
        action,
        Side::Second,
        Site::SetPowerFromVariable2,
    )?;
    let power = variable(game, &second, Site::SetPowerFromVariable2)?
        .parse_float(&game.state.level_variables.arrays);
    game.state.mcc = first
        .slot()
        .filter(|at| game.world.guns.get(*at).is_some())
        .map(Subject::Gun);
    gun_mut(game, &first, Site::SetPowerFromVariable3)?.stat_power = power;
    Ok(())
}

/// `mcc=guns[A]` of cases 128, 129 and 219: `undefined` (`None`) for a
/// gun that does not exist.
fn take_gun(game: &mut Game, first: &TargetValue) {
    game.state.mcc = first
        .slot()
        .filter(|at| game.world.guns.get(*at).is_some())
        .map(Subject::Gun);
}

/// Case 128: gun A fires `parseFloat` of variable B bullets a shot
/// (`stat_count`), the block's `let` local `count`. A is converted and
/// written back, and the gun goes to the global `mcc` first; a gun that
/// does not exist throws at the write.
pub(crate) fn set_bullet_count_from_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(
        game.level,
        action,
        Side::First,
        Site::SetBulletCountFromVariable1,
    )?;
    let second = read(
        game.level,
        action,
        Side::Second,
        Site::SetBulletCountFromVariable2,
    )?;
    let count = variable(game, &second, Site::SetBulletCountFromVariable2)?
        .parse_float(&game.state.level_variables.arrays);
    take_gun(game, &first);
    gun_mut(game, &first, Site::SetBulletCountFromVariable3)?.stat_count = count;
    Ok(())
}

/// Case 129: gun A's spread `stat_averange` becomes `parseFloat` of
/// variable B, the runner's `var` local `accuracy`, in degrees, as
/// radians. A is converted and written back, and the gun goes to the
/// global `mcc` first; a gun that does not exist throws at the write.
pub(crate) fn set_spread_from_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(
        game.level,
        action,
        Side::First,
        Site::SetSpreadFromVariable1,
    )?;
    let second = read(
        game.level,
        action,
        Side::Second,
        Site::SetSpreadFromVariable2,
    )?;
    let accuracy = variable(game, &second, Site::SetSpreadFromVariable2)?
        .parse_float(&game.state.level_variables.arrays);
    take_gun(game, &first);
    gun_mut(game, &first, Site::SetSpreadFromVariable3)?.stat_averange =
        accuracy / HALF_TURN_DEGREES * core::f64::consts::PI;
    Ok(())
}

/// Case 219: gun A's knockback multiplier `knockback_multiplier` becomes
/// variable B as it is, the runner's `var` local `knockback`. A is
/// converted and written back, and the gun goes to the global `mcc`
/// first; a gun that does not exist throws at the write. A variable
/// that is no number is kept as it is.
pub(crate) fn set_knockback_from_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(
        game.level,
        action,
        Side::First,
        Site::SetKnockbackFromVariable1,
    )?;
    let second = read(
        game.level,
        action,
        Side::Second,
        Site::SetKnockbackFromVariable2,
    )?;
    let knockback = variable(game, &second, Site::SetKnockbackFromVariable2)?;
    take_gun(game, &first);
    gun_mut(game, &first, Site::SetKnockbackFromVariable3)?.knockback_multiplier = knockback;
    Ok(())
}

/// Case 239: gun A's spread decrease `stat_averange_substract` becomes
/// `parseFloat(B)`, the runner's `var` local `accuracy`; A is converted and
/// written back, B is not; `mcc` is a `let` local of the case; a gun that
/// does not exist throws.
pub(crate) fn set_spread_decrease(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetSpreadDecrease1)?;
    let accuracy = read(game.level, action, Side::Second, Site::SetSpreadDecrease2)?.parse_float();
    gun_mut(game, &first, Site::SetSpreadDecrease3)?
        .clip
        .stat_averange_substract = accuracy;
    Ok(())
}

/// Case 324: gun A runs trigger `parse_integer(B)` when it has reloaded
/// (`onreload`); both are converted and written back; a gun that does not
/// exist throws. A target that is no number, which the gun's trigger
/// cannot hold here, stops.
pub(crate) fn set_reload_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::SetReloadTrigger1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetReloadTrigger2)?;
    let trigger = match second {
        TargetValue::Number(number) => crate::region::UseTarget::Index(number),
        TargetValue::Undefined | TargetValue::Text(_) | TargetValue::Method => {
            gun_mut(game, &first, Site::SetReloadTrigger3)?;
            return Err(Stop::Untranslated(Site::SetReloadTrigger3));
        }
    };
    gun_mut(game, &first, Site::SetReloadTrigger3)?
        .clip
        .onreload = trigger;
    Ok(())
}

/// Case 336: variable A takes 1 where gun B's clip faces right
/// (`scaleY>0`), else -1. A is written back as it is, B converted and
/// written back; a gun that does not exist throws.
pub(crate) fn set_gun_side(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetGunSide1)?;
    crate::trigger::target::write(game.level, action, Side::First, first, Site::SetGunSide1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SetGunSide2)?;
    let scale = second
        .slot()
        .and_then(|at| game.world.guns.get(at))
        .ok_or(Stop::Thrown(Site::SetGunSide3))?
        .clip
        .scale_y
        .to_number(&game.state.level_variables.arrays);
    let side = if scale > 0.0 {
        FACING_RIGHT
    } else {
        FACING_LEFT
    };
    crate::trigger::variables::set_first(
        game,
        action,
        VariableValue::Number(side),
        Site::SetGunSide3,
    )
}

/// The values case 336 gives a gun facing right and left.
const FACING_RIGHT: f64 = 1.0;

/// The value case 336 gives a gun facing left.
const FACING_LEFT: f64 = -1.0;

/// The kind of the constraint between a gun's atoms that case 306 joins
/// again.
const GUN_LINK_KIND: f64 = 0.0;

/// Case 306: gun A's rear atom offset `len2` becomes `parseFloat(B)`, and
/// its constraint `ch_ch1` joins its atoms `b_p1` and `b_p2` again at
/// |`len1`−`len2`| with the stiffness of one not given, 1
/// ([`crate::reconnect::re_connect`]). A is converted at each of its six
/// reads and not written back. A gun that does not exist throws at 3971.
/// The plain object a thrown grenade leaves gets `len2` as a new
/// property, and having no constraint, atoms or `len1`, the constraint
/// arrays get their property `"undefined"`, at a rest length of
/// |`undefined`−`len2`|, NaN
/// ([`crate::reconnect::re_connect_undefined`]).
pub(crate) fn set_gun_length(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetGunLength1)?.parse_integer();
    let length = read(game.level, action, Side::Second, Site::SetGunLength1)?.parse_float();
    let gun = gun_mut(game, &first, Site::SetGunLength1)?;
    match gun.plain_object.as_mut() {
        Some(plain) => plain.len2 = Some(length),
        None => gun.len2 = length,
    }
    let gun = gun_mut(game, &first, Site::SetGunLength2)?;
    if let Some(plain) = gun.plain_object.as_ref() {
        let len1 = crate::script_value::UNDEFINED_NUMBER;
        let len2 = plain.len2.unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let rest = crate::physics::math_abs(len1 - len2);
        crate::reconnect::re_connect_undefined(
            game.world,
            GUN_LINK_KIND,
            rest,
            crate::constraint::NOT_GIVEN,
        );
        return Ok(());
    }
    let chain = gun.clip.ch_ch1;
    let grip = gun.b_p1.ok_or(Stop::Untranslated(Site::SetGunLength2))?;
    let muzzle = gun.b_p2.ok_or(Stop::Untranslated(Site::SetGunLength2))?;
    let rest = crate::physics::math_abs(gun.len1 - gun.len2);
    crate::reconnect::re_connect(
        game.world,
        chain,
        (grip, muzzle),
        GUN_LINK_KIND,
        rest,
        crate::constraint::NOT_GIVEN,
    )
    .ok_or(Stop::Untranslated(Site::SetGunLength2))
}

/// Cases 287 and 296: gun A becomes a gun of the class the model names,
/// `make_gun_by_class(model, guns[A], true)`
/// ([`crate::map_load::gun::rebuild_gun_by_class`]): case 287 takes the
/// model from target B itself, case 296 from the variable B names. A is
/// converted and not written back. A model that is not a string makes
/// nothing. A gun that does not exist throws inside, after the class's
/// clip was made, through the runner's `catch`; so does an index below
/// 0, which names no element either. The plain object a thrown grenade
/// leaves gets `picken_by` -1 and the new clip goes to `guns.undefined`
/// ([`crate::map_load::gun::Rebuilt::AtUndefined`]).
pub(crate) fn rebuild_gun(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let line = if case == REBUILD_BY_VARIABLE {
        Site::RebuildGun1
    } else {
        Site::RebuildGun2
    };
    let model = if case == REBUILD_BY_VARIABLE {
        model_text_of_variable(game, action, line)?
    } else {
        model_text_of_target(&read(game.level, action, Side::Second, line)?)
    };
    let first = read(game.level, action, Side::First, line)?.parse_integer();
    let gun = first.slot();
    let mut map_events = alloc::vec::Vec::new();
    let rebuilt = crate::map_load::gun::rebuild_gun_by_class(
        game.state,
        game.world,
        game.level,
        model.as_deref(),
        gun,
        &mut map_events,
    );
    game.events.push(Event::LoadMap(map_events));
    match rebuilt {
        Ok(_) => Ok(()),
        Err(crate::map_load::LoadError::Thrown(_)) => Err(Stop::Thrown(line)),
        Err(_) => Err(Stop::Untranslated(line)),
    }
}

/// The case that reads its model from a variable.
const REBUILD_BY_VARIABLE: u32 = 296;

/// The model a target gives where it is a string.
fn model_text_of_target(target: &TargetValue) -> Option<alloc::string::String> {
    match target {
        TargetValue::Text(text) => Some(text.clone()),
        TargetValue::Undefined | TargetValue::Number(_) | TargetValue::Method => None,
    }
}

/// The model the variable target B names holds where it is a string.
fn model_text_of_variable(
    game: &Game,
    action: Action,
    line: Site,
) -> Result<Option<alloc::string::String>, Stop> {
    let value = crate::trigger::variables::variable_at(game, action, Side::Second, line)?;
    Ok(match value {
        VariableValue::Text(text) => Some(text),
        VariableValue::Undefined
        | VariableValue::Number(_)
        | VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(_) => None,
    })
}

/// Which scale of a gun's clip cases 470 and 473 set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GunScale {
    /// Case 470: `scaleX`.
    Across,
    /// Case 473: `scaleY`.
    Down,
}

/// Cases 470 and 473: the clip of gun A takes variable B as it is for
/// its `scaleX` (470) or `scaleY` (473): a text stays a text, which the
/// tests of a scale read as a number. A and B are the values the runner
/// read before the `switch`, A not converted, so a text that is not an
/// index names no gun and throws.
pub(crate) fn set_gun_scale(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    scale: GunScale,
) -> Result<(), Stop> {
    let line = match scale {
        GunScale::Across => Site::SetGunScale1,
        GunScale::Down => Site::SetGunScale2,
    };
    let (first, second) = targets;
    gun_mut(game, first, line)?;
    let value = crate::trigger::variables::variable_of(game, second, line)?;
    let clip = &mut gun_mut(game, first, line)?.clip;
    match scale {
        GunScale::Across => clip.scale_x = value,
        GunScale::Down => clip.scale_y = value,
    }
    Ok(())
}

/// Which display value of a gun cases 471, 472 and 474 read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GunLook {
    /// Case 471: `rotation`.
    Rotation,
    /// Case 472: `scaleX`.
    ScaleAcross,
    /// Case 474: `scaleY`.
    ScaleDown,
}

/// Cases 471, 472 and 474: variable A takes the rotation, `scaleX` or
/// `scaleY` of gun B; A and B are the values the runner read before the
/// `switch`. The plain object a thrown grenade leaves has none of them
/// (`undefined`); a gun that does not exist throws.
pub(crate) fn read_gun_look(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    look: GunLook,
) -> Result<(), Stop> {
    let line = match look {
        GunLook::Rotation => Site::ReadGunLook1,
        GunLook::ScaleAcross => Site::ReadGunLook2,
        GunLook::ScaleDown => Site::ReadGunLook3,
    };
    let (first, second) = targets;
    let gun = gun_mut(game, second, line)?;
    let value = if gun.plain_object.is_some() {
        VariableValue::Undefined
    } else {
        match look {
            GunLook::Rotation => gun.rotation.0.clone(),
            GunLook::ScaleAcross => gun.clip.scale_x.clone(),
            GunLook::ScaleDown => gun.clip.scale_y.clone(),
        }
    };
    let name = crate::trigger::variables::name_of(first, line)?;
    crate::level_variables::write_variable(game.state, line, name, value);
    Ok(())
}

/// Case 509: variable A takes the length `len2` of gun `Math.floor(A)`;
/// A is the value the runner read before the `switch`. The plain object a
/// thrown grenade leaves has it only where case 306 gave it; a gun that
/// does not exist throws.
pub(crate) fn read_gun_length(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, _) = targets;
    let index = TargetValue::Number(pb2_js_number::js_floor(first.to_number()));
    let gun = gun_mut(game, &index, Site::ReadGunLength)?;
    let value = match gun.plain_object.as_ref() {
        Some(plain) => plain
            .len2
            .map_or(VariableValue::Undefined, VariableValue::Number),
        None => VariableValue::Number(gun.len2),
    };
    let name = crate::trigger::variables::name_of(first, Site::ReadGunLength)?;
    crate::level_variables::write_variable(game.state, Site::ReadGunLength, name, value);
    Ok(())
}

/// Case 410: where character `Math.floor(B)` holds a gun (`curwea` is not
/// -1), variable A takes that gun's `model` (`undefined` on the plain
/// object a thrown grenade leaves). A character or a held gun that does
/// not exist throws.
pub(crate) fn read_held_model(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(second.to_number());
    read_held_model_of(game, first, index, Site::ReadHeldModel)
}

/// Variable `name` takes the model of the gun character `index` holds,
/// where it holds one; a character or a held gun that does not exist
/// throws at `line`.
fn read_held_model_of(
    game: &mut Game,
    name: &TargetValue,
    index: f64,
    line: Site,
) -> Result<(), Stop> {
    let held = crate::atom::slot(index)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(line))?
        .curwea;
    if held != crate::gun_pickup::NOBODY {
        let gun = crate::atom::slot(held)
            .and_then(|at| game.world.guns.get(at))
            .ok_or(Stop::Thrown(line))?;
        let model = if gun.plain_object.is_some() {
            VariableValue::Undefined
        } else {
            VariableValue::Text(gun.model.clone())
        };
        let key = crate::trigger::variables::name_of(name, line)?;
        crate::level_variables::write_variable(game.state, line, key, model);
    }
    Ok(())
}

/// What cases 334 and 335 read of gun B.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GunReadiness {
    /// Case 334: `totalFrames` while it is ready, else
    /// `Math.max(0, floatframe-2)`, the reload frames left.
    Frames,
    /// Case 335: 1 while it is ready, else 0.
    Ready,
}

/// Cases 334 and 335: variable A takes how ready gun B is; A is written
/// back as it is, B converted (`parse_integer`) and written back. The
/// plain object a thrown grenade leaves is not ready and has no
/// `floatframe`; a gun that does not exist throws.
pub(crate) fn read_gun_readiness(
    game: &mut Game,
    action: Action,
    readiness: GunReadiness,
) -> Result<(), Stop> {
    let line = match readiness {
        GunReadiness::Frames => Site::ReadGunReadiness1,
        GunReadiness::Ready => Site::ReadGunReadiness2,
    };
    let first = read(game.level, action, Side::First, line)?;
    crate::trigger::target::write(game.level, action, Side::First, first.clone(), line)?;
    let second = parse_integer(game.level, action, Side::Second, line)?;
    let gun = gun_mut(game, &second, line)?;
    let is_ready = gun.plain_object.is_none() && gun.ready;
    let frame = if gun.plain_object.is_some() {
        crate::script_value::UNDEFINED_NUMBER
    } else {
        gun.floatframe
    };
    let value = readiness_value(readiness, is_ready, (gun.total_frames, frame));
    let name = crate::trigger::variables::name_of(&first, line)?;
    crate::level_variables::write_variable(game.state, line, name, VariableValue::Number(value));
    Ok(())
}

/// The number cases 334 and 335 store for a gun that is ready or not,
/// of its `totalFrames` and `floatframe`.
fn readiness_value(readiness: GunReadiness, is_ready: bool, (total, frame): (f64, f64)) -> f64 {
    match readiness {
        GunReadiness::Frames if is_ready => total,
        GunReadiness::Frames => crate::contact::js_max(0.0, frame - FRAMES_BEFORE_READY),
        GunReadiness::Ready if is_ready => 1.0,
        GunReadiness::Ready => 0.0,
    }
}

/// What case 334 takes from a gun's `floatframe`.
const FRAMES_BEFORE_READY: f64 = 2.0;

/// Case 176: gun A's projectile frame `stat_bullets` becomes variable B as
/// it is, the runner's `var` local `bullets`. A is converted and written
/// back, and the gun goes to the global `mcc` first; a gun that does not
/// exist throws at the write. A variable that is no number is kept as it
/// is.
pub(crate) fn set_projectile_from_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(
        game.level,
        action,
        Side::First,
        Site::SetProjectileFromVariable1,
    )?;
    let second = read(
        game.level,
        action,
        Side::Second,
        Site::SetProjectileFromVariable2,
    )?;
    let bullets = variable(game, &second, Site::SetProjectileFromVariable2)?;
    take_gun(game, &first);
    gun_mut(game, &first, Site::SetProjectileFromVariable3)?.stat_bullets = bullets;
    Ok(())
}

/// Case 555: the runner's local B becomes `Math.floor` of variable B;
/// where character `Math.floor(B)` holds a gun (`curwea` is not -1),
/// variable A takes that gun's `model`, as case 410 does.
pub(crate) fn read_held_model_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let value = crate::trigger::variables::variable_of(game, second, Site::ReadHeldModel2)?;
    let index = pb2_js_number::js_floor(value.to_number(&game.state.level_variables.arrays));
    read_held_model_of(game, first, index, Site::ReadHeldModel2)
}
