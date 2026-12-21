mod pressure;
use crate::character::motion::rig::pressure::Faces;
use crate::skeleton::{Limit, Link, Point};
use crate::{Atom, Offset, PhysicsQuality, Rectangle, World, character::tuning};
use pb2_js_number::js_sqrt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Solver {
    #[cfg(feature = "authored-world")]
    Spawn,
    Targets,
    Free,
    Intact,
    Surface,
}

/// Port of game/scripts/frame2.js:25843.
const PASSES: usize = 4;
/// Port of game/scripts/frame2.js:25890–25891,25907,25933,25999–26003,26038.
const HALF: f64 = 0.5;
/// Port of game/scripts/frame2.js:25932.
const SOFT: f64 = 0.6;
/// Port of game/scripts/frame2.js:25987.
const STRETCH: f64 = 10.;
/// Port of game/scripts/frame2.js:25987.
const MAX_RATIO: f64 = 1.5;
/// Port of game/scripts/frame2.js:25987.
const MIN_RATIO: f64 = 0.75;
/// Port of game/scripts/frame2.js:25987.
const MARGIN: f64 = 5.;
/// Port of game/scripts/frame2.js:26038.
const RETRY: f64 = 15.;

/// Port of game/scripts/frame2.js:6896–6899.
fn distance(first: Offset, second: Offset) -> f64 {
    let across = first.horizontal - second.horizontal;
    let down = first.vertical - second.vertical;
    js_sqrt(across * across + down * down)
}

impl Link {
    /// Exact strength flag from game/scripts/frame2.js:25971,26032.
    fn rigid(self) -> bool {
        self.4.to_bits() == 1.0_f64.to_bits()
    }
    /// Port of game/scripts/frame2.js:25971–25972,26032–26035.
    fn active(self, length: f64) -> bool {
        match self.2 {
            Limit::Fixed => true,
            Limit::Min => length < self.3,
            Limit::Max => length > self.3,
        }
    }

    /// Port of game/scripts/frame2.js:25890–26004 for active offline links. See `flash/pb2_re34_fla/MainTimeline.as:23545–23630`.
    fn apply(self, first: &mut Atom, second: &mut Atom, speed: f64, walls: &[Rectangle]) {
        let Self(_, _, limit, rest, strength) = self;
        let start = first.position;
        let end = second.position;
        let center = Offset {
            horizontal: (start.horizontal + end.horizontal) * HALF,
            vertical: (start.vertical + end.vertical) * HALF,
        };
        let measured = distance(start, end);
        let length = measured.max(1.);
        let mut correction = (measured - rest).abs() * strength * HALF;
        if speed > 1. {
            correction /= speed;
        }
        if self.active(length) {
            if length > rest && correction < SOFT {
                correction *= HALF;
            }
            if length > rest {
                correction = -correction;
            }
            let across = (start.horizontal - end.horizontal) / length * correction;
            let down = (start.vertical - end.vertical) / length * correction;
            second.velocity.horizontal -= across;
            second.velocity.vertical -= down;
            first.velocity.horizontal += across;
            first.velocity.vertical += down;
            if self.rigid() {
                let shift = (start.horizontal - center.horizontal) * rest / length;
                let lift = (start.vertical - center.vertical) * rest / length;
                first.position = Offset {
                    horizontal: center.horizontal + shift,
                    vertical: center.vertical + lift,
                };
                second.position = Offset {
                    horizontal: center.horizontal - shift,
                    vertical: center.vertical - lift,
                };
            }
        }
        if limit != Limit::Min
            && (length > rest + STRETCH
                || length > rest * MAX_RATIO + MARGIN
                || length < rest * MIN_RATIO - MARGIN)
            && walls.iter().any(|floor| {
                (floor.left..=floor.left + floor.width).contains(&center.horizontal)
                    && (floor.top..=floor.top + floor.height).contains(&center.vertical)
            })
        {
            let shift = center.horizontal - second.position.horizontal;
            let lift = center.vertical - second.position.vertical;
            for atom in [first, second] {
                atom.position.horizontal += shift;
                atom.position.vertical += lift;
                atom.velocity.horizontal *= HALF;
                atom.velocity.vertical *= HALF;
            }
        }
    }
}

