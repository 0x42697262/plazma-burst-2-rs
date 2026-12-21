use crate::skeleton::Point;
use crate::{Atom, Offset, PhysicsQuality, World, character::movement};
use pb2_js_number::{js_cos, js_sin, js_sqrt};
/// Port of game/scripts/frame2.js:7789–7790,36795–36796.
const SPREAD: f64 = 5.0;
/// Port of game/scripts/frame2.js:7789–7790,36751.
const SOLE: f64 = -3.0;
/// Port of game/scripts/frame2.js:36746.
const REST: f64 = 0.3;
/// Port of game/scripts/frame2.js:36746.
const RELAX: f64 = 0.5;
/// Port of game/scripts/frame2.js:36751.
const REACH: f64 = 13.0;
/// Port of game/scripts/frame2.js:36751.
const LIFT: f64 = 5.0;
/// Port of game/scripts/frame2.js:36751,36851–36852.
const DOUBLE: f64 = 2.0;
/// Port of game/scripts/frame2.js:36764.
const STANCE: f64 = 15.0;
/// Port of game/scripts/frame2.js:36770.
const SWING: f64 = 10.0;
/// Port of game/scripts/frame2.js:36771.
const REAR: f64 = 5.0;
/// Port of game/scripts/frame2.js:36751.
const GROUND_GAIN: f64 = 0.4;
/// Port of game/scripts/frame2.js:36860.
const AIR_GAIN: f64 = 0.8;
/// Port of game/scripts/frame2.js:36851–36871.
const RADIUS: f64 = 31.0;
/// Port of game/scripts/frame2.js:36851,36862.
const DRIFT: f64 = 3.0;
/// Port of game/scripts/frame2.js:36851–36852.
const BIAS: f64 = 5.0;
/// Port of game/scripts/frame2.js:36851,36862.
const DAMPING: f64 = 0.1;
/// Port of game/scripts/frame2.js:36852.
const FIRST_HEIGHT: f64 = -15.0;
/// Port of game/scripts/frame2.js:36863.
const SECOND_HEIGHT: f64 = -10.0;

/// Port of game/scripts/frame2.js:36851–36871.
fn limit(mut across: f64, mut down: f64) -> (f64, f64) {
    let distance = js_sqrt(across * across + down * down);
    if distance > RADIUS {
        across /= distance / RADIUS;
        down /= distance / RADIUS;
    }
    (across, -RADIUS + down)
}

impl World {
    /// Choose the history correction in game/scripts/frame2.js:17783–17849.
    #[must_use]
    pub fn with_physics(mut self, quality: PhysicsQuality) -> Self {
        self.quality = quality;
        self
    }
    /// Unwrapped leg phase from game/scripts/frame2.js:36746,36800.
    #[must_use]
    pub fn gait(&self) -> f64 {
        self.player.gait
    }
    /// Leg atoms in spawn order from game/scripts/frame2.js:7789–7790.
    #[must_use]
    pub fn legs(&self) -> [Atom; 2] {
        [self.atoms.get(Point::First), self.atoms.get(Point::Second)]
    }

    /// Apply the paired calls at game/scripts/frame2.js:36751–36771,36795–36796,36860–36871.
    pub(super) fn target_legs(&mut self, targets: [(f64, f64); 2], gain: f64, speed: f64) {
        let velocity = Offset {
            horizontal: self.player.across,
            vertical: self.player.down,
        };
        for (point, (across, down)) in [Point::First, Point::Second].into_iter().zip(targets) {
            let target = Offset {
                horizontal: self.player.horizontal + across,
                vertical: self.player.vertical + down,
            };
            let mut atom = self.atoms.get(point);
            atom.turn_bone(target, velocity, gain, speed, self.quality);
            self.atoms.set(point, atom);
        }
    }

    /// Port of game/scripts/frame2.js:36743–36774 and `flash/pb2_re34_fla/MainTimeline.as:32849–32985`.
    pub(super) fn ground_legs(&mut self, speed: f64) {
        if self.player.moving_speed == 0. {
            self.player.gait += js_sin(self.player.gait - REST) * RELAX * speed;
        }
        let amplitude = self.player.moving_speed.abs();
        let tuck = self.player.sit * movement::SIT_MAX;
        let sine = js_sin(self.player.gait);
        let cosine = js_cos(self.player.gait);
        let targets = if self.player.sit == 0. {
            let reach = (1. - self.player.stability) * SWING + sine * REACH;
            let lift = cosine * LIFT * amplitude * DOUBLE;
            [(reach, SOLE + lift), (-reach, SOLE - lift)]
        } else {
            let (front, back) = if amplitude == 0. {
                (
                    (self.player.side * STANCE, SOLE - tuck),
                    (-self.player.side * STANCE, SOLE - tuck),
                )
            } else {
                let swing = sine * SWING;
                let lift = cosine.min(0.) * LIFT * amplitude;
                (
                    (swing + self.player.side * SWING, SOLE + lift - tuck),
                    (-swing - self.player.side * REAR, SOLE - lift - tuck),
                )
            };
            let [first, second] = self.legs();
            let first_side = first.position.horizontal * self.player.side;
            let second_side = second.position.horizontal * self.player.side;
            match first_side.partial_cmp(&second_side) {
                Some(core::cmp::Ordering::Greater) => [front, back],
                _ => [back, front],
            }
        };
        self.target_legs(targets, GROUND_GAIN + 0.2 * self.player.stability, speed);
    }

    /// Port of game/scripts/frame2.js:36795–36796 after the jump impulse.
    pub(super) fn jump_legs(&mut self, speed: f64) {
        self.target_legs(
            [
                (-self.player.across - SPREAD, 0.),
                (-self.player.across + SPREAD, 0.),
            ],
            self.player.stability,
            speed,
        );
    }

    /// Port of game/scripts/frame2.js:36851–36871 before air steering.
    pub(super) fn air_legs(&mut self, speed: f64) {
        let drift = self.player.across * DRIFT;
        let fall = self.player.down + BIAS;
        let first = limit(
            (self.player.across * DOUBLE + drift) * fall * DAMPING,
            FIRST_HEIGHT + fall * DOUBLE + RADIUS,
        );
        let second = limit(
            (-self.player.across + drift) * self.player.down * DAMPING,
            SECOND_HEIGHT + RADIUS,
        );
        self.target_legs([first, second], AIR_GAIN * self.player.stability, speed);
    }
}
