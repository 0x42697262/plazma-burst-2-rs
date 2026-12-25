//! A projectile's list of targets it passes through, `$Аp0ре0`: the
//! closures `$AМ1clр` and `$сOо01Т` that `new_bullet` stores on each
//! projectile (frame2.js:31458–31535).
use crate::atom::{IgnoredTarget, World, slot};
use crate::barrel::number_at;
use crate::contact::State;
use crate::physics::dist2_d;
use crate::projectile::{PLAYER_KIND, projectile, projectile_mut, tracked};

/// Kind text of an ignored projectile.
///
/// Original: `$cМНp1`, game/_strings.js
pub(crate) const BULLET_KIND: &str = "bullet";

/// Kind text of an ignored gun.
///
/// Original: `$AАТрТ`, game/_strings.js
pub(crate) const GUN_KIND: &str = "gun";

/// Kind text of an ignored barrel.
///
/// Original: `$TAHо`, game/_strings.js
pub(crate) const BARREL_KIND: &str = "barrel";

/// A character stays ignored while its body is closer than this times
/// its scale to either end of the projectile's step.
///
/// Original: literals in `$AМ1clр`, game/scripts/frame2.js:31472–31473
const PLAYER_REACH: f64 = 120.0;

/// Time units of `fun_time_spend` after which another target is no
/// longer ignored.
///
/// Original: literal in `$AМ1clр`, game/scripts/frame2.js:31485–31485
const OTHER_TIME: f64 = 5.0;

/// `$AМ1clр(kind, index)`: whether projectile `bullet` passes through
/// the target. When the projectile moved since the last check, the list
/// first drops the characters that left its reach and the other targets
/// older than 5. `None` where the original throws: a missing projectile
/// or character, or a NaN position written to the tracked properties
/// `$0ТТHеl` and `$сelMеH`.
///
/// Original: `$AМ1clр`, game/scripts/frame2.js:31458–31520
///
/// The original keeps the character object; this reads `mens[index]`,
/// the same object while the slot is not refilled.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn is_ignored(
    state: &mut State,
    world: &mut World,
    bullet: f64,
    kind: &str,
    index: f64,
) -> Option<bool> {
    let current = projectile(world, bullet)?;
    if current.position_horizontal != current.ignore_checked_horizontal
        || current.position_vertical != current.ignore_checked_vertical
    {
        let horizontal = tracked(state, current.position_horizontal)?;
        let vertical = tracked(state, current.position_vertical)?;
        let flown = projectile_mut(world, bullet)?;
        flown.ignore_checked_horizontal = horizontal;
        flown.ignore_checked_vertical = vertical;
        let mut item_index = 0;
        while item_index < projectile(world, bullet)?.ignored.len() {
            let current = projectile(world, bullet)?;
            let item = current.ignored.get(item_index)?;
            let is_dropped = if item.kind == PLAYER_KIND {
                let character = world.mens.get(slot(item.index)?)?;
                let body_horizontal = number_at(&world.atoms.ax, character.b_body);
                let body_vertical = number_at(&world.atoms.ay, character.b_body);
                let is_near = character.io
                    && (dist2_d(body_horizontal, body_vertical, current.nx, current.ny)
                        < PLAYER_REACH * character.scale
                        || dist2_d(
                            body_horizontal,
                            body_vertical,
                            current.flight.lx.to_number(),
                            current.flight.ly.to_number(),
                        ) < PLAYER_REACH * character.scale);
                !is_near
            } else {
                state.fun_time_spend > item.time + OTHER_TIME
            };
            if is_dropped {
                projectile_mut(world, bullet)?.ignored.remove(item_index);
                continue;
            }
            item_index += 1;
        }
    }
    let current = projectile(world, bullet)?;
    for item in &current.ignored {
        if item.index == index && item.kind == kind {
            return Some(true);
        }
    }
    Some(false)
}

/// `$сOо01Т(kind, index)` for a target that is not a character: its
/// object is `null`, which is not `undefined`, so it never throws there.
/// [`crate::projectile::ignore_character`] is the character's case.
/// `None` where projectile `bullet` is missing.
///
/// Original: `$сOо01Т`, game/scripts/frame2.js:31521–31535
pub(crate) fn ignore_target(
    state: &State,
    world: &mut World,
    bullet: f64,
    kind: &'static str,
    index: f64,
) -> Option<()> {
    projectile_mut(world, bullet)?.ignored.push(IgnoredTarget {
        kind,
        index,
        time: state.fun_time_spend,
    });
    Some(())
}
