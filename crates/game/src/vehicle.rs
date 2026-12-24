//! The vehicle loop of the game loop (frame2.js:38754–40520): each
//! vehicle in use near the view, driven or in multiplayer a ledge, runs
//! the logic of its kind, then its health bar and visibility follow.
//! Kinds 0 to 5 and 7 are cars, walkers, boxes, drones and ropes; kind 6
//! is a ledge players hang on and climb.
use crate::atom::{ElementKey, Vehicle, World, element, slot};
use crate::contact::{Event, Events, Player, State, Subject, js_max, js_min};
use crate::frame::FrameLocals;
use crate::map_load::level::ClipRef;
use crate::physics::{dist2_d, get_lite_phys, math_abs};
use crate::script_value::{ScriptValue, read, write};
use pb2_js_number::{js_pow, js_sqrt};

/// Margin around the render bounds within which a vehicle runs.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38759–38762
const VEHICLE_MARGIN: f64 = 400.0;

/// Kind of a ledge.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:40148–40148
const LEDGE: f64 = 6.0;

/// Speed of a ledge's door above which its riders fall off, and the rest
/// that follows.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40175–40178
const LEDGE_JERK: (f64, f64) = (50.0, 30.0);

/// Distance from the ledge within which a body is grabbed, and the
/// largest speed difference from the ledge's.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40204–40208
const GRAB_REACH: (f64, f64) = (50.0, 14.0);

/// Least vertical speed, above the ledge's, of a body that is grabbed.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:40210–40210
const GRAB_FALL_SPEED: f64 = 0.2;

/// Offset of the two box tests of a ledge on a door.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40212–40212
const LEDGE_PROBE: f64 = 5.0;

/// Stability a rider is held at most.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:40239–40240
const RIDER_STABILITY: f64 = -0.1;

/// Stability below which a rider lets go.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:40266–40266
const LET_GO_STABILITY: f64 = -0.3;

/// Rest after a rider lets go, and after one climbs up.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40275, 40340
const LEDGE_REST: (f64, f64) = (60.0, 30.0);

/// Fields of a rider other than its atoms, read together.
struct Rider {
    idd: f64,
    isplayer: bool,
    act_movey: f64,
    act_movex: f64,
    side: f64,
    dead: bool,
    stability: f64,
    atoms: RiderAtoms,
}

/// The atoms of a rider.
#[derive(Clone, Copy)]
struct RiderAtoms {
    arm1: Option<f64>,
    arm2: Option<f64>,
    body: Option<f64>,
    toe: Option<f64>,
    leg1: Option<f64>,
    leg2: Option<f64>,
    head_start: Option<f64>,
    head_end: Option<f64>,
}

impl Rider {
    fn from_player(character: &Player) -> Self {
        Self {
            idd: character.idd,
            isplayer: character.isplayer,
            act_movey: character.act_movey,
            act_movex: character.act_movex,
            side: character.side,
            dead: character.dead,
            stability: character.stability,
            atoms: RiderAtoms {
                arm1: character.b_arm1,
                arm2: character.b_arm2,
                body: character.b_body,
                toe: character.b_toe,
                leg1: character.b_leg1,
                leg2: character.b_leg2,
                head_start: character.b_head_start,
                head_end: character.b_head_end,
            },
        }
    }
}

fn vehicle(world: &World, index: f64) -> Option<&Vehicle> {
    world.vehicles.get(slot(index)?)
}

fn vehicle_mut(world: &mut World, index: f64) -> Option<&mut Vehicle> {
    world.vehicles.get_mut(slot(index)?)
}

fn atom_mut(list: &mut [f64], atom: impl ElementKey) -> Option<&mut f64> {
    list.get_mut(slot(atom)?)
}

/// Run each vehicle in use; the loop variable is the frame's local `i`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38754–38767
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40476–40520
///
/// # Incomplete
/// The health fix of multiplayer (38768–38774) is not translated: in
/// multiplayer a vehicle that runs returns `None`. `clock` is
/// `getTimer()`, which the explosions of a destroyed car (38850), walker
/// (39068), drone or corvette (39906–39908) read.
pub fn update_vehicles(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    frame_time: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let mut index = 0.0;
    locals.loop_index = Some(index);
    while index < state.vehiclestotal {
        if vehicle(world, index)?.io {
            update_vehicle(state, world, events, locals, index, frame_time, clock)?;
        }
        index += 1.0;
        locals.loop_index = Some(index);
    }
    Some(())
}

