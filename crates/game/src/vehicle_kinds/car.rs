//! The car, vehicle kind 0 (frame2.js:38776–38963): two wheels driven by
//! the driver's walk keys, a gun for vehicles on its body, and a wreck
//! whose wheels come off when its health runs out.
use crate::atom::{ElementKey, World};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::bone::turn_bone3;
use crate::contact::{Event, Events, State};
use crate::frame::FrameLocals;
use crate::level_variables::VariableValue;
use crate::projectile::{PointShape, create_point};
use crate::script_value::read;
use crate::vehicle_kinds::blast::{explosion_sound, physics_explosion};
use crate::vehicle_kinds::seat::{SeatCheck, put_in_car, putout_car};
use crate::vehicle_kinds::{
    Aim, BONE_POWER, Clock, GunReach, NO_OWNER, VehicleSound, atom_motion, character,
    character_mut, gun_mut, has_collided, hold_driver_subject, hold_gun, hold_gun_subject, number,
    number_mut, snap_bone, take_vehicle_guns, vehicle, vehicle_mut,
};
use pb2_js_number::{js_atan2, js_cos, js_sin};

/// Reach of a car for guns for vehicles.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38786–38786
const GUN_REACH: GunReach = GunReach {
    side: 100.0,
    above: 100.0,
    below: 100.0,
};

/// Frame of a wrecked car's clip.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38833–38833
const WRECK_FRAME: f64 = 3.0;

/// Height below the body at which the wreck explodes.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38847–38850
const BLAST_DROP: f64 = 30.0;

/// Size, power and damage of the wreck's explosion.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38850–38850
const BLAST: (f64, f64, f64) = (300.0, 20.0, 100.0);

/// Source text of the explosion, `$ОМНоT`.
///
/// Original: `$ОМНоT`, game/scripts/frame2.js:38850–38850
pub(crate) const VEHICLE_SOURCE: &str = "vehicle";

/// Upward kicks of the body atoms and the wheels as the car is wrecked:
/// `b_c`, `b_c2`, `b_c3`, `b_w1`, `b_w2`.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38852–38857
const WRECK_KICKS: [f64; 5] = [10.0, 15.0, 5.0, 8.0, 6.0];

/// Material of the loose wheels.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38859–38860
const LOOSE_WHEEL_MATERIAL: f64 = 4.0;

/// Radius and material of the axles a wreck keeps where its wheels were.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38862–38866
const AXLE: (f64, f64) = (8.0, 5.0);

/// Push of a wheel per walk key and tick.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38894–38903
const WHEEL_PUSH: f64 = 3.0;

/// Box around a car in which the local player gets in: to each side,
/// above and below.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38921–38921
const ENTRY_REACH: (f64, f64) = (200.0, 100.0);

/// Driver stability while driving.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38882–38882
pub(crate) const DRIVER_STABILITY: f64 = -0.1;

/// Turn of the body clip at heading 0, in degrees, and degrees per half
/// turn.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38962–38962
pub(crate) const BODY_TURN: (f64, f64) = (270.0, 180.0);

/// A car's tick: its heading in the global `xx` from the second wheel to
/// the first, its gun, its wreck or its driver, then its position and its
/// clips. `clock` is `getTimer()` for the wreck's explosion.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38776–38963
#[expect(clippy::float_cmp, reason = "The original compares numbers loosely")]
pub fn update_car(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
    clock: &Clock<'_>,
) -> Option<()> {
    let car = vehicle(world, index)?;
    let (first_wheel, second_wheel) = (car.b_w1, car.b_w2);
    state.xx = js_atan2(
        number(&world.atoms.ax, first_wheel)? - number(&world.atoms.ax, second_wheel)?,
        number(&world.atoms.ay, first_wheel)? - number(&world.atoms.ay, second_wheel)?,
    );
    if vehicle(world, index)?.wep0 == -1.0 {
        take_vehicle_guns(state, world, events, locals, index, GUN_REACH)?;
    } else {
        aim_gun(state, world, events, index)?;
    }
    if vehicle(world, index)?.hea <= 0.0 {
        if !vehicle(world, index)?.dead {
            wreck(state, world, events, index, clock)?;
        }
    } else {
        drive(state, world, events, index)?;
    }
    let heading = state.xx;
    place(world, events, index, heading)
}

