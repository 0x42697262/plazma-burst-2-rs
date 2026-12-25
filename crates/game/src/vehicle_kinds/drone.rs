//! The drone and the corvette, vehicle kinds 4 and 7
//! (frame2.js:39723–39920): a flying body of four atoms its driver
//! steers with the walk keys, which turns toward the driver's target, a
//! bot driver avoiding the ground, and which explodes when its health
//! runs out.
use crate::atom::World;
use crate::bone::turn_bone3;
use crate::contact::{Event, Events, State, Subject};
use crate::frame::FrameLocals;
use crate::level_variables::VariableValue;
use crate::line_trace::trace_line;
use crate::script_value::ScriptValue;
use crate::vehicle_kinds::blast::physics_explosion;
use crate::vehicle_kinds::car::{BODY_TURN, DRIVER_STABILITY, VEHICLE_SOURCE};
use crate::vehicle_kinds::{
    Aim, BONE_POWER, Clock, GunReach, NO_OWNER, VehicleSound, character, character_mut, gun_mut,
    hold_driver_subject, hold_gun, hold_gun_subject, number, number_mut, set_atom_state,
    set_sleep_time, take_vehicle_guns, vehicle, vehicle_mut,
};
use pb2_js_number::{js_atan2, js_pow};

/// Kind of the drone.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39724–39724
const DRONE: f64 = 4.0;

/// Kind of the corvette.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39724–39724
const CORVETTE: f64 = 7.0;

/// Reach of a drone for guns for vehicles.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39734–39734
const GUN_REACH: GunReach = GunReach {
    side: 100.0,
    above: 100.0,
    below: 100.0,
};

/// How far below a bot's drone looks for the ground, how far ahead a
/// bot's vehicle looks per walk key, and how far up and down.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39784–39795
const BOT_LOOK: (f64, f64, f64) = (400.0, 200.0, 100.0);

/// Steering factors `u` and `v` of the corvette; the drone's are 1.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39800–39806
const CORVETTE_STEER: (f64, f64) = (2.0, 1.5);

/// Lift of the upper atoms and weight of the lower ones per tick.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39809–39813
const HOVER: f64 = 0.8;

/// Share of the atoms' speed kept per tick.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39816–39826
const DAMPING: f64 = 0.9;

/// Climb per up or down key, push per walk key of the front atoms and of
/// the back ones.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39828–39835
const STEER: (f64, f64, f64) = (2.0, 1.0, 0.5);

/// Distance behind the vehicle at which the driver's target turns it.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39847–39847
const TURN_MARGIN: f64 = 50.0;

/// Frame of a destroyed drone's clip.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39895–39895
const WRECK_FRAME: f64 = 3.0;

/// Size, power and damage of the drone's explosion and of the
/// corvette's.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39906–39908
const BLASTS: ((f64, f64, f64), (f64, f64, f64)) = ((200.0, 8.0, 30.0), (400.0, 11.0, 80.0));

/// Height of the vehicle's position below its front atom, and of the
/// body clip above it.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39915–39916
const BODY_DROP: f64 = 100.0;

/// A drone's or corvette's tick: its heading in the global `xx2` from its
/// back atom to its front, its gun, its driver's flight, its destruction,
/// then its position and its body clip. `clock` is `getTimer()` for the
/// explosion.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39723–39920
///
/// # Incomplete
/// A destroyed vehicle with a driver
/// whose `mc2` is not a character (39890–39892: the driver's slot not in
/// use) returns `None` there: `hea` of a gun or another object is not
/// modeled.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparisons of numbers and nested tests"
)]
pub fn update_drone(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
    clock: &Clock<'_>,
) -> Option<()> {
    heading(state, world, index)?;
    if vehicle(world, index)?.wep0 == -1.0 {
        take_vehicle_guns(state, world, events, locals, index, GUN_REACH)?;
    } else {
        aim_gun(state, world, index)?;
    }
    let master = vehicle(world, index)?.master;
    if master != -1.0 {
        if character(world, master)?.io {
            fly(state, world, events, locals, index, master)?;
        }
    }
    if vehicle(world, index)?.hea <= 0.0 {
        if !vehicle(world, index)?.dead {
            destroy(state, world, events, index, clock)?;
        }
    }
    let front = vehicle(world, index)?.b_c;
    let horizontal = number(&world.atoms.ax, front)?;
    let vertical = number(&world.atoms.ay, front)? + BODY_DROP;
    let flier = vehicle_mut(world, index)?;
    flier.position_horizontal = horizontal;
    flier.position_vertical = vertical;
    events.push(Event::VehicleBodyLift(index, -BODY_DROP));
    let (at_zero, half_turn) = BODY_TURN;
    events.push(Event::VehicleBodyTurn(
        index,
        at_zero - state.xx2 / core::f64::consts::PI * half_turn,
    ));
    Some(())
}

