//! Actions that set a gun's properties: its bullets, spread, power,
//! reload and recoil multipliers, hand reach, attachment, shot trigger,
//! firing sound and projectile scale. A gun that does not exist throws
//! where its property is written.
use crate::contact::{Event, Subject};
use crate::integration::Gun;
use crate::level_variables::{VariableValue, read_variable};
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, parse_number, read};
use crate::trigger::{Action, Game, Stop};

/// The bullets of a gun case 65 makes a plain one.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1741–1741
const PLAIN_BULLETS: f64 = 1.0;

/// The class of a gun case 65 makes a plain one.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1742–1742
const PLAIN_CLASS: f64 = 0.0;

/// Degrees in half a turn, which case 63 divides by.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1720–1720
const HALF_TURN_DEGREES: f64 = 180.0;

/// The sound name case 260 reads as no sound.
///
/// Original: literal in `$oАTТ`, game/scripts/actions.js:3492–3492
const NO_SOUND: &str = "null";

/// `guns[v]`. A key `undefined` names `guns.undefined`, the clip a
/// rebuild of a thrown grenade's plain object leaves there
/// ([`crate::atom::World::gun_at_undefined`]), whose properties are not
/// all kept: where it exists, that stops at `line`.
fn gun_mut<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: u32,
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

/// `level_variables[v]`; a name inherited from `Object.prototype` stops
/// at `line`.
fn variable(game: &Game, name: &TargetValue, line: u32) -> Result<VariableValue, Stop> {
    let key = name.to_text().ok_or(Stop::Untranslated(line))?;
    read_variable(&game.state.level_variables, &key).ok_or(Stop::Untranslated(line))
}

/// The number a numeric property of a gun takes from a variable; a gun
/// property cannot hold `undefined`, a text or an array, which stop at
/// `line`.
fn held_number(value: &VariableValue, line: u32) -> Result<f64, Stop> {
    match value {
        VariableValue::Number(number) => Ok(*number),
        VariableValue::Undefined | VariableValue::Text(_) | VariableValue::Array(_) => {
            Err(Stop::Untranslated(line))
        }
    }
}

/// Case 62: gun A fires B bullets a shot. `mcc` is a local of the case.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1703–1712
pub(crate) fn set_bullet_count(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1705)?;
    let second = parse_integer(game.level, action, Side::Second, 1706)?;
    gun_mut(game, &first, 1710)?;
    let count = second.to_held_number(1710)?;
    gun_mut(game, &first, 1710)?.stat_count = count;
    Ok(())
}

/// Case 63: gun A's spread becomes B degrees, in radians.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1713–1722
pub(crate) fn set_spread(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1715)?;
    let degrees = parse_number(game.level, action, Side::Second, 1716)?;
    gun_mut(game, &first, 1720)?.stat_averange =
        degrees / HALF_TURN_DEGREES * core::f64::consts::PI;
    Ok(())
}

/// Case 64: gun A's damage per bullet becomes B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1723–1732
pub(crate) fn set_power(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1725)?;
    let power = parse_number(game.level, action, Side::Second, 1726)?;
    gun_mut(game, &first, 1730)?.stat_power = power;
    Ok(())
}

/// Case 65: gun A fires plain bullets of class 0. B is converted and not
/// read.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1733–1745
pub(crate) fn make_plain(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1735)?;
    parse_number(game.level, action, Side::Second, 1736)?;
    let gun = gun_mut(game, &first, 1741)?;
    gun.stat_bullets = PLAIN_BULLETS;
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
    lines: (u32, u32, u32),
}

/// What cases 66, 67 and 68 give: plasma (1, 2), grenades (8, 4) and the
/// last kind (10, 5).
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:1754–1755
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:1767–1768
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:1780–1781
const SHOT_KINDS: [ShotKind; 3] = [
    ShotKind {
        case: 66,
        bullets: 1.0,
        class: 2.0,
        lines: (1748, 1749, 1754),
    },
    ShotKind {
        case: 67,
        bullets: 8.0,
        class: 4.0,
        lines: (1761, 1762, 1767),
    },
    ShotKind {
        case: 68,
        bullets: 10.0,
        class: 5.0,
        lines: (1774, 1775, 1780),
    },
];

