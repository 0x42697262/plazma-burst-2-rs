//! The stride of the walker, vehicle kind 1 (frame2.js:39110–39326):
//! with a driver its walk keys swing the legs, its up and down keys lower
//! and raise the body, and a gap ahead lifts the steps; without one it
//! stands, and the local player gets in with the use key.
use crate::atom::{ElementKey, World};
use crate::bone::turn_bone4;
use crate::contact::{Event, Events, State};
use crate::script_value::ScriptValue;
use crate::trace::trace_point;
use crate::vehicle_kinds::car::DRIVER_STABILITY;
use crate::vehicle_kinds::seat::{SeatCheck, put_in_car, putout_car};
use crate::vehicle_kinds::{
    VehicleSound, character, character_mut, has_collided, hold_driver_subject, number, number_mut,
    set_atom_state, set_sleep_time, snap_bone, vehicle, vehicle_mut,
};
use pb2_js_number::{js_cos, js_sin};

/// Swing of a driven stride, horizontal, and its height per stride
/// height, and above a stride height of 1 the height, offset and factor.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39123–39127
const DRIVEN_SWING: (f64, f64, (f64, f64, f64)) = (30.0, 10.0, (40.0, 0.75, 2.0));

/// Stride height below which it drops to 0, and its step per tick.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39134–39137
const SETTLE: (f64, f64) = (0.05, 0.05);

/// Least and most body height, its step down and up per tick, the height
/// it rests at, and its rest step.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39142–39185
const BODY_HEIGHT: (f64, f64, f64, f64, f64) = (60.0, 100.0, 5.0, 90.0, 1.0);

/// Push down on each atom per tick as the body lowers, and up as it
/// rises.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39147–39166
const BODY_PUSH: (f64, f64) = (1.0, 2.0);

/// Forward push of `b_p1`, `b_p2`, `b_p3`, `b_w1` and `b_w2` per walk key
/// as the body rises.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39171–39175
const RISE_PUSH: [f64; 5] = [3.0, 1.0, 2.0, 1.0, 2.0];

/// Half the width between the top and the middle atom while driven, and
/// while standing with its drop.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39205, 39315
const HIPS: (f64, f64, f64) = (25.0, 23.0, 10.0);

/// Phase step per walk key, and its stride height factor.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39223–39225
const PHASE_STEP: (f64, f64) = (0.08, 2.0);

/// Push of the top atom per walk key on the ground.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39253–39253
const WALK_PUSH: f64 = 1.5;

/// Stride height below which a walk raises it, and the step.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39255–39256
const RAISE: (f64, f64) = (0.95, 0.05);

/// How far ahead a walker looks for an obstacle, then the stride height
/// below which an obstacle raises it, the height it is set to beyond, and
/// the height above which a free way lowers it.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39264–39274
const LOOK_AHEAD: (f64, f64, f64, f64) = (150.0, 1.45, 1.5, 1.05);

/// Swing of a standing walker, horizontal and per stride height, the
/// height of its body and the offset of its second leg.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39290–39308
const STANDING_SWING: (f64, f64, f64, f64) = (25.0, 10.0, 90.0, 10.0);

/// Box around a walker in which the local player gets in: to each side,
/// above and below.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39319–39319
const ENTRY_REACH: (f64, f64, f64) = (200.0, 100.0, 300.0);