/// `xx2` becomes the heading from `b_c1` to `b_c`.
fn heading(state: &mut State, world: &World, index: f64) -> Option<()> {
    let flier = vehicle(world, index)?;
    let (front, back) = (flier.b_c, flier.b_c1);
    state.xx2 = js_atan2(
        number(&world.atoms.ax, front)? - number(&world.atoms.ax, back)?,
        number(&world.atoms.ay, front)? - number(&world.atoms.ay, back)?,
    );
    Some(())
}

/// The gun faces the vehicle's side; it follows a living driver's aim
/// from `b_c2`, else points back along the heading. `mc2` is the gun,
/// `yy` the aim.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39746–39767
#[expect(
    clippy::float_cmp,
    reason = "The original compares the driver loosely, both numbers"
)]
fn aim_gun(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let flier = vehicle(world, index)?;
    let (gun_index, master, side, anchor) = (flier.wep0, flier.master, flier.side, flier.b_c2);
    let health = flier.hea;
    hold_gun_subject(state, gun_index)?;
    gun_mut(world, gun_index)?.clip.scale_y = VariableValue::Number(side);
    if master != -1.0 && health > 0.0 {
        state.yy = character(world, master)?.ang;
        character_mut(world, master)?.curwea = gun_index;
        hold_gun(state, world, gun_index, anchor, state.yy, Aim::Along)?;
    } else {
        hold_gun(state, world, gun_index, anchor, state.xx2, Aim::Against)?;
    }
    Some(())
}

/// A driver whose slot is in use: a dead one destroys the vehicle; a
/// living one steers it, a bot keeping off the ground and walls, and it
/// turns toward the driver's target; the driver rides at its front atom,
/// still. `mc2` is the driver, `u` and `v` the steering factors, `xx`
/// and `yy` the front atom's position and the frame's local `i2` the
/// swap.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39773–39880
#[expect(clippy::float_cmp, reason = "The original compares numbers loosely")]
fn fly(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
    master: f64,
) -> Option<()> {
    hold_driver_subject(state, master)?;
    if character(world, master)?.dead {
        vehicle_mut(world, index)?.hea = 0.0;
    }
    if vehicle(world, index)?.hea > 0.0 {
        if !character(world, master)?.isplayer {
            steer_bot(state, world, index, master)?;
        }
        state.horizontal_contact = 1.0;
        state.vertical_contact = 1.0;
        if vehicle(world, index)?.typ == CORVETTE {
            (state.horizontal_contact, state.vertical_contact) = CORVETTE_STEER;
        }
        push_atoms(state, world, index, master)?;
        let flier = vehicle(world, index)?;
        let tarx = character(world, master)?.tarx;
        let horizontal = flier.position_horizontal;
        if (tarx > horizontal + TURN_MARGIN && flier.side == -1.0)
            || (tarx < horizontal - TURN_MARGIN && flier.side == 1.0)
        {
            let flier = vehicle_mut(world, index)?;
            locals.second_loop_index = flier.b_c;
            flier.b_c = flier.b_c1;
            flier.b_c1 = locals.second_loop_index;
            locals.second_loop_index = flier.b_c2;
            flier.b_c2 = flier.b_c3;
            flier.b_c3 = locals.second_loop_index;
            if tarx > flier.position_horizontal {
                flier.side = 1.0;
            } else {
                flier.side = -1.0;
            }
            events.push(Event::VehicleBodyScale(index, flier.side));
            heading(state, world, index)?;
        }
    } else {
        vehicle_mut(world, index)?.hea = 0.0;
    }
    character_mut(world, master)?.stability = DRIVER_STABILITY;
    let front = vehicle(world, index)?.b_c;
    state.xx = number(&world.atoms.ax, front)?;
    state.yy = number(&world.atoms.ay, front)?;
    let toe = character(world, master)?.b_toe;
    turn_bone3(
        state,
        world,
        toe,
        (state.xx, state.yy),
        (0.0, 0.0),
        BONE_POWER,
    )?;
    let rider = character_mut(world, master)?;
    rider.position_horizontal = state.xx;
    rider.position_vertical = state.yy;
    rider.tox = 0.0;
    rider.toy = 0.0;
    Some(())
}

/// A bot's drone climbs while ground lies within 400 units below; a
/// bot's corvette climbs when the way up ahead is blocked; either dives
/// when the way down ahead is blocked.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39783–39798
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn steer_bot(state: &mut State, world: &mut World, index: f64, master: f64) -> Option<()> {
    let (below, ahead, rise) = BOT_LOOK;
    let flier = vehicle(world, index)?;
    let (kind, horizontal, vertical) = (
        flier.typ,
        flier.position_horizontal,
        flier.position_vertical,
    );
    if kind == DRONE {
        if trace_line(
            state,
            world,
            horizontal,
            vertical,
            horizontal,
            vertical + below,
        )? {
            character_mut(world, master)?.act_movey = 1.0;
        }
    }
    if kind == CORVETTE {
        let act_movex = character(world, master)?.act_movex;
        let is_free = trace_line(
            state,
            world,
            horizontal,
            vertical,
            horizontal + act_movex * ahead,
            vertical - rise,
        )?;
        if !is_free {
            character_mut(world, master)?.act_movey = 1.0;
        }
    }
    let act_movex = character(world, master)?.act_movex;
    let is_free = trace_line(
        state,
        world,
        horizontal,
        vertical,
        horizontal + act_movex * ahead,
        vertical + rise,
    )?;
    if !is_free {
        character_mut(world, master)?.act_movey = -1.0;
    }
    Some(())
}