/// Cases 66, 67 and 68: gun A fires the projectile frame `stat_bullets`
/// of the class `stat_class` the case gives ([`SHOT_KINDS`]), as cases 65
/// and 69 do. A and B are converted and written back, B not read again;
/// the gun is a `let` local; a gun that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1746–1784
pub(crate) fn set_shot_kind(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let kind = SHOT_KINDS
        .iter()
        .find(|kind| kind.case == case)
        .copied()
        .ok_or(Stop::Untranslated(1746))?;
    let (first_line, second_line, write_line) = kind.lines;
    let first = parse_integer(game.level, action, Side::First, first_line)?;
    parse_number(game.level, action, Side::Second, second_line)?;
    let gun = gun_mut(game, &first, write_line)?;
    gun.stat_bullets = kind.bullets;
    gun.stat_class = kind.class;
    Ok(())
}

/// The projectile frame case 69 gives, a rocket.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1793–1793
const ROCKET_BULLETS: f64 = 7.0;

/// The class case 69 gives, rockets.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1794–1794
const ROCKET_CLASS: f64 = 1.0;

/// Case 69: gun A fires rockets of class 1. B is converted and not read;
/// the gun is a `let` local; a gun that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1785–1797
pub(crate) fn make_rocket(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 1787)?;
    parse_number(game.level, action, Side::Second, 1788)?;
    let gun = gun_mut(game, &first, 1793)?;
    gun.stat_bullets = ROCKET_BULLETS;
    gun.stat_class = ROCKET_CLASS;
    Ok(())
}

/// `Math.floor(replace_with_variables(B))` of cases 355 and 377: B, the
/// runner's local, as text with each level variable written in, read by
/// `Number`.
fn floored_replaced(game: &Game, target: &TargetValue, line: u32) -> Result<f64, Stop> {
    let text = target.to_text().ok_or(Stop::Untranslated(line))?;
    let replaced =
        crate::level_variables::replace_with_variables(&game.state.level_variables, &text);
    Ok(pb2_js_number::js_floor(
        crate::script_value::string_to_number(&replaced),
    ))
}

/// Case 355: gun `Math.floor(A)`'s cursor `stat_cursor` becomes
/// `Math.floor` of the text B with the level's variables written in. The
/// gun goes into `mc`, the runner's `var` local (actions.js:2653), not
/// the global; a gun that does not exist leaves it `undefined`, which
/// throws at the write. The plain object a thrown grenade leaves takes
/// the property as a new one
/// ([`crate::integration::PlainObject::stat_cursor`]).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4411–4414
pub(crate) fn set_gun_cursor(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(first.to_number());
    let at = crate::atom::slot(index).filter(|at| game.world.guns.get(*at).is_some());
    let cursor = floored_replaced(game, second, 4413)?;
    let gun = at
        .and_then(|at| game.world.guns.get_mut(at))
        .ok_or(Stop::Thrown(4413))?;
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
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4562–4564
pub(crate) fn set_gun_upgrade(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(first.to_number());
    let at = crate::atom::slot(index).filter(|at| game.world.guns.get(*at).is_some());
    let upgrade = floored_replaced(game, second, 4563)?;
    let gun = at
        .and_then(|at| game.world.guns.get_mut(at))
        .ok_or(Stop::Thrown(4563))?;
    match gun.plain_object.as_mut() {
        Some(plain) => plain.upg = Some(upgrade),
        None => gun.clip.upg = upgrade,
    }
    Ok(())
}

/// Case 237: gun A's largest spread `stat_averange_max` becomes
/// `parseFloat(B)`, the runner's `var` local `accuracy`; A is converted
/// and written back, B is not; a gun that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3297–3306
pub(crate) fn set_largest_spread(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 3299)?;
    let accuracy = read(game.level, action, Side::Second, 3300)?.parse_float();
    gun_mut(game, &first, 3304)?.clip.stat_averange_max = accuracy;
    Ok(())
}

/// Cases 444 and 486: gun A's projectiles live (444, `custom_life`) or
/// fly (486, `custom_speed`) `parseFloat` of variable B times as long or
/// fast. A and B are the values the runner read before the `switch`, A
/// not converted, so a text that is not an index names no gun and
/// throws; case 444 reaches the guns through `this`, the global object.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4979–4981 and 5340–5342
pub(crate) fn set_custom_flight(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    case: u32,
) -> Result<(), Stop> {
    let line = if case == CUSTOM_LIFE {
        4980
    } else {
        5341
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
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:4979–4979
const CUSTOM_LIFE: u32 = 444;

/// Case 81: a shot of gun A calls trigger B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2071–2076
pub(crate) fn set_shot_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2072)?;
    let second = parse_integer(game.level, action, Side::Second, 2073)?;
    gun_mut(game, &first, 2075)?;
    let target = second.to_use_target().ok_or(Stop::Untranslated(2075))?;
    gun_mut(game, &first, 2075)?.onshot = target;
    Ok(())
}

