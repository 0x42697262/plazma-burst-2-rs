//! The action that skips the rest of a trigger by whether two regions'
//! middles see each other.
use crate::site::Site;
use crate::trace::{ThinRectangles, trace_line_f_nopushers, trace_point_no_ragdolls};
use crate::trigger::characters::region;
use crate::trigger::target::{Side, TargetValue, parse_integer};
use crate::trigger::{Action, Game, Runner, Stop};

/// The type of the case that goes on where the middles do not see each
/// other; 96 goes on where they do.
const BLIND_CASE: f64 = 95.0;

/// The middle `x+w/2`, `y+h/2` of region `value`, which throws at `line`
/// where it does not exist.
fn middle(game: &Game, value: &TargetValue, line: Site) -> Result<(f64, f64), Stop> {
    let place = region(game, value, line)?;
    Ok((
        place.position_horizontal + place.width / 2.0,
        place.position_vertical + place.height / 2.0,
    ))
}

/// Cases 95 and 96: the middles of regions A and B see each other where
/// the line between them misses every wall and door
/// (`trace_line_f_nopushers`) and neither middle is inside one
/// (`trace_point_no_ragdolls`); case 95 skips the rest of the trigger
/// where they see each other, case 96 where they do not. `wants_sight`
/// and `regions_see_each_other` are `var` locals of the runner.
#[expect(
    clippy::needless_late_init,
    clippy::needless_bool_assign,
    reason = "Keep the original's declaration and branches"
)]
pub(crate) fn skip_by_sight(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
    kind: f64,
) -> Result<(), Stop> {
    let skips_when;
    if kind == BLIND_CASE {
        skips_when = false;
    } else {
        skips_when = true;
    }
    let first = parse_integer(game.level, action, Side::First, Site::SkipBySight1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::SkipBySight2)?;
    let from = middle(game, &first, Site::SkipBySight3)?;
    let to = middle(game, &second, Site::SkipBySight4)?;
    let mut sees =
        trace_line_f_nopushers(game.state, from.0, from.1, to.0, to.1, ThinRectangles::Test)
            .ok_or(Stop::Untranslated(Site::SkipBySight3))?;
    if sees {
        let from = middle(game, &first, Site::SkipBySight5)?;
        sees = trace_point_no_ragdolls(game.state, from.0, from.1)
            .ok_or(Stop::Untranslated(Site::SkipBySight5))?;
    }
    if sees {
        let to = middle(game, &second, Site::SkipBySight6)?;
        sees = trace_point_no_ragdolls(game.state, to.0, to.1)
            .ok_or(Stop::Untranslated(Site::SkipBySight6))?;
    }
    if sees == skips_when {
        runner.position = game
            .level
            .triggers
            .get(action.trigger)
            .ok_or(Stop::Thrown(Site::SkipBySight7))?
            .actions_total;
    }
    Ok(())
}
