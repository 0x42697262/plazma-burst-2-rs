use crate::{
    Horizontal, Rectangle, Vertical, WallGrid, World,
    character::{movement, tuning},
};

/// Port of game/scripts/frame2.js:4072.
const PAD: f64 = 10.;
/// Port of game/scripts/frame2.js:36065.
const HEIGHT: f64 = 82.;
/// Port of game/scripts/frame2.js:23708.
const TOP: f64 = 42.;
/// Port of game/scripts/frame2.js:23751.
const BOTTOM: f64 = 100.;
/// game/scripts/frame2.js:23751–23772 and `flash/pb2_re34_fla/MainTimeline.as:22020–22034`.
const END_WIDTH: f64 = 20.;
/// Port of game/scripts/frame2.js:23787–23801.
const HALF: f64 = 0.5;
/// Port of game/scripts/frame2.js:23868.
const SPACE: f64 = 30.;
/// Port of game/scripts/frame2.js:23868.
const MIN_SPEED: f64 = 6.;
/// Port of game/scripts/frame2.js:23868.
const MAX_SPEED: f64 = 16.;
/// Port of game/scripts/frame2.js:23868,23889.
const SLOW: f64 = 4.;
/// Port of game/scripts/frame2.js:23871–23876.
const PUSH: f64 = 7.;
/// Port of game/scripts/frame2.js:23881–23882.
const TRAIL: f64 = 2.;
/// Port of game/scripts/frame2.js:23881–23882.
const SPREAD: f64 = 5.;
/// Port of game/scripts/frame2.js:23893.
const RETAIN: f64 = 9.;
/// Port of game/scripts/frame2.js:23893.
const BLEND: f64 = 0.1;
/// Port of game/scripts/frame2.js:23906,23916.
const REBOUND: f64 = 0.25;

impl World {
    /// Add tall stationary sides to the single floor. The player starts inside.
    /// Port of game/scripts/frame2.js:36060–36072,23774–23808.
    #[must_use]
    pub fn with_corridor(
        mut self,
        grid: WallGrid,
        left: Rectangle,
        right: Rectangle,
    ) -> Option<Self> {
        let floor = *self.level.walls().first()?;
        for wall in [left, right] {
            grid.coverage(wall)?;
            if wall.width + PAD + PAD >= wall.height
                || wall.top > floor.top - HEIGHT
                || wall.top + wall.height < floor.top
            {
                return None;
            }
        }
        if left.left + left.width + PAD >= self.player.horizontal
            || right.left - PAD <= self.player.horizontal
        {
            return None;
        }
        self.level = alloc::sync::Arc::new(crate::Level::indexed(
            self.level.spawn(),
            alloc::vec![floor, left, right],
            grid,
        )?);
        Some(self)
    }

    /// Static point probe in game/scripts/frame2.js:19636–19646,23714–23737.
    /// See `flash/pb2_re34_fla/MainTimeline.as:21992–22019`.
    pub(super) fn obstructed(&self, horizontal: f64, vertical: f64) -> bool {
        self.level.walls().iter().any(|wall| {
            (wall.left..=wall.left + wall.width).contains(&horizontal)
                && (wall.top..=wall.top + wall.height).contains(&vertical)
        })
    }

    /// Expanded dimensions at game/scripts/frame2.js:23609–23615.
    /// Face selection at game/scripts/frame2.js:23708–23807 and
    /// `flash/pb2_re34_fla/MainTimeline.as:21992–22072`.
    fn normal(&self, wall: Rectangle, top: f64, bottom: f64, speed: f64) -> (f64, f64) {
        let left = wall.left - PAD;
        let right = wall.left + wall.width + PAD;
        if self.player.vertical < top + TOP {
            if self.player.horizontal < wall.left || self.player.horizontal > wall.left + wall.width
            {
                let mut direction = 1.;
                if self.player.horizontal > (left + right) * HALF {
                    direction = -1.;
                }
                let probe = self.player.horizontal + direction * (PAD + SPREAD);
                if self.obstructed(probe, top - 75.) || self.obstructed(probe, top - 35.) {
                    return (direction, 0.);
                }
            }
            return (0., 1.);
        }
        if self.player.vertical > bottom - BOTTOM {
            if self.player.horizontal < left + END_WIDTH {
                return (1., 0.);
            }
            if self.player.horizontal > right - END_WIDTH {
                return (-1., 0.);
            }
            return (0., -1.);
        }
        let previous = self.player.vertical - HEIGHT * HALF - self.player.down * speed;
        let prior = self.player.horizontal - self.player.across * speed;
        if right - left > bottom - top {
            let half = (bottom - top) * HALF;
            return (
                (left + half).max((right - half).min(prior)) - prior,
                top + half - previous,
            );
        }
        let half = (right - left) * HALF;
        (
            left + half - prior,
            (top + half).max((bottom - half).min(previous)) - previous,
        )
    }