/// Case 170: gun A reloads B times as fast.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2777–2786
pub(crate) fn set_speed_multiplier(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2779)?;
    let multiplier = parse_number(game.level, action, Side::Second, 2780)?;
    gun_mut(game, &first, 2784)?.speed_multiplier = multiplier;
    Ok(())
}

/// Cases 76 and 77: gun A becomes a gun for people (76) or for vehicles
/// (77), `forcars`; a gun that changes kind is first let go,
/// `picken_by=-1`, through its setter
/// ([`crate::gun_pickup::set_picken_by`]). A is converted and written
/// back; the gun is a `let` local; a gun that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1988–2017
pub(crate) fn set_for_vehicles(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let is_for_vehicles = case == FOR_VEHICLES;
    let lines = if is_for_vehicles {
        (2005, 2010, 2012, 2015)
    } else {
        (1990, 1995, 1997, 2000)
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
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:2003–2003
const FOR_VEHICLES: u32 = 77;

/// Case 238: gun A's added spread `stat_averange_add` becomes
/// `parseFloat(B)`, the runner's `var` local `accuracy`; A is converted
/// and written back, B is not; a gun that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3307–3316
pub(crate) fn set_added_spread(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 3309)?;
    let accuracy = read(game.level, action, Side::Second, 3310)?.parse_float();
    gun_mut(game, &first, 3314)?.stat_averange_add = accuracy;
    Ok(())
}

/// Case 171: gun A reloads as fast as variable B says. `$HOoНМ` is a
/// local of the runner; the gun goes to the global `mcc` first.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2787–2794
pub(crate) fn set_speed_multiplier_from_variable(
    game: &mut Game,
    action: Action,
) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2788)?;
    let second = read(game.level, action, Side::Second, 2789)?;
    let value = variable(game, &second, 2789)?;
    game.state.mcc = first
        .slot()
        .filter(|at| game.world.guns.get(*at).is_some())
        .map(Subject::Gun);
    gun_mut(game, &first, 2793)?;
    let multiplier = held_number(&value, 2793)?;
    gun_mut(game, &first, 2793)?.speed_multiplier = multiplier;
    Ok(())
}

/// Case 172: gun A's recoil is multiplied by B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2795–2804
pub(crate) fn set_recoil_multiplier(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2797)?;
    let multiplier = parse_number(game.level, action, Side::Second, 2798)?;
    gun_mut(game, &first, 2802)?.recoil_multiplier = multiplier;
    Ok(())
}

/// Case 173: gun A's recoil is multiplied by variable B. `$HOoНМ` and
/// `mcc` are locals of the case.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2805–2814
pub(crate) fn set_recoil_multiplier_from_variable(
    game: &mut Game,
    action: Action,
) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2807)?;
    let second = read(game.level, action, Side::Second, 2808)?;
    let value = variable(game, &second, 2808)?;
    gun_mut(game, &first, 2812)?;
    let multiplier = held_number(&value, 2812)?;
    gun_mut(game, &first, 2812)?.recoil_multiplier = multiplier;
    Ok(())
}

/// Case 175: gun A's projectile becomes B. The gun goes to the global
/// `mcc` first.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2820–2826
pub(crate) fn set_projectile(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2821)?;
    let second = parse_integer(game.level, action, Side::Second, 2822)?;
    game.state.mcc = first
        .slot()
        .filter(|at| game.world.guns.get(*at).is_some())
        .map(Subject::Gun);
    gun_mut(game, &first, 2825)?;
    let bullets = second.to_held_number(2825)?;
    gun_mut(game, &first, 2825)?.stat_bullets = bullets;
    Ok(())
}

/// Case 303: gun A's front hand reaches `parseFloat(B)`. A is converted
/// and not written back.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3954–3958
pub(crate) fn set_front_reach(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 3956)?.parse_integer();
    let reach = read(game.level, action, Side::Second, 3956)?.parse_float();
    gun_mut(game, &first, 3956)?.xpos1 = reach;
    Ok(())
}

/// Case 304: gun A's back hand reaches `parseFloat(B)`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3959–3963
pub(crate) fn set_back_reach(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 3961)?.parse_integer();
    let reach = read(game.level, action, Side::Second, 3961)?.parse_float();
    gun_mut(game, &first, 3961)?.xpos2 = reach;
    Ok(())
}

