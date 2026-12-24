//! The capsule, vehicle kind 2 (frame2.js:39367–39498): a box of eight
//! atoms its driver rides inside, which bursts open when its health runs
//! out.
use crate::atom::World;
use crate::bone::turn_bone3;
use crate::contact::{Event, Events, State};
use crate::frame::FrameLocals;
use crate::script_value::{ScriptValue, write};
use crate::vehicle_kinds::car::DRIVER_STABILITY;
use crate::vehicle_kinds::seat::{SeatCheck, putout_car};
use crate::vehicle_kinds::{
    BONE_POWER, character, character_mut, hold_driver_subject, number, number_mut, vehicle,
    vehicle_mut,
};
use pb2_js_number::js_atan2;

/// Frame of a burst capsule's clip.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39380–39380
const BURST_FRAME: f64 = 3.0;

/// Kicks of the burst: `b_lb2` and `b_lt2` to the left, `b_rb2` and
/// `b_rt2` to the right.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39419–39423
const BURST_KICKS: (f64, f64, f64, f64) = (5.0, 10.0, 5.0, 10.0);

/// Least upward kick of the top corners, and the range a draw adds.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39425–39426
const LID_RISE: (f64, f64) = (2.0, 10.0);

/// Least sideways kick of the top corners, and the range a draw adds.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39429–39429
const LID_SLIDE: (f64, f64) = (3.0, 4.0);

/// Stability of the driver thrown out.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39438–39438
const THROWN_STABILITY: f64 = -1.0;

/// Height of the driver's legs below and of its head above the middle.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39463–39468
const RIDER_HEIGHT: f64 = 30.0;

/// Turns of the bottom, top and left cap clips at heading 0, in degrees,
/// and degrees per half turn; the right cap's is its negated heading.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39478–39493
const CAP_TURNS: ([f64; 3], f64) = ([270.0, 90.0, 180.0], 180.0);

/// The corner atom `b_lt`, `b_rt`, `b_lb` or `b_rb` (0 to 3); `None`
/// where it holds `undefined`, which a capsule never does.
#[expect(
    clippy::option_option,
    reason = "The outer `None` is a missing object, the inner the original's `undefined`"
)]
fn corner(world: &World, index: f64, number: usize) -> Option<Option<f64>> {
    vehicle(world, index)?.corners.get(number).copied()
}