/// The loop body for a vehicle in use.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38756–38767
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40476–40520
#[expect(
    clippy::float_cmp,
    reason = "The original compares the driver loosely, both numbers"
)]
fn update_vehicle(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
    frame_time: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let mut shown = false;
    let current = vehicle(world, index)?;
    let is_near = current.position_horizontal > state.render_min_x - VEHICLE_MARGIN
        && current.position_horizontal < state.render_max_x + VEHICLE_MARGIN
        && current.position_vertical > state.render_min_y - VEHICLE_MARGIN
        && current.position_vertical < state.render_max_y + VEHICLE_MARGIN;
    let is_run = is_near
        || (current.master != -1.0 && read(&world.atoms.aactive, current.master).is_truthy())
        || (current.typ == LEDGE && state.mp_mode);
    if is_run {
        state.mc = ClipRef::Vehicle(slot(index)?);
        write(
            &mut world.atoms.aactive,
            index + state.owner_base_vehicles,
            ScriptValue::Boolean(true),
        )?;
        if state.mp_mode {
            return None;
        }
        run_kind(state, world, events, locals, index, clock)?;
        let current = vehicle(world, index)?;
        events.push(Event::UpdateVehicleHealthBar(
            index,
            current.hea,
            current.hmax,
            state.gspeed,
        ));
        shown = current.shown;
        events.push(Event::SampleVehicleClips(index, frame_time));
    } else {
        write(
            &mut world.atoms.aactive,
            index + state.owner_base_vehicles,
            ScriptValue::Boolean(false),
        )?;
    }
    events.push(Event::VehicleVisible(index, shown));
    Some(())
}

/// The logic of the vehicle's kind, tested in the original's order: the
/// car and the walker each by their own `if`, then one chain from the
/// capsule to the ledge.
///
/// `clock` is `getTimer()`, which the kinds' explosions read.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38776–40148
#[expect(
    clippy::float_cmp,
    reason = "The original compares the kind loosely, both numbers"
)]
fn run_kind(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let shared = core::cell::RefCell::new(clock);
    let timer = || (shared.borrow_mut())();
    if vehicle(world, index)?.typ == 0.0 {
        crate::vehicle_kinds::car::update_car(state, world, events, locals, index, &timer)?;
    }
    if vehicle(world, index)?.typ == 1.0 {
        crate::vehicle_kinds::walker::update_walker(state, world, events, locals, index, &timer)?;
    }
    let kind = vehicle(world, index)?.typ;
    if kind == 2.0 {
        crate::vehicle_kinds::capsule::update_capsule(state, world, events, locals, index)?;
    } else if kind == 3.0 {
        crate::vehicle_kinds::gun_box::update_gun_box(state, world, events, locals, index)?;
    } else if kind == 4.0 || kind == 7.0 {
        crate::vehicle_kinds::drone::update_drone(state, world, events, locals, index, &timer)?;
    } else if kind == 5.0 {
        crate::vehicle_kinds::rope::update_rope(state, world, events, locals, index)?;
    } else if kind == LEDGE {
        update_ledge(state, world, events, locals, index)?;
    }
    Some(())
}

