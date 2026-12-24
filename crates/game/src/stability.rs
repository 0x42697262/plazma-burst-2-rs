//! Stability of a living character (frame2.js:37374–37484), the last
//! block inside `if(mc.hea>0)` of `PlayerLogic`: the local player's fall
//! key throws the character down and rolls it with the movement keys, a
//! standing character regains its boost, a fallen one slowly gets up when
//! its toe is still and the floor holds it, and stability stays between
//! -0.5 and 1.
use crate::atom::{ElementKey, World, element, slot};
use crate::contact::{Player, State, js_max, js_min};
use crate::line_trace::trace_line;
use crate::trace::trace_point_no_ragdolls;
use core::f64::consts::PI;
use pb2_js_number::{js_atan2, js_cos, js_sin, js_sqrt};

/// `MP_type` (the global `game_mode`) in which the fall key is ignored
/// while the match state is 2: `$ММ.$рocoТ`.
///
/// Original: `$ММ.$рocoТ`, game/scripts/libs/flash.js:38–38
const GAME_MODE_TWO: f64 = 2.0;

/// Match state in which the fall key is ignored: `$ММ.$ОоcОMH`.
///
/// Original: `$ММ.$ОоcОMH`, game/scripts/libs/flash.js:43–43
const MATCH_STATE_TWO: f64 = 2.0;

/// Share of a positive stability kept, then the amount taken, when the
/// fall key throws the character down.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37387–37388
const THROWN_DOWN: (f64, f64) = (0.7, 0.1);

/// Stability of a character the fall key holds down.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37390–37391
const HELD_DOWN: f64 = -0.1;

/// Divisor of the movement key's roll and of its push on the body.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37396–37415
const ROLL_DIVISORS: (f64, f64) = (4.0, 2.0);

/// Boost regained per tick while standing.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37420–37420
const BOOST_GAIN: f64 = 0.4;

/// Recovery factor of a fallen character lying flat and of one whose legs
/// hang below its body.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37425–37427
const RECOVERY: (f64, f64) = (1.0, 2.0);

/// Height above the body below which the legs count as lying flat.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37426–37426
const FLAT_HEIGHT: f64 = 70.0;

/// Toe speed, per recovery factor, below which a fallen character
/// recovers.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37432–37432
const STILL_SPEED: f64 = 4.0;

/// Stability a still, fallen character regains per tick.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37435–37435
const STILL_GAIN: f64 = 0.02;

/// Height above the toe of the trace that finds room to get up.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37439–37439
const ROOM_HEIGHT: f64 = 20.0;

/// Reach of the two diagonal floor traces from the toe: to the side, and
/// down and to the other side.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37440–37440
const FLOOR_REACH: (f64, f64) = (30.0, 60.0);

/// Stability a fallen character on a floor regains per tick, per
/// recovery factor and mobility.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37443–37443
const FLOOR_GAIN: f64 = 0.04;

/// Distance below an atom's radius at which a box makes it stand.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37449–37453
const STAND_MARGIN: f64 = 5.0;

/// Lift of the toe and body, of the arms and head, and spread of the legs
/// per tick while a box is under one of them.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37455–37467
const GET_UP: (f64, f64, f64) = (0.5, 1.0, 0.3);

/// Smallest stability the recovery of a standing character grows from,
/// and its share regained per tick.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37475–37475
const STANDING_RECOVERY: (f64, f64) = (0.1, 0.1);

/// Lowest stability.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37481–37482
const LOWEST_STABILITY: f64 = -0.5;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

fn speed_mut(list: &mut [f64], atom: impl ElementKey) -> Option<&mut f64> {
    list.get_mut(slot(atom)?)
}

