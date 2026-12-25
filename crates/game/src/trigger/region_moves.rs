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

/// Case 424: region A's middle goes to the toe atom of the character
/// variable B names, floored (`$НpНoс`), each value through the runner's
/// `Number`, which is `parseFloat`; as case 353 otherwise.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4878–4881
pub(crate) fn center_on_toe_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    region_mut(game, first, 4879)?;
    let toe = toe_of_variable(game, second, 4879)?;
    let horizontal = toe_coordinate(&game.world.atoms.ax, toe);
    let (width, _) = region_size(game, first, 4879)?;
    region_mut(game, first, 4879)?.position_horizontal =
        horizontal - number_text_float(width) / 2.0;
    let toe = toe_of_variable(game, second, 4880)?;
    let vertical = toe_coordinate(&game.world.atoms.ay, toe);
    let (_, height) = region_size(game, first, 4880)?;
    region_mut(game, first, 4880)?.position_vertical = vertical - number_text_float(height) / 2.0;
    Ok(())
}

/// `mens[$НpНoс(level_variables[v])].b_toe`; a character that does not
/// exist throws at `line`.
fn toe_of_variable(game: &Game, target: &TargetValue, line: u32) -> Result<Option<f64>, Stop> {
    let value = crate::trigger::variables::variable_of(game, target, line)?;
    let index = pb2_js_number::js_floor(value.to_number(&game.state.level_variables.arrays));
    slot(index)
        .and_then(|at| game.world.mens.get(at))
        .map(|character| character.b_toe)
        .ok_or(Stop::Thrown(line))
}

/// The text case 373 splits B at, `$HcеА`.
///
/// Original: `$HcеА`, game/scripts/actions.js:4551–4551
const REGION_PAIR_SEPARATOR: &str = ", ";

/// Degrees in half a turn, which the angle is scaled to and shifted by.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:4551–4551
const HALF_TURN_DEGREES: f64 = 180.0;

/// The prefix of a uid, `$TlAp`, as `decode_uid` reads it.
///
/// Original: `$TlAp`, game/scripts/frame2.js:10428–10428
const UID_PREFIX: char = '#';

/// Case 373: variable A takes the angle in degrees, 0 to 360, from the
/// second region to the first of the two uids B lists (`"a, b"`), by
/// their top left corners: `atan2(dy,dx)/PI*180+180`. Each region is read
/// anew through `decode_uid` of B's parts; B that is no text throws at its
/// `split`, a part that names no region throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4550–4552
pub(crate) fn set_region_angle(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let vertical = pair_region(game, second, 0)?.position_vertical
        - pair_region(game, second, 1)?.position_vertical;
    let horizontal = pair_region(game, second, 0)?.position_horizontal
        - pair_region(game, second, 1)?.position_horizontal;
    let angle = pb2_js_number::js_atan2(vertical, horizontal) / core::f64::consts::PI
        * HALF_TURN_DEGREES
        + HALF_TURN_DEGREES;
    let name = crate::trigger::variables::name_of(first, 4551)?;
    crate::level_variables::write_variable(
        game.state,
        4551,
        name,
        crate::level_variables::VariableValue::Number(angle),
    );
    Ok(())
}

/// `regions[decode_uid(B.split(", ")[part])]`, read for case 373. A
/// value that is no text has no `split` and throws; `decode_uid` of a
/// missing part reads `undefined` as `"-1"`. A part that names no region
/// throws, but a text that is no uid could name a member of the array
/// (`length`, a method), which is not modeled: it stops.
fn pair_region(game: &Game, pair: &TargetValue, part: usize) -> Result<Region, Stop> {
    let TargetValue::Text(text) = pair else {
        return Err(Stop::Thrown(4551));
    };
    let named = match text.split(REGION_PAIR_SEPARATOR).nth(part) {
        Some(found) => crate::region::UseTarget::Name(alloc::string::String::from(found)),
        None => crate::region::UseTarget::Index(-1.0),
    };
    match crate::map_load::uid::decode_use_target(game.level, &named) {
        crate::region::UseTarget::Index(index) => slot(index)
            .and_then(|at| game.world.regions.get(at))
            .cloned()
            .ok_or(Stop::Thrown(4551)),
        crate::region::UseTarget::Name(left) if left.starts_with(UID_PREFIX) => {
            Err(Stop::Thrown(4551))
        }
        crate::region::UseTarget::Name(_) => Err(Stop::Untranslated(4551)),
    }
}

/// The text case 398 drops once from B, `$lсcе`.
///
/// Original: `$lсcе`, game/scripts/actions.js:4675–4675
const REGION_LIST_SPACE: &str = " ";