/// A ledge follows its door; a jerk of the door drops its riders. Once
/// rested it grabs falling players beside it, then it holds, lifts and
/// lets go of its riders.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40149–40475
fn update_ledge(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<()> {
    let door_speed = follow_door(state, world, locals, index)?;
    let ledge = vehicle_mut(world, index)?;
    if ledge.resttim > 0.0 {
        ledge.resttim -= state.gspeed2;
    }
    if ledge.resttim <= 0.0 {
        grab_players(state, world, locals, index, door_speed)?;
    }
    let mut rider = 0;
    while rider < vehicle(world, index)?.riders.len() {
        let rider_slot = *vehicle(world, index)?.riders.get(rider)?;
        let idd = world.mens.get(rider_slot)?.idd;
        if read(&world.atoms.aactive, idd).is_truthy() {
            hold_rider(state, world, events, index, rider_slot, door_speed)?;
        }
        rider += 1;
    }
    Some(())
}

/// A ledge on a door takes the door's edge on its side and its speed; a
/// move of more than 50 units per tick drops the riders and rests it.
/// Returns the door's speed, 0 without a door.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40150–40188
#[expect(
    clippy::float_cmp,
    reason = "The original compares the door and the side loosely, both numbers"
)]
fn follow_door(
    state: &State,
    world: &mut World,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<(f64, f64)> {
    let mut door_speed = (0.0, 0.0);
    locals.door_speed_horizontal = Some(0.0);
    locals.door_speed_vertical = Some(0.0);
    let ledge = vehicle(world, index)?;
    if ledge.attached != -1.0 {
        let mut moved_horizontal = ledge.position_horizontal;
        let mut moved_vertical = ledge.position_vertical;
        locals.ledge_move_horizontal = Some(moved_horizontal);
        locals.ledge_move_vertical = Some(moved_vertical);
        let door = state.doors.get(slot(ledge.attached)?)?;
        let horizontal = if ledge.side == 1.0 {
            door.position_horizontal
        } else {
            door.position_horizontal + door.width
        };
        let vertical = door.position_vertical;
        door_speed = (door.tox, door.toy);
        locals.door_speed_horizontal = Some(door.tox);
        locals.door_speed_vertical = Some(door.toy);
        let ledge = vehicle_mut(world, index)?;
        ledge.position_horizontal = horizontal;
        ledge.position_vertical = vertical;
        if !ledge.riders.is_empty() {
            moved_horizontal -= ledge.position_horizontal;
            moved_vertical -= ledge.position_vertical;
            locals.ledge_move_horizontal = Some(moved_horizontal);
            locals.ledge_move_vertical = Some(moved_vertical);
            let speed = dist2_d(moved_horizontal, moved_vertical, 0.0, 0.0) / state.gspeed;
            locals.ledge_speed = Some(speed);
            let (jerk, rest) = LEDGE_JERK;
            if speed > jerk {
                ledge.resttim = rest;
                drop_riders(world, index)?;
            }
        }
    }
    Some(door_speed)
}

/// `$AeA1Оe(player)`: a player not yet on the list is added, and holds
/// the ledge.
///
/// Original: anonymous method, game/scripts/frame2.js:15511–15536
///
/// # Quirk
/// A player already holding a vehicle (15513–15526) or on the list
/// (15530–15531) runs only the statement `8;`.
fn add_rider(world: &mut World, index: f64, rider_slot: usize) -> Option<()> {
    let ledge = vehicle_mut(world, index)?;
    if !ledge.riders.contains(&rider_slot) {
        ledge.riders.push(rider_slot);
    }
    let idd = ledge.idd;
    world.mens.get_mut(rider_slot)?.holding_vehicle = idd;
    Some(())
}

/// `$oАOТТI(player)`: the player leaves the list and holds nothing.
///
/// Original: anonymous method, game/scripts/frame2.js:15538–15552
///
/// # Quirk
/// A player holding another vehicle (15540–15543) or not on the list
/// (15548–15549) runs only the statement `8;`.
pub(crate) fn remove_rider(world: &mut World, index: f64, rider_slot: usize) -> Option<()> {
    let ledge = vehicle_mut(world, index)?;
    if let Some(position) = ledge.riders.iter().position(|found| *found == rider_slot) {
        ledge.riders.remove(position);
    }
    world.mens.get_mut(rider_slot)?.holding_vehicle = -1.0;
    Some(())
}

/// `$НоH0lM()`: every rider is removed, first to last.
///
/// Original: anonymous method, game/scripts/frame2.js:15554–15558
fn drop_riders(world: &mut World, index: f64) -> Option<()> {
    while let Some(first) = vehicle(world, index)?.riders.first().copied() {
        remove_rider(world, index, first)?;
    }
    Some(())
}

/// A rested ledge grabs each living, falling player on foot who faces it,
/// is behind its edge within 50 units, moves toward it or down, is not
/// pressing up, falls faster than the ledge, and holds nothing; on a door
/// both box probes must hit. The use key keeps the local player from
/// grabbing. The loop variable is the frame's local `i2`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40191–40229
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons of numbers and nested tests"
)]
fn grab_players(
    state: &mut State,
    world: &mut World,
    locals: &mut FrameLocals,
    index: f64,
    door_speed: (f64, f64),
) -> Option<()> {
    let mut player_index = 0.0;
    locals.second_loop_index = Some(player_index);
    while player_index < state.playerstotal {
        if !state.key_pick || player_index != state.mp_myid {
            if may_grab(state, world, index, player_index, door_speed)? {
                add_rider(world, index, slot(player_index)?)?;
                if state.mp_mode {
                    if player_index == state.mp_myid {
                        state.mp_last_linked = index;
                    }
                }
            }
        }
        player_index += 1.0;
        locals.second_loop_index = Some(player_index);
    }
    Some(())
}