/// Case 305: gun A hangs at attachment B. Neither target is written
/// back.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3964–3968
pub(crate) fn set_attachment(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 3966)?.parse_integer();
    gun_mut(game, &first, 3966)?;
    let second = read(game.level, action, Side::Second, 3966)?.parse_integer();
    let attachment = second.to_held_number(3966)?;
    gun_mut(game, &first, 3966)?.clip.attachment = attachment;
    Ok(())
}

/// Case 260: gun A fires with no sound where B is the text `null`, else
/// with the sound named B, `DefineSoundSource(B)`. A is converted and not
/// written back. The simulation reads only whether the gun has a sound
/// ([`crate::integration::Gun::has_sound`]); the name goes to the sound
/// as [`TriggerEvent::GunSound`].
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3490–3507
pub(crate) fn set_sound(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = read(game.level, action, Side::Second, 3492)?;
    let is_silent = matches!(&second, TargetValue::Text(text) if text == NO_SOUND);
    if is_silent {
        let first = read(game.level, action, Side::First, 3494)?.parse_integer();
        gun_mut(game, &first, 3494)?.has_sound = false;
        game.events.push(Event::Trigger(TriggerEvent::GunSound(
            first.to_number(),
            None,
        )));
    } else {
        let first = read(game.level, action, Side::First, 3504)?.parse_integer();
        gun_mut(game, &first, 3504)?;
        let name = second.to_text().ok_or(Stop::Untranslated(3504))?;
        gun_mut(game, &first, 3504)?.has_sound = true;
        game.events.push(Event::Trigger(TriggerEvent::GunSound(
            first.to_number(),
            Some(name),
        )));
    }
    Ok(())
}

/// Case 301: gun A's projectiles are drawn `parseFloat(B)` times as
/// large. A is converted and not written back.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3944–3948
pub(crate) fn set_projectile_scale(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 3946)?.parse_integer();
    let scale = read(game.level, action, Side::Second, 3946)?.parse_float();
    gun_mut(game, &first, 3946)?.projectile_scale = scale;
    Ok(())
}

/// Case 302: gun A's projectiles are drawn `parseFloat` of variable B
/// times as large.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3949–3953
pub(crate) fn set_projectile_scale_from_variable(
    game: &mut Game,
    action: Action,
) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 3951)?.parse_integer();
    let name = read(game.level, action, Side::Second, 3951)?;
    let scale = variable(game, &name, 3951)?.parse_float(&game.state.level_variables.arrays);
    gun_mut(game, &first, 3951)?.projectile_scale = scale;
    Ok(())
}

/// Case 130: gun A's power `stat_power` becomes `parseFloat` of variable
/// B, the runner's `var` local `$МecHM`; A is converted and written back
/// and the gun goes to the global `mcc` first; a gun that does not exist
/// throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2472–2480
pub(crate) fn set_power_from_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2473)?;
    let second = read(game.level, action, Side::Second, 2474)?;
    let power = variable(game, &second, 2474)?.parse_float(&game.state.level_variables.arrays);
    game.state.mcc = first
        .slot()
        .filter(|at| game.world.guns.get(*at).is_some())
        .map(Subject::Gun);
    gun_mut(game, &first, 2478)?.stat_power = power;
    Ok(())
}

/// Case 239: gun A's spread decrease `stat_averange_substract` becomes
/// `parseFloat(B)`, the runner's `var` local `accuracy`; A is converted and
/// written back, B is not; `$Т0TpA` is a `let` local of the case; a gun
/// that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3317–3326
pub(crate) fn set_spread_decrease(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 3319)?;
    let accuracy = read(game.level, action, Side::Second, 3320)?.parse_float();
    gun_mut(game, &first, 3324)?.clip.stat_averange_substract = accuracy;
    Ok(())
}

/// Case 324: gun A runs trigger `$eАеА0(B)` when it has reloaded
/// (`onreload`); both are converted and written back; a gun that does not
/// exist throws. A target that is no number, which the gun's trigger
/// cannot hold here, stops.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4160–4165
pub(crate) fn set_reload_trigger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 4161)?;
    let second = parse_integer(game.level, action, Side::Second, 4162)?;
    let trigger = match second {
        TargetValue::Number(number) => crate::region::UseTarget::Index(number),
        TargetValue::Undefined | TargetValue::Text(_) | TargetValue::Method => {
            gun_mut(game, &first, 4164)?;
            return Err(Stop::Untranslated(4164));
        }
    };
    gun_mut(game, &first, 4164)?.clip.onreload = trigger;
    Ok(())
}

