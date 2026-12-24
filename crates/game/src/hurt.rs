//! Pain reaction of a character: the voice line, the jolt of its limbs by
//! the region last hit, and the hand-over to dying.
use crate::atom::{Atoms, ElementKey, World, slot};
use crate::contact::{Event, Events, Player, State, VoiceList};
use crate::effect::{BUBBLE_EFFECT, effect};
use crate::heal::make_dying;
use crate::limb_break::hurt_nopain;
use crate::spawn::spawn_player_immediately;
use pb2_js_number::js_floor;

/// Strength of a hit when the caller passes none.
///
/// Original: default `$ррpОео=1` in `$оo1pO`, game/scripts/frame2.js:16730–16730
pub const DEFAULT_HURT_POWER: f64 = 1.0;

/// Minimum alpha of a ghost that is hurt.
///
/// Original: literal in `$оo1pO`, game/scripts/frame2.js:16750–16751
const GHOST_HURT_ALPHA: f64 = 0.3;

/// Stability of a dying character after a hit.
///
/// Original: literal in `$оo1pO`, game/scripts/frame2.js:16950–16950
const DYING_STABILITY: f64 = -2.0;

/// Add to one element of an atom array; `None` where the original would
/// write to a property that is not an element.
fn add(list: &mut [f64], atom: impl ElementKey, amount: f64) -> Option<()> {
    let element = list.get_mut(slot(atom)?)?;
    *element += amount;
    Some(())
}

/// Subtract from one element of an atom array; `None` as for `add`.
fn subtract(list: &mut [f64], atom: impl ElementKey, amount: f64) -> Option<()> {
    let element = list.get_mut(slot(atom)?)?;
    *element -= amount;
    Some(())
}

/// Jolt the limbs of a character away from the region last hit,
/// frame2.js:16877–16935.
fn jolt(state: &State, atoms: &mut Atoms, player: &Player, power: f64) -> Option<()> {
    let side = player.side;
    if player.lastshot.loosely_equals_number(state.head_hit) {
        subtract(&mut atoms.atox, player.b_head_end, side * 4.0 * power)?;
        subtract(&mut atoms.atox, player.b_head_start, side * 3.0 * power)?;
        subtract(&mut atoms.atoy, player.b_arm1, 3.0 * power)?;
        subtract(&mut atoms.atoy, player.b_arm2, 2.0 * power)?;
        add(&mut atoms.atox, player.b_leg1, side * 3.0 * power)?;
        subtract(&mut atoms.atoy, player.b_leg1, 2.0 * power)?;
    } else if player.lastshot.loosely_equals_number(state.body_hit) {
        add(&mut atoms.atox, player.b_head_end, side * 1.0 * power)?;
        subtract(&mut atoms.atox, player.b_head_start, side * 1.0 * power)?;
        subtract(&mut atoms.atox, player.b_toe, side * 2.0 * power)?;
        subtract(&mut atoms.atox, player.b_arm1, side * 1.0 * power)?;
        subtract(&mut atoms.atox, player.b_arm2, side * 2.0 * power)?;
        add(&mut atoms.atoy, player.b_arm1, 1.0 * power)?;
        add(&mut atoms.atoy, player.b_arm2, 2.0 * power)?;
        add(&mut atoms.atox, player.b_leg1, side * 2.0 * power)?;
        subtract(&mut atoms.atox, player.b_leg2, side * 1.0 * power)?;
    } else if player.lastshot.loosely_equals_number(state.arms_hit) {
        add(&mut atoms.atox, player.b_head_end, side * 1.0 * power)?;
        subtract(&mut atoms.atox, player.b_head_start, side * 1.0 * power)?;
        subtract(&mut atoms.atox, player.b_body, side * 2.0 * power)?;
        subtract(&mut atoms.atox, player.b_arm1, side * 2.0 * power)?;
        subtract(&mut atoms.atox, player.b_arm2, side * 2.0 * power)?;
        subtract(&mut atoms.atoy, player.b_arm1, 4.0 * power)?;
        subtract(&mut atoms.atoy, player.b_arm2, 3.0 * power)?;
    } else if player.lastshot.loosely_equals_number(state.legs_hit) {
        subtract(&mut atoms.atox, player.b_head_end, side * 1.0 * power)?;
        add(&mut atoms.atox, player.b_head_start, side * 1.0 * power)?;
        subtract(&mut atoms.atox, player.b_toe, side * 1.0 * power)?;
        add(&mut atoms.atox, player.b_arm1, side * 1.0 * power)?;
        add(&mut atoms.atox, player.b_arm2, side * 1.0 * power)?;
        subtract(&mut atoms.atoy, player.b_arm1, 2.0 * power)?;
        subtract(&mut atoms.atoy, player.b_arm2, 3.0 * power)?;
        subtract(&mut atoms.atox, player.b_leg1, side * 3.0 * power)?;
        subtract(&mut atoms.atox, player.b_leg2, side * 4.0 * power)?;
    }
    Some(())
}