/// The gun follows the driver's aim and faces the side it aims at; a dead
/// driver gets out. Without a driver it faces the car's side and points
/// back along the heading. `mc2` is the gun, `yy` the aim.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38795–38824
#[expect(
    clippy::float_cmp,
    clippy::if_not_else,
    reason = "The original compares the driver loosely and tests it first"
)]
fn aim_gun(state: &mut State, world: &mut World, events: &mut Events, index: f64) -> Option<()> {
    let car = vehicle(world, index)?;
    let (gun_index, master, side, body) = (car.wep0, car.master, car.side, car.b_c);
    hold_gun_subject(state, gun_index)?;
    if master != -1.0 {
        state.yy = character(world, master)?.ang;
        character_mut(world, master)?.curwea = gun_index;
        if js_sin(state.yy) > 0.0 {
            gun_mut(world, gun_index)?.clip.scale_y = VariableValue::Number(1.0);
        } else {
            gun_mut(world, gun_index)?.clip.scale_y = VariableValue::Number(-1.0);
        }
        hold_gun(state, world, gun_index, body, state.yy, Aim::Along)?;
        if character(world, master)?.dead {
            putout_car(state, world, events, index, SeatCheck::Checked)?;
        }
    } else {
        gun_mut(world, gun_index)?.clip.scale_y = VariableValue::Number(side);
        hold_gun(state, world, gun_index, body, state.xx, Aim::Against)?;
    }
    Some(())
}

/// The car is wrecked: its clip and sound, the driver gets out, the
/// explosion, its atoms kicked up, and loose wheels made where the wheels
/// were while the axles stay, small and square.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38831–38870
///
/// # Quirk
/// The second loose wheel takes the first wheel's speed (38860).
#[expect(
    clippy::float_cmp,
    reason = "The original compares the driver loosely, both numbers"
)]
fn wreck(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &Clock<'_>,
) -> Option<()> {
    let car = vehicle_mut(world, index)?;
    car.dead = true;
    car.current_frame = WRECK_FRAME;
    events.push(Event::VehicleFrame(index, WRECK_FRAME));
    crate::positioned_sound::place_sound(
        state,
        events,
        car.position_horizontal,
        car.position_vertical,
        crate::positioned_sound::Listing::Listed,
    )?;
    events.push(Event::PlayVehicleSound(
        VehicleSound::SteelHard,
        car.position_horizontal,
        car.position_vertical,
    ));
    events.push(Event::VehicleBodyScale(index, car.side));
    if car.master != -1.0 {
        putout_car(state, world, events, index, SeatCheck::Checked)?;
    }
    let body = vehicle(world, index)?.b_c;
    let horizontal = number(&world.atoms.ax, body)?;
    let vertical = number(&world.atoms.ay, body)? + BLAST_DROP;
    explosion_sound(state, world, events, horizontal, vertical)?;
    let horizontal = number(&world.atoms.ax, body)?;
    let vertical = number(&world.atoms.ay, body)? + BLAST_DROP;
    physics_explosion(
        state,
        world,
        events,
        (horizontal, vertical),
        BLAST,
        NO_OWNER,
        VEHICLE_SOURCE,
        clock,
    )?;
    let car = vehicle(world, index)?;
    let kicked = [car.b_c, car.b_c2, car.b_c3, car.b_w1, car.b_w2];
    let (first_wheel, second_wheel) = (car.b_w1, car.b_w2);
    for (atom, kick) in kicked.into_iter().zip(WRECK_KICKS) {
        *number_mut(&mut world.atoms.atoy, atom)? -= kick;
    }
    let (radius, material) = AXLE;
    let owner = state.owner_base_vehicles + index;
    let (horizontal, vertical, speed_horizontal, speed_vertical) = atom_motion(world, first_wheel)?;
    let first_shape = PointShape {
        speed_horizontal,
        speed_vertical,
        radius: number(&world.atoms.arad, first_wheel)?,
        round: true,
        material: LOOSE_WHEEL_MATERIAL,
        owner,
    };
    let first_loose = create_point(state, world, horizontal, vertical, first_shape)?;
    vehicle_mut(world, index)?.b_w1b = Some(first_loose);
    let (horizontal, vertical, _, _) = atom_motion(world, second_wheel)?;
    let (_, _, speed_horizontal, speed_vertical) = atom_motion(world, first_wheel)?;
    let second_shape = PointShape {
        speed_horizontal,
        speed_vertical,
        radius: number(&world.atoms.arad, second_wheel)?,
        round: true,
        material: LOOSE_WHEEL_MATERIAL,
        owner,
    };
    let second_loose = create_point(state, world, horizontal, vertical, second_shape)?;
    vehicle_mut(world, index)?.b_w2b = Some(second_loose);
    *number_mut(&mut world.atoms.arad, first_wheel)? = radius;
    *number_mut(&mut world.atoms.arad, second_wheel)? = radius;
    *number_mut(&mut world.atoms.amat, first_wheel)? = material;
    *number_mut(&mut world.atoms.amat, second_wheel)? = material;
    *world
        .atoms
        .around
        .get_mut(crate::atom::slot(first_wheel)?)? = false;
    *world
        .atoms
        .around
        .get_mut(crate::atom::slot(second_wheel)?)? = false;
    Some(())
}

