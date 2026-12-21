#[cfg(feature = "player-motion")]
use crate::skeleton::Link;
use crate::{
    Spawn,
    skeleton::{LINKS, Limit, Point},
};
use pb2_js_number::js_floor;

/// game/scripts/frame2.js:7785–7802 and `flash/pb2_re34_fla/MainTimeline.as:9909–9918`.
const COUNT: usize = 8;
/// game/scripts/frame2.js:7804–7834 and `flash/pb2_re34_fla/MainTimeline.as:9919–9938`.
const JOINTS: usize = LINKS.len();
/// Atom buckets were added in HTML5 at game/scripts/frame2.js:6909–6918.
/// The Flash point initializer at `flash/pb2_re34_fla/MainTimeline.as:9551–9566` has no hash.
const BUCKET: f64 = 200.0;
/// game/scripts/frame2.js:6916. No corresponding Flash hash.
const STRIDE: f64 = 10000.0;

/// Original point arrays for a single authored spawn.
#[derive(Debug, Clone, Copy)]
pub struct Atoms {
    /// Horizontal coordinates.
    pub horizontal: [f64; COUNT],
    /// Vertical coordinates.
    pub vertical: [f64; COUNT],
    /// Previous horizontal coordinates.
    pub previous_horizontal: [f64; COUNT],
    /// Previous vertical coordinates.
    pub previous_vertical: [f64; COUNT],
    /// Horizontal velocities.
    pub speed_horizontal: [f64; COUNT],
    /// Vertical velocities.
    pub speed_vertical: [f64; COUNT],
    /// Point radii.
    pub radius: [f64; COUNT],
    /// Material codes.
    pub material: [i8; COUNT],
    /// Active point flags.
    pub live: [bool; COUNT],
    /// Atom spatial buckets.
    pub cells: [f64; COUNT],
}

/// game/scripts/frame2.js:6909–6918,25123–25135. No hash in
/// `flash/pb2_re34_fla/MainTimeline.as:9551–9566`.
pub(crate) fn cell(horizontal: f64, vertical: f64) -> f64 {
    js_floor(vertical / BUCKET) * STRIDE + js_floor(horizontal / BUCKET)
}

impl Spawn {
    /// Create points in game/scripts/frame2.js:7012–7062,7785–7802,12265–12280 order.
    /// See `flash/pb2_re34_fla/MainTimeline.as:9551–9566,9909–9918,13594–13597`.
    #[must_use]
    pub fn atoms(self) -> Atoms {
        let across = self.horizontal;
        let down = self.vertical;
        let left = across - 5.0;
        let right = across + 5.0;
        let foot = down - 3.0;
        let toe = down - 31.0 - 3.0;
        let torso = toe - 23.0;
        let arm = torso + 30.0;
        let head = toe - 25.0 - 4.0;
        let horizontal = [across, left, right, left, right, across, across, across];
        let vertical = [toe, foot, foot, arm, arm, torso, head, head - 9.0];
        let mut cells = [0.0; COUNT];
        for ((bucket, position_horizontal), position_vertical) in
            cells.iter_mut().zip(horizontal).zip(vertical)
        {
            *bucket = cell(position_horizontal, position_vertical);
        }
        Atoms {
            horizontal,
            vertical,
            previous_horizontal: horizontal,
            previous_vertical: vertical,
            speed_horizontal: [self.speed_horizontal; COUNT],
            speed_vertical: [self.speed_vertical; COUNT],
            radius: [7.0, 6.0, 6.0, 3.0, 3.0, 8.0, 8.0, 8.0],
            material: [1, 0, 0, -1, -1, 1, -1, 1],
            live: [true; COUNT],
            cells,
        }
    }
}

/// Constraint slots in original connection order.
#[derive(Debug, Clone, Copy)]
pub struct Constraints {
    /// Parent slot.
    pub(crate) parent: [Point; JOINTS],
    /// Child slot.
    pub(crate) child: [Point; JOINTS],
    /// Original type code.
    pub(crate) kind: [Limit; JOINTS],
    /// Rest length.
    pub rest: [f64; JOINTS],
    /// Strength.
    pub damping: [f64; JOINTS],
    /// Live links.
    pub live: [bool; JOINTS],
}

