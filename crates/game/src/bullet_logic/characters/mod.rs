//! Projectiles hitting characters (frame2.js:30315–30581): each character
//! a projectile may hit is tested limb by limb, and the limb hit takes
//! the damage.
use crate::atom::{World, slot};
use crate::bullet_logic::characters::limbs::{Limb, find_limb};
use crate::bullet_logic::ignore::is_ignored;
use crate::bullet_logic::kinds;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, FIRST_REDUCED_MODE, Player, State, Subject};
use crate::number_text::number_to_string;
use crate::projectile::{PLAYER_KIND, projectile};

mod hit;
mod limbs;
pub(crate) mod sync;

/// Limb part `head` (the Flash game's text, MainTimeline.as:27606).
///
/// Original: `$AН1ОН`, game/scripts/frame2.js:4797–4797
pub(crate) const HEAD: f64 = 0.0;

/// Limb part `arms`.
///
/// Original: `$сМАМc`, game/scripts/frame2.js:4798–4798
pub(crate) const ARMS: f64 = 1.0;

/// Limb part `legs`.
///
/// Original: `$TМАoМ`, game/scripts/frame2.js:4799–4799
pub(crate) const LEGS: f64 = 2.0;

/// Limb part `body`.
///
/// Original: `$АAНHe`, game/scripts/frame2.js:4800–4800
pub(crate) const BODY: f64 = 3.0;

/// Projectile frame that hits a dying character even when it is its
/// shooter, passes through it or is of the same team.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30319–30323
const FRAME_HITTING_DYING: f64 = 41.0;

/// [`crate::bullet_logic::globals::BulletGlobals::hit_fraction`] before
/// the limb tests: no crossing test found a fraction.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30328–30328
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30402–30402
const NO_HIT_FRACTION: f64 = 2.0;

/// The middle of the step divides the sum of its ends by this.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30397–30398
const HALVES: f64 = 2.0;

/// Projectile `pass.index` hits the characters it reaches, unless it is
/// a hand grenade: for each character that is in play, can be hit, is a
/// valid target and is on foot, the limbs are tested in order and the one
/// hit takes the damage. `None` where the original throws: a missing
/// projectile or character, or a NaN written to a tracked property.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30315–30581
pub(crate) fn hit_characters(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let index = pass.index;
    if projectile(world, index)?.cclass != kinds::HAND_GRENADE {
        let mut character = 0.0;
        while character < state.playerstotal {
            if is_target(state, world, index, character)? {
                hit_character(state, world, events, index, character, clock)?;
            }
            character += 1.0;
        }
    }
    Some(())
}

/// The tests before a character is tried (frame2.js:30317–30324): in
/// play, can be hit, not the shooter (unless a rail or a frame 41 shot
/// at a dying one), not passed through, an enemy or a valid friendly
/// target, and not in a vehicle. Testing whether it is passed through
/// updates the projectile's list.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn is_target(state: &State, world: &mut World, index: f64, character: f64) -> Option<bool> {
    let target = world.mens.get(slot(character)?)?;
    if !target.io || !target.can_be_hit {
        return Some(false);
    }
    let bullet = projectile(world, index)?;
    let is_dying_shot = bullet.current_frame == FRAME_HITTING_DYING && target.dying;
    if !(character != bullet.master || bullet.cclass == kinds::RAIL || is_dying_shot) {
        return Some(false);
    }
    let is_passed = is_ignored(state, world, index, PLAYER_KIND, character)?;
    let target = world.mens.get(slot(character)?)?;
    let bullet = projectile(world, index)?;
    let is_dying_shot = bullet.current_frame == FRAME_HITTING_DYING && target.dying;
    if is_passed && !is_dying_shot {
        return Some(false);
    }
    let owner = world.mens.get(slot(bullet.master)?)?;
    let is_valid = target.team != owner.team
        || bullet.current_frame == FRAME_HITTING_DYING
        || (target.team != 0.0 && !state.pro_bots && !state.mp_mode)
        || (target.hea <= 0.0 || (target.dying && !state.mp_mode))
        || (state.mp_mode && state.game_mode == FIRST_REDUCED_MODE);
    if !is_valid {
        return Some(false);
    }
    Some(target.incar == -1.0)
}

/// The character `mc2` holds; `None` while it holds anything else. In
/// this block it is always the character tried: only this block writes
/// it and no callee changes it.
pub(crate) fn subject<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(subject_index(state)?)
}

/// The index in `mens` of the character `mc2` holds.
pub(crate) fn subject_index(state: &State) -> Option<usize> {
    match state.mc2? {
        Subject::Character(index) => Some(index),
        Subject::Gun(_) | Subject::Barrel(_) | Subject::Vehicle(_) => None,
    }
}

/// `str=part`: the global `str` holds the limb part. The text global
/// keeps it as `String(part)`, which is what the readers of `str` as
/// text see; this block reads the number back from its return value.
pub(crate) fn set_part(state: &mut State, part: f64) -> f64 {
    state.str_text = Some(number_to_string(part));
    part
}

/// Character `character` is tried (frame2.js:30325–30581): it becomes
/// `mc2`, its limbs are tested, the hit position is the middle of the
/// step or the point the crossing test found, and a limb hit applies.
/// `i3` is not -1 after the tests only when a limb was hit: a hit atom
/// has a buffered position, so its number is never -1; the `None` for a
/// miss with `i3` not -1 is never reached.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn hit_character(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    character: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    state.mc2 = Some(Subject::Character(slot(character)?));
    state.i3 = -1.0;
    state.bullet_logic.hit_fraction = NO_HIT_FRACTION;
    let part = find_limb(state, world, index)?;
    let bullet = projectile(world, index)?;
    let last_horizontal = bullet.flight.lx.to_number();
    let last_vertical = bullet.flight.ly.to_number();
    let mut hit_horizontal = (last_horizontal + bullet.nx) / HALVES;
    let mut hit_vertical = (last_vertical + bullet.ny) / HALVES;
    if state.bullet_logic.hit_fraction != NO_HIT_FRACTION {
        let fraction = state.bullet_logic.hit_fraction;
        hit_horizontal = bullet.nx * fraction + last_horizontal * (1.0 - fraction);
        hit_vertical = bullet.ny * fraction + last_vertical * (1.0 - fraction);
    }
    if state.i3 != -1.0 {
        let Limb::Hit(part) = part else {
            return None;
        };
        crate::bullet_logic::characters::hit::apply_hit(
            state,
            world,
            events,
            (index, character),
            (hit_horizontal, hit_vertical),
            part,
            clock,
        )?;
    }
    Some(())
}