/// The nested tests of one player of [`grab_players`], in their order.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40198–40214
#[expect(
    clippy::float_cmp,
    clippy::neg_cmp_op_on_partial_ord,
    reason = "The original compares numbers loosely and strictly; a failed test of NaN is kept"
)]
fn may_grab(
    state: &mut State,
    world: &World,
    index: f64,
    player_index: f64,
    door_speed: (f64, f64),
) -> Option<bool> {
    let (reach, speed_reach) = GRAB_REACH;
    let (door_horizontal, door_vertical) = door_speed;
    let ledge = vehicle(world, index)?;
    let character = world.mens.get(slot(player_index)?)?;
    if character.key_fall
        || !read(&world.atoms.aactive, player_index).is_truthy()
        || character.dead
        || character.incar != -1.0
        || character.side != ledge.side
    {
        return Some(false);
    }
    let is_behind = (character.position_horizontal < ledge.position_horizontal
        && ledge.side == 1.0)
        || (character.position_horizontal > ledge.position_horizontal && ledge.side == -1.0);
    if !is_behind {
        return Some(false);
    }
    let body = character.b_body;
    let body_horizontal = element(&world.atoms.ax, body)?;
    let body_vertical = element(&world.atoms.ay, body)?;
    let distance = dist2_d(
        ledge.position_horizontal,
        ledge.position_vertical,
        body_horizontal,
        body_vertical,
    );
    if !(distance < reach) {
        return Some(false);
    }
    if !(character.act_movey == -1.0 || character.act_movex == ledge.side) {
        return Some(false);
    }
    if character.act_movey == 1.0 {
        return Some(false);
    }
    let speed_horizontal = element(&world.atoms.atox, body)?;
    let speed_vertical = element(&world.atoms.atoy, body)?;
    if !(dist2_d(
        speed_horizontal,
        speed_vertical,
        door_horizontal,
        door_vertical,
    ) < speed_reach)
    {
        return Some(false);
    }
    if !(body_vertical > ledge.position_vertical) {
        return Some(false);
    }
    if !(speed_vertical > GRAB_FALL_SPEED + door_vertical) {
        return Some(false);
    }
    if character.stand {
        return Some(false);
    }
    let is_clear = if ledge.attached == -1.0 {
        true
    } else {
        let (ledge_horizontal, ledge_vertical) =
            (ledge.position_horizontal, ledge.position_vertical);
        let side = ledge.side;
        state.spatial.trace_point_only_boxes(
            ledge_horizontal + side * LEDGE_PROBE,
            ledge_vertical - LEDGE_PROBE,
            &mut state.tracep,
        )? && state.spatial.trace_point_only_boxes(
            ledge_horizontal - side * LEDGE_PROBE,
            ledge_vertical + LEDGE_PROBE,
            &mut state.tracep,
        )?
    };
    if !is_clear {
        return Some(false);
    }
    let rider_slot = slot(player_index)?;
    if ledge.riders.contains(&rider_slot) {
        return Some(false);
    }
    Some(character.holding_vehicle == -1.0)
}