/// game/scripts/frame2.js:7785–7802 and `flash/pb2_re34_fla/MainTimeline.as:9909–9918`.
impl From<Point> for u8 {
    fn from(point: Point) -> u8 {
        match point {
            Point::Toe => 0,
            Point::First => 1,
            Point::Second => 2,
            Point::Front => 3,
            Point::Back => 4,
            Point::Torso => 5,
            Point::Head => 6,
            Point::End => 7,
        }
    }
}
impl From<Limit> for u8 {
    fn from(limit: Limit) -> u8 {
        match limit {
            Limit::Fixed => 0,
            Limit::Min => 1,
            Limit::Max => 2,
        }
    }
}

#[cfg(feature = "player-motion")]
impl Constraints {
    pub(crate) fn iter(&self) -> impl Iterator<Item = Link> {
        self.parent
            .iter()
            .zip(&self.child)
            .zip(&self.kind)
            .zip(&self.rest)
            .zip(&self.damping)
            .zip(&self.live)
            .filter_map(|(((((&parent, &child), &kind), &rest), &damping), &live)| {
                live.then_some(Link(parent, child, kind, rest, damping))
            })
    }
}

impl Default for Constraints {
    /// game/scripts/frame2.js:7146–7167,7804–7834 and
    /// `flash/pb2_re34_fla/MainTimeline.as:9665–9687,9919–9938`.
    fn default() -> Self {
        Self {
            parent: LINKS.map(|link| link.0),
            child: LINKS.map(|link| link.1),
            kind: LINKS.map(|link| link.2),
            rest: LINKS.map(|link| link.3),
            damping: LINKS.map(|link| link.4),
            live: [true; JOINTS],
        }
    }
}

#[cfg(feature = "player-motion")]
impl Point {
    /// Slot order in game/scripts/frame2.js:7785–7802 and
    /// `flash/pb2_re34_fla/MainTimeline.as:9909–9918`.
    pub(crate) const ALL: [Point; COUNT] = [
        Point::Toe,
        Point::First,
        Point::Second,
        Point::Front,
        Point::Back,
        Point::Torso,
        Point::Head,
        Point::End,
    ];

    fn select<Scalar>(self, array: &mut [Scalar; COUNT]) -> &mut Scalar {
        let [toe, first, second, front, back, torso, head, end] = array;
        match self {
            Point::Toe => toe,
            Point::First => first,
            Point::Second => second,
            Point::Front => front,
            Point::Back => back,
            Point::Torso => torso,
            Point::Head => head,
            Point::End => end,
        }
    }

    fn read(self, mut array: [f64; COUNT]) -> f64 {
        *self.select(&mut array)
    }
}

#[cfg(feature = "player-motion")]
impl Atoms {
    pub(crate) fn get(&self, point: Point) -> crate::Atom {
        crate::Atom {
            position: crate::Offset {
                horizontal: point.read(self.horizontal),
                vertical: point.read(self.vertical),
            },
            previous: crate::Offset {
                horizontal: point.read(self.previous_horizontal),
                vertical: point.read(self.previous_vertical),
            },
            velocity: crate::Offset {
                horizontal: point.read(self.speed_horizontal),
                vertical: point.read(self.speed_vertical),
            },
        }
    }

    pub(crate) fn set(&mut self, point: Point, atom: crate::Atom) {
        *point.select(&mut self.horizontal) = atom.position.horizontal;
        *point.select(&mut self.vertical) = atom.position.vertical;
        *point.select(&mut self.previous_horizontal) = atom.previous.horizontal;
        *point.select(&mut self.previous_vertical) = atom.previous.vertical;
        *point.select(&mut self.speed_horizontal) = atom.velocity.horizontal;
        *point.select(&mut self.speed_vertical) = atom.velocity.vertical;
    }

    /// game/scripts/frame2.js:25123–25135, before prediction.
    /// No hash in `flash/pb2_re34_fla/MainTimeline.as:23038–23088`.
    pub(crate) fn update_cells(&mut self) {
        for ((bucket, horizontal), vertical) in self
            .cells
            .iter_mut()
            .zip(self.horizontal)
            .zip(self.vertical)
        {
            *bucket = cell(horizontal, vertical);
        }
    }
}

#[cfg(feature = "debug-views")]
impl Constraints {
    /// Active endpoints in game/scripts/frame2.js:7804–7834 and
    /// `flash/pb2_re34_fla/MainTimeline.as:9919–9938`.
    pub fn endpoints(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.parent
            .iter()
            .zip(&self.child)
            .zip(&self.live)
            .filter_map(|((&parent, &child), &live)| {
                live.then_some((usize::from(u8::from(parent)), usize::from(u8::from(child))))
            })
    }
}
