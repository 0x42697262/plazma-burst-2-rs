//! Body pose of a stable character (frame2.js:36633–36734), part of the
//! standing block of `PlayerLogic` ([`crate::standing`]): the toe is held
//! under the position, the body above the toe swaying with `waiting`, the
//! head above the body and turned with the aim, then the walking speed of
//! the movement keys.
use crate::atom::{World, element};
use crate::contact::{Player, State, js_min};
use crate::standing::{turn, verify_character_atoms};
use core::f64::consts::PI;
use pb2_js_number::{js_cos, js_sin};

/// Checkpoint number `verift_mp` receives after the toe.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36637–36644
const CHECKPOINT_TOE_POSE: f64 = 122.0;

/// Checkpoint number `verift_mp` receives after the body.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36656–36663
const CHECKPOINT_BODY_POSE: f64 = 123.0;

/// Checkpoint number `verift_mp` receives after the head.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36702–36709
const CHECKPOINT_HEAD_POSE: f64 = 1.0;

/// Height of the hip above the position, in units of the scale, written
/// `-31-3` in the original.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36633 and 36651
const HIP_HEIGHT: f64 = 31.0;

/// Height of the toe above the hip, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36633 and 36651
const TOE_RISE: f64 = 3.0;

/// Drop of the body per unit of crouch, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36651–36651
const CROUCH_BODY_DROP: f64 = 7.0;

/// Pull of the toe at no stability and per unit of stability.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:36633–36633
const TOE_PULL: (f64, f64) = (0.2, 0.6);

/// Pull of the body at no stability and per unit of stability.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:36651–36651
const BODY_PULL: (f64, f64) = (0.1, 0.6);

/// Pull of each end of the head at no stability and per unit of
/// stability.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:36692 and 36697
const HEAD_PULL: (f64, f64) = (0.1, 0.8);

/// Share of the horizontal speed the head leads the body by.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36690 and 36694
const HEAD_LEAD: f64 = 0.3;

/// Forward lean of the head while firing, in units of the scale; the
/// global `xx`.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36667–36667
const FIRING_LEAN: f64 = 2.0;

/// Length of the head from its start to its end, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36694 and 36696
const HEAD_REACH: f64 = 5.0;

/// Height of the head's end above its start, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36696–36696
const HEAD_END_HEIGHT: f64 = 9.0;

/// Fastest walking speed of the mobility, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36713 and 36716
const MOBILITY_LIMIT: f64 = 2.0;

/// Walking speed factor of a player without a gun.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36725–36725
const UNARMED_SPEED: f64 = 1.1;

/// Stability below which the walking speed is reduced.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36730–36730
const UNSTEADY: f64 = 0.5;

/// Walking speed factor below [`UNSTEADY`].
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36732–36732
const UNSTEADY_SPEED: f64 = 0.4;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// Pose the toe, body and head of `mc` and set its walking speed.
/// `None` where the original throws.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36633–36734
pub(crate) fn pose_torso(state: &mut State, world: &mut World) -> Option<()> {
    let mover = character(state, world)?;
    let toe_target = (
        mover.position_horizontal,
        mover.position_vertical + (-HIP_HEIGHT - TOE_RISE) * mover.scale,
    );
    let toe_power = TOE_PULL.0 + TOE_PULL.1 * mover.stability;
    let toe = mover.b_toe;
    turn(state, world, toe, toe_target, toe_power)?;
    if state.mp_mode {
        verify_character_atoms(state, world, CHECKPOINT_TOE_POSE)?;
    }
    pose_body(state, world)?;
    if state.mp_mode {
        verify_character_atoms(state, world, CHECKPOINT_BODY_POSE)?;
    }
    if character(state, world)?.act_fire {
        state.xx = FIRING_LEAN;
    } else {
        state.xx = 0.0;
    }
    pose_head(state, world)?;
    if state.mp_mode {
        verify_character_atoms(state, world, CHECKPOINT_HEAD_POSE)?;
    }
    set_moving_speed(state, world)
}

/// The body above the toe by the spine, led by the speed, swaying with
/// `waiting` and lowered by the crouch.
///
/// Original: statement in `$0Мpеol`, game/scripts/frame2.js:36651–36651
fn pose_body(state: &State, world: &mut World) -> Option<()> {
    let mover = character(state, world)?;
    let target = (
        element(&world.atoms.ax, mover.b_toe)?
            + mover.tox * 1.0
            + js_sin(mover.waiting) * mover.scale,
        mover.position_vertical
            + (-HIP_HEIGHT - TOE_RISE - state.normal_spine_length
                + state.normal_shoulder_length
                + mover.sit * CROUCH_BODY_DROP)
                * mover.scale,
    );
    let power = BODY_PULL.0 + BODY_PULL.1 * mover.stability;
    let body = mover.b_body;
    turn(state, world, body, target, power)
}

/// The head's start above the body, leaning toward its side by `xx`;
/// its end turned with the aim angle `ang`.
///
/// Original: statements in `$0Мpеol`, game/scripts/frame2.js:36690–36697
fn pose_head(state: &State, world: &mut World) -> Option<()> {
    let lean = state.xx;
    let mover = character(state, world)?;
    let target = (
        element(&world.atoms.ax, mover.b_body)?
            + mover.tox * HEAD_LEAD
            + mover.side * lean * mover.scale,
        element(&world.atoms.ay, mover.b_body)? - state.normal_shoulder_length * mover.scale,
    );
    let power = HEAD_PULL.0 + HEAD_PULL.1 * mover.stability;
    let head_start = mover.b_head_start;
    turn(state, world, head_start, target, power)?;
    let mover = character(state, world)?;
    let target = (
        element(&world.atoms.ax, mover.b_body)?
            + mover.tox * HEAD_LEAD
            + (-js_sin(mover.ang - PI / 2.0) * mover.side * HEAD_REACH + mover.side * lean)
                * mover.scale,
        element(&world.atoms.ay, mover.b_body)?
            + (-state.normal_shoulder_length
                - HEAD_END_HEIGHT
                - js_cos(mover.ang - PI / 2.0) * HEAD_REACH * mover.side)
                * mover.scale,
    );
    let power = HEAD_PULL.0 + HEAD_PULL.1 * mover.stability;
    let head_end = mover.b_head_end;
    turn(state, world, head_end, target, power)
}

/// The walking speed of the horizontal movement key, by mobility and
/// scale; faster for a player without a gun, slower when unsteady.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36712–36734
#[expect(
    clippy::float_cmp,
    clippy::manual_midpoint,
    clippy::neg_multiply,
    reason = "Keep the original exact comparisons, its halving of mobility plus one and its -1*"
)]
fn set_moving_speed(state: &State, world: &mut World) -> Option<()> {
    let mover = character_mut(state, world)?;
    if mover.act_movex == 1.0 {
        mover.moving_speed =
            1.0 * js_min((mover.mobility + 1.0) / 2.0, MOBILITY_LIMIT) * mover.scale;
    } else if mover.act_movex == -1.0 {
        mover.moving_speed =
            -1.0 * js_min((mover.mobility + 1.0) / 2.0, MOBILITY_LIMIT) * mover.scale;
    } else {
        mover.moving_speed = 0.0;
    }
    if mover.curwea == -1.0 && mover.isplayer {
        mover.moving_speed *= UNARMED_SPEED;
    }
    if mover.stability < UNSTEADY {
        mover.moving_speed *= UNSTEADY_SPEED;
    }
    Some(())
}