    /// Ordered static candidates, overhead veto and face responses from
    /// game/scripts/frame2.js:23618–23633,23738–23742,23807–23920,24008–24095,
    /// 36060–36104,36580–36602,36776 and
    /// `flash/pb2_re34_fla/MainTimeline.as:21921–22267,32239–32276,32885`.
    pub(super) fn contacts(
        &mut self,
        horizontal: Horizontal,
        vertical: Vertical,
        speed: f64,
    ) -> bool {
        let query_horizontal = self.player.horizontal;
        let query_vertical = self.player.vertical - tuning::QUERY_HEIGHT;
        let mut left_contact = false;
        let mut right_contact = false;
        let mut overhead = false;
        let mut ceiling = false;
        let level = alloc::sync::Arc::clone(&self.level);
        for (_, wall) in level.candidates(query_horizontal, query_vertical) {
            let left = wall.left - PAD;
            let right = wall.left + wall.width + PAD;
            let top = wall.top + self.player.sit * movement::SIT_MAX;
            let bottom = wall.top + wall.height + HEIGHT;
            if (left + 1.0..=right - 1.0).contains(&self.player.horizontal)
                && (bottom - movement::SIT_MAX..=bottom + self.player.sit * movement::SIT_MAX)
                    .contains(&self.player.vertical)
            {
                overhead = true;
            }
            if !(left..=right).contains(&self.player.horizontal)
                || !(top..=bottom).contains(&self.player.vertical)
            {
                continue;
            }
            let (across, down) = self.normal(wall, top, bottom, speed);
            if across.abs() <= down.abs() {
                self.vertical_impact(down);
                if self.player.vertical < top + TOP
                    && self.player.vertical > top + 15.
                    && down != 0.
                {
                    self.player.across *= 0.8;
                }
                if !self.player.stand {
                    self.brake(speed);
                }
                if down < 0. {
                    self.player.down = self.player.down.max(0.);
                    self.player.down += self.player.down.abs() * REBOUND;
                    self.player.vertical = bottom + 2.;
                    ceiling = true;
                } else {
                    self.player.down = 0.;
                    self.player.stand = true;
                    if !ceiling {
                        self.player.vertical = top + tuning::FLOOR_OVERLAP;
                    }
                }
                continue;
            }
            left_contact |= across < 0.;
            right_contact |= across >= 0.;
            self.horizontal_impact();
            let away = if across < 0. {
                Horizontal::Right
            } else {
                Horizontal::Left
            };
            let into = matches!(
                (away, horizontal),
                (Horizontal::Right, Horizontal::Left) | (Horizontal::Left, Horizontal::Right)
            );
            if vertical == Vertical::Jump
                && bottom > self.player.vertical + SPACE
                && !into
                && self.player.across.abs() > MIN_SPEED
                && self.player.across.abs() < MAX_SPEED
                && self.player.down > movement::JUMP
                && self.player.down < SLOW
            {
                let impulse = if across < 0. && self.player.horizontal > (left + right) * HALF {
                    PUSH
                } else {
                    -PUSH
                };
                self.player.across = impulse;
                self.player.down = self.player.down.min(-PUSH);
                let shift = -self.player.across * TRAIL;
                self.target_legs([(shift - SPREAD, 0.), (shift + SPREAD, 0.)], 1., speed);
                continue;
            }
            if self.player.across.abs() < SLOW {
                self.player.across = 0.;
            } else {
                self.player.down = self.player.down * RETAIN * BLEND;
            }
            if across < 0. {
                self.player.horizontal = right + 1.;
                self.player.across = self.player.across.max(0.);
                self.player.across += self.player.across.abs() * REBOUND;
            } else {
                self.player.horizontal = left - 1.;
                self.player.across = self.player.across.min(0.);
                self.player.across -= self.player.across.abs() * REBOUND;
            }
        }
        if ceiling && self.player.stand && self.player.sit < 0.8 {
            self.player.sit = 1.;
        } else if (ceiling && self.player.stand) || (left_contact && right_contact) {
            self.player.stability = self.player.stability.min(-0.1);
        }
        if self.player.status.pressure > 0. {
            self.player.status.pressure -= 1.;
        }
        overhead
    }
}

#[cfg(feature = "authored-world")]
impl World {
    /// One additional authored wall after the floor, retaining input order.
    /// game/scripts/frame2.js:10339–10343,36060–36072 and
    /// `flash/pb2_re34_fla/MainTimeline.as:13039–13044,32239–32247`.
    #[must_use]
    pub fn with_wall(mut self, grid: WallGrid, wall: Rectangle) -> Option<Self> {
        grid.coverage(wall)?;
        self.level = alloc::sync::Arc::new(crate::Level::indexed(
            self.level.spawn(),
            alloc::vec![*self.level.walls().first()?, wall],
            grid,
        )?);
        Some(self)
    }
}

#[cfg(test)]
mod tests;