/// React to a hit on the character `player_index` with strength `power`
/// (1 by default in the original). `clock` is `Date.now()`, read where
/// the original reads it (frame2.js:16873) and passed on. Returns `None` where the original would
/// throw on a missing character or write outside the atom arrays, or where
/// a random draw is missing.
///
/// `say` (frame2.js:6811), which only plays the line and writes its own
/// time stamp, is emitted as an event in call order.
///
/// Original: `$оo1pO`, game/scripts/frame2.js:16730–16952
/// Flash: `Hurt`, `flash/pb2_re34_fla/MainTimeline.as:16421`
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Preserve the original nested tests and exact comparisons"
)]
pub fn hurt(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    power: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let mut power = power;
    let index = slot(player_index)?;
    let isplayer = world.mens.get(index)?.isplayer;
    if !state.mp_mode
        || state.apply_remote_impulses
        || (player_index == state.mp_myid && !state.mp_spectator)
        || !isplayer
    {
    } else {
        power = 0.0;
    }
    let player = world.mens.get_mut(index)?;
    player.regentim = 0.0;
    if player.notspawned {
        spawn_player_immediately(state, world, events, player_index)?;
    }
    let player = world.mens.get_mut(index)?;
    player.last_contact = 0.0;
    if player.hea > 0.0 {
        if player.is_ghost {
            if player.alpha < GHOST_HURT_ALPHA {
                player.alpha = GHOST_HURT_ALPHA;
            }
        }
        if clock() > player.voice_quiet_until {
            if player.voice_hurt_lines > 0.0 {
                let line = js_floor(state.random()? * player.voice_hurt_lines);
                let at = (player.position_horizontal, player.position_vertical);
                events.push(Event::SayAlways(
                    player_index,
                    VoiceList::Hurt,
                    line,
                    at,
                    clock(),
                ));
            }
        }
        let player = world.mens.get(index)?;
        jolt(state, &mut world.atoms, player, power)?;
        if player.inwater {
            let head = slot(player.b_head_start)?;
            let (horizontal, vertical) = (*world.atoms.ax.get(head)?, *world.atoms.ay.get(head)?);
            effect(
                state,
                world,
                events,
                horizontal,
                vertical,
                BUBBLE_EFFECT,
                0.0,
                0.0,
            )?;
        }
    }
    let player = world.mens.get(index)?;
    if player.hea < state.dying_after
        && (player_index != state.mp_myid || state.mp_spectator || state.mp_mode || state.pro_bots)
    {
        make_dying(state, world, events, player_index, clock)?;
    }
    hurt_nopain(state, world, events, player_index, clock)?;
    let player = world.mens.get_mut(index)?;
    if player.dying {
        player.stability = DYING_STABILITY;
    }
    Some(())
}