impl World {
    /// Enable the intact player links before targeting.
    #[must_use]
    pub fn with_intact_rig(mut self) -> Self {
        self.solver = Solver::Intact;
        self
    }

    /// Enable the selected physics setting with the intact rig and floor responses.
    #[must_use]
    pub fn with_floor_contacts(mut self) -> Self {
        self.solver = Solver::Surface;
        self
    }
    /// Port of game/scripts/frame2.js:24988,25077–25094,25140–25189,25901–25902,
    /// 26051–26061 and 38460–38466. Lite always solves the links. See `flash/pb2_re34_fla/MainTimeline.as:23038–23088,23497,23555–23557,23680–23691`.
    pub(super) fn solve_rig(&mut self, speed: f64) {
        const DOUBLE: f64 = 2.;
        if self.quality == PhysicsQuality::Full {
            self.integrate_points(speed, 1.);
            self.constraints(speed);
            return;
        }
        for point in Point::ALL {
            let mut atom = self.atoms.get(point);
            if self.predict {
                let speed = self.clock.world_speed();
                atom.position.horizontal =
                    atom.previous.horizontal + atom.velocity.horizontal * speed;
                atom.position.vertical = atom.previous.vertical + atom.velocity.vertical * speed;
            } else {
                atom.previous = atom.position;
            }
            self.atoms.set(point, atom);
        }
        if !self.predict {
            self.integrate_points(speed * DOUBLE, DOUBLE);
        }
        self.constraints(speed * DOUBLE);
        for point in Point::ALL {
            let mut atom = self.atoms.get(point);
            let current = atom.position;
            atom.position.horizontal = (current.horizontal + atom.previous.horizontal) * HALF;
            atom.position.vertical = (current.vertical + atom.previous.vertical) * HALF;
            atom.previous = current;
            self.atoms.set(point, atom);
        }
        self.predict = !self.predict;
    }

    /// Port of game/scripts/frame2.js:19660–19677,24415–24420,25381–25382,25561–25589,25610–25652,25771,25835–26046. See `flash/pb2_re34_fla/MainTimeline.as:23203–23204,23375–23398,23497`.
    fn integrate_points(&mut self, speed: f64, sweep: f64) {
        self.move_atoms(speed);
        for (slot, (point, radius)) in Point::ALL.into_iter().zip(self.atoms.radius).enumerate() {
            let mut atom = self.atoms.get(point);
            #[cfg(feature = "authored-world")]
            self.impacts.begin(slot);
            let position = atom.position;
            let walls = self
                .level
                .candidates(position.horizontal, position.vertical)
                .map(|(_, wall)| wall);
            let occupied = |horizontal: f64, vertical: f64| {
                self.level.walls().iter().any(|wall| {
                    (wall.left..=wall.left + wall.width).contains(&horizontal)
                        && (wall.top..=wall.top + wall.height).contains(&vertical)
                })
            };
            let supported = walls.clone().any(|wall| {
                (wall.left..=wall.left + wall.width).contains(&position.horizontal)
                    && position.vertical + radius + speed >= wall.top
                    && position.vertical <= wall.top + wall.height
            });
            if !supported {
                atom.velocity.vertical += tuning::GRAVITY * speed;
            }
            if self.solver == Solver::Surface {
                let prior = Offset {
                    horizontal: position.horizontal - atom.velocity.horizontal * speed * sweep,
                    vertical: position.vertical - atom.velocity.vertical * speed * sweep,
                };
                let mut faces = Faces::default();
                for wall in walls {
                    let impact = crate::character::motion::surface::collide(
                        &mut atom, wall, radius, speed, position, prior, occupied,
                    );
                    if let Some((value, face)) = impact {
                        self.impacts.contact(slot, value);
                        faces.add(face);
                    }
                }
                self.atoms.set(point, atom);
                self.pressure(&faces);
                continue;
            }
            self.atoms.set(point, atom);
        }
    }

