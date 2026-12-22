//! Characters pushing each other apart (frame2.js:36414–36559), part of
//! the standing block of `PlayerLogic` ([`crate::standing`]): a stable,
//! living character whose box overlaps `mc`'s is moved apart from it
//! sideways, sharing their speed by mobility, or, when they overlap more
//! in height, one stands on the other.
use crate::atom::{World, slot};
use crate::contact::{Player, State, Subject, js_max};
use crate::physics::math_abs;
use crate::player_logic::Center;
use crate::script_value::ScriptValue;

/// Half the width of a character of scale 1 as `mc` tests the overlap.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36424–36425
const OWN_HALF_WIDTH: f64 = 10.0;

/// Half the width of a character of scale 1 as the other one is tested.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36424–36425
const OTHER_HALF_WIDTH: f64 = 20.0;

/// Height of a character of scale 1.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36426–36427,
/// 36433, 36463, 36474 and 36514
const CHARACTER_HEIGHT: f64 = 82.0;

/// Factor of the horizontal distance against the vertical one.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36430–36430
const SIDEWAYS_WEIGHT: f64 = 2.5;

/// Depth below the other's top within which `mc` stands on it.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36433–36433
const STANDING_DEPTH: f64 = 32.0;

/// Distance each of the two keeps from their middle.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36445–36457
const HALF_GAP: f64 = 15.0;

/// Speed each of the two keeps away from their shared speed.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36448–36457
const PART_SPEED: f64 = 0.1;

/// Ticks over which the one on top takes the speed of the one below.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36495 and 36535
const CARRY_TICKS: f64 = 6.0;

/// Most speed per tick the one on top gains toward the one below.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36497–36503
/// and 36537–36543 (`0.5*3`)
const CARRY_STEP: f64 = 0.5 * 3.0;

fn player(world: &World, index: usize) -> Option<&Player> {
    world.mens.get(index)
}

fn player_mut(world: &mut World, index: usize) -> Option<&mut Player> {
    world.mens.get_mut(index)
}

