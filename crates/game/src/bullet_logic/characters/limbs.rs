//! Which limb of the character in `mc2` a projectile hits
//! (frame2.js:30329–30395).
use crate::atom::World;
use crate::bullet_logic::atom_cross::bullet_hits_atom;
use crate::bullet_logic::characters::{ARMS, BODY, HEAD, LEGS, set_part, subject};
use crate::bullet_logic::segment_cross::bullet_hits_segment;
use crate::contact::State;

/// What the limb tests found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Limb {
    /// A limb of this part was hit; `str` holds the part.
    Hit(f64),
    /// No limb was hit: `i3` is -1 and `str` keeps its value.
    Missed,
}

/// The limbs of `mc2` in the order the original tests them: the head's
/// two atoms, the body or, while the body is whole, the segment from the
/// body to the toe, the toe, each arm while the character is dying or
/// dead, and each leg or the segment from the toe to it. Each `||` and
/// `&&` stops as the original's does, and each property of `mc2` is read
/// when the original reads it. The first hit sets `i3` to its atom,
/// writes its part to `str` and returns it; with none `i3` is -1.
/// `None` where the original throws. A hit atom is a number: an
/// `undefined` atom id (a removed corpse's) finds no position record and
/// is never hit.
pub(crate) fn find_limb(state: &mut State, world: &mut World, bullet: f64) -> Option<Limb> {
    let head_end = subject(state, world)?.b_head_end;
    let mut is_hit = bullet_hits_atom(state, world, bullet, head_end)?;
    if !is_hit {
        let head_start = subject(state, world)?.b_head_start;
        is_hit = bullet_hits_atom(state, world, bullet, head_start)?;
    }
    if is_hit {
        state.i3 = subject(state, world)?.b_head_end?;
        return Some(Limb::Hit(set_part(state, HEAD)));
    }
    let body = subject(state, world)?.b_body;
    is_hit = bullet_hits_atom(state, world, bullet, body)?;
    if !is_hit && !subject(state, world)?.brk_body {
        let found = subject(state, world)?;
        let (body, toe) = (found.b_body, found.b_toe);
        is_hit = bullet_hits_segment(state, world, bullet, body, toe)?;
    }
    if is_hit {
        state.i3 = subject(state, world)?.b_body?;
        return Some(Limb::Hit(set_part(state, BODY)));
    }
    let toe = subject(state, world)?.b_toe;
    if bullet_hits_atom(state, world, bullet, toe)? {
        state.i3 = subject(state, world)?.b_toe?;
        return Some(Limb::Hit(set_part(state, LEGS)));
    }
    let arm = subject(state, world)?.b_arm1;
    is_hit = bullet_hits_atom(state, world, bullet, arm)?;
    if is_hit {
        let found = subject(state, world)?;
        is_hit = found.dying || found.dead;
    }
    if is_hit {
        state.i3 = subject(state, world)?.b_arm1?;
        return Some(Limb::Hit(set_part(state, ARMS)));
    }
    let arm = subject(state, world)?.b_arm2;
    is_hit = bullet_hits_atom(state, world, bullet, arm)?;
    if is_hit {
        let found = subject(state, world)?;
        is_hit = found.dying || found.dead;
    }
    if is_hit {
        state.i3 = subject(state, world)?.b_arm2?;
        return Some(Limb::Hit(set_part(state, ARMS)));
    }
    let leg = subject(state, world)?.b_leg1;
    is_hit = bullet_hits_atom(state, world, bullet, leg)?;
    if !is_hit {
        let found = subject(state, world)?;
        let (toe, leg) = (found.b_toe, found.b_leg1);
        is_hit = bullet_hits_segment(state, world, bullet, toe, leg)?;
    }
    if is_hit {
        state.i3 = subject(state, world)?.b_leg1?;
        return Some(Limb::Hit(set_part(state, LEGS)));
    }
    let leg = subject(state, world)?.b_leg2;
    is_hit = bullet_hits_atom(state, world, bullet, leg)?;
    if !is_hit {
        let found = subject(state, world)?;
        let (toe, leg) = (found.b_toe, found.b_leg2);
        is_hit = bullet_hits_segment(state, world, bullet, toe, leg)?;
    }
    if is_hit {
        state.i3 = subject(state, world)?.b_leg2?;
        return Some(Limb::Hit(set_part(state, LEGS)));
    }
    state.i3 = -1.0;
    Some(Limb::Missed)
}
