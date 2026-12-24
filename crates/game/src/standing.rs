//! Standing of a living character (frame2.js:36386–36900), the third block
//! inside `if(mc.hea>0)` of `PlayerLogic`: a stable character takes its
//! crouch and position from its toe when nearly fallen, is pushed apart
//! from the other characters, slows its stability at speed, crouches,
//! sways, and poses its body ([`crate::torso`]) and legs on foot
//! ([`crate::stride`]) or in the air ([`crate::airborne_legs`]); a
//! fallen one follows its toe. The network check closes the block.
use crate::airborne_legs::stride_in_air;
use crate::atom::{ElementKey, World, element};
use crate::bone::{turn_bone, verift_mp};
use crate::contact::{Events, Player, State};
use crate::player_logic::Center;
use crate::player_push::push_players;
use crate::stride::stride_on_foot;
use crate::torso::pose_torso;
use core::f64::consts::PI;
use pb2_js_number::js_pow;

/// Checkpoint number `verift_mp` receives after the crouch from the toe.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36404–36411
const CHECKPOINT_TOE: f64 = 100.0;

/// Checkpoint number `verift_mp` receives after the push.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36562–36569
const CHECKPOINT_PUSH: f64 = 110.0;

/// Checkpoint number `verift_mp` receives after the crouch.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36606–36613
const CHECKPOINT_CROUCH: f64 = 120.0;

/// Checkpoint number `verift_mp` receives after the sway.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36623–36630
const CHECKPOINT_SWAY: f64 = 121.0;

/// Checkpoint number `verift_mp` receives at the end of the block.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36892–36899
const CHECKPOINT_STANDING: f64 = 2.0;

/// Stability below which the crouch and position follow the toe.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36389–36389
const NEARLY_FALLEN: f64 = 0.2;

/// Height above the crouch at which the position follows the toe.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36399–36399
const TOE_LIFT: f64 = 10.0;

/// Squared speed, in units of the scale per tick, above which stability
/// is lost.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36572–36572
const FAST_SQUARED: f64 = 400.0;

/// Share of stability kept per tick at speed.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36576–36576
const FAST_STABILITY_KEPT: f64 = 0.9;

/// Stability lost per tick at speed.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36577–36577
const FAST_STABILITY_LOSS: f64 = 0.05;

/// Factor of the crouch gained per tick, times gravity over `sitmax`,
/// and of the drop per tick, times gravity.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36586 and 36590
const CROUCH_GAIN: f64 = 5.0;

/// Crouch lost per tick.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36599–36599
const CROUCH_LOSS: f64 = 0.3;

/// Sway phase gained per tick.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36616–36616
const SWAY_STEP: f64 = 0.1;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// `verift_mp` on the eight atoms of `mc`, in the original order, with a
/// checkpoint number it does not read.
///
/// Original: calls in `$0Мpеol`, game/scripts/frame2.js:36404–36411,
/// 36562–36569, 36606–36613, 36623–36630, 36637–36644, 36656–36663,
/// 36702–36709 and 36892–36899
pub(crate) fn verify_character_atoms(
    state: &State,
    world: &mut World,
    checkpoint: f64,
) -> Option<()> {
    let mover = character(state, world)?;
    let atoms = [
        mover.b_body,
        mover.b_toe,
        mover.b_leg1,
        mover.b_leg2,
        mover.b_arm1,
        mover.b_arm2,
        mover.b_head_start,
        mover.b_head_end,
    ];
    for atom in atoms {
        verift_mp(world, atom, checkpoint)?;
    }
    Some(())
}

/// `turn_bone(atom, target, mc, power)`; the share it returns is unused.
pub(crate) fn turn(
    state: &State,
    world: &mut World,
    atom: impl ElementKey,
    target: (f64, f64),
    power: f64,
) -> Option<()> {
    turn_bone(state, world, atom, target, state.mc.character()?, power)?;
    Some(())
}

/// Stand, crouch and pose `mc`, player `player_index`, while it is
/// stable, else let it follow its toe; then the network check. `events`
/// receives the step sounds. `None` where the original throws.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36386–36900
pub fn update_standing(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    center: &mut Center,
) -> Option<()> {
    if character(state, world)?.stability > 0.0 {
        follow_toe_when_falling(state, world)?;
        if state.mp_mode {
            verify_character_atoms(state, world, CHECKPOINT_TOE)?;
        }
        if state.global_collision {
            push_players(state, world, player_index, center)?;
        }
        if state.mp_mode {
            verify_character_atoms(state, world, CHECKPOINT_PUSH)?;
        }
        lose_stability_at_speed(state, world)?;
        crouch(state, world, player_index)?;
        if state.mp_mode {
            verify_character_atoms(state, world, CHECKPOINT_CROUCH)?;
        }
        let speed = state.thispulspeed;
        let mover = character_mut(state, world)?;
        mover.waiting += SWAY_STEP * speed;
        if mover.waiting > PI * 2.0 {
            mover.waiting -= PI * 2.0;
        }
        if state.mp_mode {
            verify_character_atoms(state, world, CHECKPOINT_SWAY)?;
        }
        pose_torso(state, world)?;
        if character(state, world)?.stand {
            stride_on_foot(state, world, events)?;
        } else {
            stride_in_air(state, world)?;
        }
    } else {
        lie_on_toe(state, world)?;
    }
    if state.mp_mode {
        verify_character_atoms(state, world, CHECKPOINT_STANDING)?;
    }
    Some(())
}

