//! Actions that move a region: by an offset, or so that its middle is on
//! a character, a character's aim, a character's toe or a gun.
use crate::atom::{element, slot};
use crate::region::Region;
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue, parse_integer, parse_number};
use crate::trigger::{Action, Game, Stop};

/// `regions[v]`.
fn region_mut<'world>(
    game: &'world mut Game,
    value: &TargetValue,
    line: Site,
) -> Result<&'world mut Region, Stop> {
    value
        .slot()
        .and_then(|at| game.world.regions.get_mut(at))
        .ok_or(Stop::Thrown(line))
}

/// `regions[v].w` and `regions[v].h`.
fn region_size(game: &Game, value: &TargetValue, line: Site) -> Result<(f64, f64), Stop> {
    let found = value
        .slot()
        .and_then(|at| game.world.regions.get(at))
        .ok_or(Stop::Thrown(line))?;
    Ok((found.width, found.height))
}

/// `mens[action_loop_index]`'s `(x, y)`, or `(tarx, tary)` with `aim`.
fn looped_point(game: &Game, aim: Point, line: Site) -> Result<f64, Stop> {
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
pub(crate) fn center_on_character(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::CenterOnCharacter1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::CenterOnCharacter2)?;
    game.state.action_loop_index = second.to_held_number(Site::CenterOnCharacter3)?;
    region_mut(game, &first, Site::CenterOnCharacter4)?;
    let horizontal = looped_point(game, Point::Horizontal, Site::CenterOnCharacter4)?;
    let (width, _) = region_size(game, &first, Site::CenterOnCharacter4)?;
    region_mut(game, &first, Site::CenterOnCharacter4)?.position_horizontal =
        horizontal - width / 2.0;
    let vertical = looped_point(game, Point::Vertical, Site::CenterOnCharacter5)?;
    let (_, height) = region_size(game, &first, Site::CenterOnCharacter5)?;
    region_mut(game, &first, Site::CenterOnCharacter5)?.position_vertical = vertical - height / 2.0;
    Ok(())
}

/// Case 259: region A's middle goes to where character B aims, which
/// the global `action_loop_index` holds.
pub(crate) fn center_on_character_aim(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::CenterOnCharacterAim1)?;
    let second = parse_integer(
        game.level,
        action,
        Side::Second,
        Site::CenterOnCharacterAim2,
    )?;
    game.state.action_loop_index = second.to_held_number(Site::CenterOnCharacterAim3)?;
    region_mut(game, &first, Site::CenterOnCharacterAim4)?;
    let horizontal = looped_point(game, Point::AimHorizontal, Site::CenterOnCharacterAim4)?;
    let (width, _) = region_size(game, &first, Site::CenterOnCharacterAim4)?;
    region_mut(game, &first, Site::CenterOnCharacterAim4)?.position_horizontal =
        horizontal - width / 2.0;
    let vertical = looped_point(game, Point::AimVertical, Site::CenterOnCharacterAim5)?;
    let (_, height) = region_size(game, &first, Site::CenterOnCharacterAim5)?;
    region_mut(game, &first, Site::CenterOnCharacterAim5)?.position_vertical =
        vertical - height / 2.0;
    Ok(())
}

/// Case 83: region A moves B to the right.
pub(crate) fn move_right(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::MoveRight1)?;
    let offset = parse_number(game.level, action, Side::Second, Site::MoveRight2)?;
    region_mut(game, &first, Site::MoveRight3)?.position_horizontal += offset;
    Ok(())
}

/// Case 84: region A moves B down.
pub(crate) fn move_down(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::MoveDown1)?;
    let offset = parse_number(game.level, action, Side::Second, Site::MoveDown2)?;
    region_mut(game, &first, Site::MoveDown3)?.position_vertical += offset;
    Ok(())
}

/// Case 87: region A's middle goes to where the character that started
/// the trigger aims; `action_loop_index` takes that character.
pub(crate) fn center_on_aim(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::CenterOnAim1)?;
    parse_integer(game.level, action, Side::Second, Site::CenterOnAim2)?;
    game.state.action_loop_index = game.state.trigger_player_initiator;
    region_mut(game, &first, Site::CenterOnAim3)?;
    let horizontal = looped_point(game, Point::AimHorizontal, Site::CenterOnAim3)?;
    let (width, _) = region_size(game, &first, Site::CenterOnAim3)?;
    region_mut(game, &first, Site::CenterOnAim3)?.position_horizontal = horizontal - width / 2.0;
    let vertical = looped_point(game, Point::AimVertical, Site::CenterOnAim4)?;
    let (_, height) = region_size(game, &first, Site::CenterOnAim4)?;
    region_mut(game, &first, Site::CenterOnAim4)?.position_vertical = vertical - height / 2.0;
    Ok(())
}