/// Fall key, boost and stability of `mc`, player `player_index`. `None`
/// where the original throws.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37374–37484
#[expect(
    clippy::float_cmp,
    clippy::manual_clamp,
    reason = "The original compares the player index strictly and clamps with two tests"
)]
pub fn update_stability(state: &mut State, world: &mut World, player_index: f64) -> Option<()> {
    if player_index == state.mp_myid {
        let key_fall = state.key_fall;
        character_mut(state, world)?.key_fall = key_fall;
    }
    if character(state, world)?.key_fall {
        let is_allowed = !state.mp_mode
            || state.game_mode != GAME_MODE_TWO
            || state.mp_gamestate != MATCH_STATE_TWO;
        if is_allowed {
            throw_down(state, world)?;
        }
    }
    let speed = state.thispulspeed;
    let mover = character_mut(state, world)?;
    if mover.stand {
        mover.boost = js_min(mover.boost + BOOST_GAIN * speed, mover.stability);
    }
    if character(state, world)?.stability < 0.0 {
        recover_fallen(state, world, player_index)?;
    } else if character(state, world)?.stability < 1.0 {
        let (least, share) = STANDING_RECOVERY;
        let mover = character_mut(state, world)?;
        if !mover.mp_controlled {
            mover.stability += js_max(least, mover.stability) * share * speed;
        }
    }
    let mover = character_mut(state, world)?;
    if mover.stability > 1.0 {
        mover.stability = 1.0;
    }
    if mover.stability < LOWEST_STABILITY {
        mover.stability = LOWEST_STABILITY;
    }
    Some(())
}

/// The fall key throws the character down to -0.1 and the movement keys
/// roll it about its toe: the angle across its spine goes to the global
/// `xx`, the head and body move one way and the legs the other.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37384–37416
fn throw_down(state: &mut State, world: &mut World) -> Option<()> {
    let (kept, taken) = THROWN_DOWN;
    let mover = character_mut(state, world)?;
    if mover.stability > 0.0 {
        mover.stability *= kept;
        mover.stability -= taken;
    }
    if mover.stability > HELD_DOWN {
        mover.stability = HELD_DOWN;
    }
    let mover = character(state, world)?.clone();
    let atoms = &mut world.atoms;
    state.xx = js_atan2(
        element(&atoms.ax, mover.b_toe)? - element(&atoms.ax, mover.b_body)?,
        element(&atoms.ay, mover.b_toe)? - element(&atoms.ay, mover.b_body)?,
    ) + PI / 2.0;
    let (roll, push) = ROLL_DIVISORS;
    let keys = mover.act_movex;
    let speed = state.thispulspeed;
    let angle = state.xx;
    for head in [mover.b_head_start, mover.b_head_end] {
        *speed_mut(&mut atoms.atox, head)? += js_sin(angle) * keys / roll * speed;
        *speed_mut(&mut atoms.atoy, head)? += js_cos(angle) * keys / roll * speed;
    }
    *speed_mut(&mut atoms.atox, mover.b_body)? +=
        (js_sin(angle) * keys / roll + keys / push) * speed;
    *speed_mut(&mut atoms.atoy, mover.b_body)? += js_cos(angle) * keys / roll * speed;
    for leg in [mover.b_toe, mover.b_leg1, mover.b_leg2] {
        *speed_mut(&mut atoms.atox, leg)? -= js_sin(angle) * keys / roll * speed;
        *speed_mut(&mut atoms.atoy, leg)? -= js_cos(angle) * keys / roll * speed;
    }
    Some(())
}

