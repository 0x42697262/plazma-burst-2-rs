//! Authored subset of game/scripts/frame2.js:10554–14566 and
//! `flash/pb2_re34_fla/MainTimeline.as:12238–13991`.
mod slots;
pub use crate::level::slots::{Atoms, Constraints};

#[cfg(test)]
mod tests;

use crate::{Rectangle, WallGrid};
use alloc::vec::Vec;
use core::str::SplitWhitespace;

/// Spawn inputs in game/scripts/frame2.js:12253–12294 and
/// `flash/pb2_re34_fla/MainTimeline.as:13583–13627`.
#[derive(Debug, Clone, Copy)]
pub struct Spawn {
    /// Horizontal position.
    pub horizontal: f64,
    /// Vertical position.
    pub vertical: f64,
    /// Initial horizontal speed.
    pub speed_horizontal: f64,
    /// Initial vertical speed.
    pub speed_vertical: f64,
}

/// Static map inputs and offline grid, in file order.
#[derive(Debug, Clone)]
pub struct Level {
    spawn: Spawn,
    walls: Vec<Rectangle>,
    cells: Vec<Vec<usize>>,
    grid: WallGrid,
}

fn number(attributes: &mut SplitWhitespace<'_>, key: &str) -> Option<f64> {
    let (name, quoted) = attributes.next()?.split_once('=')?;
    if name != key {
        return None;
    }
    let value = quoted
        .strip_prefix('"')?
        .strip_suffix('"')?
        .parse::<f64>()
        .ok()?;
    if !value.is_finite() {
        return None;
    }
    Some(value)
}

/// Only the single-player defaults in maps/test are supported.
/// game/scripts/frame2.js:12253–12330 and `flash/pb2_re34_fla/MainTimeline.as:13583–13627`.
fn player(attributes: &mut SplitWhitespace<'_>) -> Option<Spawn> {
    let spawn = Spawn {
        horizontal: number(attributes, "x")?,
        vertical: number(attributes, "y")?,
        speed_horizontal: number(attributes, "tox")?,
        speed_vertical: number(attributes, "toy")?,
    };
    if !attributes.eq([
        "hea=\"100\"",
        "hmax=\"100\"",
        "team=\"0\"",
        "botaction=\"0\"",
        "side=\"1\"",
        "incar=\"-1\"",
        "char=\"0\"",
        "ondeath=\"-1\"",
    ]) {
        return None;
    }
    Some(spawn)
}

impl Level {
    /// Load the canonical authored subset, one self-closing child per line.
    /// Reject unsupported elements, materials and player settings.
    /// game/scripts/frame2.js:10718–10778,11446–11506,12253–12294 and
    /// `flash/pb2_re34_fla/MainTimeline.as:12443–12478,13020–13043,13583–13627`.
    #[must_use]
    pub fn load(source: &str) -> Option<Self> {
        let mut walls = Vec::new();
        let mut spawn = None;
        for line in source
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
        {
            let mut fields = line
                .strip_prefix('<')?
                .strip_suffix("/>")?
                .split_whitespace();
            match fields.next()? {
                "box" => {
                    let wall = Rectangle {
                        left: number(&mut fields, "x")?,
                        top: number(&mut fields, "y")?,
                        width: number(&mut fields, "w")?,
                        height: number(&mut fields, "h")?,
                    };
                    if !fields.eq(["m=\"1\""]) || wall.width <= 0.0 || wall.height <= 0.0 {
                        return None;
                    }
                    walls.try_reserve(1).ok()?;
                    walls.push(wall);
                }
                "player" if spawn.is_none() => spawn = Some(player(&mut fields)?),
                _ => return None,
            }
        }
        Self::from_geometry(spawn?, walls)
    }

    /// Static bounds and insertion order from `game/scripts/frame2.js:11438–11534`
    /// and `flash/pb2_re34_fla/MainTimeline.as:13015–13069`.
    #[must_use]
    pub fn from_geometry(spawn: Spawn, walls: Vec<Rectangle>) -> Option<Self> {
        if ![
            spawn.horizontal,
            spawn.vertical,
            spawn.speed_horizontal,
            spawn.speed_vertical,
        ]
        .into_iter()
        .all(f64::is_finite)
        {
            return None;
        }
        let first = walls.first()?;
        let mut left = first.left;
        let mut top = first.top;
        let mut right = left + first.width;
        let mut bottom = top + first.height;
        for wall in &walls {
            left = left.min(wall.left);
            top = top.min(wall.top);
            right = right.max(wall.left + wall.width);
            bottom = bottom.max(wall.top + wall.height);
        }
        let bounds = Rectangle {
            left,
            top,
            width: right - left,
            height: bottom - top,
        };
        let grid = WallGrid::new(bounds, u32::try_from(walls.len()).ok()?)?;
        Self::indexed(spawn, walls, grid)
    }

