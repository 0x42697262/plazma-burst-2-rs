//! The walk of a character on foot (frame2.js:36798–36846), part of its
//! legs in the standing block of `PlayerLogic` ([`crate::stride`]): the
//! walking speed advances the legs' phase and the speed, and each half
//! turn of the step phase plays a step sound while not crouched.
use crate::atom::World;
use crate::contact::{Events, Player, Sound, State};
use core::f64::consts::PI;
use pb2_js_number::parse_int_of_number;

/// Phase step of the walk per unit of walking speed.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36800 and 36804
const WALK_PHASE: f64 = 0.2;

/// Crouch slowdown of the walk.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36800–36804
const CROUCH_SLOWDOWN: f64 = 0.75;

/// Acceleration of the walk, halved, per unit of walking speed.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36802–36802
const WALK_ACCELERATION: f64 = 3.0;

/// Number of step sounds.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36815–36815
const STEP_SOUNDS: f64 = 4.0;

/// `armored` of a robot, which steps with the robot sounds.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36816–36816
const ROBOT: f64 = 2.0;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// The walk: the legs' phase and the step sounds' phase advance, the
/// speed grows, and each half turn of the step phase plays one of four
/// step sounds while not crouched.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36799–36846
pub(crate) fn walk(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    let speed = state.thispulspeed;
    let mover = character_mut(state, world)?;
    mover.idle_phase -=
        WALK_PHASE * (2.0 - mover.sit * CROUCH_SLOWDOWN) * mover.moving_speed / mover.scale * speed;
    mover.tox +=
        mover.moving_speed * (2.0 - mover.sit * CROUCH_SLOWDOWN) / 2.0 * WALK_ACCELERATION * speed;
    mover.step_sound_phase -=
        WALK_PHASE * (2.0 - mover.sit * CROUCH_SLOWDOWN) * mover.moving_speed / mover.scale * speed;
    if mover.step_sound_phase > PI || mover.step_sound_phase < -PI {
        if mover.step_sound_phase > 0.0 {
            mover.step_sound_phase -= PI;
        } else {
            mover.step_sound_phase += PI;
        }
        if mover.sit == 0.0 {
            state.i3 = parse_int_of_number(state.random()? * STEP_SOUNDS);
            play_step(state, world, events)?;
        }
    }
    Some(())
}

/// One of the four step sounds by `i3`, the robot's for an `armored`
/// of 2, at the character's position.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36816–36843
#[expect(
    clippy::float_cmp,
    reason = "The original compares the step number exactly"
)]
fn play_step(state: &mut State, world: &World, events: &mut Events) -> Option<()> {
    let mover = character(state, world)?;
    let (horizontal, vertical) = (mover.position_horizontal, mover.position_vertical);
    let is_robot = mover.armored == ROBOT;
    if is_robot {
        if state.i3 == 0.0 {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::RoboStep1,
                horizontal,
                vertical,
            )?;
        } else if state.i3 == 1.0 {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::RoboStep2,
                horizontal,
                vertical,
            )?;
        } else if state.i3 == 2.0 {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::RoboStep3,
                horizontal,
                vertical,
            )?;
        } else if state.i3 == 3.0 {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::RoboStep4,
                horizontal,
                vertical,
            )?;
        }
    } else {
        if state.i3 == 0.0 {
            crate::positioned_sound::play_sound(state, events, Sound::Step1, horizontal, vertical)?;
        } else if state.i3 == 1.0 {
            crate::positioned_sound::play_sound(state, events, Sound::Step2, horizontal, vertical)?;
        } else if state.i3 == 2.0 {
            crate::positioned_sound::play_sound(state, events, Sound::Step3, horizontal, vertical)?;
        } else if state.i3 == 3.0 {
            crate::positioned_sound::play_sound(state, events, Sound::Step4, horizontal, vertical)?;
        }
    }
    Some(())
}
