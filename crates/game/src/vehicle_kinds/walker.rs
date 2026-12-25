//! The walker, vehicle kind 1 (frame2.js:38964–39366): a body on two legs
//! that strides while its driver walks, a gun for vehicles on its back,
//! and a wreck that may explode and fades away. The stride itself is in
//! [`crate::vehicle_kinds::walker_stride`].
use crate::atom::World;
use crate::contact::{Event, Events, State, js_max, js_min};
use crate::frame::FrameLocals;
use crate::level_variables::VariableValue;
use crate::physics::dist2_d;
use crate::script_value::ScriptValue;
use crate::vehicle_kinds::blast::{explosion_sound, physics_explosion};
use crate::vehicle_kinds::car::{BODY_TURN, VEHICLE_SOURCE};
use crate::vehicle_kinds::seat::{SeatCheck, putout_car};
use crate::vehicle_kinds::walker_stride::{stand, walk};
use crate::vehicle_kinds::{
    Aim, Clock, GunReach, NO_OWNER, VehicleSound, character, character_mut, gun_mut, hold_gun,
    hold_gun_subject, is_collided, number, number_mut, set_atom_state, take_vehicle_guns, vehicle,
    vehicle_mut,
};
use pb2_js_number::{js_atan2, js_round, js_sin};

/// Reach of a walker for guns for vehicles.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38975–38975
const GUN_REACH: GunReach = GunReach {
    side: 200.0,
    above: 100.0,
    below: 300.0,
};

/// Least distance ahead of a walker at which its driver aims.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38991–38997
const AIM_AHEAD: f64 = 300.0;

/// Rest length of `ch_cross2` once the walker is dead.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39054–39054
const DEAD_CROSS: f64 = 70.0;

/// Health below which a dead walker explodes.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39064–39064
const EXPLODING_HEALTH: f64 = -100.0;

/// Height below the top at which the walker explodes, and size, power
/// and damage of the explosion.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39066–39068
const BLAST: (f64, (f64, f64, f64)) = (30.0, (300.0, 20.0, 100.0));

/// Kicks of the explosion: `b_p2` up, `b_p1` and `b_p3` forward, `b_w1`
/// and `b_w2` back.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39070–39076
const BLAST_KICKS: (f64, f64, f64, f64) = (10.0, 5.0, 10.0, 5.0);

/// Ticks after death before the walker fades, and the count per tick.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39082, 39105
const FADE_AFTER: (f64, f64) = (1000.0, 10.0);

/// Opacity the fade starts from, its step per tick and the opacity below
/// which the walker is removed.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39086–39091
const FADE: (f64, f64, f64) = (0.7, 0.05, 0.3);

/// Length per leg frame, the frames of a leg clip and the tolerance of
/// `set_mc_frame`.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39339–39339
const LEG_FRAMES: (f64, f64, f64) = (210.0, 100.0, 5.0);

/// The leg and foot clips of a walker, for
/// [`crate::contact::Event::PlaceWalkerLegs`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WalkerLegs {
    /// `leg1.rotation` and `leg2.rotation` in degrees.
    pub rotations: [f64; 2],
    /// Frames `set_mc_frame(leg, frame, 5)` asks of `leg1` and `leg2`.
    pub frames: [f64; 2],
    /// Positions of the feet `leg1b` and `leg2b` relative to the walker.
    pub feet: [(f64, f64); 2],
    /// Whether each foot settles, its rotation decreased by
    /// `Math.sin(rotation/180*Math.PI)*25*gspeed` (frame2.js:39355,
    /// 39360); otherwise it takes its leg's rotation.
    pub settles: [bool; 2],
    /// `gspeed` of the settling.
    pub gspeed: f64,
}

/// A walker's tick: its heading in the global `xx` from its middle to its
/// top, its gun, its death, fade or driver, then its legs' lengths, its
/// position and its clips. `clock` is `getTimer()` for the explosion.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38964–39366
#[expect(clippy::float_cmp, reason = "The original compares numbers loosely")]
pub fn update_walker(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
    clock: &Clock<'_>,
) -> Option<()> {
    let walker = vehicle(world, index)?;
    let (top, middle) = (walker.b_p1, walker.b_p2);
    state.xx = js_atan2(
        number(&world.atoms.ax, top)? - number(&world.atoms.ax, middle)?,
        number(&world.atoms.ay, top)? - number(&world.atoms.ay, middle)?,
    );
    if vehicle(world, index)?.wep0 == -1.0 {
        take_vehicle_guns(state, world, events, locals, index, GUN_REACH)?;
    } else {
        aim_gun(state, world, events, index)?;
    }
    let walker = vehicle(world, index)?;
    let (health, dead, used, master) = (walker.hea, walker.dead, walker.io, walker.master);
    if health <= 0.0 {
        if !dead {
            die(state, world, events, index, clock)?;
        } else if used {
            fade(state, world, index)?;
        }
    } else if master != -1.0 {
        walk(state, world, events, index)?;
    } else {
        stand(state, world, events, index)?;
    }
    stretch_legs(world, index)?;
    let walker = vehicle(world, index)?;
    let top = walker.b_p1;
    let horizontal = number(&world.atoms.ax, top)?;
    let vertical = number(&world.atoms.ay, top)?;
    let walker = vehicle_mut(world, index)?;
    walker.position_horizontal = horizontal;
    walker.position_vertical = vertical;
    let (at_zero, half_turn) = BODY_TURN;
    events.push(Event::VehicleBodyTurn(
        index,
        at_zero - state.xx / core::f64::consts::PI * half_turn,
    ));
    place_legs(state, world, events, index)
}

