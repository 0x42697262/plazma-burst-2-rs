//! A homing rocket (frame2.js:30235–30312): a projectile showing frame 43
//! or 54, or any projectile on April 1 2025, turns toward the nearest
//! enemy in sight, leading the enemy's motion, and keeps its speed.
use crate::atom::{World, slot};
use crate::barrel::number_at;
use crate::bone::morph_with_time_scale;
use crate::bullet_logic::pass::Pass;
use crate::contact::{State, Subject, js_max};
use crate::line_trace::trace_line;
use crate::physics::dist2_d;
use crate::projectile::{projectile, projectile_mut};
use crate::script_value::ScriptValue;
use core::f64::consts::PI;
use pb2_js_number::js_atan2;

/// The clip frames of the homing rockets.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30235–30235
const HOMING_FRAMES: (f64, f64) = (43.0, 54.0);

/// The speed a homing rocket keeps, before `rocket_speed_mult`; on April
/// 1 2025 also the least such speed.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30237–30242
const HOMING_SPEED: f64 = 25.0;

/// Share of its speed a homing rocket keeps per tick of time scale while
/// it turns.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30238–30238
const KEPT_SHARE: f64 = 0.95;

/// [`KEPT_SHARE`] on April 1 2025.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30246–30246
const APRIL_KEPT_SHARE: f64 = 0.9;

/// No target found yet.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30249–30273
const NO_TARGET: f64 = -1.0;

/// Range within which a target is sought.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30250–30250
const SIGHT_RANGE: f64 = 600.0;

/// `incar` of a character on foot.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30254–30254
const ON_FOOT: f64 = -1.0;

/// Rounds of leading the target's motion by the flight time.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30280–30280
const AIM_ROUNDS: f64 = 3.0;

/// Offset of the clip's rotation from the speed's angle, in degrees.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30304–30304
const ROTATION_OFFSET: f64 = 270.0;

/// Degrees in half a turn.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30304–30304
const HALF_TURN: f64 = 180.0;

/// The toe of the character the global `mc2` holds; this block only
/// stores characters in it, so the outer `None` never happens; the inner
/// is a removed corpse's `undefined`.
#[expect(
    clippy::option_option,
    reason = "The outer `None` is a missing object, the inner the original's `undefined`"
)]
fn held_character_toe(state: &State, world: &World) -> Option<Option<f64>> {
    match state.mc2? {
        Subject::Character(index) => Some(world.mens.get(index)?.b_toe),
        Subject::Gun(_) | Subject::Barrel(_) | Subject::Vehicle(_) | Subject::Decor(_) => None,
    }
}

/// Turn projectile `pass.index` toward the nearest enemy when it homes.
/// On April 1 2025 every projectile homes, at its own speed of at least
/// 25, turning faster. `None` where the original throws.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30235–30250
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30312–30312
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn steer_homing(state: &mut State, world: &mut World, pass: &Pass) -> Option<()> {
    let bullet = pass.index;
    let (first_frame, second_frame) = HOMING_FRAMES;
    let is_homing = state.april_2025
        || projectile(world, bullet)?.current_frame == first_frame
        || projectile(world, bullet)?.current_frame == second_frame;
    if is_homing {
        let mut homing_speed = HOMING_SPEED;
        let mut kept_share = KEPT_SHARE;
        if state.april_2025 {
            let current = projectile(world, bullet)?;
            homing_speed = js_max(HOMING_SPEED, dist2_d(current.spx, current.spy, 0.0, 0.0));
            if homing_speed < 1.0 {
                homing_speed = 1.0;
            }
            kept_share = APRIL_KEPT_SHARE;
        }
        let (target, distance) = find_target(state, world, bullet)?;
        turn_toward(
            state,
            world,
            bullet,
            (target, distance),
            homing_speed,
            kept_share,
        )?;
    }
    Some(())
}

