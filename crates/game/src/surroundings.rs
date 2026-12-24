//! What the map does to a character after the fire block of `PlayerLogic`
//! (frame2.js:35915–36008): the network check, the kill below the map or
//! outside its sides, and the pushers the character's atoms overlap.
use crate::atom::{World, element, slot};
use crate::bone::verift_mp;
use crate::contact::{Events, Hit, Player, State, js_max, js_min};
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::physics::math_abs;
use crate::player_logic::Center;
use crate::script_value::ScriptValue;

/// Checkpoint number `verift_mp` receives after the fire block.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35919–35926
const CHECKPOINT_AFTER_FIRE: f64 = -3.0;

/// `lastshotbygun` of a character killed outside the map's sides or by a
/// pusher, `$oеAIН`; `lastshotbygun_name` (frame2.js:8352) reads it as
/// `"nothing"`.
///
/// Original: `$oеAIН`, game/scripts/frame2.js:4793–4793
const NOTHING: f64 = -16.0;

/// `lastshotbygun` of a character that fell below the map, `$оoАсН`.
///
/// Original: `$оoАсН`, game/scripts/frame2.js:4794–4794
const FELL: f64 = -17.0;

/// Distance around a pusher within which its overlap is tested.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35949–35951
const PUSHER_NEAR: f64 = 150.0;

/// Distance below a pusher within which its overlap is tested.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35952–35952
const PUSHER_NEAR_BELOW: f64 = 240.0;

/// Margin around the character's atoms for the pusher overlap.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35955–35959
const PUSHER_MARGIN: f64 = 10.0;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// From the fire block's end to the pushers, for `mc`, player
/// `player_index`. `clock` is `getTimer()`. `None` where the original
/// throws.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35915–36008
pub fn update_surroundings(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    clock: &dyn Fn() -> f64,
    center: &mut Center,
) -> Option<()> {
    character_mut(state, world)?.last_shoot_chance = false;
    if state.mp_mode {
        let mover = character(state, world)?.clone();
        for atom in [
            mover.b_body,
            mover.b_toe,
            mover.b_leg1,
            mover.b_leg2,
            mover.b_arm1,
            mover.b_arm2,
            mover.b_head_start,
            mover.b_head_end,
        ] {
            verift_mp(world, atom, CHECKPOINT_AFTER_FIRE)?;
        }
    }
    kill_outside_map(state, world)?;
    state.i2 = 0.0;
    while state.i2 < state.pushstotal {
        push(state, world, events, player_index, clock, center)?;
        state.i2 += 1.0;
    }
    Some(())
}

/// Below the map's bottom, or, unless its top is open, above its top or
/// beyond a side, the character's health is gone.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35929–35946
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn kill_outside_map(state: &State, world: &mut World) -> Option<()> {
    let body_hit = state.body_hit;
    let mover = character_mut(state, world)?;
    if mover.position_vertical > state.g_maxy {
        mover.hea = 0.0;
        mover.lastshot = Hit::Number(body_hit);
        mover.lastshotbygun = crate::last_shot_by_gun::LastShotByGun::Number(FELL);
    }
    if !state.open_top {
        if mover.position_vertical < state.g_miny
            || mover.position_horizontal < state.g_minx
            || mover.position_horizontal > state.g_maxx
        {
            mover.hea = 0.0;
            mover.lastshot = Hit::Number(body_hit);
            mover.lastshotbygun = crate::last_shot_by_gun::LastShotByGun::Number(NOTHING);
        }
    }
    Some(())
}

/// The box around the character's legs, upper head, body and toe, with
/// the original's `Math.min` of the body and the toe inside the maxima
/// and its one-argument `Math.min` and `Math.max` of the toe.
///
/// Original: statements in `$0Мpеol`, game/scripts/frame2.js:35955–35959
///
/// # Quirk
/// The right and bottom edges take the smaller of the body and the toe
/// (`Math.max(...,Math.min($Il[b_body],Math.max($Il[b_toe])))`), so they
/// can miss a toe beyond the body. Kept as written.
fn atom_box(list: &[f64], mover: &Player) -> Option<(f64, f64)> {
    let leg1 = element(list, mover.b_leg1)?;
    let leg2 = element(list, mover.b_leg2)?;
    let head = element(list, mover.b_head_end)?;
    let body = element(list, mover.b_body)?;
    let toe = element(list, mover.b_toe)?;
    let low = js_min(leg1, js_min(leg2, js_min(head, js_min(body, toe)))) - PUSHER_MARGIN;
    let high = js_max(leg1, js_max(leg2, js_max(head, js_min(body, toe)))) + PUSHER_MARGIN;
    Some((low, high))
}

