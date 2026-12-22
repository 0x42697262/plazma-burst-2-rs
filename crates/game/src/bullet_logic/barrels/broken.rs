//! A projectile against the two halves of a broken barrel
//! (frame2.js:30143–30231): each half is a square around its clip that
//! the step's segment crosses on a diagonal.
use crate::atom::{BarrelClip, World};
use crate::bullet_logic::barrels::{HIDDEN_POWER, held_barrel, push_atom, throw_sparks, wake};
use crate::bullet_logic::ignore::{BARREL_KIND, ignore_target};
use crate::contact::{Events, State, js_max, js_min};
use crate::effect::{SPARK_EFFECT, effect};
use crate::projectile::{projectile, projectile_mut};
use crate::trace::check_cross;

/// The last half, `b2`, of the loop over the halves `b1` and `b2`.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30143–30143
const LAST_HALF: f64 = 2.0;

/// Half the side of the square around a half's clip.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30149–30209
const HALF_SIDE: f64 = 10.0;

/// `mc2["b"+i3]`: the clip of half `half`; `None` for another number,
/// whose property reads `undefined`, on which the original throws.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn half_clip(state: &State, world: &World, half: f64) -> Option<BarrelClip> {
    let held = held_barrel(state, world)?;
    if half == 1.0 {
        return Some(held.b1);
    }
    if half == LAST_HALF {
        return Some(held.b2);
    }
    None
}

/// `mc2.x+mc2["b"+i3].x` and `mc2.y+mc2["b"+i3].y`: the middle of the
/// half `i3`, read anew at each use as the original does.
fn half_center(state: &State, world: &World) -> Option<(f64, f64)> {
    let clip = half_clip(state, world, state.i3)?;
    let held = held_barrel(state, world)?;
    Some((
        held.position_horizontal + clip.position_horizontal,
        held.position_vertical + clip.position_vertical,
    ))
}

/// The broken barrel `barrel`, held in `mc2`, against projectile
/// `bullet`, for each half; the loop variable is the global `i3`.
/// `None` where the original throws or a callee reaches code not
/// translated.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30143–30148
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30231–30231
pub(crate) fn hit_broken_barrel(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    bullet: f64,
    barrel: f64,
) -> Option<()> {
    state.i3 = 1.0;
    while state.i3 <= LAST_HALF {
        hit_half(state, world, events, bullet, barrel)?;
        state.i3 += 1.0;
    }
    Some(())
}

/// Half `i3` of the broken barrel `mc2`: when the step's box meets the
/// half's square and the step crosses one of its diagonals, the
/// projectile passes the barrel from now on and pushes the half's four
/// atoms.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30149–30152
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30230–30230
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn hit_half(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    bullet: f64,
    barrel: f64,
) -> Option<()> {
    let current = projectile(world, bullet)?;
    let (next_horizontal, next_vertical) = (current.nx, current.ny);
    let last_horizontal = current.flight.lx.to_number();
    let last_vertical = current.flight.ly.to_number();
    let (center_horizontal, center_vertical) = half_center(state, world)?;
    if js_max(next_horizontal, last_horizontal) >= center_horizontal - HALF_SIDE {
        if js_min(next_horizontal, last_horizontal) <= center_horizontal + HALF_SIDE {
            if js_max(next_vertical, last_vertical) >= center_vertical - HALF_SIDE {
                if js_min(next_vertical, last_vertical) <= center_vertical + HALF_SIDE {
                    if crosses_half(state, world, bullet)? {
                        push_half(state, world, events, bullet, barrel)?;
                    }
                }
            }
        }
    }
    Some(())
}

/// The two `check_cross` tests of the step against the half's rising,
/// then falling diagonal; the second runs only when the first misses.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30153–30162
fn crosses_half(state: &mut State, world: &World, bullet: f64) -> Option<bool> {
    let current = projectile(world, bullet)?;
    let (next_horizontal, next_vertical) = (current.nx, current.ny);
    let last_horizontal = current.flight.lx.to_number();
    let last_vertical = current.flight.ly.to_number();
    let (center_horizontal, center_vertical) = half_center(state, world)?;
    let crosses_rising = check_cross(
        state,
        last_horizontal,
        last_vertical,
        next_horizontal,
        next_vertical,
        center_horizontal - HALF_SIDE,
        center_vertical + HALF_SIDE,
        center_horizontal + HALF_SIDE,
        center_vertical - HALF_SIDE,
        bullet,
    );
    if crosses_rising {
        return Some(true);
    }
    let current = projectile(world, bullet)?;
    let (next_horizontal, next_vertical) = (current.nx, current.ny);
    let last_horizontal = current.flight.lx.to_number();
    let last_vertical = current.flight.ly.to_number();
    let (center_horizontal, center_vertical) = half_center(state, world)?;
    Some(check_cross(
        state,
        last_horizontal,
        last_vertical,
        next_horizontal,
        next_vertical,
        center_horizontal - HALF_SIDE,
        center_vertical - HALF_SIDE,
        center_horizontal + HALF_SIDE,
        center_vertical + HALF_SIDE,
        bullet,
    ))
}

/// The step crossed half `i3`: the projectile passes the barrel from now
/// on, pushes and wakes the half's atoms (the upper half's `b_left_top`,
/// `b_right_top`, `b_right1`, `b_left1`; the lower half's `b_left2`,
/// `b_right2`, `b_right_bottom`, `b_left_bottom`), throws sparks from the
/// step's start clamped into the square, and hides when it is spent.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30163–30229
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn push_half(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    bullet: f64,
    barrel: f64,
) -> Option<()> {
    ignore_target(state, world, bullet, BARREL_KIND, barrel)?;
    if state.i3 == 1.0 {
        let held = held_barrel(state, world)?;
        let atoms = [
            held.b_left_top,
            held.b_right_top,
            held.b_right1,
            held.b_left1,
        ];
        for atom in atoms {
            push_atom(world, bullet, atom)?;
        }
        let held = held_barrel(state, world)?;
        let atoms = [
            held.b_left_top,
            held.b_right_top,
            held.b_right1,
            held.b_left1,
        ];
        for atom in atoms {
            wake(world, atom)?;
        }
    } else {
        let held = held_barrel(state, world)?;
        let atoms = [
            held.b_left2,
            held.b_right2,
            held.b_right_bottom,
            held.b_left_bottom,
        ];
        for atom in atoms {
            push_atom(world, bullet, atom)?;
        }
        let held = held_barrel(state, world)?;
        let atoms = [
            held.b_right_bottom,
            held.b_left_bottom,
            held.b_right2,
            held.b_left2,
        ];
        for atom in atoms {
            wake(world, atom)?;
        }
    }
    let last_horizontal = projectile(world, bullet)?.flight.lx.to_number();
    let (center_horizontal, _) = half_center(state, world)?;
    let horizontal = js_max(
        center_horizontal - HALF_SIDE,
        js_min(last_horizontal, center_horizontal + HALF_SIDE),
    );
    let last_vertical = projectile(world, bullet)?.flight.ly.to_number();
    let (_, center_vertical) = half_center(state, world)?;
    let vertical = js_max(
        center_vertical - HALF_SIDE,
        js_min(last_vertical, center_vertical + HALF_SIDE),
    );
    let power = projectile(world, bullet)?.power;
    effect(
        state,
        world,
        events,
        horizontal,
        vertical,
        SPARK_EFFECT,
        power,
        0.0,
    )?;
    if projectile(world, bullet)?.power < HIDDEN_POWER {
        projectile_mut(world, bullet)?.visible = false;
    }
    throw_sparks(state, world, events, bullet, (horizontal, vertical))
}