/// A fallen character: the recovery factor goes to the global `xx`, and
/// one not dying nor held down by the fall key, whose toe is nearly still,
/// regains stability, crouches where a floor holds its toe, and is lifted
/// while a box is under one of its limbs.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37424–37470
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::manual_midpoint,
    reason = "Keep the original exact comparisons, nested tests, sum and halving"
)]
fn recover_fallen(state: &mut State, world: &mut World, player_index: f64) -> Option<()> {
    let (flat, hanging) = RECOVERY;
    state.xx = flat;
    let mover = character(state, world)?;
    let atoms = &world.atoms;
    let legs_vertical =
        (element(&atoms.ay, mover.b_leg1)? + element(&atoms.ay, mover.b_leg2)?) / 2.0;
    if legs_vertical > element(&atoms.ay, mover.b_body)? - FLAT_HEIGHT {
        state.xx = hanging;
    }
    if !mover.dying {
        if !mover.key_fall {
            let toe_speed_horizontal = element(&atoms.atox, mover.b_toe)?;
            let toe_speed_vertical = element(&atoms.atoy, mover.b_toe)?;
            let toe_speed = js_sqrt(
                toe_speed_horizontal * toe_speed_horizontal
                    + toe_speed_vertical * toe_speed_vertical,
            );
            if toe_speed < STILL_SPEED * state.xx {
                let speed = state.thispulspeed;
                let mover = character_mut(state, world)?;
                if !mover.mp_controlled {
                    mover.stability += STILL_GAIN * speed;
                }
                let is_simulated =
                    !state.mp_mode || state.mp_myid == player_index || !mover.isplayer;
                if is_simulated {
                    crouch_on_floor(state, world)?;
                }
                let mover = character(state, world)?;
                if !mover.inwater {
                    if mover.stability != HELD_DOWN {
                        if is_on_box(state, world)? {
                            lift(state, world)?;
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// With room above the toe and a floor along one of the two diagonals
/// from it, the character regains stability and crouches.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37439–37445
fn crouch_on_floor(state: &mut State, world: &mut World) -> Option<()> {
    let toe = character(state, world)?.b_toe;
    let toe_horizontal = element(&world.atoms.ax, toe)?;
    let toe_vertical = element(&world.atoms.ay, toe)?;
    let (side, down) = FLOOR_REACH;
    if trace_line(
        state,
        world,
        toe_horizontal,
        toe_vertical,
        toe_horizontal,
        toe_vertical - ROOM_HEIGHT,
    )? {
        let toe_horizontal = element(&world.atoms.ax, toe)?;
        let toe_vertical = element(&world.atoms.ay, toe)?;
        let is_floor_ahead = !trace_line(
            state,
            world,
            toe_horizontal + side,
            toe_vertical,
            toe_horizontal - side,
            toe_vertical + down,
        )?;
        let is_floor = is_floor_ahead || {
            let toe_horizontal = element(&world.atoms.ax, toe)?;
            let toe_vertical = element(&world.atoms.ay, toe)?;
            !trace_line(
                state,
                world,
                toe_horizontal - side,
                toe_vertical,
                toe_horizontal + down,
                toe_vertical + down,
            )?
        };
        if is_floor {
            let factor = state.xx;
            let speed = state.thispulspeed;
            let mover = character_mut(state, world)?;
            if !mover.mp_controlled {
                mover.stability += factor * FLOOR_GAIN * js_min(1.0, mover.mobility) * speed;
            }
            mover.sit = 1.0;
        }
    }
    Some(())
}

/// A box lies under the first leg, the second leg, an arm or the toe,
/// tested in that order until one is found.
///
/// Original: condition in `$0Мpеol`, game/scripts/frame2.js:37449–37453
fn is_on_box(state: &mut State, world: &World) -> Option<bool> {
    let mover = character(state, world)?;
    for atom in [
        mover.b_leg1,
        mover.b_leg2,
        mover.b_arm1,
        mover.b_arm2,
        mover.b_toe,
    ] {
        let atoms = &world.atoms;
        let below = element(&atoms.ay, atom)? + element(&atoms.arad, atom)? + STAND_MARGIN;
        if !trace_point_no_ragdolls(state, element(&atoms.ax, atom)?, below)? {
            return Some(true);
        }
    }
    Some(false)
}

/// Lift the toe, body and head, turn the arms apart and spread the legs.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37454–37468
fn lift(state: &State, world: &mut World) -> Option<()> {
    let (low, high, spread) = GET_UP;
    let speed = state.thispulspeed;
    let mover = character(state, world)?.clone();
    let atoms = &mut world.atoms;
    *speed_mut(&mut atoms.atoy, mover.b_toe)? -= low * speed;
    *speed_mut(&mut atoms.atoy, mover.b_body)? -= low * speed;
    *speed_mut(&mut atoms.atoy, mover.b_arm1)? -= high * speed;
    *speed_mut(&mut atoms.atoy, mover.b_arm2)? += high * speed;
    *speed_mut(&mut atoms.atoy, mover.b_head_start)? -= high * speed;
    *speed_mut(&mut atoms.atoy, mover.b_head_end)? -= high * speed;
    *speed_mut(&mut atoms.atox, mover.b_leg1)? -= spread * speed;
    *speed_mut(&mut atoms.atox, mover.b_leg2)? += spread * speed;
    *speed_mut(&mut atoms.atoy, mover.b_leg1)? += low * speed;
    *speed_mut(&mut atoms.atoy, mover.b_leg2)? += low * speed;
    Some(())
}
