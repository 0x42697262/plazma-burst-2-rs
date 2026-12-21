use crate::skeleton::Point;
use crate::{Atom, Offset, World};
use core::f64::consts::{FRAC_PI_2, TAU};
use pb2_js_number::{js_cos, js_sin};

/// Port of game/scripts/frame2.js:7785,36633.
const TOE: f64 = -34.;
/// Port of game/scripts/frame2.js:363,7795.
const TORSO: f64 = 23.;
/// Port of game/scripts/frame2.js:364,36651.
const NECK: f64 = 4.;
/// Port of game/scripts/frame2.js:7802,36696.
const LENGTH: f64 = 9.;
/// Port of game/scripts/frame2.js:36616.
const IDLE_RATE: f64 = 0.1;
/// Port of game/scripts/frame2.js:36633 and `flash/pb2_re34_fla/MainTimeline.as:32760–32830`.
const TOE_GAIN: f64 = 0.2;
/// Port of game/scripts/frame2.js:36651 and `flash/pb2_re34_fla/MainTimeline.as:32760–32830`.
const TORSO_GAIN: f64 = 0.1;
/// Port of game/scripts/frame2.js:36651.
const CROUCH: f64 = 7.;
/// Port of game/scripts/frame2.js:36690–36697 and `flash/pb2_re34_fla/MainTimeline.as:32760–32830`.
const HEAD_GAIN: f64 = 0.1;
/// Port of game/scripts/frame2.js:36690–36694.
const LEAN: f64 = 0.3;
/// Port of game/scripts/frame2.js:36694–36696.
const AIM_RADIUS: f64 = 5.;

/// Port of game/scripts/frame2.js:36666–36669.
const ATTACK_OFFSET: f64 = 2.;
impl World {
    /// Toe, torso, head base and head end in world coordinates.
    #[must_use]
    pub fn body(&self) -> [Atom; 4] {
        [
            self.atoms.get(Point::Toe),
            self.atoms.get(Point::Torso),
            self.atoms.get(Point::Head),
            self.atoms.get(Point::End),
        ]
    }

    /// Idle phase from game/scripts/frame2.js:36616–36618.
    #[must_use]
    pub fn waiting(&self) -> f64 {
        self.player.waiting
    }

    /// Port of game/scripts/frame2.js:36616–36697 at unit scale.
    /// Each target depends on the preceding atom's updated position.
    pub(super) fn update_body(&mut self, speed: f64) {
        self.player.waiting += IDLE_RATE * speed;
        if self.player.waiting > TAU {
            self.player.waiting -= TAU;
        }
        let velocity = Offset {
            horizontal: self.player.across,
            vertical: self.player.down,
        };
        let turn = |atom: &mut Atom, horizontal, vertical, gain| {
            atom.turn_bone(
                Offset {
                    horizontal,
                    vertical,
                },
                velocity,
                gain,
                speed,
                self.quality,
            );
        };
        let mut body = self.body();
        let [toe, torso, head, end] = &mut body;
        turn(
            toe,
            self.player.horizontal,
            self.player.vertical + TOE,
            TOE_GAIN + 0.6 * self.player.stability,
        );
        turn(
            torso,
            toe.position.horizontal + self.player.across + js_sin(self.player.waiting),
            self.player.vertical + (TOE - TORSO + NECK + self.player.sit * CROUCH),
            TORSO_GAIN + 0.6 * self.player.stability,
        );
        let lean = torso.position.horizontal + self.player.across * LEAN;
        let shift = if self.player.attacking {
            self.player.side * ATTACK_OFFSET
        } else {
            0.
        };
        turn(
            head,
            lean + shift,
            torso.position.vertical - NECK,
            HEAD_GAIN + 0.8 * self.player.stability,
        );
        turn(
            end,
            lean + (-js_sin(self.player.aim - FRAC_PI_2) * self.player.side * AIM_RADIUS + shift),
            torso.position.vertical
                + (-NECK
                    - LENGTH
                    - js_cos(self.player.aim - FRAC_PI_2) * AIM_RADIUS * self.player.side),
            HEAD_GAIN + 0.8 * self.player.stability,
        );
        for (point, atom) in [Point::Toe, Point::Torso, Point::Head, Point::End]
            .into_iter()
            .zip(body)
        {
            self.atoms.set(point, atom);
        }
    }
}