/// Push `mc`, player `player_index`, apart from every other character in
/// use; the loop runs on the global `i2` and leaves each candidate in
/// `mc2`. `None` where the original throws.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36415–36558
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn push_players(
    state: &mut State,
    world: &mut World,
    player_index: f64,
    center: &mut Center,
) -> Option<()> {
    state.i2 = 0.0;
    while state.i2 < state.playerstotal {
        if state.i2 != player_index {
            let other = slot(state.i2)?;
            if player(world, other)?.io {
                state.mc2 = Some(Subject::Character(other));
                let mover = player(world, state.mc.character()?)?;
                let pushed = player(world, other)?;
                if pushed.team != mover.team || mover.team > 0.0 || pushed.team > 0.0 {
                    if pushed.stability > 0.0 {
                        if pushed.hea > 0.0 {
                            if overlaps(state, mover, pushed) {
                                push_pair(state, world, other, center)?;
                            }
                        }
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    Some(())
}

/// The boxes of `mover` and `pushed` overlap.
///
/// Original: conditions in `$0Мpеol`, game/scripts/frame2.js:36424–36427
fn overlaps(state: &State, mover: &Player, pushed: &Player) -> bool {
    let sitmax = state.sitmax;
    mover.position_horizontal + OWN_HALF_WIDTH * mover.scale
        > pushed.position_horizontal - OTHER_HALF_WIDTH * pushed.scale
        && mover.position_horizontal - OWN_HALF_WIDTH * mover.scale
            < pushed.position_horizontal + OTHER_HALF_WIDTH * pushed.scale
        && mover.position_vertical - mover.sit * sitmax * mover.scale
            > pushed.position_vertical - CHARACTER_HEIGHT * pushed.scale
        && mover.position_vertical - CHARACTER_HEIGHT * mover.scale
            < pushed.position_vertical - pushed.sit * sitmax * pushed.scale
}

/// Push `mc` and `mens[other]` apart: sideways where the weighted
/// horizontal distance `cx` exceeds the vertical one `cy`, else one on
/// top of the other.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36428–36555
fn push_pair(
    state: &mut State,
    world: &mut World,
    other: usize,
    center: &mut Center,
) -> Option<()> {
    let sitmax = state.sitmax;
    let mover = player(world, state.mc.character()?)?;
    let pushed = player(world, other)?;
    center.horizontal = ScriptValue::Number(
        math_abs(pushed.position_horizontal - mover.position_horizontal) * SIDEWAYS_WEIGHT,
    );
    center.vertical =
        ScriptValue::Number(math_abs(pushed.position_vertical - mover.position_vertical));
    let is_on_top = mover.position_vertical
        < pushed.position_vertical - CHARACTER_HEIGHT * pushed.scale
            + mover.sit * sitmax * mover.scale
            + STANDING_DEPTH;
    if is_on_top {
        center.horizontal = ScriptValue::Number(0.0);
        center.vertical = ScriptValue::Number(1.0);
    }
    if center.horizontal.to_number() > center.vertical.to_number() {
        push_sideways(state, world, other)
    } else {
        stack(state, world, other)
    }
}

/// Both move 15 units of the scale from their middle and part with
/// their speed shared by mobility.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36439–36459
#[expect(
    clippy::manual_midpoint,
    reason = "The original adds and halves; midpoint rounds differently"
)]
fn push_sideways(state: &mut State, world: &mut World, other: usize) -> Option<()> {
    let own = state.mc.character()?;
    let mover = player(world, own)?;
    let pushed = player(world, other)?;
    state.horizontal_contact = (mover.position_horizontal + pushed.position_horizontal) / 2.0;
    state.vertical_contact = (mover.tox * mover.mobility + pushed.tox * pushed.mobility)
        / js_max(1.0, mover.mobility + pushed.mobility);
    let middle = state.horizontal_contact;
    let shared = state.vertical_contact;
    if mover.position_horizontal < pushed.position_horizontal {
        player_mut(world, own)?.position_horizontal = middle - HALF_GAP;
        player_mut(world, other)?.position_horizontal = middle + HALF_GAP;
        player_mut(world, own)?.tox = shared - PART_SPEED;
        player_mut(world, other)?.tox = shared + PART_SPEED;
    } else {
        player_mut(world, other)?.position_horizontal = middle - HALF_GAP;
        player_mut(world, own)?.position_horizontal = middle + HALF_GAP;
        player_mut(world, other)?.tox = shared - PART_SPEED;
        player_mut(world, own)?.tox = shared + PART_SPEED;
    }
    Some(())
}

/// The one above stands on the one below when it falls onto it: both
/// meet at the middle of their heights `u` with their vertical speed
/// shared by mobility `v`, and the one on top, landing, takes the
/// horizontal speed of the one below (`x4`).
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36461–36546
#[expect(
    clippy::collapsible_else_if,
    reason = "Keep the original if-else of who is on top"
)]
fn stack(state: &mut State, world: &mut World, other: usize) -> Option<()> {
    let own = state.mc.character()?;
    let sitmax = state.sitmax;
    let mover = player(world, own)?;
    let pushed = player(world, other)?;
    state.horizontal_contact = (mover.position_vertical
        - (CHARACTER_HEIGHT - mover.sit * sitmax) * mover.scale / 2.0
        + pushed.position_vertical
        - (CHARACTER_HEIGHT - pushed.sit * sitmax) * pushed.scale / 2.0)
        / 2.0;
    state.vertical_contact = (mover.toy * mover.mobility + pushed.toy * pushed.mobility)
        / js_max(1.0, mover.mobility + pushed.mobility);
    let middle = state.horizontal_contact;
    let shared = state.vertical_contact;
    if mover.position_vertical < pushed.position_vertical {
        if mover.toy >= pushed.toy {
            let mover_lift = mover.sit * sitmax / 2.0 * mover.scale;
            player_mut(world, own)?.position_vertical = middle + mover_lift;
            let pushed = player_mut(world, other)?;
            if !pushed.stand {
                pushed.position_vertical = middle + CHARACTER_HEIGHT * pushed.scale - mover_lift;
            }
            player_mut(world, own)?.toy = shared;
            player_mut(world, other)?.toy = shared;
            if !player(world, own)?.stand {
                player_mut(world, own)?.stand = true;
                state.x4 = player(world, other)?.tox;
                carry(state, world, own)?;
            }
        }
    } else {
        if mover.toy <= pushed.toy {
            let pushed_lift = pushed.sit * sitmax / 2.0;
            player_mut(world, other)?.position_vertical = middle + pushed_lift;
            let mover = player_mut(world, own)?;
            if !mover.stand {
                mover.position_vertical = middle + CHARACTER_HEIGHT - pushed_lift;
            }
            player_mut(world, other)?.toy = shared;
            player_mut(world, own)?.toy = shared;
            if !player(world, other)?.stand {
                player_mut(world, other)?.stand = true;
                state.x4 = player(world, own)?.tox;
                carry(state, world, other)?;
            }
        }
    }
    Some(())
}

/// `mens[rider]`'s horizontal speed moves a sixth of the way toward `x4`,
/// then at most 1.5 per tick more, else it takes `x4`.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36495–36503 and
/// 36535–36543
fn carry(state: &State, world: &mut World, rider: usize) -> Option<()> {
    let target = state.x4;
    let speed = state.thispulspeed;
    let rider = player_mut(world, rider)?;
    rider.tox += (target / CARRY_TICKS - rider.tox * 1.0 / CARRY_TICKS) * speed;
    if rider.tox > target + CARRY_STEP * speed {
        rider.tox -= CARRY_STEP * speed;
    } else if rider.tox < target - CARRY_STEP * speed {
        rider.tox += CARRY_STEP * speed;
    } else {
        rider.tox = target;
    }
    Some(())
}