/// Pusher `i2`: near the character and overlapping its atoms, it pushes
/// it, takes stability and, unless it is dead, does its damage: a
/// negative damage also bleeds at a random point inside the pusher and
/// always hurts, a positive one hurts one tick in twenty.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35949–36007
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn push(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    clock: &dyn Fn() -> f64,
    center: &mut Center,
) -> Option<()> {
    let pushers = &world.pushers;
    let pusher = state.i2;
    let left = element(&pushers.pushx, pusher)?;
    let top = element(&pushers.pushy, pusher)?;
    let mover = character(state, world)?;
    let is_near = mover.position_horizontal > left - PUSHER_NEAR
        && mover.position_horizontal < element(&pushers.pushw, pusher)? + PUSHER_NEAR
        && mover.position_vertical > top - PUSHER_NEAR
        && mover.position_vertical < element(&pushers.pushh, pusher)? + PUSHER_NEAR_BELOW;
    if !is_near {
        return Some(());
    }
    let (low_horizontal, high_horizontal) = atom_box(&world.atoms.ax, mover)?;
    center.horizontal = ScriptValue::Number(low_horizontal);
    state.xx = high_horizontal;
    let (low_vertical, high_vertical) = atom_box(&world.atoms.ay, mover)?;
    center.vertical = ScriptValue::Number(low_vertical);
    state.yy = high_vertical;
    let right = element(&pushers.pushw, pusher)?;
    let bottom = element(&pushers.pushh, pusher)?;
    let misses = (state.xx < left || center.horizontal.to_number() > right)
        || (state.yy < top || center.vertical.to_number() > bottom);
    if misses {
        return Some(());
    }
    let speed = state.thispulspeed;
    let push_horizontal = element(&pushers.pushtox, pusher)?;
    let push_vertical = element(&pushers.pushtoy, pusher)?;
    let stability = element(&pushers.pushstab, pusher)?;
    let damage = element(&pushers.pushdamage, pusher)?;
    let mover = character_mut(state, world)?;
    mover.tox += push_horizontal * speed;
    mover.toy += push_vertical * speed;
    mover.stability -= stability * 0.01 * speed;
    if damage != 0.0 && !mover.dead {
        if !state.mp_mode || state.mp_myid == player_index || !mover.isplayer {
            mover.hea -= math_abs(damage * speed);
            mover.lastshot = Hit::Number(state.body_hit);
            mover.lastshotbygun = crate::last_shot_by_gun::LastShotByGun::Number(NOTHING);
        }
        if damage < 0.0 {
            bleed(
                state,
                world,
                events,
                player_index,
                (left, top, right, bottom),
            )?;
        }
        if state.random()? > 0.95 || damage < 0.0 {
            hurt(
                state,
                world,
                events,
                player_index,
                DEFAULT_HURT_POWER,
                clock,
            )?;
        }
    }
    Some(())
}

/// Blood at a random point near the character, kept inside the pusher;
/// a dead local player or a dead enemy loses its body health first.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35979–36002
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn bleed(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    pusher: (f64, f64, f64, f64),
) -> Option<()> {
    let (left, top, right, bottom) = pusher;
    let mover = character(state, world)?;
    state.horizontal_contact = mover.position_horizontal - 20.0 + state.random()? * 40.0;
    let mover = character(state, world)?;
    state.vertical_contact = mover.position_vertical - state.random()? * 80.0;
    if state.horizontal_contact < left {
        state.horizontal_contact = left;
    }
    if state.horizontal_contact > right {
        state.horizontal_contact = right;
    }
    if state.vertical_contact < top {
        state.vertical_contact = top;
    }
    if state.vertical_contact > bottom {
        state.vertical_contact = bottom;
    }
    let mover = character(state, world)?;
    if mover.hea <= 0.0 {
        let is_mine = state.mp_myid == player_index && !state.casual_mode;
        if is_mine || mover.team != world.mens.get(slot(state.mp_myid)?)?.team {
            let mover = character_mut(state, world)?;
            if mover.hp_body > 0.0 {
                mover.hp_body = 0.0;
            }
        }
    }
    state.effcolor = Some(player_index);
    let first = -3.0 + state.random()? * 6.0;
    let second = -3.0 + state.random()? * 6.0;
    crate::flow::flow_at(
        state,
        world,
        events,
        (state.horizontal_contact, state.vertical_contact),
        0.0,
        (first, second),
        5.0,
        crate::flow::FlowSync::Quiet,
    )
}