/// The driver sits in the walker; the stride follows its keys; the local
/// player's use key gets it out. `mc2` is the driver, `x3`, `y3` the
/// stride, `x4` the pull and `xx2`, `yy2` the middle of two atoms.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39110–39284
#[expect(clippy::float_cmp, reason = "The original compares numbers loosely")]
pub(crate) fn walk(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let walker = vehicle(world, index)?;
    let (master, side) = (walker.master, walker.side);
    let (top, middle, low) = (walker.b_p1, walker.b_p2, walker.b_p3);
    hold_driver_subject(state, master)?;
    let driver = character_mut(world, master)?;
    driver.stability = DRIVER_STABILITY;
    driver.side = side;
    let parts = (driver.b_leg1, driver.b_leg2, driver.b_body, driver.b_toe);
    snap_bone(state, world, parts.0, middle)?;
    snap_bone(state, world, parts.1, middle)?;
    snap_bone(state, world, parts.2, low)?;
    snap_bone(state, world, parts.3, top)?;
    let (swing, per_height, (high_swing, high_offset, high_factor)) = DRIVEN_SWING;
    let walker = vehicle(world, index)?;
    state.vehicle_kinds.x3 = js_sin(walker.move_state) * swing;
    state.vehicle_kinds.y3 = js_cos(walker.move_state) * per_height * walker.move_height;
    if walker.move_height > 1.0 {
        state.vehicle_kinds.y3 = js_cos(walker.move_state)
            * high_swing
            * (walker.move_height - high_offset)
            * high_factor;
    }
    state.x4 = 1.0;
    let (least, step) = SETTLE;
    if character(world, master)?.act_movex == 0.0 {
        let walker = vehicle_mut(world, index)?;
        if walker.move_height > least {
            walker.move_height -= step * state.gspeed;
        } else {
            walker.move_height = 0.0;
        }
    }
    raise_body(state, world, index, master)?;
    pose_legs(state, world, index, PoseHeights::Driven)?;
    let walker = vehicle(world, index)?;
    let feet = (walker.b_w1, walker.b_w2);
    for atom in [top, feet.0, feet.1] {
        set_atom_state(world, atom, ScriptValue::Boolean(true))?;
        set_sleep_time(world, atom, ScriptValue::Number(0.0))?;
    }
    if character(world, master)?.act_movex != 0.0 {
        step_forward(state, world, events, index, master)?;
    }
    if state.key_pick
        && character(world, master)?.hea > 0.0
        && vehicle(world, index)?.master == state.mp_myid
    {
        putout_car(state, world, events, index, SeatCheck::Checked)?;
    }
    Some(())
}

/// The up key lowers the body down to 60, pushing the walker down on the
/// ground; the down key raises it up to 100, pushing it up and forward;
/// otherwise it returns to 90.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39140–39186
///
/// # Quirk
/// Lowering pushes `b_w1` twice and `b_w2` not at all (39150–39151);
/// raising adds 5 without the tick speed (39160).
#[expect(
    clippy::float_cmp,
    clippy::similar_names,
    reason = "The original compares its two keys loosely, both numbers"
)]
fn raise_body(state: &State, world: &mut World, index: f64, master: f64) -> Option<()> {
    let (lowest, highest, height_step, rest, rest_step) = BODY_HEIGHT;
    let (down_push, up_push) = BODY_PUSH;
    let gspeed = state.gspeed;
    let driver = character(world, master)?;
    let (act_movey, act_movex) = (driver.act_movey, driver.act_movex);
    let walker = vehicle(world, index)?;
    let (top, middle, low, first_foot, second_foot) = (
        walker.b_p1,
        walker.b_p2,
        walker.b_p3,
        walker.b_w1,
        walker.b_w2,
    );
    if act_movey == 1.0 {
        if walker.corpse_h > lowest {
            vehicle_mut(world, index)?.corpse_h -= height_step * gspeed;
            if has_collided(world, first_foot) || has_collided(world, second_foot) {
                for atom in [top, middle, low, first_foot, first_foot] {
                    *number_mut(&mut world.atoms.atoy, atom)? += down_push * gspeed;
                }
            }
        }
    } else if act_movey == -1.0 {
        if walker.corpse_h < highest {
            vehicle_mut(world, index)?.corpse_h += height_step;
            if has_collided(world, first_foot) || has_collided(world, second_foot) {
                for atom in [top, middle, low] {
                    *number_mut(&mut world.atoms.atoy, atom)? -= up_push * gspeed;
                }
                for (atom, push) in [top, middle, low, first_foot, second_foot]
                    .into_iter()
                    .zip(RISE_PUSH)
                {
                    *number_mut(&mut world.atoms.atox, atom)? += act_movex * push * gspeed;
                }
            }
        }
    } else {
        let walker = vehicle_mut(world, index)?;
        if walker.corpse_h < rest {
            walker.corpse_h += rest_step * gspeed;
        } else if walker.corpse_h > rest {
            walker.corpse_h -= rest_step * gspeed;
        }
    }
    Some(())
}

/// The body heights of [`pose_legs`]: the driven stride's `corpse_h`, or
/// 90 and the second leg's offset of a standing walker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PoseHeights {
    Driven,
    Standing,
}

