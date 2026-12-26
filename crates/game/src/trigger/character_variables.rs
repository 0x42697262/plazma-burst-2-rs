//! Character actions whose character is the floor of a level variable:
//! the enemies in a region hunt it, blood of its color flows, and it
//! takes a gun in hand.
use crate::atom::slot;
use crate::site::Site;
use crate::trigger::characters::{is_inside, region, standing_point};
use crate::trigger::target::TargetValue;
use crate::trigger::variables::variable_of;
use crate::trigger::{Game, Stop};
use pb2_js_number::js_floor;

/// `hunt` of a character that hunts nobody.
const HUNTS_NOBODY: f64 = -1.0;

/// The effect kind of case 540's drops, blood.
const BLOOD_KIND: f64 = 0.0;

/// Drops case 540 makes.
const DROPS: f64 = 2.0;

/// The gun index of no gun in hand.
const NO_GUN: f64 = -1.0;

/// `to_int(level_variables[A])`, the character index cases 516, 540 and
/// 542 floor A's value to.
fn floored_variable(game: &Game, target: &TargetValue, line: Site) -> Result<f64, Stop> {
    let value = variable_of(game, target, line)?;
    Ok(js_floor(
        value.to_number(&game.state.level_variables.arrays),
    ))
}

/// Case 516: every character in play of another team than character
/// `to_int` of variable A whose point (its place where it stands and
/// lives, else its toe atom) is strictly inside region `to_int(B)`, and
/// that hunts nobody, hunts that character. A and B are the runner's
/// locals, floored in place; the loop index is the global
/// `action_loop_index`. A character or region that does not exist throws
/// at its first read.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn hunt_in_region_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let hunted = floored_variable(game, first, Site::HuntInRegionByVariable1)?;
    let to = TargetValue::Number(js_floor(second.to_number()));
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = slot(game.state.action_loop_index)
            .and_then(|at| game.world.mens.get(at))
            .cloned()
            .ok_or(Stop::Thrown(Site::HuntInRegionByVariable2))?;
        if current.io {
            let team = slot(hunted)
                .and_then(|at| game.world.mens.get(at))
                .ok_or(Stop::Thrown(Site::HuntInRegionByVariable3))?
                .team;
            if current.team != team {
                let (horizontal, vertical, is_standing) = standing_point(game, &current);
                let line = if is_standing {
                    Site::HuntInRegionByVariable4
                } else {
                    Site::HuntInRegionByVariable5
                };
                let place = region(game, &to, line)?;
                if is_inside(horizontal, vertical, &place) && current.hunt == HUNTS_NOBODY {
                    slot(game.state.action_loop_index)
                        .and_then(|at| game.world.mens.get_mut(at))
                        .ok_or(Stop::Thrown(line))?
                        .hunt = hunted;
                }
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// Case 540: the effect color `effcolor` becomes `to_int` of variable A,
/// then two drops of blood flow from the middle of region `to_int(B)` at
/// rest (`flow_at`), as case 283 does. A and B are the runner's locals,
/// floored in place; a region that does not exist throws.
pub(crate) fn flow_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let color = floored_variable(game, first, Site::FlowByVariable1)?;
    let to = TargetValue::Number(js_floor(second.to_number()));
    game.state.effcolor = Some(color);
    let place = region(game, &to, Site::FlowByVariable2)?;
    let origin = (
        place.position_horizontal + place.width / 2.0,
        place.position_vertical + place.height / 2.0,
    );
    crate::flow::flow_at(
        game.state,
        game.world,
        game.events,
        origin,
        BLOOD_KIND,
        (0.0, 0.0),
        DROPS,
        crate::flow::FlowSync::Quiet,
    )
    .ok_or(Stop::Untranslated(Site::FlowByVariable2))
}

/// Case 542: character `to_int` of variable A takes gun `to_int(B)` in
/// hand, or none for -1, where it holds that gun (its `picken_by`), and
/// its psi blade is redrawn ([`crate::weapon::redraw_psi`]); no gun is
/// taken or let go. A is the runner's local, floored in place; B the
/// value it read before the `switch`. A gun that does not exist throws,
/// and so does a character that does not exist where it would take one.
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
pub(crate) fn hold_gun_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let holder = js_floor(floored_variable(game, first, Site::HoldGunByVariable1)?);
    let gun = js_floor(second.to_number());
    let takes = if gun == NO_GUN {
        true
    } else {
        slot(gun)
            .and_then(|at| game.world.guns.get(at))
            .ok_or(Stop::Thrown(Site::HoldGunByVariable2))?
            .picken_by
            == holder
    };
    if takes {
        let line = if gun == NO_GUN {
            Site::HoldGunByVariable3
        } else {
            Site::HoldGunByVariable4
        };
        slot(holder)
            .and_then(|at| game.world.mens.get_mut(at))
            .ok_or(Stop::Thrown(line))?
            .curwea = gun;
        crate::weapon::redraw_psi(game.state, game.world, game.events, holder)
            .ok_or(Stop::Untranslated(line))?;
    }
    Ok(())
}
