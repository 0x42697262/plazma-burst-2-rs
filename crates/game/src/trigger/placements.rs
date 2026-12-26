//! Actions that put a character at a random point of a region: a point
//! above a floor, away from water and, for a character of another team
//! than the local player's, not too near the local player. The loop keeps
//! its point in the globals `u` and `v`
//! ([`crate::contact::State::horizontal_contact`],
//! [`crate::contact::State::vertical_contact`]), its flag in `ok`, its
//! tries in the global [`crate::contact::State::placement_tries`], the
//! water loop index in `i2` and the redraws near the local player in `i3`,
//! which these cases do not reset.
use crate::atom::{element, slot};
use crate::number_text::number_to_string;
use crate::physics::dist2_d;
use crate::script_text::parse_float;
use crate::site::Site;
use crate::trigger::target::TargetValue;
use crate::trigger::variables::variable_of;
use crate::trigger::{Game, Stop};
use pb2_js_number::js_floor;

/// Tries of a random point before the last one is taken.
const MOST_TRIES: f64 = 10000.0;

/// How far below a free point the floor must be.
const FLOOR_DEPTH: f64 = 100.0;

/// How far from water the point must be.
const WATER_MARGIN: f64 = 100.0;

/// How near the local player a character of another team may land before
/// a new point is drawn.
const PLAYER_MARGIN: f64 = 400.0;

/// Points too near the local player redrawn at most, counted by `i3`.
const MOST_REDRAWS: f64 = 10.0;

/// Whether the loop reads a region's width and the water's left and top
/// edges through the runner's `Number`, `parseFloat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EdgeRead {
    /// Cases 371 and 556: `Number(w)`, `Number(wax[i2])`,
    /// `Number(way[i2])`.
    Parsed,
    /// Cases 514 and 515: the values as they are.
    Plain,
}

/// The places of the original one placement loop names.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlacementLines {
    /// The region's place and width.
    pub(crate) region: Site,
    /// The first random draw.
    pub(crate) first_draw: Site,
    /// The second random draw.
    pub(crate) second_draw: Site,
    /// The trace at the point.
    pub(crate) first_trace: Site,
    /// The trace below it.
    pub(crate) second_trace: Site,
    /// The teams compared.
    pub(crate) teams: Site,
}

/// `parseFloat(number)`: the number through its text (`-0` reads 0).
fn parse_number(number: f64) -> f64 {
    parse_float(&number_to_string(number))
}

/// An edge as the loop reads it.
fn edge(number: f64, read: EdgeRead) -> f64 {
    match read {
        EdgeRead::Parsed => parse_number(number),
        EdgeRead::Plain => number,
    }
}

/// The loop: while `ok`, at most 10000 tries, draw a point of region
/// `region`; it is kept only where there is a floor within 100 below a
/// free point, no water within 100 and, for character `mover` of another
/// team than the local player's, the local player not within 400 (at most
/// ten redraws, by `i3`). The point is left in `u` and `v`.
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and loose comparisons"
)]
pub(crate) fn draw_place(
    game: &mut Game,
    (region, mover): (f64, f64),
    read: EdgeRead,
    lines: PlacementLines,
) -> Result<(), Stop> {
    game.state.placement_tries = 0.0;
    while game.state.ok {
        game.state.placement_tries += 1.0;
        if game.state.placement_tries > MOST_TRIES {
            break;
        }
        game.state.ok = true;
        let place = slot(region)
            .and_then(|at| game.world.regions.get(at))
            .cloned()
            .ok_or(Stop::Thrown(lines.region))?;
        let draw = game
            .state
            .random()
            .ok_or(Stop::Untranslated(lines.first_draw))?;
        game.state.horizontal_contact = place.position_horizontal + draw * edge(place.width, read);
        let draw = game
            .state
            .random()
            .ok_or(Stop::Untranslated(lines.second_draw))?;
        game.state.vertical_contact =
            game.state.g_miny + (game.state.g_maxy - game.state.g_miny) * draw;
        let (horizontal, vertical) = (game.state.horizontal_contact, game.state.vertical_contact);
        if crate::trace::trace_point_no_ragdolls(game.state, horizontal, vertical)
            .ok_or(Stop::Untranslated(lines.first_trace))?
        {
            if !crate::trace::trace_point_no_ragdolls(
                game.state,
                horizontal,
                vertical + FLOOR_DEPTH,
            )
            .ok_or(Stop::Untranslated(lines.second_trace))?
            {
                game.state.ok = false;
            }
        }
        avoid_water(game, read);
        let local = slot(game.state.mp_myid)
            .and_then(|at| game.world.mens.get(at))
            .cloned()
            .ok_or(Stop::Thrown(lines.teams))?;
        let team = slot(mover)
            .and_then(|at| game.world.mens.get(at))
            .ok_or(Stop::Thrown(lines.teams))?
            .team;
        if local.team != team {
            let distance = dist2_d(
                game.state.horizontal_contact,
                game.state.vertical_contact,
                local.position_horizontal,
                local.position_vertical,
            );
            if distance < PLAYER_MARGIN {
                if game.state.i3 < MOST_REDRAWS {
                    game.state.ok = true;
                    game.state.i3 += 1.0;
                }
            }
        }
    }
    Ok(())
}