/// Hold one rider: its back hand on the ledge, then it lets go (pressing
/// up or away, the fall key, dead or knocked), or climbs while it pushes
/// toward the ledge or is a bot, or is pressed against it; its body is
/// pulled level with the ledge and kept behind the edge. `mc2` is the
/// rider and `xx2`, `yy2` and `u` the time factors.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40235–40473
#[expect(
    clippy::float_cmp,
    reason = "The original compares numbers loosely and strictly"
)]
fn hold_rider(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    rider_slot: usize,
    door_speed: (f64, f64),
) -> Option<()> {
    state.mc2 = Some(Subject::Character(rider_slot));
    let character = world.mens.get_mut(rider_slot)?;
    if character.stability > RIDER_STABILITY {
        character.stability = RIDER_STABILITY;
    }
    let rider = Rider::from_player(character);
    let ledge = vehicle(world, index)?;
    let (ledge_horizontal, ledge_vertical) = (ledge.position_horizontal, ledge.position_vertical);
    let (door_horizontal, door_vertical) = door_speed;
    let atoms = &mut world.atoms;
    *atom_mut(&mut atoms.ax, rider.atoms.arm2)? = ledge_horizontal;
    *atom_mut(&mut atoms.ay, rider.atoms.arm2)? = ledge_vertical;
    if get_lite_phys(state.lite_phys) {
        *atom_mut(&mut atoms.lax, rider.atoms.arm2)? = ledge_horizontal;
        *atom_mut(&mut atoms.lay, rider.atoms.arm2)? = ledge_vertical;
    }
    *atom_mut(&mut atoms.atox, rider.atoms.arm2)? = door_horizontal;
    *atom_mut(&mut atoms.atoy, rider.atoms.arm2)? = door_vertical;
    if rider.idd == state.mp_myid {
        state.xx2 = js_sqrt(state.gspeed2);
    } else {
        state.xx2 = js_sqrt(state.gspeed);
    }
    state.yy2 = state.xx2;
    state.horizontal_contact = state.xx2 * 2.0;
    state.xx2 *= 1.5;
    let lets_go = (rider.isplayer
        && (rider.act_movey == 1.0
            || rider.act_movex == -rider.side
            || (state.key_fall && rider.idd == state.mp_myid)))
        || rider.dead
        || rider.stability < LET_GO_STABILITY;
    if lets_go {
        *atom_mut(&mut world.atoms.atoy, rider.atoms.toe)? += 0.5;
        if rider.idd == state.mp_myid {
            state.key_fall = false;
        }
        let (let_go_rest, _) = LEDGE_REST;
        vehicle_mut(world, index)?.resttim = let_go_rest;
        remove_rider(world, index, rider_slot)?;
    } else {
        climb(state, world, events, index, rider_slot, &rider, door_speed)?;
        pull_level(state, world, &rider, ledge_vertical)?;
    }
    keep_behind_edge(state, world, &rider, ledge_horizontal, door_horizontal)
}

/// A rider pushing toward the ledge, a bot, or the local player with the
/// use key climbs while its toe is behind the edge, else its toe is
/// pushed to it.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40283–40395
#[expect(
    clippy::float_cmp,
    reason = "The original compares numbers loosely and strictly"
)]
fn climb(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    rider_slot: usize,
    rider: &Rider,
    door_speed: (f64, f64),
) -> Option<()> {
    let pushes = !rider.isplayer
        || rider.act_movey == -1.0
        || rider.act_movex == rider.side
        || (state.key_pick && rider.idd == state.mp_myid);
    if !pushes {
        return Some(());
    }
    let ledge = vehicle(world, index)?;
    let (ledge_horizontal, ledge_vertical) = (ledge.position_horizontal, ledge.position_vertical);
    let ledge_side = ledge.side;
    let toe_horizontal = element(&world.atoms.ax, rider.atoms.toe)?;
    let is_behind = (toe_horizontal < ledge_horizontal + 5.0 && rider.side == 1.0)
        || (toe_horizontal > ledge_horizontal - 5.0 && rider.side == -1.0);
    if is_behind {
        lift(state, world, rider)?;
        let leg1_speed = element(&world.atoms.atox, rider.atoms.leg1)?;
        let leg2_speed = element(&world.atoms.atox, rider.atoms.leg2)?;
        if math_abs(leg1_speed) < 2.0 || math_abs(leg2_speed) < 2.0 {
            raise_body(state, world, rider, ledge_side)?;
            let toe_vertical = element(&world.atoms.ay, rider.atoms.toe)?;
            let leg1_vertical = element(&world.atoms.ay, rider.atoms.leg1)?;
            let leg2_vertical = element(&world.atoms.ay, rider.atoms.leg2)?;
            if toe_vertical < ledge_vertical - 5.0
                || (leg1_vertical < ledge_vertical || leg2_vertical < ledge_vertical)
            {
                climb_up(
                    state,
                    world,
                    events,
                    index,
                    rider_slot,
                    (ledge_horizontal, ledge_vertical),
                    door_speed,
                )?;
            }
        }
    } else if rider.side == 1.0 {
        *atom_mut(&mut world.atoms.atox, rider.atoms.toe)? -= 0.3 * state.xx2;
    } else {
        *atom_mut(&mut world.atoms.atox, rider.atoms.toe)? += 0.3 * state.xx2;
    }
    Some(())
}

