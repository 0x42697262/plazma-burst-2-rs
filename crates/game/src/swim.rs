//! Swimming (frame2.js:37308–37370), part of the limb poses of
//! `PlayerLogic` ([`crate::limb_pose`]): the movement keys push the body,
//! toe and head through the water (the global `u` is the stroke), the
//! legs kick with the idle phase, and jumping from the bottom leaves the
//! water upward.
use crate::atom::{World, slot};
use crate::contact::{Player, State};
use crate::script_value::ScriptValue;
use pb2_js_number::js_sin;

/// Stroke in water with friction, and in water without it (the water's
/// friction 0 makes the local `$0с0Мlс` falsy).
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37310 and 37314
const STROKE: (f64, f64) = (0.75, 0.36);

/// Stroke in water with friction in a multiplayer game not of the team
/// mode.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37320–37320
const MULTIPLAYER_STROKE: f64 = 1.0;

/// Game mode `$ММ.$рocoТ`.
///
/// Original: `$ММ.$рocoТ`, game/scripts/libs/flash.js:38–38
pub(crate) const TEAM_MODE: f64 = 2.0;

/// Share of the stroke on a diagonal, the original's four digits of
/// one over the square root of 2.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37327–37327
#[expect(
    clippy::approx_constant,
    reason = "The original writes 0.7071, not the exact constant"
)]
const DIAGONAL_SHARE: f64 = 0.7071;

/// Strokes of the body, the toe and each end of the head sideways.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37332–37343
const SIDEWAYS_STROKES: (f64, f64, f64) = (3.0, 1.0, 1.0);

/// Strokes of the body, the toe and each end of the head up and down.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37348–37358
const VERTICAL_STROKES: (f64, f64, f64) = (3.0, 2.0, 1.0);

/// Idle phase gained per tick of a sideways stroke.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37336 and 37344
const STROKE_PHASE: f64 = 0.1;

/// Rate of the kick per unit of idle phase, and its strength per tick.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37360–37361
const KICK: (f64, f64) = (2.0, 0.3);

/// Vertical speed of the body and of the character jumping from the
/// bottom.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37366–37367
const LEAP_SPEED: f64 = -8.0;

/// Stability after jumping from the bottom.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37368–37368
const LEAP_STABILITY: f64 = 0.7;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// Swim with the movement keys of `mc`. `water_friction` is the local
/// `$0с0Мlс` (frame2.js:36301, 36311). `None` where an atom is missing.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37308–37370
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and exact comparisons"
)]
pub(crate) fn swim(
    state: &mut State,
    world: &mut World,
    water_friction: ScriptValue,
) -> Option<()> {
    let (wet_stroke, slippery_stroke) = STROKE;
    state.horizontal_contact = wet_stroke;
    if !water_friction.is_truthy() {
        state.horizontal_contact = slippery_stroke;
    } else if state.mp_mode {
        if state.game_mode != TEAM_MODE {
            state.horizontal_contact = MULTIPLAYER_STROKE;
        }
    }
    let speed = state.thispulspeed;
    state.horizontal_contact *= speed;
    let mover = character(state, world)?;
    if mover.act_movex != 0.0 && mover.act_movey != 0.0 {
        state.horizontal_contact *= DIAGONAL_SHARE;
    }
    let (body, toe, head) = SIDEWAYS_STROKES;
    if character(state, world)?.act_movex == 1.0 {
        stroke_atoms(
            state,
            world,
            Axis::Horizontal,
            [body, toe, head, head],
            Direction::Forward,
        )?;
        character_mut(state, world)?.idle_phase += STROKE_PHASE * speed;
    }
    if character(state, world)?.act_movex == -1.0 {
        stroke_atoms(
            state,
            world,
            Axis::Horizontal,
            [body, toe, head, head],
            Direction::Back,
        )?;
        character_mut(state, world)?.idle_phase += STROKE_PHASE * speed;
    }
    let (body, toe, head) = VERTICAL_STROKES;
    if character(state, world)?.act_movey == -1.0 {
        stroke_atoms(
            state,
            world,
            Axis::Vertical,
            [body, toe, head, head],
            Direction::Back,
        )?;
    }
    if character(state, world)?.act_movey == 1.0 {
        stroke_atoms(
            state,
            world,
            Axis::Vertical,
            [body, toe, head, head],
            Direction::Forward,
        )?;
    }
    let mover = character(state, world)?;
    let (rate, strength) = KICK;
    let kick = js_sin(mover.idle_phase * rate) * strength * speed;
    let (first_leg, second_leg) = (slot(mover.b_leg1)?, slot(mover.b_leg2)?);
    *world.atoms.atoy.get_mut(first_leg)? += kick;
    *world.atoms.atoy.get_mut(second_leg)? -= kick;
    let mover = character(state, world)?;
    if mover.stand {
        if mover.act_movey == -1.0 {
            let body = slot(mover.b_body)?;
            *world.atoms.atoy.get_mut(body)? = LEAP_SPEED;
            let mover = character_mut(state, world)?;
            mover.toy = LEAP_SPEED;
            mover.stability = LEAP_STABILITY;
        }
    }
    Some(())
}

/// The speed list a stroke moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    /// `atox`.
    Horizontal,
    /// `atoy`.
    Vertical,
}

/// Whether a stroke adds to the speeds or subtracts from them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    /// `+=`: right or down.
    Forward,
    /// `-=`: left or up.
    Back,
}

/// Move the body, the toe and the head's start and end by their factors
/// times the stroke, the global `u`.
fn stroke_atoms(
    state: &State,
    world: &mut World,
    axis: Axis,
    factors: [f64; 4],
    direction: Direction,
) -> Option<()> {
    let stroke = state.horizontal_contact;
    let mover = character(state, world)?;
    let atoms = [
        mover.b_body,
        mover.b_toe,
        mover.b_head_start,
        mover.b_head_end,
    ];
    let list = match axis {
        Axis::Horizontal => &mut world.atoms.atox,
        Axis::Vertical => &mut world.atoms.atoy,
    };
    for (atom, factor) in atoms.into_iter().zip(factors) {
        let speed = list.get_mut(slot(atom)?)?;
        match direction {
            Direction::Forward => *speed += factor * stroke,
            Direction::Back => *speed -= factor * stroke,
        }
    }
    Some(())
}