/// The driver aims at least 300 units ahead; the gun follows its aim
/// from the middle atom and faces the side it aims at; a dead driver gets
/// out. Without a driver the gun faces the walker's side and points back
/// along the heading. `mc2` is the gun, `yy` the aim.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38983–39023
#[expect(
    clippy::float_cmp,
    clippy::if_not_else,
    reason = "The original compares numbers loosely and tests the driver first"
)]
fn aim_gun(state: &mut State, world: &mut World, events: &mut Events, index: f64) -> Option<()> {
    let walker = vehicle(world, index)?;
    let (gun_index, master, side, middle) = (walker.wep0, walker.master, walker.side, walker.b_p2);
    let horizontal = walker.position_horizontal;
    hold_gun_subject(state, gun_index)?;
    if master != -1.0 {
        let driver = character_mut(world, master)?;
        if side == 1.0 {
            if driver.tarx < horizontal + AIM_AHEAD {
                driver.tarx = horizontal + AIM_AHEAD;
            }
        } else if driver.tarx > horizontal - AIM_AHEAD {
            driver.tarx = horizontal - AIM_AHEAD;
        }
        state.yy = driver.ang;
        driver.curwea = gun_index;
        if js_sin(state.yy) > 0.0 {
            gun_mut(world, gun_index)?.clip.scale_y = VariableValue::Number(1.0);
        } else {
            gun_mut(world, gun_index)?.clip.scale_y = VariableValue::Number(-1.0);
        }
        hold_gun(state, world, gun_index, middle, state.yy, Aim::Along)?;
        if character(world, master)?.dead {
            putout_car(state, world, events, index, SeatCheck::Checked)?;
        }
    } else {
        gun_mut(world, gun_index)?.clip.scale_y = VariableValue::Number(side);
        hold_gun(state, world, gun_index, middle, state.xx, Aim::Against)?;
    }
    Some(())
}

/// The walker dies: its clips face its side, its sound, its cross
/// constraint lengthens, the driver gets out, and below -100 health it
/// explodes and is thrown apart.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39029–39077
#[expect(
    clippy::float_cmp,
    reason = "The original compares the driver loosely, both numbers"
)]
fn die(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &Clock<'_>,
) -> Option<()> {
    let walker = vehicle_mut(world, index)?;
    walker.dead = true;
    walker.deadtim = 0.0;
    events.push(Event::WalkerLegsSide(index, walker.side));
    events.push(Event::VehicleBodyScale(index, walker.side));
    crate::positioned_sound::place_sound(
        state,
        events,
        walker.position_horizontal,
        walker.position_vertical,
        crate::positioned_sound::Listing::Listed,
    )?;
    events.push(Event::PlayVehicleSound(
        VehicleSound::WalkerDie,
        walker.position_horizontal,
        walker.position_vertical,
    ));
    let cross = walker.ch_cross2;
    *number_mut(&mut world.chains.chdef, cross)? = DEAD_CROSS;
    if vehicle(world, index)?.master != -1.0 {
        putout_car(state, world, events, index, SeatCheck::Checked)?;
    }
    if vehicle(world, index)?.hea < EXPLODING_HEALTH {
        let (drop, strength) = BLAST;
        let top = vehicle(world, index)?.b_p1;
        let horizontal = number(&world.atoms.ax, top)?;
        let vertical = number(&world.atoms.ay, top)? + drop;
        explosion_sound(state, world, events, horizontal, vertical)?;
        let horizontal = number(&world.atoms.ax, top)?;
        let vertical = number(&world.atoms.ay, top)? + drop;
        physics_explosion(
            state,
            world,
            events,
            (horizontal, vertical),
            strength,
            NO_OWNER,
            VEHICLE_SOURCE,
            clock,
        )?;
        let (up, forward, back_first, back_second) = BLAST_KICKS;
        let walker = vehicle(world, index)?.clone();
        let side = walker.side;
        let atoms = &mut world.atoms;
        *number_mut(&mut atoms.atoy, walker.b_p2)? -= up;
        *number_mut(&mut atoms.atox, walker.b_p1)? += forward * side;
        *number_mut(&mut atoms.atox, walker.b_p3)? += forward * side;
        *number_mut(&mut atoms.atox, walker.b_w1)? -= back_first * side;
        *number_mut(&mut atoms.atox, walker.b_w2)? -= back_second * side;
    }
    Some(())
}