/// Case 336: variable A takes 1 where gun B's clip faces right
/// (`scaleY>0`), else -1. A is written back as it is, B converted and
/// written back; a gun that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4257–4264
pub(crate) fn set_gun_side(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 4259)?;
    crate::trigger::target::write(game.level, action, Side::First, first, 4259)?;
    let second = parse_integer(game.level, action, Side::Second, 4260)?;
    let scale = second
        .slot()
        .and_then(|at| game.world.guns.get(at))
        .ok_or(Stop::Thrown(4262))?
        .clip
        .scale_y
        .to_number(&game.state.level_variables.arrays);
    let side = if scale > 0.0 {
        FACING_RIGHT
    } else {
        FACING_LEFT
    };
    crate::trigger::variables::set_first(game, action, VariableValue::Number(side), 4262)
}

/// The values case 336 gives a gun facing right and left.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:4262–4262
const FACING_RIGHT: f64 = 1.0;

/// The value case 336 gives a gun facing left.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:4262–4262
const FACING_LEFT: f64 = -1.0;

/// The kind of the constraint between a gun's atoms that case 306 joins
/// again.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:3973–3973
const GUN_LINK_KIND: f64 = 0.0;

/// Case 306: gun A's rear atom offset `len2` becomes `parseFloat(B)`, and
/// its constraint `ch_ch1` joins its atoms `b_p1` and `b_p2` again at
/// |`len1`−`len2`| with the stiffness of one not given, 1
/// ([`crate::reconnect::re_connect`]). A is converted at each of its six
/// reads and not written back. A gun that does not exist throws at 3971.
/// The plain object a thrown grenade leaves (frame2.js:41400–41401) gets
/// `len2` as a new property, and having no constraint, atoms or `len1`,
/// the constraint arrays get their property `"undefined"`, at a rest
/// length of |`undefined`−`len2`|, NaN
/// ([`crate::reconnect::re_connect_undefined`]).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3969–3975
pub(crate) fn set_gun_length(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 3971)?.parse_integer();
    let length = read(game.level, action, Side::Second, 3971)?.parse_float();
    let gun = gun_mut(game, &first, 3971)?;
    match gun.plain_object.as_mut() {
        Some(plain) => plain.len2 = Some(length),
        None => gun.len2 = length,
    }
    let gun = gun_mut(game, &first, 3973)?;
    if let Some(plain) = gun.plain_object {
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
    let grip = gun.b_p1.ok_or(Stop::Untranslated(3973))?;
    let muzzle = gun.b_p2.ok_or(Stop::Untranslated(3973))?;
    let rest = crate::physics::math_abs(gun.len1 - gun.len2);
    crate::reconnect::re_connect(
        game.world,
        chain,
        (grip, muzzle),
        GUN_LINK_KIND,
        rest,
        crate::constraint::NOT_GIVEN,
    )
    .ok_or(Stop::Untranslated(3973))
}

/// Cases 287 and 296: gun A becomes a gun of the class the model names,
/// `make_gun_by_class(model, guns[A], true)`
/// ([`crate::map_load::gun::rebuild_gun_by_class`]): case 287 takes the
/// model from target B itself, case 296 from the variable B names. A is
/// converted and not written back. A model that is not a string makes
/// nothing. A gun that does not exist throws inside, after the class's
/// clip was made (frame2.js:8993), through the runner's `catch`; so does
/// an index below 0, which names no element either. The plain object a
/// thrown grenade leaves gets `picken_by` -1 and the new clip goes to
/// `guns.undefined` ([`crate::map_load::gun::Rebuilt::AtUndefined`]).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3802–3806
/// Original: `$pАTIТ`, game/scripts/actions.js:3864–3868
pub(crate) fn rebuild_gun(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let line = if case == REBUILD_BY_VARIABLE {
        3866
    } else {
        3804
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
///
/// Original: case label of `$pАTIТ`, game/scripts/actions.js:3864–3864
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
    line: u32,
) -> Result<Option<alloc::string::String>, Stop> {
    let value = crate::trigger::variables::variable_at(game, action, Side::Second, line)?;
    Ok(match value {
        VariableValue::Text(text) => Some(text),
        VariableValue::Undefined | VariableValue::Number(_) | VariableValue::Array(_) => None,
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
///
/// Original: `$pАTIТ`, game/scripts/actions.js:5210–5212
/// Original: `$pАTIТ`, game/scripts/actions.js:5219–5221
pub(crate) fn set_gun_scale(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    scale: GunScale,
) -> Result<(), Stop> {
    let line = match scale {
        GunScale::Across => 5211,
        GunScale::Down => 5220,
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