    /// Port of game/scripts/frame2.js:25835–26047. See `flash/pb2_re34_fla/MainTimeline.as:23500–23544,23652–23675`.
    fn constraints(&mut self, speed: f64) {
        for _pass in 0..PASSES {
            for link in self.links.iter() {
                let mut first = self.atoms.get(link.0);
                let mut second = self.atoms.get(link.1);
                link.apply(&mut first, &mut second, speed, self.level.walls());
                self.atoms.set(link.0, first);
                self.atoms.set(link.1, second);
            }
            let retry = self.links.iter().any(|link| {
                let length = distance(
                    self.atoms.get(link.0).position,
                    self.atoms.get(link.1).position,
                );
                link.requires_retry(length)
            });
            if !retry {
                break;
            }
        }
    }
}

impl World {
    /// Current setting from game/scripts/frame2.js:336–345.
    #[must_use]
    pub fn physics(&self) -> PhysicsQuality {
        self.quality
    }

    /// Port of game/scripts/frame2.js:25811–25828 after the toggle at 38463.
    /// Only the correction pass stores fresh points in lite mode.
    #[must_use]
    pub fn records_atoms(&self) -> bool {
        self.quality == PhysicsQuality::Full || self.predict
    }
}

#[cfg(feature = "authored-world")]
impl World {
    /// Fresh owner prediction and air damping in game/scripts/frame2.js:25140–25192,
    /// 25742–25753,26051–26061 and `flash/pb2_re34_fla/MainTimeline.as:23060–23088,23483–23491,23680–23691`.
    pub(super) fn spawn_physics(&mut self, speed: f64) {
        let walls = self.level.walls().iter();
        for (point, radius) in Point::ALL.into_iter().zip(self.atoms.radius) {
            let mut atom = self.atoms.get(point);
            if self.quality == PhysicsQuality::Lite {
                let next = Offset {
                    horizontal: atom.previous.horizontal + atom.velocity.horizontal * speed,
                    vertical: atom.previous.vertical + atom.velocity.vertical * speed,
                };
                atom.position.horizontal = (next.horizontal + atom.previous.horizontal) * HALF;
                atom.position.vertical = (next.vertical + atom.previous.vertical) * HALF;
                atom.previous = next;
            } else {
                let probe = atom.position.vertical + radius + 3.0;
                if !walls.clone().any(|wall| {
                    (wall.left..=wall.left + wall.width).contains(&atom.position.horizontal)
                        && (wall.top..=wall.top + wall.height).contains(&probe)
                }) {
                    atom.velocity.horizontal *= 0.98;
                    atom.velocity.vertical *= 0.98;
                }
            }
            self.atoms.set(point, atom);
        }
        self.predict = false;
    }

    /// Inactive at creation until the player loop wakes the owner. Lite still
    /// predicts moving points and toggles its phase on the spawn frame.
    /// Load velocities at game/scripts/frame2.js:12265–12280 and
    /// `flash/pb2_re34_fla/MainTimeline.as:13594–13597`.
    /// game/scripts/frame2.js:7045,24988,25192,25848,33355,38460–38489 and
    /// `flash/pb2_re34_fla/MainTimeline.as:9563,23088,23509–23514,29753`.
    #[must_use]
    pub fn at_spawn(mut self, spawn: crate::Spawn) -> Self {
        self.player.across = spawn.speed_horizontal;
        self.player.down = spawn.speed_vertical;
        self.atoms = spawn.atoms();
        self.solver = Solver::Spawn;
        self
    }
}

impl Link {
    /// Residual check from `game/scripts/frame2.js:26028–26041` and
    /// `flash/pb2_re34_fla/MainTimeline.as:23654–23670`.
    fn requires_retry(self, length: f64) -> bool {
        let error = (self.3 - length).abs();
        self.rigid() && self.active(length) && error > RETRY && error > self.3 * HALF
    }
}

#[cfg(test)]
mod tests;