/// A dead walker in use counts its time; after 1000 it fades from 0.7,
/// and below 0.3 its atoms are disposed and its slot freed.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39081–39106
fn fade(state: &State, world: &mut World, index: f64) -> Option<()> {
    let (after, per_tick) = FADE_AFTER;
    let (start, step, gone) = FADE;
    let walker = vehicle_mut(world, index)?;
    if walker.deadtim > after {
        if walker.alpha > start {
            walker.alpha = start;
        } else {
            walker.alpha -= step * state.gspeed;
        }
        if walker.alpha < gone {
            let walker = vehicle(world, index)?;
            let atoms = [
                walker.b_p1,
                walker.b_p2,
                walker.b_p3,
                walker.b_w1,
                walker.b_w2,
                walker.b_w1b,
                walker.b_w2b,
            ];
            for atom in atoms {
                set_atom_state(world, atom, ScriptValue::Number(-1.0))?;
            }
            vehicle_mut(world, index)?.io = false;
        }
    }
    vehicle_mut(world, index)?.deadtim += per_tick * state.gspeed;
    Some(())
}

/// Each leg's two constraints take a third of the distance from the top
/// to its foot; the lower is set first, as the chained assignment does.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39328–39329
fn stretch_legs(world: &mut World, index: f64) -> Option<()> {
    let walker = vehicle(world, index)?;
    let [leg1_upper, leg1_lower, leg2_upper, leg2_lower] = walker.ch_legs;
    let (top, first_foot, second_foot) = (walker.b_p1, walker.b_w1, walker.b_w2);
    for (upper, lower, foot) in [
        (leg1_upper, leg1_lower, first_foot),
        (leg2_upper, leg2_lower, second_foot),
    ] {
        let atoms = &world.atoms;
        let length = dist2_d(
            number(&atoms.ax, top)?,
            number(&atoms.ay, top)?,
            number(&atoms.ax, foot)?,
            number(&atoms.ay, foot)?,
        ) / 3.0;
        *number_mut(&mut world.chains.chdef, lower)? = length;
        *number_mut(&mut world.chains.chdef, upper)? = length;
    }
    Some(())
}

/// The leg clips turn toward the feet and show their length; the feet
/// follow their atoms and settle while on the ground, unless the walker
/// is dead.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39338–39362
fn place_legs(state: &State, world: &World, events: &mut Events, index: f64) -> Option<()> {
    let walker = vehicle(world, index)?;
    let (top, feet) = (walker.b_p1, [walker.b_w1, walker.b_w2]);
    let (per_frame, last_frame, _) = LEG_FRAMES;
    let (_, half_turn) = BODY_TURN;
    let atoms = &world.atoms;
    let top_horizontal = number(&atoms.ax, top)?;
    let top_vertical = number(&atoms.ay, top)?;
    let mut legs = WalkerLegs {
        rotations: [0.0; 2],
        frames: [0.0; 2],
        feet: [(0.0, 0.0); 2],
        settles: [false; 2],
        gspeed: state.gspeed,
    };
    for (leg, foot) in feet.into_iter().enumerate() {
        let foot_horizontal = number(&atoms.ax, foot)?;
        let foot_vertical = number(&atoms.ay, foot)?;
        *legs.rotations.get_mut(leg)? = half_turn
            - js_atan2(
                top_horizontal - foot_horizontal,
                top_vertical - foot_vertical,
            ) / core::f64::consts::PI
                * half_turn;
        let length = dist2_d(top_horizontal, top_vertical, foot_horizontal, foot_vertical);
        *legs.frames.get_mut(leg)? = js_max(
            1.0,
            js_min(last_frame, js_round(length / per_frame * last_frame)),
        );
    }
    for (leg, foot) in feet.into_iter().enumerate() {
        *legs.feet.get_mut(leg)? = (
            number(&atoms.ax, foot)? - number(&atoms.ax, top)?,
            number(&atoms.ay, foot)? - number(&atoms.ay, top)?,
        );
    }
    for (leg, foot) in feet.into_iter().enumerate() {
        *legs.settles.get_mut(leg)? = is_collided(world, foot) && !walker.dead;
    }
    events.push(Event::PlaceWalkerLegs(index, legs));
    Some(())
}