/// The text case 398 splits B at, `$ТОlе`.
///
/// Original: `$ТОlе`, game/scripts/actions.js:4675–4675
const REGION_LIST_SEPARATOR: &str = ",";

/// The exponent of `Math.pow(v,2)`.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:4680–4680
const SQUARE: f64 = 2.0;

/// Case 398: variable A takes the distance between the top left corners
/// of the two regions B lists: a text loses its first space and is split
/// at commas, each part read through `decode_uid`, and B becomes the two
/// regions; a B that is no text, or a part that names no region, throws
/// at the distance (`$сp0pН[0][x]`).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4673–4681
pub(crate) fn set_region_distance(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let TargetValue::Text(text) = second else {
        return Err(Stop::Thrown(4680));
    };
    let listed = text.replacen(REGION_LIST_SPACE, "", 1);
    let mut parts = listed.split(REGION_LIST_SEPARATOR);
    let first_region = uid_region(game, parts.next(), 4680)?;
    let second_region = uid_region(game, parts.next(), 4680)?;
    let horizontal = first_region.position_horizontal - second_region.position_horizontal;
    let vertical = first_region.position_vertical - second_region.position_vertical;
    let distance = pb2_js_number::js_sqrt(
        pb2_js_number::js_pow(horizontal, SQUARE) + pb2_js_number::js_pow(vertical, SQUARE),
    );
    let name = crate::trigger::variables::name_of(first, 4679)?;
    crate::level_variables::write_variable(
        game.state,
        4679,
        name,
        crate::level_variables::VariableValue::Number(distance),
    );
    Ok(())
}

/// `regions[decode_uid(part)]`, a missing part being `undefined`, which
/// `decode_uid` reads as `"-1"`: a part that names no region throws at
/// `line`, but a text that is no uid could name a member of the array
/// (`length`, a method), which is not modeled: it stops.
fn uid_region(game: &Game, part: Option<&str>, line: u32) -> Result<Region, Stop> {
    let named = match part {
        Some(found) => crate::region::UseTarget::Name(alloc::string::String::from(found)),
        None => crate::region::UseTarget::Index(-1.0),
    };
    match crate::map_load::uid::decode_use_target(game.level, &named) {
        crate::region::UseTarget::Index(index) => slot(index)
            .and_then(|at| game.world.regions.get(at))
            .cloned()
            .ok_or(Stop::Thrown(line)),
        crate::region::UseTarget::Name(left) if left.starts_with(UID_PREFIX) => {
            Err(Stop::Thrown(line))
        }
        crate::region::UseTarget::Name(_) => Err(Stop::Untranslated(line)),
    }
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

/// Case 396: region A moves to the view's corner, `-game.x/game_scale`
/// and `-game.y/game_scale`. A is the value the runner read before the
/// `switch`, not converted; a region that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4666–4669
pub(crate) fn move_to_view(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, _) = targets;
    let at = first
        .slot()
        .filter(|at| game.world.regions.get(*at).is_some())
        .ok_or(Stop::Thrown(4667))?;
    let horizontal = -game.state.game_horizontal / game.state.game_scale;
    let vertical = -game.state.game_vertical / game.state.game_scale;
    let region = game.world.regions.get_mut(at).ok_or(Stop::Thrown(4667))?;
    region.position_horizontal = horizontal;
    region.position_vertical = vertical;
    Ok(())
}

/// Cases 480 and 481: region `Math.floor(A)` moves right (480) or down
/// (481) by `Number` (`parseFloat`) of variable B. A and B are the values
/// the runner read before the `switch`; a region that does not exist
/// throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:5272–5277
pub(crate) fn move_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    case: u32,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let is_right = case == MOVE_RIGHT_CASE;
    let line = if is_right {
        5273
    } else {
        5276
    };
    let index = pb2_js_number::js_floor(first.to_number());
    let at = slot(index)
        .filter(|at| game.world.regions.get(*at).is_some())
        .ok_or(Stop::Thrown(line))?;
    let arrays = &game.state.level_variables.arrays;
    let step = crate::trigger::variables::variable_of(game, second, line)?.parse_float(arrays);
    let region = game.world.regions.get_mut(at).ok_or(Stop::Thrown(line))?;
    if is_right {
        region.position_horizontal += step;
    } else {
        region.position_vertical += step;
    }
    Ok(())
}

/// The case that moves a region right; 481 moves it down.
///
/// Original: case label of `$pАTIТ`, game/scripts/actions.js:5272–5272
const MOVE_RIGHT_CASE: u32 = 480;
