//! Actions on the projectiles in a region: hide and stop them, move them
//! to another region, scale their speed, and skip the rest of a trigger
//! by whether one is there; and the region sight action that calls a
//! function no script defines.
use crate::atom::{Projectile, slot};
use crate::region::Region;
use crate::site::Site;
use crate::trigger::characters::region;
use crate::trigger::target::TargetValue;
use crate::trigger::{Action, Game, Runner, Stop};

/// The type of the case that goes on where a projectile is in the
/// region; 493 goes on where none is.
const EMPTY_CASE: f64 = 492.0;

/// What case 487, 488 or 491 does to a visible projectile in region A.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ProjectileChange {
    /// Case 487: hidden, its power 0.
    Stop,
    /// Case 488: moved to the middle of region B.
    Move,
    /// Case 491: its speed times `Number(B)`, the runner's `parseFloat`.
    Speed,
}

/// Whether a visible projectile is strictly inside `place`.
fn is_inside(projectile: &Projectile, place: &Region) -> bool {
    projectile.position_horizontal > place.position_horizontal
        && projectile.position_horizontal < place.position_horizontal + place.width
        && projectile.position_vertical > place.position_vertical
        && projectile.position_vertical < place.position_vertical + place.height
}

/// `puls[index]` where it is not `null` or `undefined` and is visible.
fn visible(game: &Game, index: f64) -> Option<Projectile> {
    slot(index)
        .and_then(|at| game.world.puls.get(at))
        .and_then(Option::as_ref)
        .filter(|projectile| projectile.visible)
        .cloned()
}

/// Cases 487, 488 and 491: each visible projectile of `puls` up to
/// `pulscur` inside region A, the value itself as the key, changes
/// ([`ProjectileChange`]). The loop index is the runner's `var` local
/// (`box_index_487`, `box_index_488`, `box_index_491`). A region that does
/// not exist throws once a projectile is visible.
pub(crate) fn change_projectiles_in_region(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    change: ProjectileChange,
    lines: (Site, Site),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let (test_line, change_line) = lines;
    let mut index = 0.0;
    while index < game.state.pulscur {
        if let Some(projectile) = visible(game, index) {
            let place = region(game, first, test_line)?;
            if is_inside(&projectile, &place) {
                let at = slot(index).ok_or(Stop::Untranslated(change_line))?;
                let target = match change {
                    ProjectileChange::Move => Some(region(game, second, change_line)?),
                    ProjectileChange::Stop | ProjectileChange::Speed => None,
                };
                let factor = second.parse_float();
                let moved = game
                    .world
                    .puls
                    .get_mut(at)
                    .and_then(Option::as_mut)
                    .ok_or(Stop::Untranslated(change_line))?;
                match (change, target) {
                    (ProjectileChange::Stop, _) => {
                        moved.visible = false;
                        moved.power = 0.0;
                    }
                    (ProjectileChange::Move, Some(target)) => {
                        moved.position_horizontal = (target.position_horizontal
                            + (target.position_horizontal + target.width))
                            / 2.0;
                        moved.position_vertical = (target.position_vertical
                            + (target.position_vertical + target.height))
                            / 2.0;
                    }
                    (ProjectileChange::Speed, _) => {
                        moved.spx *= factor;
                        moved.spy *= factor;
                    }
                    (ProjectileChange::Move, None) => {
                        return Err(Stop::Untranslated(change_line));
                    }
                }
            }
        }
        index += 1.0;
    }
    Ok(())
}

/// Cases 492 and 493: `wants_sight` is false for 492 and true for 493;
/// the rest of the trigger is skipped (`action_index` becomes
/// `to_int(actions_total)`) where whether a visible projectile of `puls`
/// is inside region A equals it. The loop stops at the first one inside;
/// `box_index_hits` and `box_hit` are the runner's `var` locals. A region
/// that does not exist throws once a projectile is visible.
#[expect(
    clippy::needless_late_init,
    clippy::needless_bool_assign,
    reason = "Keep the original's declaration and branches"
)]
pub(crate) fn skip_by_projectiles(
    game: &mut Game,
    runner: &mut Runner,
    (action, kind): (Action, f64),
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let wants_sight;
    if kind == EMPTY_CASE {
        wants_sight = false;
    } else {
        wants_sight = true;
    }
    let mut box_hit = false;
    let mut index = 0.0;
    while index < game.state.pulscur {
        if let Some(projectile) = visible(game, index) {
            let place = region(game, &targets.0, Site::SkipByProjectiles1)?;
            if is_inside(&projectile, &place) {
                box_hit = true;
                if box_hit == wants_sight {
                    skip_rest(game, runner, action, Site::SkipByProjectiles2)?;
                }
                break;
            }
        }
        index += 1.0;
    }
    if box_hit == wants_sight {
        skip_rest(game, runner, action, Site::SkipByProjectiles3)?;
    }
    Ok(())
}

/// `action_index=to_int(triggers[a].actions_total)`.
fn skip_rest(game: &Game, runner: &mut Runner, action: Action, line: Site) -> Result<(), Stop> {
    let total = game
        .level
        .triggers
        .get(action.trigger)
        .ok_or(Stop::Thrown(line))?
        .actions_total;
    runner.position = pb2_js_number::js_floor(total);
    Ok(())
}

/// Cases 406 and 407: the runner's `var` locals `r1` and `r2` take
/// regions `to_int(A)` and `to_int(B)`, then the case calls a function
/// that no script defines, to see whether their middles see each other:
/// the call throws a `ReferenceError` before its arguments are read.
pub(crate) fn regions_see_each_other(line: Site) -> Result<(), Stop> {
    Err(Stop::Thrown(line))
}