/// The toe and body rise.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40287–40296
fn lift(state: &State, world: &mut World, rider: &Rider) -> Option<()> {
    let speed = state.xx2;
    let step = state.horizontal_contact;
    let atoms = &mut world.atoms;
    *atom_mut(&mut atoms.atoy, rider.atoms.toe)? -= 0.5 * speed;
    *atom_mut(&mut atoms.atoy, rider.atoms.body)? -= 0.5 * speed;
    *atom_mut(&mut atoms.ay, rider.atoms.toe)? -= 2.0 * step;
    *atom_mut(&mut atoms.ay, rider.atoms.body)? -= 3.0 * step;
    if get_lite_phys(state.lite_phys) {
        *atom_mut(&mut atoms.lay, rider.atoms.toe)? -= 2.0 * step;
        *atom_mut(&mut atoms.lay, rider.atoms.body)? -= 3.0 * step;
    }
    Some(())
}

/// With a leg slow, the body, toe and head slow down and rise, leaning
/// over the ledge.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40301–40335
fn raise_body(state: &State, world: &mut World, rider: &Rider, ledge_side: f64) -> Option<()> {
    let speed = state.xx2;
    let step = state.horizontal_contact;
    let keep = js_pow(0.7, state.yy2);
    let atoms = &mut world.atoms;
    let parts = rider.atoms;
    *atom_mut(&mut atoms.atoy, parts.body)? *= keep;
    *atom_mut(&mut atoms.atoy, parts.toe)? *= js_pow(0.7, state.yy2);
    *atom_mut(&mut atoms.atoy, parts.head_start)? *= js_pow(0.7, state.yy2);
    *atom_mut(&mut atoms.atoy, parts.head_end)? *= js_pow(0.7, state.yy2);
    *atom_mut(&mut atoms.atoy, parts.body)? -= speed;
    *atom_mut(&mut atoms.ay, parts.body)? -= step;
    *atom_mut(&mut atoms.atoy, parts.head_start)? -= 0.6 * speed;
    *atom_mut(&mut atoms.ay, parts.head_start)? -= 0.6 * step;
    *atom_mut(&mut atoms.atox, parts.head_start)? += ledge_side * 0.8 * speed;
    *atom_mut(&mut atoms.atoy, parts.head_end)? -= 0.6 * speed;
    *atom_mut(&mut atoms.ay, parts.head_end)? -= 0.6 * step;
    *atom_mut(&mut atoms.atox, parts.head_end)? += ledge_side * speed;
    *atom_mut(&mut atoms.atoy, parts.toe)? -= speed;
    *atom_mut(&mut atoms.ay, parts.toe)? -= step;
    if !get_lite_phys(state.lite_phys) {
        *atom_mut(&mut atoms.atox, parts.body)? += ledge_side * 0.7 * speed;
        *atom_mut(&mut atoms.atox, parts.toe)? += ledge_side * 0.5 * speed;
    }
    if get_lite_phys(state.lite_phys) {
        *atom_mut(&mut atoms.lay, parts.body)? -= step;
        *atom_mut(&mut atoms.lay, parts.toe)? -= step;
        *atom_mut(&mut atoms.lay, parts.head_start)? -= 0.6 * step;
        *atom_mut(&mut atoms.lay, parts.head_end)? -= 0.6 * step;
    }
    Some(())
}

/// The rider is on top: it leaves the list, the ledge rests, and it
/// stands crouched on the ledge with the door's speed; its clips move by
/// the same offset (`u`, `v`).
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40339–40383
fn climb_up(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    rider_slot: usize,
    ledge_position: (f64, f64),
    door_speed: (f64, f64),
) -> Option<()> {
    let (ledge_horizontal, ledge_vertical) = ledge_position;
    let (_, climb_rest) = LEDGE_REST;
    vehicle_mut(world, index)?.resttim = climb_rest;
    remove_rider(world, index, rider_slot)?;
    let sitmax = state.sitmax;
    let character = world.mens.get_mut(rider_slot)?;
    character.stability = 0.5;
    character.sit = 1.0;
    (character.tox, character.toy) = door_speed;
    state.horizontal_contact =
        ledge_horizontal + character.side * 5.0 * character.scale - character.position_horizontal;
    state.vertical_contact =
        ledge_vertical + sitmax * character.scale - character.position_vertical;
    state.horizontal_contact = -state.horizontal_contact;
    state.vertical_contact = -state.vertical_contact;
    character.position_horizontal = ledge_horizontal + character.side * 5.0 * character.scale;
    character.position_vertical = ledge_vertical + sitmax * character.scale;
    events.push(Event::ShiftCharacterClips(
        crate::atom::index_value(rider_slot)?,
        state.horizontal_contact,
        state.vertical_contact,
    ));
    Some(())
}