/// Case 323: region A's middle goes to gun B.
pub(crate) fn center_on_gun(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::CenterOnGun1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::CenterOnGun2)?;
    region_mut(game, &first, Site::CenterOnGun3)?;
    let gun = second
        .slot()
        .and_then(|at| game.world.guns.get(at))
        .ok_or(Stop::Thrown(Site::CenterOnGun3))?;
    let (horizontal, vertical) = (gun.position_horizontal, gun.position_vertical);
    let (width, _) = region_size(game, &first, Site::CenterOnGun3)?;
    region_mut(game, &first, Site::CenterOnGun3)?.position_horizontal = horizontal - width / 2.0;
    let (_, height) = region_size(game, &first, Site::CenterOnGun4)?;
    region_mut(game, &first, Site::CenterOnGun4)?.position_vertical = vertical - height / 2.0;
    Ok(())
}

/// Case 353: region A's middle goes to character B's toe atom, each
/// value through the runner's `Number`, which is `parseFloat`. A and B
/// are the values the runner read before the `switch`.
pub(crate) fn center_on_toe(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    region_mut(game, first, Site::CenterOnToe1)?;
    let toe = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::CenterOnToe1))?
        .b_toe;
    let horizontal = toe_coordinate(&game.world.atoms.ax, toe);
    let (width, _) = region_size(game, first, Site::CenterOnToe1)?;
    region_mut(game, first, Site::CenterOnToe1)?.position_horizontal =
        horizontal - number_text_float(width) / 2.0;
    let toe = second
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .ok_or(Stop::Thrown(Site::CenterOnToe2))?
        .b_toe;
    let vertical = toe_coordinate(&game.world.atoms.ay, toe);
    let (_, height) = region_size(game, first, Site::CenterOnToe2)?;
    region_mut(game, first, Site::CenterOnToe2)?.position_vertical =
        vertical - number_text_float(height) / 2.0;
    Ok(())
}

/// Case 424: region A's middle goes to the toe atom of the character
/// variable B names, floored, each value through the runner's `Number`,
/// which is `parseFloat`; as case 353 otherwise.
pub(crate) fn center_on_toe_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    region_mut(game, first, Site::CenterOnToeByVariable1)?;
    let toe = toe_of_variable(game, second, Site::CenterOnToeByVariable1)?;
    let horizontal = toe_coordinate(&game.world.atoms.ax, toe);
    let (width, _) = region_size(game, first, Site::CenterOnToeByVariable1)?;
    region_mut(game, first, Site::CenterOnToeByVariable1)?.position_horizontal =
        horizontal - number_text_float(width) / 2.0;
    let toe = toe_of_variable(game, second, Site::CenterOnToeByVariable2)?;
    let vertical = toe_coordinate(&game.world.atoms.ay, toe);
    let (_, height) = region_size(game, first, Site::CenterOnToeByVariable2)?;
    region_mut(game, first, Site::CenterOnToeByVariable2)?.position_vertical =
        vertical - number_text_float(height) / 2.0;
    Ok(())
}

/// `mens[to_int(level_variables[v])].b_toe`; a character that does not
/// exist throws at `line`.
fn toe_of_variable(game: &Game, target: &TargetValue, line: Site) -> Result<Option<f64>, Stop> {
    let value = crate::trigger::variables::variable_of(game, target, line)?;
    let index = pb2_js_number::js_floor(value.to_number(&game.state.level_variables.arrays));
    slot(index)
        .and_then(|at| game.world.mens.get(at))
        .map(|character| character.b_toe)
        .ok_or(Stop::Thrown(line))
}

/// The text case 373 splits B at, `region_pair_separator`.
const REGION_PAIR_SEPARATOR: &str = ", ";

/// Degrees in half a turn, which the angle is scaled to and shifted by.
const HALF_TURN_DEGREES: f64 = 180.0;

/// The prefix of a uid, `uid_prefix`, as `decode_uid` reads it.
const UID_PREFIX: char = '#';

/// Case 373: variable A takes the angle in degrees, 0 to 360, from the
/// second region to the first of the two uids B lists (`"a, b"`), by
/// their top left corners: `atan2(dy,dx)/PI*180+180`. Each region is read
/// anew through `decode_uid` of B's parts; B that is no text throws at its
/// `split`, a part that names no region throws.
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
    let name = crate::trigger::variables::name_of(first, Site::SetRegionAngle)?;
    crate::level_variables::write_variable(
        game.state,
        Site::SetRegionAngle,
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
        return Err(Stop::Thrown(Site::SetRegionAngle));
    };
    let named = match text.split(REGION_PAIR_SEPARATOR).nth(part) {
        Some(found) => crate::region::UseTarget::Name(alloc::string::String::from(found)),
        None => crate::region::UseTarget::Index(-1.0),
    };
    match crate::map_load::uid::decode_use_target(game.level, &named) {
        crate::region::UseTarget::Index(index) => slot(index)
            .and_then(|at| game.world.regions.get(at))
            .cloned()
            .ok_or(Stop::Thrown(Site::SetRegionAngle)),
        crate::region::UseTarget::Name(left) if left.starts_with(UID_PREFIX) => {
            Err(Stop::Thrown(Site::SetRegionAngle))
        }
        crate::region::UseTarget::Name(_) => Err(Stop::Untranslated(Site::SetRegionAngle)),
    }
}

