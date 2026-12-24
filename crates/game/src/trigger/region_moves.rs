//! Actions that move a region: by an offset, or so that its middle is on
//! a character, a character's aim, a character's toe or a gun.
use crate::atom::{element, slot};
use crate::region::Region;
use crate::trigger::target::{Side, TargetValue, parse_integer, parse_number};
use crate::trigger::{Action, Game, Stop};

/// `regions[v]`.
fn region_mut<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: u32,
) -> Result<&'world mut Region, Stop> {
    value
        .slot()
        .and_then(|at| game.world.regions.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// `regions[v].w` and `regions[v].h`.
fn region_size(game: &Game, value: &TargetValue, line: u32) -> Result<(f64, f64), Stop> {
    let found = value
        .slot()
        .and_then(|at| game.world.regions.get(at))
        .ok_or(Stop::Thrown(line))?;
    Ok((found.width, found.height))
}

/// `mens[action_loop_index]`'s `(x, y)`, or `(tarx, tary)` with `aim`.
fn looped_point(game: &Game, aim: Point, line: u32) -> Result<f64, Stop> {
    let character = slot(game.state.action_loop_index)
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(line))?;
    Ok(match aim {
        Point::Horizontal => character.position_horizontal,
        Point::Vertical => character.position_vertical,
        Point::AimHorizontal => character.tarx,
        Point::AimVertical => character.tary,
    })
}

/// Which coordinate of a character [`looped_point`] reads.
#[derive(Debug, Clone, Copy)]
enum Point {
    /// `x`.
    Horizontal,
    /// `y`.
    Vertical,
    /// `tarx`.
    AimHorizontal,
    /// `tary`.
    AimVertical,
}

/// Case 80: region A's middle goes to character B, which the global
/// `action_loop_index` holds.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2061–2070
pub(crate) fn center_on_character(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2062)?;
    let second = parse_integer(game.level, action, Side::Second, 2063)?;
    game.state.action_loop_index = second.to_held_number(2065)?;
    region_mut(game, &first, 2067)?;
    let horizontal = looped_point(game, Point::Horizontal, 2067)?;
    let (width, _) = region_size(game, &first, 2067)?;
    region_mut(game, &first, 2067)?.position_horizontal = horizontal - width / 2.0;
    let vertical = looped_point(game, Point::Vertical, 2068)?;
    let (_, height) = region_size(game, &first, 2068)?;
    region_mut(game, &first, 2068)?.position_vertical = vertical - height / 2.0;
    Ok(())
}

/// Case 259: region A's middle goes to where character B aims, which
/// the global `action_loop_index` holds.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3479–3488
pub(crate) fn center_on_character_aim(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 3480)?;
    let second = parse_integer(game.level, action, Side::Second, 3481)?;
    game.state.action_loop_index = second.to_held_number(3483)?;
    region_mut(game, &first, 3485)?;
    let horizontal = looped_point(game, Point::AimHorizontal, 3485)?;
    let (width, _) = region_size(game, &first, 3485)?;
    region_mut(game, &first, 3485)?.position_horizontal = horizontal - width / 2.0;
    let vertical = looped_point(game, Point::AimVertical, 3486)?;
    let (_, height) = region_size(game, &first, 3486)?;
    region_mut(game, &first, 3486)?.position_vertical = vertical - height / 2.0;
    Ok(())
}

/// Case 83: region A moves B to the right.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2083–2088
pub(crate) fn move_right(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2084)?;
    let offset = parse_number(game.level, action, Side::Second, 2085)?;
    region_mut(game, &first, 2087)?.position_horizontal += offset;
    Ok(())
}

/// Case 84: region A moves B down.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2089–2094
pub(crate) fn move_down(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2090)?;
    let offset = parse_number(game.level, action, Side::Second, 2091)?;
    region_mut(game, &first, 2093)?.position_vertical += offset;
    Ok(())
}

/// Case 87: region A's middle goes to where the character that started
/// the trigger aims; `action_loop_index` takes that character.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2107–2116
pub(crate) fn center_on_aim(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2108)?;
    parse_integer(game.level, action, Side::Second, 2109)?;
    game.state.action_loop_index = game.state.trigger_player_initiator;
    region_mut(game, &first, 2113)?;
    let horizontal = looped_point(game, Point::AimHorizontal, 2113)?;
    let (width, _) = region_size(game, &first, 2113)?;
    region_mut(game, &first, 2113)?.position_horizontal = horizontal - width / 2.0;
    let vertical = looped_point(game, Point::AimVertical, 2114)?;
    let (_, height) = region_size(game, &first, 2114)?;
    region_mut(game, &first, 2114)?.position_vertical = vertical - height / 2.0;
    Ok(())
}

/// Case 323: region A's middle goes to gun B.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4151–4159
pub(crate) fn center_on_gun(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 4153)?;
    let second = parse_integer(game.level, action, Side::Second, 4154)?;
    region_mut(game, &first, 4156)?;
    let gun = second
        .slot()
        .and_then(|at| game.world.guns.get(at))
        .ok_or(Stop::Thrown(4156))?;
    let (horizontal, vertical) = (gun.position_horizontal, gun.position_vertical);
    let (width, _) = region_size(game, &first, 4156)?;
    region_mut(game, &first, 4156)?.position_horizontal = horizontal - width / 2.0;
    let (_, height) = region_size(game, &first, 4157)?;
    region_mut(game, &first, 4157)?.position_vertical = vertical - height / 2.0;
    Ok(())
}

/// Case 353: region A's middle goes to character B's toe atom, each
/// value through the runner's `Number`, which is `parseFloat`. A and B
/// are the values the runner read before the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4404–4407
pub(crate) fn center_on_toe(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    region_mut(game, first, 4405)?;
    let toe = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(4405))?
        .b_toe;
    let horizontal = toe_coordinate(&game.world.atoms.ax, toe);
    let (width, _) = region_size(game, first, 4405)?;
    region_mut(game, first, 4405)?.position_horizontal =
        horizontal - number_text_float(width) / 2.0;
    let toe = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(4406))?
        .b_toe;
    let vertical = toe_coordinate(&game.world.atoms.ay, toe);
    let (_, height) = region_size(game, first, 4406)?;
    region_mut(game, first, 4406)?.position_vertical = vertical - number_text_float(height) / 2.0;
    Ok(())
}

/// `parseFloat` of a number: its text read back.
fn number_text_float(value: f64) -> f64 {
    crate::script_text::parse_float(&crate::number_text::number_to_string(value))
}

/// `parseFloat(list[toe])`: NaN where the toe or its element is missing
/// (`parseFloat(undefined)`).
fn toe_coordinate(list: &[f64], toe: Option<f64>) -> f64 {
    match toe.and_then(|index| element(list, index)) {
        Some(value) => number_text_float(value),
        None => f64::NAN,
    }
}