/// The nearest living enemy on foot whose toe the projectile sees,
/// closer than 600, each candidate held in `mc2`; the loop variable is
/// `bullet_logic`'s local `i2`. Returns the target's index, -1 for none,
/// and its distance, 600 for none.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30251–30272
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn find_target(state: &mut State, world: &World, bullet: f64) -> Option<(f64, f64)> {
    let mut target = NO_TARGET;
    let mut distance = SIGHT_RANGE;
    let mut candidate = 0.0;
    while candidate < state.playerstotal {
        let character = world.mens.get(slot(candidate)?)?;
        if character.io {
            let master = projectile(world, bullet)?.master;
            if character.team != world.mens.get(slot(master)?)?.team {
                if character.incar == ON_FOOT {
                    if character.hea > 0.0 {
                        state.mc2 = Some(Subject::Character(slot(candidate)?));
                        let current = projectile(world, bullet)?;
                        let (horizontal, vertical) =
                            (current.position_horizontal, current.position_vertical);
                        let toe = held_character_toe(state, world)?;
                        let toe_horizontal = number_at(&world.atoms.ax, toe);
                        let toe_vertical = number_at(&world.atoms.ay, toe);
                        if trace_line(
                            state,
                            world,
                            horizontal,
                            vertical,
                            toe_horizontal,
                            toe_vertical,
                        )? {
                            let current = projectile(world, bullet)?;
                            let toe = held_character_toe(state, world)?;
                            let candidate_distance = dist2_d(
                                current.position_horizontal,
                                current.position_vertical,
                                number_at(&world.atoms.ax, toe),
                                number_at(&world.atoms.ay, toe),
                            );
                            if candidate_distance < distance {
                                distance = candidate_distance;
                                target = candidate;
                            }
                        }
                    }
                }
            }
        }
        candidate += 1.0;
    }
    Some((target, distance))
}

/// Toward a target farther than 1, held in `mc2`: aim where its toe will
/// be when the projectile arrives (three rounds of flight time), turn
/// the speed toward that point, bring it back to the homing speed, turn
/// the clip along it and drag the atom the projectile rides.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30273–30311
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn turn_toward(
    state: &mut State,
    world: &mut World,
    bullet: f64,
    found: (f64, f64),
    homing_speed: f64,
    kept_share: f64,
) -> Option<()> {
    let (target, mut distance) = found;
    if target != NO_TARGET {
        if distance > 1.0 {
            state.mc2 = Some(Subject::Character(slot(target)?));
            let mut aim_horizontal = ScriptValue::Undefined;
            let mut aim_vertical = ScriptValue::Undefined;
            let mut round = 0.0;
            while round < AIM_ROUNDS {
                let toe = held_character_toe(state, world)?;
                let current = projectile(world, bullet)?;
                let flight_time = distance / homing_speed / state.rocket_speed_mult;
                aim_horizontal = ScriptValue::Number(
                    number_at(&world.atoms.ax, toe)
                        + (number_at(&world.atoms.atox, toe) - current.spx) * flight_time,
                );
                let toe = held_character_toe(state, world)?;
                let flight_time = distance / homing_speed / state.rocket_speed_mult;
                aim_vertical = ScriptValue::Number(
                    number_at(&world.atoms.ay, toe)
                        + (number_at(&world.atoms.atoy, toe) - current.spy) * flight_time,
                );
                distance = dist2_d(
                    current.position_horizontal,
                    current.position_vertical,
                    aim_horizontal.to_number(),
                    aim_vertical.to_number(),
                );
                round += 1.0;
            }
            let current = projectile(world, bullet)?;
            let mut target_horizontal = (aim_horizontal.to_number() - current.position_horizontal)
                / distance
                * homing_speed
                * state.rocket_speed_mult;
            let mut target_vertical = (aim_vertical.to_number() - current.position_vertical)
                / distance
                * homing_speed
                * state.rocket_speed_mult;
            let flown = projectile_mut(world, bullet)?;
            flown.spx =
                morph_with_time_scale(flown.spx, target_horizontal, kept_share, state.thispulspeed);
            flown.spy =
                morph_with_time_scale(flown.spy, target_vertical, kept_share, state.thispulspeed);
            distance = dist2_d(flown.spx, flown.spy, 0.0, 0.0);
            if distance > 1.0 {
                target_horizontal = flown.spx / distance * homing_speed * state.rocket_speed_mult;
                target_vertical = flown.spy / distance * homing_speed * state.rocket_speed_mult;
                flown.spx = morph_with_time_scale(
                    flown.spx,
                    target_horizontal,
                    kept_share,
                    state.thispulspeed,
                );
                flown.spy = morph_with_time_scale(
                    flown.spy,
                    target_vertical,
                    kept_share,
                    state.thispulspeed,
                );
            }
            flown.rotation = ROTATION_OFFSET - js_atan2(flown.spx, flown.spy) / PI * HALF_TURN;
            let (attached, speed_horizontal, speed_vertical) =
                (flown.attached, flown.spx, flown.spy);
            if attached >= 0.0 {
                *world.atoms.atox.get_mut(slot(attached)?)? = speed_horizontal;
                *world.atoms.atoy.get_mut(slot(attached)?)? = speed_vertical;
            }
        }
    }
    Some(())
}
