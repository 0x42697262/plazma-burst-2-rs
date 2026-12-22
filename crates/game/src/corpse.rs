//! The corpse of a bot (frame2.js:37754–37833): a dead bot that is an
//! enemy, or any bot in multiplayer or of a team other than 0, counts
//! `deadtim`, fades after 100 or 200 ticks, and once transparent leaves the
//! game; in single player, but for the local player's slot, its atoms are
//! disposed of and its clip is removed.
use crate::atom::{World, slot};
use crate::atom_life::dispose_atom;
use crate::contact::{Event, Events, Player, State};
use crate::script_value::{ScriptValue, write};

/// `deadtim` after which a corpse fades while the simulation is behind,
/// and the opacity it loses per tick then.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37771–37772
const STRESSED_FADE: (f64, f64) = (100.0, 0.4);

/// `deadtim` after which a corpse fades, and the opacity it loses per
/// tick.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37777–37778
const FADE: (f64, f64) = (200.0, 0.1);

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// Count, fade and remove the corpse of `mc`, player `player_index`.
/// `None` where the original throws.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37754–37833
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparisons of numbers and nested tests"
)]
pub fn fade_corpse(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
) -> Option<()> {
    let mover = character(state, world)?;
    if mover.dead {
        if !mover.isplayer {
            let local_team = world.mens.get(slot(state.mp_myid)?)?.team;
            if mover.team != local_team || state.mp_mode || mover.team != 0.0 {
                fade(state, world)?;
                if character(state, world)?.alpha < 0.0 {
                    remove(state, world, events, player_index)?;
                }
            }
        }
    }
    Some(())
}

/// `deadtim` grows by the tick speed on the plain quality settings, in
/// meat mode or in multiplayer; the corpse fades by 0.4 after 100 ticks
/// while the simulation is behind in single player, else by 0.1 after
/// 200 ticks while it is not transparent.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37761–37779
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn fade(state: &State, world: &mut World) -> Option<()> {
    let counts = (!state.super_computer && !state.hq) || state.meat_mode || state.mp_mode;
    let speed = state.gspeed;
    let mover = character_mut(state, world)?;
    if counts {
        mover.deadtim += speed;
    }
    if state.c_sim_stress && !state.mp_mode {
        let (after, loss) = STRESSED_FADE;
        if mover.deadtim > after {
            mover.alpha -= loss;
        }
    } else {
        let (after, loss) = FADE;
        if mover.alpha >= 0.0 {
            if mover.deadtim > after {
                mover.alpha -= loss;
            }
        }
    }
    Some(())
}

/// The transparent corpse leaves the game: not in use, hidden and
/// inactive; in single player, but for the local player's slot, its ten
/// atoms are disposed of, their indices become `undefined` (NaN here),
/// the display removes its clip and its slot is no longer in use.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37782–37832
///
/// # Quirk
/// The slot is marked inactive twice (frame2.js:37786 and 37792) and no
/// longer in use twice (37784 and 37824, `mens[i]` being `mc`); the
/// atoms of a whole body are disposed of twice, since its split atoms
/// are its body and toe.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparison of the player index and nested tests"
)]
fn remove(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
) -> Option<()> {
    let mover = character_mut(state, world)?;
    mover.io = false;
    mover.visible = false;
    write(
        &mut world.atoms.aactive,
        player_index,
        ScriptValue::Boolean(false),
    )?;
    if !state.mp_mode {
        if player_index != state.mp_myid {
            write(
                &mut world.atoms.aactive,
                player_index,
                ScriptValue::Boolean(false),
            )?;
            let mover = character(state, world)?;
            let atoms = [
                mover.b_toe,
                mover.b_body,
                mover.b_arm1,
                mover.b_arm2,
                mover.b_leg1,
                mover.b_leg2,
                mover.b_head_start,
                mover.b_head_end,
                mover.b_brk1,
                mover.b_brk2,
            ];
            for atom in atoms {
                dispose_atom(state, world, atom)?;
            }
            let mover = character_mut(state, world)?;
            mover.b_toe = f64::NAN;
            mover.b_body = f64::NAN;
            mover.b_arm1 = f64::NAN;
            mover.b_arm2 = f64::NAN;
            mover.b_leg1 = f64::NAN;
            mover.b_leg2 = f64::NAN;
            mover.b_head_start = f64::NAN;
            mover.b_head_end = f64::NAN;
            mover.b_brk1 = f64::NAN;
            mover.b_brk2 = f64::NAN;
            events.push(Event::RemoveCharacterClip(player_index));
            world.mens.get_mut(slot(player_index)?)?.io = false;
        }
    }
    Some(())
}