/// The legs are pulled to the stride about the middle of the top and each
/// foot, and the top and the middle atom apart along the side. `xx2` and
/// `yy2` are each middle.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39188–39206
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39298–39316
fn pose_legs(state: &mut State, world: &mut World, index: f64, heights: PoseHeights) -> Option<()> {
    let walker = vehicle(world, index)?;
    let (top, middle, side) = (walker.b_p1, walker.b_p2, walker.side);
    let (first_foot, second_foot) = (walker.b_w1, walker.b_w2);
    let (_, _, standing_height, second_offset) = STANDING_SWING;
    let (driven_hips, standing_hips, hips_drop) = HIPS;
    let (height, offset, hips, drop) = match heights {
        PoseHeights::Driven => (walker.corpse_h, 0.0, driven_hips, 0.0),
        PoseHeights::Standing => (standing_height, second_offset, standing_hips, hips_drop),
    };
    let x4 = state.x4;
    let (x3, y3) = (state.vehicle_kinds.x3, state.vehicle_kinds.y3);
    middle_of(state, world, top, first_foot)?;
    turn_bone4(
        state,
        world,
        top,
        (state.xx2 + x3, state.yy2 - height + y3),
        x4,
    )?;
    turn_bone4(
        state,
        world,
        first_foot,
        (state.xx2 - x3, state.yy2 + height - y3),
        x4,
    )?;
    middle_of(state, world, top, second_foot)?;
    let (top_target, foot_target) = match heights {
        PoseHeights::Driven => (
            (state.xx2 - x3, state.yy2 - height - y3),
            (state.xx2 + x3, state.yy2 + height + y3),
        ),
        PoseHeights::Standing => (
            (state.xx2 - offset - x3, state.yy2 - height - y3),
            (state.xx2 + offset + x3, state.yy2 + height + y3),
        ),
    };
    turn_bone4(state, world, top, top_target, x4)?;
    turn_bone4(state, world, second_foot, foot_target, x4)?;
    middle_of(state, world, top, middle)?;
    let (top_target, middle_target) = match heights {
        PoseHeights::Driven => (
            (state.xx2 - hips * side, state.yy2),
            (state.xx2 + hips * side, state.yy2),
        ),
        PoseHeights::Standing => (
            (state.xx2 - hips * side, state.yy2 - drop),
            (state.xx2 + hips * side, state.yy2 + drop),
        ),
    };
    turn_bone4(state, world, top, top_target, x4)?;
    turn_bone4(state, world, middle, middle_target, x4)
}

/// `xx2` and `yy2` become the middle of two atoms.
#[expect(clippy::manual_midpoint, reason = "The original halves sums")]
fn middle_of(
    state: &mut State,
    world: &World,
    first: impl ElementKey,
    second: impl ElementKey,
) -> Option<()> {
    state.xx2 = (number(&world.atoms.ax, first)? + number(&world.atoms.ax, second)?) / 2.0;
    state.yy2 = (number(&world.atoms.ay, first)? + number(&world.atoms.ay, second)?) / 2.0;
    Some(())
}