/// A nearly fallen character crouches fully and moves toward its toe by
/// the share of stability it lost.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36389–36400
fn follow_toe_when_falling(state: &State, world: &mut World) -> Option<()> {
    if character(state, world)?.stability < NEARLY_FALLEN {
        character_mut(state, world)?.sit = 1.0;
        let toe = character(state, world)?.b_toe;
        let toe_horizontal = element(&world.atoms.ax, toe)?;
        let mover = character_mut(state, world)?;
        mover.position_horizontal =
            toe_horizontal * (1.0 - mover.stability) + mover.position_horizontal * mover.stability;
        let toe_vertical = element(&world.atoms.ay, toe)?;
        let sitmax = state.sitmax;
        let mover = character_mut(state, world)?;
        mover.position_vertical = (toe_vertical + (mover.sit * sitmax + TOE_LIFT) * mover.scale)
            * (1.0 - mover.stability)
            + mover.position_vertical * mover.stability;
    }
    Some(())
}

/// Stability decays at a speed above 20 units of the scale per tick.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36572–36578
fn lose_stability_at_speed(state: &State, world: &mut World) -> Option<()> {
    let speed = state.thispulspeed;
    let mover = character_mut(state, world)?;
    let is_fast = mover.tox / mover.scale * mover.tox / mover.scale
        + mover.toy / mover.scale * mover.toy / mover.scale
        > FAST_SQUARED;
    if is_fast {
        if mover.stability > 0.0 {
            mover.stability *= js_pow(FAST_STABILITY_KEPT, speed);
        }
        mover.stability -= FAST_STABILITY_LOSS * speed;
    }
    Some(())
}

/// Crouch when the crouch key is held, in the air (except the local
/// player in multiplayer) or under a ceiling (`hup`), dropping the
/// position with the crouch on the ground; else stand up.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36580–36602
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn crouch(state: &State, world: &mut World, player_index: f64) -> Option<()> {
    let speed = state.thispulspeed;
    let gravity = state.gravity;
    let sitmax = state.sitmax;
    let mover = character_mut(state, world)?;
    let is_remote_or_bot = !state.mp_mode || (state.mp_myid != player_index || !mover.isplayer);
    if mover.act_movey == 1.0 || (!mover.stand && is_remote_or_bot) || state.hup {
        if mover.sit < 1.0 {
            mover.sit += gravity / sitmax * speed * CROUCH_GAIN;
            if mover.stand {
                if mover.stability >= 0.0 {
                    mover.position_vertical += gravity * speed * CROUCH_GAIN;
                }
            }
        }
        if mover.sit > 1.0 {
            mover.sit = 1.0;
        }
    } else {
        if mover.sit > 0.0 {
            mover.sit -= CROUCH_LOSS * speed;
        }
        if mover.sit < 0.0 {
            mover.sit = 0.0;
        }
    }
    Some(())
}

/// A fallen character takes its toe's position and speed, between its
/// feet vertically, crouched.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36881–36887
#[expect(
    clippy::manual_midpoint,
    reason = "The original adds and halves; midpoint rounds differently"
)]
fn lie_on_toe(state: &State, world: &mut World) -> Option<()> {
    let mover = character(state, world)?;
    let (toe, first_leg, second_leg) = (mover.b_toe, mover.b_leg1, mover.b_leg2);
    let atoms = &world.atoms;
    let toe_horizontal = element(&atoms.ax, toe)?;
    let feet_vertical = (element(&atoms.ay, first_leg)? + element(&atoms.ay, second_leg)?) / 2.0;
    let toe_speed_horizontal = element(&atoms.atox, toe)?;
    let toe_speed_vertical = element(&atoms.atoy, toe)?;
    let mover = character_mut(state, world)?;
    mover.position_horizontal = toe_horizontal;
    mover.position_vertical = feet_vertical;
    mover.sit = 1.0;
    mover.tox = toe_speed_horizontal;
    mover.toy = toe_speed_vertical;
    Some(())
}