/// The water loop on the global `i2`: `ok` where the point is within 100
/// of a water area.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn avoid_water(game: &mut Game, read: EdgeRead) {
    let (horizontal, vertical) = (game.state.horizontal_contact, game.state.vertical_contact);
    game.state.i2 = 0.0;
    while game.state.i2 < game.state.watertotal {
        let water = &game.world.water;
        let at = game.state.i2;
        let read_at =
            |list: &[f64]| element(list, at).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let (left, top) = (read_at(&water.wax), read_at(&water.way));
        let (width, height) = (read_at(&water.waw), read_at(&water.wah));
        if horizontal > edge(left, read) - WATER_MARGIN {
            if horizontal < left + width + WATER_MARGIN {
                if vertical > edge(top, read) - WATER_MARGIN {
                    if vertical < top + height + WATER_MARGIN {
                        game.state.ok = true;
                    }
                }
            }
        }
        game.state.i2 += 1.0;
    }
}

/// `mens[index].x=u; mens[index].y=v`; a character that does not exist
/// throws at `line`.
fn move_to_place(game: &mut Game, index: f64, line: Site) -> Result<(), Stop> {
    let (horizontal, vertical) = (game.state.horizontal_contact, game.state.vertical_contact);
    let moved = slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(line))?;
    moved.position_horizontal = horizontal;
    moved.position_vertical = vertical;
    Ok(())
}

/// The lines of case 371's loop.
const RANDOM_PLACE_LINES: PlacementLines = PlacementLines {
    region: Site::PlaceRandomly1,
    first_draw: Site::PlaceRandomly1,
    second_draw: Site::PlaceRandomly2,
    first_trace: Site::PlaceRandomly3,
    second_trace: Site::PlaceRandomly4,
    teams: Site::PlaceRandomly5,
};

/// Case 371: character `to_int(A)` moves to a random point of region
/// `to_int(B)` ([`draw_place`]): only its `x` and `y` change. A and B are
/// the values the runner read before the `switch`. A region that does
/// not exist throws at its first try, a character that does not exist at
/// the teams' test or the move.
pub(crate) fn place_randomly(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let mover = js_floor(first.to_number());
    let region = js_floor(second.to_number());
    game.state.ok = true;
    draw_place(game, (region, mover), EdgeRead::Parsed, RANDOM_PLACE_LINES)?;
    move_to_place(game, mover, Site::PlaceRandomly6)
}

/// The lines of case 556's loop.
const VARIABLE_PLACE_LINES: PlacementLines = PlacementLines {
    region: Site::PlaceRandomlyByVariable2,
    first_draw: Site::PlaceRandomlyByVariable2,
    second_draw: Site::PlaceRandomlyByVariable3,
    first_trace: Site::PlaceRandomlyByVariable4,
    second_trace: Site::PlaceRandomlyByVariable5,
    teams: Site::PlaceRandomlyByVariable6,
};

/// Case 556: case 371 for the character `to_int` of variable A; A is the
/// runner's local, floored in place.
pub(crate) fn place_randomly_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let value = variable_of(game, first, Site::PlaceRandomlyByVariable1)?;
    let mover = js_floor(value.to_number(&game.state.level_variables.arrays));
    let region = js_floor(second.to_number());
    game.state.ok = true;
    draw_place(
        game,
        (region, mover),
        EdgeRead::Parsed,
        VARIABLE_PLACE_LINES,
    )?;
    move_to_place(game, mover, Site::PlaceRandomlyByVariable7)
}