/// A walk key moves the stride's phase and the two step sounds' phases,
/// each sounding as it passes half a turn; on the ground it pushes the
/// top; the stride rises, and higher where the point 150 units ahead is
/// inside a wall. `xx2` is the phase step.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39222–39275
///
/// # Quirk
/// The point ahead is taken from the middle of `b_w1` and itself
/// (39264).
#[expect(clippy::manual_midpoint, reason = "The original halves sums")]
fn step_forward(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    master: f64,
) -> Option<()> {
    let (per_key, height_factor) = PHASE_STEP;
    let act_movex = character(world, master)?.act_movex;
    let walker = vehicle(world, index)?;
    if walker.move_height < 1.0 {
        state.xx2 = -act_movex * per_key * walker.move_height;
    } else {
        state.xx2 = -act_movex * per_key * (height_factor - walker.move_height);
    }
    let gspeed = state.gspeed;
    let walker = vehicle_mut(world, index)?;
    walker.move_state += state.xx2 * gspeed;
    walker.jump_state += state.xx2 * gspeed;
    let position = (walker.position_horizontal, walker.position_vertical);
    let half_turn = core::f64::consts::PI;
    if walker.jump_state > half_turn {
        crate::positioned_sound::place_sound(
            state,
            events,
            position.0,
            position.1,
            crate::positioned_sound::Listing::Listed,
        )?;
        events.push(Event::PlayVehicleSound(
            VehicleSound::WalkerPhase1,
            position.0,
            position.1,
        ));
        walker.jump_state -= half_turn;
    }
    if walker.jump_state < -half_turn {
        crate::positioned_sound::place_sound(
            state,
            events,
            position.0,
            position.1,
            crate::positioned_sound::Listing::Listed,
        )?;
        events.push(Event::PlayVehicleSound(
            VehicleSound::WalkerPhase1,
            position.0,
            position.1,
        ));
        walker.jump_state += half_turn;
    }
    walker.jump_state2 += state.xx2 * gspeed;
    if walker.jump_state2 > half_turn {
        crate::positioned_sound::place_sound(
            state,
            events,
            position.0,
            position.1,
            crate::positioned_sound::Listing::Listed,
        )?;
        events.push(Event::PlayVehicleSound(
            VehicleSound::WalkerPhase2,
            position.0,
            position.1,
        ));
        walker.jump_state2 -= half_turn;
    }
    if walker.jump_state2 < -half_turn {
        crate::positioned_sound::place_sound(
            state,
            events,
            position.0,
            position.1,
            crate::positioned_sound::Listing::Listed,
        )?;
        events.push(Event::PlayVehicleSound(
            VehicleSound::WalkerPhase2,
            position.0,
            position.1,
        ));
        walker.jump_state2 += half_turn;
    }
    let (top, first_foot, second_foot) = (walker.b_p1, walker.b_w1, walker.b_w2);
    if has_collided(world, first_foot) || has_collided(world, second_foot) {
        let act_movex = character(world, master)?.act_movex;
        *number_mut(&mut world.atoms.atox, top)? += act_movex * WALK_PUSH * gspeed;
    }
    let (below, raise_step) = RAISE;
    let walker = vehicle_mut(world, index)?;
    if walker.move_height < below {
        walker.move_height += raise_step * gspeed;
    }
    let (ahead, gap_below, gap_height, ground_above) = LOOK_AHEAD;
    let act_movex = character(world, master)?.act_movex;
    let atoms = &world.atoms;
    let horizontal =
        (number(&atoms.ax, first_foot)? + number(&atoms.ax, first_foot)?) / 2.0 + act_movex * ahead;
    let vertical = (number(&atoms.ay, first_foot)? + number(&atoms.ay, first_foot)?) / 2.0;
    let is_free = trace_point(state, world, horizontal, vertical)?;
    let walker = vehicle_mut(world, index)?;
    if !is_free {
        if walker.move_height < gap_below {
            walker.move_height += raise_step * gspeed;
        } else {
            walker.move_height = gap_height * gspeed;
        }
    } else if walker.move_height > ground_above {
        walker.move_height -= raise_step * gspeed;
    }
    Some(())
}

/// A walker without a driver stands with its stride settling; the local
/// player gets in with the use key while it stands near. `x3`, `y3` are
/// the stride and `x4` the pull.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39288–39326
///
/// # Quirk
/// It puts player 0 in, not the local player, and leaves the use key
/// pressed (39324); the stride settles without the tick speed (39294).
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn stand(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let (swing, per_height, _, _) = STANDING_SWING;
    state.x4 = 1.0;
    let walker = vehicle(world, index)?;
    state.vehicle_kinds.x3 = js_sin(walker.move_state) * swing;
    state.vehicle_kinds.y3 = js_cos(walker.move_state) * per_height * walker.move_height;
    let (least, step) = SETTLE;
    let walker = vehicle_mut(world, index)?;
    if walker.move_height > least {
        walker.move_height -= step;
    } else {
        walker.move_height = 0.0;
    }
    pose_legs(state, world, index, PoseHeights::Standing)?;
    if state.key_pick && character(world, state.mp_myid)?.hea > 0.0 {
        let walker = vehicle(world, index)?;
        let local = character(world, state.mp_myid)?;
        let (side_reach, above, below) = ENTRY_REACH;
        if local.position_horizontal > walker.position_horizontal - side_reach
            && local.position_horizontal < walker.position_horizontal + side_reach
            && local.position_vertical > walker.position_vertical - above
            && local.position_vertical < walker.position_vertical + below
        {
            if local.stability >= 1.0 {
                put_in_car(state, world, events, 0.0, index, SeatCheck::Checked)?;
            }
        }
    }
    Some(())
}