/// The upper atoms lift and the lower sink, all slow down, the up and
/// down keys climb and the walk keys push, and all four stay awake.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39809–39845
#[expect(clippy::similar_names, reason = "The original's two keys")]
fn push_atoms(state: &State, world: &mut World, index: f64, master: f64) -> Option<()> {
    let gspeed = state.gspeed;
    let (steer_horizontal, steer_vertical) = (state.horizontal_contact, state.vertical_contact);
    let flier = vehicle(world, index)?;
    let atoms_of = [flier.b_c, flier.b_c1, flier.b_c2, flier.b_c3];
    let [front, back, lower_front, lower_back] = atoms_of;
    let driver = character(world, master)?;
    let (act_movex, act_movey) = (driver.act_movex, driver.act_movey);
    let (climb, front_push, back_push) = STEER;
    let atoms = &mut world.atoms;
    *number_mut(&mut atoms.atoy, front)? -= HOVER * gspeed;
    *number_mut(&mut atoms.atoy, back)? -= HOVER * gspeed;
    *number_mut(&mut atoms.atoy, lower_front)? += HOVER * gspeed;
    *number_mut(&mut atoms.atoy, lower_back)? += HOVER * gspeed;
    for atom in atoms_of {
        *number_mut(&mut atoms.atox, atom)? *= js_pow(DAMPING, gspeed);
        *number_mut(&mut atoms.atoy, atom)? *= js_pow(DAMPING, gspeed);
    }
    *number_mut(&mut atoms.atoy, front)? += act_movey * climb * gspeed * steer_vertical;
    *number_mut(&mut atoms.atoy, back)? += act_movey * climb * gspeed * steer_vertical;
    *number_mut(&mut atoms.atox, front)? += act_movex * front_push * gspeed * steer_horizontal;
    *number_mut(&mut atoms.atox, back)? += act_movex * front_push * gspeed * steer_horizontal;
    *number_mut(&mut atoms.atox, lower_front)? += act_movex * back_push * gspeed * steer_horizontal;
    *number_mut(&mut atoms.atox, lower_back)? += act_movex * back_push * gspeed * steer_horizontal;
    for atom in atoms_of {
        set_atom_state(world, atom, ScriptValue::Boolean(true))?;
    }
    for atom in atoms_of {
        set_sleep_time(world, atom, ScriptValue::Number(0.0))?;
    }
    Some(())
}

/// The vehicle is destroyed: its driver, the global `mc2`, dies unseen,
/// its clip and sound, and its explosion at the back atom.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39886–39911
#[expect(
    clippy::float_cmp,
    reason = "The original compares the kind and driver loosely, both numbers"
)]
fn destroy(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &Clock<'_>,
) -> Option<()> {
    vehicle_mut(world, index)?.dead = true;
    if vehicle(world, index)?.master != -1.0 {
        let Some(Subject::Character(driver)) = state.mc2 else {
            return None;
        };
        let rider = world.mens.get_mut(driver)?;
        rider.hea = 0.0;
        rider.visible = false;
        rider.alpha = 0.0;
    }
    let flier = vehicle_mut(world, index)?;
    flier.current_frame = WRECK_FRAME;
    events.push(Event::VehicleFrame(index, WRECK_FRAME));
    events.push(Event::VehicleBodyScale(index, flier.side));
    let sound = if flier.typ == DRONE {
        VehicleSound::DroneDie
    } else {
        VehicleSound::CorvettDie
    };
    crate::positioned_sound::place_sound(
        state,
        events,
        flier.position_horizontal,
        flier.position_vertical,
        crate::positioned_sound::Listing::Listed,
    )?;
    events.push(Event::PlayVehicleSound(
        sound,
        flier.position_horizontal,
        flier.position_vertical,
    ));
    let (drone_blast, corvette_blast) = BLASTS;
    let strength = if flier.typ == DRONE {
        drone_blast
    } else {
        corvette_blast
    };
    let back = flier.b_c1;
    let center = (
        number(&world.atoms.ax, back)?,
        number(&world.atoms.ay, back)?,
    );
    physics_explosion(
        state,
        world,
        events,
        center,
        strength,
        NO_OWNER,
        VEHICLE_SOURCE,
        clock,
    )
}