/// The front hand and the body are pulled level with the ledge.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40397–40407
fn pull_level(state: &State, world: &mut World, rider: &Rider, ledge_vertical: f64) -> Option<()> {
    let speed = state.xx2;
    let atoms = &mut world.atoms;
    let parts = rider.atoms;
    let arm_gap = ledge_vertical - 5.0 - element(&atoms.ay, parts.arm1)?;
    *atom_mut(&mut atoms.atoy, parts.arm1)? += arm_gap * 0.1 * speed;
    let body_gap = ledge_vertical - element(&atoms.ay, parts.body)?;
    *atom_mut(&mut atoms.atoy, parts.body)? += body_gap * 0.1 * speed;
    let arm_gap = ledge_vertical - 5.0 - element(&atoms.ay, parts.arm1)?;
    *atom_mut(&mut atoms.ay, parts.arm1)? += arm_gap * 0.2 * speed;
    let body_gap = ledge_vertical - element(&atoms.ay, parts.body)?;
    *atom_mut(&mut atoms.ay, parts.body)? += body_gap * 0.2 * speed;
    if get_lite_phys(state.lite_phys) {
        let arm_gap = ledge_vertical - 5.0 - element(&atoms.ay, parts.arm1)?;
        *atom_mut(&mut atoms.lay, parts.arm1)? += arm_gap * 0.2 * speed;
        let body_gap = ledge_vertical - element(&atoms.ay, parts.body)?;
        *atom_mut(&mut atoms.lay, parts.body)? += body_gap * 0.2 * speed;
    }
    Some(())
}

/// The body is pulled under the ledge and the legs swing; the toe, body
/// and legs are kept behind the edge with no speed past the door's.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40411–40472
#[expect(
    clippy::float_cmp,
    reason = "The original compares the side loosely, both numbers"
)]
fn keep_behind_edge(
    state: &State,
    world: &mut World,
    rider: &Rider,
    ledge_horizontal: f64,
    door_horizontal: f64,
) -> Option<()> {
    let speed = state.xx2;
    let atoms = &mut world.atoms;
    let parts = rider.atoms;
    let body_gap = ledge_horizontal - element(&atoms.ax, parts.body)?;
    *atom_mut(&mut atoms.atox, parts.body)? += body_gap * 0.1 * speed;
    *atom_mut(&mut atoms.atox, parts.toe)? -= rider.side * 0.5 * speed;
    *atom_mut(&mut atoms.atox, parts.leg1)? += rider.side * 0.6 * speed;
    *atom_mut(&mut atoms.atox, parts.leg2)? += rider.side * 0.6 * speed;
    *atom_mut(&mut atoms.atoy, parts.leg1)? -= 0.05 * speed;
    *atom_mut(&mut atoms.atoy, parts.leg2)? += 0.05 * speed;
    let is_right = rider.side == 1.0;
    for atom in [parts.toe, parts.body, parts.leg2, parts.leg1] {
        let horizontal = element(&atoms.ax, atom)?;
        let is_past = if is_right {
            horizontal > ledge_horizontal
        } else {
            horizontal < ledge_horizontal
        };
        if is_past {
            *atom_mut(&mut atoms.lax, atom)? = ledge_horizontal;
            *atom_mut(&mut atoms.ax, atom)? = ledge_horizontal;
            let current = element(&atoms.atox, atom)?;
            if is_right {
                *atom_mut(&mut atoms.atox, atom)? = js_min(door_horizontal, current);
            } else {
                *atom_mut(&mut atoms.atox, atom)? = js_max(door_horizontal, current);
            }
        }
    }
    Some(())
}