/// The driver sits in the car, crouched on its seat; its walk keys turn
/// the wheels on the ground or asleep; the local player's use key gets
/// it out. Without a driver, the local player gets in with the use key
/// when it stands near. `mc2` is the driver.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38876–38932
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::if_not_else,
    reason = "Keep the original loose comparisons of numbers, nested tests and branches"
)]
fn drive(state: &mut State, world: &mut World, events: &mut Events, index: f64) -> Option<()> {
    let car = vehicle(world, index)?;
    let master = car.master;
    if master != -1.0 {
        let (side, body, seat) = (car.side, car.b_c, car.b_c3);
        hold_driver_subject(state, master)?;
        let driver = character_mut(world, master)?;
        driver.stability = DRIVER_STABILITY;
        driver.side = side;
        let (leg1, leg2, driver_body, ch_body) =
            (driver.b_leg1, driver.b_leg2, driver.b_body, driver.ch_body);
        snap_bone(state, world, leg1, seat)?;
        snap_bone(state, world, leg2, seat)?;
        let (_, _, seat_speed_horizontal, seat_speed_vertical) = atom_motion(world, seat)?;
        let target = (
            number(&world.atoms.ax, body)?,
            number(&world.atoms.ay, body)? - number(&world.chains.chdef, ch_body)?,
        );
        turn_bone3(
            state,
            world,
            driver_body,
            target,
            (seat_speed_horizontal, seat_speed_vertical),
            BONE_POWER,
        )?;
        if character(world, master)?.act_movex != 0.0 {
            let push = state.gspeed;
            let car = vehicle(world, index)?;
            for wheel in [car.b_w1, car.b_w2] {
                push_wheel(state, world, index, master, wheel, push)?;
            }
        }
        if state.key_pick
            && character(world, master)?.hea > 0.0
            && vehicle(world, index)?.master == state.mp_myid
        {
            putout_car(state, world, events, index, SeatCheck::Checked)?;
        }
    } else {
        if state.key_pick && character(world, state.mp_myid)?.hea > 0.0 {
            let car = vehicle(world, index)?;
            let local = character(world, state.mp_myid)?;
            let (side_reach, height_reach) = ENTRY_REACH;
            if local.position_horizontal > car.position_horizontal - side_reach
                && local.position_horizontal < car.position_horizontal + side_reach
                && local.position_vertical > car.position_vertical - height_reach
                && local.position_vertical < car.position_vertical + height_reach
            {
                if local.stability >= 1.0 {
                    state.key_pick = false;
                    put_in_car(
                        state,
                        world,
                        events,
                        state.mp_myid,
                        index,
                        SeatCheck::Checked,
                    )?;
                }
            }
        }
    }
    Some(())
}

/// A wheel on the ground or asleep is pushed along the heading by the
/// driver's walk key and woken.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38892–38907
fn push_wheel(
    state: &State,
    world: &mut World,
    index: f64,
    master: f64,
    wheel: impl ElementKey,
    push: f64,
) -> Option<()> {
    let is_driven =
        has_collided(world, wheel) || read(&world.atoms.aio, wheel).loosely_equals_boolean(false);
    if is_driven {
        let act_movex = character(world, master)?.act_movex;
        let side = vehicle(world, index)?.side;
        *number_mut(&mut world.atoms.atox, wheel)? -=
            js_sin(state.xx) * WHEEL_PUSH * act_movex * side * push;
        let act_movex = character(world, master)?.act_movex;
        let side = vehicle(world, index)?.side;
        *number_mut(&mut world.atoms.atoy, wheel)? -=
            js_cos(state.xx) * WHEEL_PUSH * act_movex * side * push;
        wake_up_atom(world, wheel, SleepTimer::Reset)?;
    }
    Some(())
}

/// The car takes its body's position; its wheel clips follow the wheels,
/// or the loose wheels of a wreck, and the body clip turns with the
/// heading, the global `xx`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38935–38962
fn place(world: &mut World, events: &mut Events, index: f64, heading: f64) -> Option<()> {
    let body = vehicle(world, index)?.b_c;
    let horizontal = number(&world.atoms.ax, body)?;
    let vertical = number(&world.atoms.ay, body)?;
    let car = vehicle_mut(world, index)?;
    car.position_horizontal = horizontal;
    car.position_vertical = vertical;
    let wheels = if car.dead {
        (car.b_w1b, car.b_w2b)
    } else {
        (car.b_w1, car.b_w2)
    };
    let (first, second) = wheels;
    let atoms = &world.atoms;
    let first_horizontal = number(&atoms.ax, first)? - number(&atoms.ax, body)?;
    let first_vertical = number(&atoms.ay, first)? - number(&atoms.ay, body)?;
    let second_horizontal = number(&atoms.ax, second)? - number(&atoms.ax, body)?;
    let second_vertical = number(&atoms.ay, second)? - number(&atoms.ay, body)?;
    events.push(Event::PlaceCarWheels(
        index,
        [
            first_horizontal,
            first_vertical,
            (horizontal + first_horizontal) * 1.0,
            second_horizontal,
            second_vertical,
            (horizontal + second_horizontal) * 1.0,
        ],
    ));
    let (at_zero, half_turn) = BODY_TURN;
    events.push(Event::VehicleBodyTurn(
        index,
        at_zero - heading / core::f64::consts::PI * half_turn,
    ));
    Some(())
}
