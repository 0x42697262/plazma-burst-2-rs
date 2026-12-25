//! Actions that hit characters: one through its head, arms, body or
//! legs, or every character in a region through its balance.
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::site::Site;
use crate::trigger::characters::{is_inside, looped, region, standing_point};
use crate::trigger::target::{Side, parse_integer, parse_number};
use crate::trigger::{Action, Game, Stop};

/// The share of A each character in the region loses from its balance.
const BALANCE_SHARE: f64 = 0.1;

/// Case 10: every character in region B loses `A*0.1` of its balance
/// `stability`: one that stands (`stability>0&&hea>0`) is tested by its
/// position, any other by its toe atom. The loop index is the global
/// `action_loop_index`; region B is read for each character tested, and
/// a region that does not exist throws there.
pub(crate) fn shake_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::ShakeInRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::ShakeInRegion2)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, Site::ShakeInRegion3)?.clone();
        if current.io {
            let (horizontal, vertical, is_standing) = standing_point(game, &current);
            let line = if is_standing {
                Site::ShakeInRegion4
            } else {
                Site::ShakeInRegion5
            };
            let place = region(game, &second, line)?;
            if is_inside(horizontal, vertical, &place) {
                let target = looped(game.state, &mut game.world.mens, Site::ShakeInRegion6)?;
                target.stability -= first.to_number() * BALANCE_SHARE;
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// The part of a character cases 141 to 144 hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HitPart {
    /// Case 141: `hp_head`.
    Head,
    /// Case 142: `hp_arms`.
    Arms,
    /// Case 143: `hp_body`.
    Body,
    /// Case 144: `hp_legs`.
    Legs,
}

/// The places of the case of `part`: where its first target is
/// converted, its second, its part written and `Hurt` called.
fn hit_line(part: HitPart) -> (Site, Site, Site, Site) {
    match part {
        HitPart::Head => (
            Site::HitLine1,
            Site::HitLine2,
            Site::HitLine3,
            Site::HitLine4,
        ),
        HitPart::Arms => (
            Site::HitLine5,
            Site::HitLine6,
            Site::HitLine7,
            Site::HitLine8,
        ),
        HitPart::Body => (
            Site::HitLine9,
            Site::HitLine10,
            Site::HitLine11,
            Site::HitLine12,
        ),
        HitPart::Legs => (
            Site::HitLine13,
            Site::HitLine14,
            Site::HitLine15,
            Site::HitLine16,
        ),
    }
}

/// Cases 141 to 144: character A's head (`hp_head`), arms (`hp_arms`),
/// body (`hp_body`) or legs (`hp_legs`) lose `parseFloat(B)` health, and
/// the character takes the hit (`Hurt`, with its default strength). Both
/// targets are converted and written back. A character that does not
/// exist throws.
pub(crate) fn hurt_part(game: &mut Game, action: Action, part: HitPart) -> Result<(), Stop> {
    let (first_line, second_line, write_line, hurt_line) = hit_line(part);
    let first = parse_integer(game.level, action, Side::First, first_line)?;
    let damage = parse_number(game.level, action, Side::Second, second_line)?;
    let target = first
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(write_line))?;
    let health = match part {
        HitPart::Head => &mut target.hp_head,
        HitPart::Arms => &mut target.hp_arms,
        HitPart::Body => &mut target.hp_body,
        HitPart::Legs => &mut target.hp_legs,
    };
    *health -= damage;
    hurt(
        game.state,
        game.world,
        game.events,
        first.to_number(),
        DEFAULT_HURT_POWER,
        game.clock.0,
    )
    .ok_or(Stop::Untranslated(hurt_line))
}
