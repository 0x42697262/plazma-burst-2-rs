//! Actions that hit characters: one through its head, arms, body or
//! legs, or every character in a region through its balance.
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::trigger::characters::{is_inside, looped, region, standing_point};
use crate::trigger::target::{Side, parse_integer, parse_number};
use crate::trigger::{Action, Game, Stop};

/// The share of A each character in the region loses from its balance.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:420–420
const BALANCE_SHARE: f64 = 0.1;

/// Case 10: every character in region B loses `A*0.1` of its balance
/// `stability`: one that stands (`stability>0&&hea>0`) is tested by its
/// position, any other by its toe atom. The loop index is the global
/// `$Осрcр`; region B is read for each character tested, and a region
/// that does not exist throws there.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:406–434
pub(crate) fn shake_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 407)?;
    let second = parse_integer(game.level, action, Side::Second, 408)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, 411)?.clone();
        if current.io {
            let (horizontal, vertical, is_standing) = standing_point(game, &current);
            let line = if is_standing {
                415
            } else {
                425
            };
            let place = region(game, &second, line)?;
            if is_inside(horizontal, vertical, &place) {
                let target = looped(game.state, &mut game.world.mens, 420)?;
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

/// The first line of the case of `part`: its first target is converted
/// there, its second the line after, its part written two lines after
/// and `Hurt` called two lines after that.
fn hit_line(part: HitPart) -> u32 {
    match part {
        HitPart::Head => 2512,
        HitPart::Arms => 2520,
        HitPart::Body => 2528,
        HitPart::Legs => 2536,
    }
}

/// Cases 141 to 144: character A's head (`hp_head`), arms (`hp_arms`),
/// body (`hp_body`) or legs (`hp_legs`) lose `parseFloat(B)` health, and
/// the character takes the hit (`Hurt`, with its default strength). Both
/// targets are converted and written back. A character that does not
/// exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2511–2542
pub(crate) fn hurt_part(game: &mut Game, action: Action, part: HitPart) -> Result<(), Stop> {
    let line = hit_line(part);
    let first = parse_integer(game.level, action, Side::First, line)?;
    let damage = parse_number(game.level, action, Side::Second, line + 1)?;
    let target = first
        .slot()
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(line + 3))?;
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
    .ok_or(Stop::Untranslated(line + 5))
}