    /// Column-major registration in `game/scripts/frame2.js:10299–10344,11446–11506`
    /// and `flash/pb2_re34_fla/MainTimeline.as:13015–13046`.
    pub(crate) fn indexed(spawn: Spawn, walls: Vec<Rectangle>, grid: WallGrid) -> Option<Self> {
        let (side, columns, rows) = grid.dimensions();
        let (left, top) = grid.origin();
        let mut cells = Vec::new();
        for column in 0..columns {
            for row in 0..rows {
                let horizontal = left + f64::from(column) * f64::from(side);
                let vertical = top + f64::from(row) * f64::from(side);
                let mut cell = Vec::new();
                for (index, wall) in walls.iter().enumerate() {
                    if grid
                        .coverage(*wall)?
                        .contains_candidate(horizontal, vertical)
                    {
                        cell.try_reserve(1).ok()?;
                        cell.push(index);
                    }
                }
                cells.try_reserve(1).ok()?;
                cells.push(cell);
            }
        }
        Some(Self {
            spawn,
            walls,
            cells,
            grid,
        })
    }

    /// Rectangles in authored slot order.
    #[must_use]
    pub fn walls(&self) -> &[Rectangle] {
        &self.walls
    }

    /// Player inputs before the first dispatch.
    #[must_use]
    pub fn spawn(&self) -> Spawn {
        self.spawn
    }

    /// Geometry and cell dimensions used by the offline loader.
    #[must_use]
    pub fn grid(&self) -> WallGrid {
        self.grid
    }

    /// Wall slots at the query point, in original insertion order.
    /// `game/scripts/frame2.js:10339–10343,11503–11506,36060–36072` and
    /// `flash/pb2_re34_fla/MainTimeline.as:13030–13046,32239–32247`.
    pub fn candidates(
        &self,
        horizontal: f64,
        vertical: f64,
    ) -> impl Iterator<Item = (usize, Rectangle)> + Clone + '_ {
        self.grid
            .cell_index(horizontal, vertical)
            .and_then(|index| self.cells.get(index))
            .into_iter()
            .flatten()
            .filter_map(|index| self.walls.get(*index).map(|wall| (*index, *wall)))
    }
}

/// One automatic ledge in the type-six vehicle list.
#[derive(Debug, Clone, Copy)]
pub struct Ledge {
    /// Wall corner horizontal coordinate.
    pub horizontal: f64,
    /// Upper face coordinate.
    pub vertical: f64,
    /// Positive on the left and negative on the right.
    pub side: i8,
}

impl Level {
    /// Vertical segment specialization of game/scripts/frame2.js:19154–19241.
    /// See `flash/pb2_re34_fla/MainTimeline.as:17606–17699`.
    fn clear_vertical(&self, horizontal: f64, top: f64, bottom: f64) -> bool {
        !self.walls.iter().any(|wall| {
            horizontal >= wall.left
                && horizontal <= wall.left + wall.width
                && bottom >= wall.top
                && top <= wall.top + wall.height
        })
    }

    /// Clear both probes, testing each rectangle in insertion order.
    /// game/scripts/frame2.js:11503–11534,15158–15178 and
    /// `flash/pb2_re34_fla/MainTimeline.as:13040–13066,15685–15706`.
    pub fn ledges(&self) -> impl Iterator<Item = Ledge> + '_ {
        self.walls.iter().flat_map(move |wall| {
            [(wall.left, 1), (wall.left + wall.width, -1)]
                .into_iter()
                .filter_map(move |(horizontal, side)| {
                    let direction = f64::from(side);
                    let vertical = wall.top;
                    if !self.clear_vertical(
                        horizontal - 15.0 * direction,
                        vertical - 30.0,
                        vertical + 75.0,
                    ) || !self.clear_vertical(
                        horizontal + 5.0 * direction,
                        vertical - 50.0,
                        vertical - 5.0,
                    ) {
                        return None;
                    }
                    Some(Ledge {
                        horizontal,
                        vertical,
                        side,
                    })
                })
        })
    }
}

#[cfg(all(test, feature = "player-motion"))]
mod fall;

#[cfg(all(test, feature = "player-motion"))]
mod fields;

#[cfg(all(test, feature = "player-motion", feature = "trace-tests"))]
mod frozen;

#[cfg(feature = "player-motion")]
impl crate::World {
    /// Build one unarmed player with the authored static walls in map order.
    /// game/scripts/frame2.js:11446–11506,12253–12294 and
    /// `flash/pb2_re34_fla/MainTimeline.as:13020–13043,13583–13627`.
    #[must_use]
    pub fn from_level(level: &Level) -> Option<Self> {
        /// `game/scripts/frame2.js:12294–12297` and `flash/pb2_re34_fla/MainTimeline.as:13612–13614`.
        const AIM_DISTANCE: f64 = 100.;
        let floor = level.walls.first()?;
        let spawn = level.spawn();
        let mut world = Self::new(
            level.grid(),
            *floor,
            (spawn.horizontal, spawn.vertical),
            crate::Equipment::EmptyHands,
        )?
        .at_spawn(spawn)
        .with_ledges(level);
        world.aim_at(crate::Offset {
            horizontal: spawn.horizontal + world.side() * AIM_DISTANCE,
            vertical: spawn.vertical,
        });
        Some(world)
    }
}