/// A capsule's tick: its middle in the globals `xx` and `yy`, its burst
/// or its driver, then its position and its cap clips.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39367–39498
#[expect(
    clippy::float_cmp,
    clippy::manual_midpoint,
    reason = "The original compares the driver loosely and halves sums"
)]
pub fn update_capsule(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<()> {
    let (left_top, right_bottom) = (corner(world, index, 0)?, corner(world, index, 3)?);
    state.xx = (number(&world.atoms.ax, left_top)? + number(&world.atoms.ax, right_bottom)?) / 2.0;
    state.yy = (number(&world.atoms.ay, left_top)? + number(&world.atoms.ay, right_bottom)?) / 2.0;
    if vehicle(world, index)?.hea <= 0.0 {
        if !vehicle(world, index)?.dead {
            burst(state, world, events, locals, index)?;
        }
    } else if vehicle(world, index)?.master != -1.0 {
        ride(state, world, index)?;
    }
    let capsule = vehicle_mut(world, index)?;
    capsule.position_horizontal = state.xx;
    capsule.position_vertical = state.yy;
    place_caps(state, world, events, index)
}

/// The capsule bursts: its clip, its constraints break, its atoms stop
/// and are kicked apart, the lid flies off by two draws, and the driver
/// is thrown out at the middle. `xx2` is the lid's slide; the frame's
/// local `i2` the driver.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39378–39443
#[expect(
    clippy::float_cmp,
    reason = "The original compares the driver loosely, both numbers"
)]
fn burst(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<()> {
    let capsule = vehicle_mut(world, index)?;
    capsule.dead = true;
    capsule.current_frame = BURST_FRAME;
    events.push(Event::VehicleFrame(index, BURST_FRAME));
    for link in capsule.ch_t {
        write(&mut world.chains.chio, link, ScriptValue::Number(-1.0))?;
    }
    let capsule = vehicle(world, index)?;
    let [left_top2, right_top2, left_bottom2, right_bottom2] = capsule.corners2;
    let (left_top, right_top) = (corner(world, index, 0)?, corner(world, index, 1)?);
    let (left_bottom, right_bottom) = (corner(world, index, 2)?, corner(world, index, 3)?);
    for atom in [
        left_top,
        left_top2,
        right_top,
        right_top2,
        left_bottom,
        left_bottom2,
        right_bottom,
        right_bottom2,
    ] {
        *number_mut(&mut world.atoms.atox, atom)? = 0.0;
        *number_mut(&mut world.atoms.atoy, atom)? = 0.0;
    }
    let (left_bottom_kick, left_top_kick, right_bottom_kick, right_top_kick) = BURST_KICKS;
    *number_mut(&mut world.atoms.atox, left_bottom2)? -= left_bottom_kick;
    *number_mut(&mut world.atoms.atox, left_top2)? -= left_top_kick;
    *number_mut(&mut world.atoms.atox, right_bottom2)? += right_bottom_kick;
    *number_mut(&mut world.atoms.atox, right_top2)? += right_top_kick;
    let (least_rise, rise_range) = LID_RISE;
    let rise = least_rise + state.random()? * rise_range;
    *number_mut(&mut world.atoms.atoy, right_top)? -= rise;
    let rise = least_rise + state.random()? * rise_range;
    *number_mut(&mut world.atoms.atoy, left_top)? -= rise;
    let (least_slide, slide_range) = LID_SLIDE;
    state.xx2 = least_slide + state.random()? * slide_range;
    *number_mut(&mut world.atoms.atox, right_top)? += state.xx2;
    *number_mut(&mut world.atoms.atox, left_top)? += state.xx2;
    let master = vehicle(world, index)?.master;
    if master != -1.0 {
        locals.second_loop_index = Some(master);
        putout_car(state, world, events, index, SeatCheck::Checked)?;
        let thrown = character_mut(world, master)?;
        thrown.stability = THROWN_STABILITY;
        thrown.position_horizontal = state.xx;
        thrown.position_vertical = state.yy;
        thrown.tox = 0.0;
        thrown.toy = 0.0;
    }
    Some(())
}

/// The driver rides at the capsule's last position, still, its legs
/// below and its head above the middle. `mc2` is the driver, `xx2` and
/// `yy2` the speed given.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39448–39471
fn ride(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let capsule = vehicle(world, index)?;
    let (master, side) = (capsule.master, capsule.side);
    let (horizontal, vertical) = (capsule.position_horizontal, capsule.position_vertical);
    hold_driver_subject(state, master)?;
    let rider = character_mut(world, master)?;
    rider.stability = DRIVER_STABILITY;
    rider.side = side;
    rider.position_horizontal = horizontal;
    rider.position_vertical = vertical;
    rider.tox = 0.0;
    rider.toy = 0.0;
    state.xx2 = 0.0;
    state.yy2 = 0.0;
    let rider = character(world, master)?;
    let (leg1, leg2, toe, head_end) = (rider.b_leg1, rider.b_leg2, rider.b_toe, rider.b_head_end);
    let speed = (state.xx2, state.yy2);
    let first_leg = (state.xx, state.yy + RIDER_HEIGHT);
    turn_bone3(state, world, leg1, first_leg, speed, BONE_POWER)?;
    let speed = (state.xx2, state.yy2);
    let second_leg = (state.xx, state.yy + RIDER_HEIGHT);
    turn_bone3(state, world, leg2, second_leg, speed, BONE_POWER)?;
    let speed = (state.xx2, state.yy2);
    turn_bone3(state, world, toe, (state.xx, state.yy), speed, BONE_POWER)?;
    let speed = (state.xx2, state.yy2);
    let head = (state.xx, state.yy - RIDER_HEIGHT);
    turn_bone3(state, world, head_end, head, speed, BONE_POWER)?;
    Some(())
}

/// The cap clips take the turn and the middle of their two corners,
/// relative to the capsule. `xx2` is each turn.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39477–39495
#[expect(clippy::manual_midpoint, reason = "The original halves sums")]
fn place_caps(state: &mut State, world: &World, events: &mut Events, index: f64) -> Option<()> {
    let capsule = vehicle(world, index)?;
    let [left_top2, right_top2, left_bottom2, right_bottom2] = capsule.corners2;
    let (left_top, right_top) = (corner(world, index, 0)?, corner(world, index, 1)?);
    let (left_bottom, right_bottom) = (corner(world, index, 2)?, corner(world, index, 3)?);
    let (turns, half_turn) = CAP_TURNS;
    let pairs = [
        (left_bottom, right_bottom),
        (left_top, right_top),
        (left_top2, left_bottom2),
        (right_top2, right_bottom2),
    ];
    let mut caps = [[0.0; 3]; 4];
    for (number_of_cap, (cap, (first, second))) in caps.iter_mut().zip(pairs).enumerate() {
        let atoms = &world.atoms;
        state.xx2 = js_atan2(
            number(&atoms.ax, first)? - number(&atoms.ax, second)?,
            number(&atoms.ay, first)? - number(&atoms.ay, second)?,
        );
        let rotation = match turns.get(number_of_cap) {
            Some(turn) => turn - state.xx2 / core::f64::consts::PI * half_turn,
            None => -state.xx2 / core::f64::consts::PI * half_turn,
        };
        let horizontal = (number(&atoms.ax, first)? + number(&atoms.ax, second)?) / 2.0 - state.xx;
        let vertical = (number(&atoms.ay, first)? + number(&atoms.ay, second)?) / 2.0 - state.yy;
        *cap = [horizontal, vertical, rotation];
    }
    events.push(Event::PlaceCapsuleCaps(index, caps));
    Some(())
}