/// The text case 398 drops once from B, `region_list_space`.
const REGION_LIST_SPACE: &str = " ";

/// The text case 398 splits B at, `region_list_separator`.
const REGION_LIST_SEPARATOR: &str = ",";

/// The exponent of `Math.pow(v,2)`.
const SQUARE: f64 = 2.0;

/// Case 398: variable A takes the distance between the top left corners
/// of the two regions B lists: a text loses its first space and is split
/// at commas, each part read through `decode_uid`, and B becomes the two
/// regions; a B that is no text, or a part that names no region, throws
/// at the distance.
pub(crate) fn set_region_distance(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let TargetValue::Text(text) = second else {
        return Err(Stop::Thrown(Site::SetRegionDistance1));
    };
    let listed = text.replacen(REGION_LIST_SPACE, "", 1);
    let mut parts = listed.split(REGION_LIST_SEPARATOR);
    let first_region = uid_region(game, parts.next(), Site::SetRegionDistance1)?;
    let second_region = uid_region(game, parts.next(), Site::SetRegionDistance1)?;
    let horizontal = first_region.position_horizontal - second_region.position_horizontal;
    let vertical = first_region.position_vertical - second_region.position_vertical;
    let distance = pb2_js_number::js_sqrt(
        pb2_js_number::js_pow(horizontal, SQUARE) + pb2_js_number::js_pow(vertical, SQUARE),
    );
    let name = crate::trigger::variables::name_of(first, Site::SetRegionDistance2)?;
    crate::level_variables::write_variable(
        game.state,
        Site::SetRegionDistance2,
        name,
        crate::level_variables::VariableValue::Number(distance),
    );
    Ok(())
}

/// `regions[decode_uid(part)]`, a missing part being `undefined`, which
/// `decode_uid` reads as `"-1"`: a part that names no region throws at
/// `line`, but a text that is no uid could name a member of the array
/// (`length`, a method), which is not modeled: it stops.
fn uid_region(game: &Game, part: Option<&str>, line: Site) -> Result<Region, Stop> {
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
pub(crate) fn move_to_view(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, _) = targets;
    let at = first
        .slot()
        .filter(|at| game.world.regions.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::MoveToView))?;
    let horizontal = -game.state.game_horizontal / game.state.game_scale;
    let vertical = -game.state.game_vertical / game.state.game_scale;
    let region = game
        .world
        .regions
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::MoveToView))?;
    region.position_horizontal = horizontal;
    region.position_vertical = vertical;
    Ok(())
}

/// Cases 480 and 481: region `Math.floor(A)` moves right (480) or down
/// (481) by `Number` (`parseFloat`) of variable B. A and B are the values
/// the runner read before the `switch`; a region that does not exist
/// throws.
pub(crate) fn move_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    case: u32,
) -> Result<(), Stop> {
    let (first, second) = targets;
    let is_right = case == MOVE_RIGHT_CASE;
    let line = if is_right {
        Site::MoveByVariable1
    } else {
        Site::MoveByVariable2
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
const MOVE_RIGHT_CASE: u32 = 480;

/// Which point of a character cases 416 and 417 center a region on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CharacterPoint {
    /// Case 416: its place, `x` and `y`.
    Place,
    /// Case 417: its target point, `tarx` and `tary`.
    Target,
}

/// Cases 416 and 417: region `Math.floor(A)` is centered on a point of
/// character `Math.floor` of variable B: the region's corner becomes
/// `Number` (the runner's `parseFloat`) of the point minus half of
/// `Number` of its size, first across, then down. A character or a
/// region that does not exist throws.
pub(crate) fn center_on_character_point(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    point: CharacterPoint,
) -> Result<(), Stop> {
    let line = match point {
        CharacterPoint::Place => Site::CenterOnCharacterPoint1,
        CharacterPoint::Target => Site::CenterOnCharacterPoint2,
    };
    let (first, second) = targets;
    let area = pb2_js_number::js_floor(first.to_number());
    let value = crate::trigger::variables::variable_of(game, second, line)?;
    let index = pb2_js_number::js_floor(value.to_number(&game.state.level_variables.arrays));
    let number = pb2_js_number::parse_float_of_number;
    for is_down in [false, true] {
        let character = slot(index)
            .and_then(|at| game.world.mens.get(at))
            .ok_or(Stop::Thrown(line))?;
        let coordinate = match (point, is_down) {
            (CharacterPoint::Place, false) => character.position_horizontal,
            (CharacterPoint::Place, true) => character.position_vertical,
            (CharacterPoint::Target, false) => character.tarx,
            (CharacterPoint::Target, true) => character.tary,
        };
        let region = slot(area)
            .and_then(|at| game.world.regions.get_mut(at))
            .ok_or(Stop::Thrown(line))?;
        let size = if is_down {
            region.height
        } else {
            region.width
        };
        let corner = number(coordinate) - number(size) / 2.0;
        if is_down {
            region.position_vertical = corner;
        } else {
            region.position_horizontal = corner;
        }
    }
    Ok(())
}
