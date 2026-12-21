use crate::skeleton::Point;
use crate::{Atom, Offset, World};
use pb2_js_number::js_sin;

/// Port of game/scripts/frame2.js:7792–7793,37284–37287.
const WIDTH: f64 = 5.;
/// Port of game/scripts/frame2.js:37284–37287.
const DROP: f64 = 25.;
/// Port of game/scripts/frame2.js:37284–37287.
const SWING: f64 = 2.;
/// Port of game/scripts/frame2.js:37284–37287.
const FREQUENCY: f64 = 0.5;
/// Port of game/scripts/frame2.js:37074–37076,37284–37287 and `flash/pb2_re34_fla/MainTimeline.as:33139–33337`.
const GAIN: f64 = 0.3;

impl World {
    /// Hand atoms in creation order. Armed targets are not yet simulated.
    #[must_use]
    pub fn hands(&self) -> [Atom; 2] {
        [self.atoms.get(Point::Front), self.atoms.get(Point::Back)]
    }

    /// Port of game/scripts/frame2.js:37074–37076,37284–37287 and game/scripts/frame2.js:37088–37092.
    /// See `flash/pb2_re34_fla/MainTimeline.as:33157–33162,33329–33333`.
    pub(super) fn update_hands(&mut self, speed: f64) {
        let [_, torso, _, _] = self.body();
        let velocity = Offset {
            horizontal: self.player.across,
            vertical: self.player.down,
        };
        let swing = WIDTH + self.player.across * SWING * js_sin(self.player.gait * FREQUENCY);
        let mut gain = GAIN;
        if self.player.stability <= 0. {
            gain *= 0.8;
        }
        for (point, sign) in [Point::Front, Point::Back].into_iter().zip([1., -1.]) {
            if self.controls.kinetic && matches!(point, Point::Back) {
                const REACH: f64 = 30.;
                const ANGLE: f64 = 0.2;
                let aim = self.player.aim + self.player.side * ANGLE;
                let target = Offset {
                    horizontal: torso.position.horizontal + js_sin(aim) * REACH,
                    vertical: torso.position.vertical + pb2_js_number::js_cos(aim) * REACH,
                };
                let mut hand = self.atoms.get(point);
                hand.turn_bone(target, velocity, 1., speed, self.quality);
                self.atoms.set(point, hand);
                self.player.status.pause = self.player.status.pause.max(1.);
                continue;
            }
            let target = Offset {
                horizontal: torso.position.horizontal + sign * swing,
                vertical: torso.position.vertical + (DROP + sign * self.player.down),
            };
            let mut hand = self.atoms.get(point);
            hand.turn_bone(target, velocity, gain, speed, self.quality);
            self.atoms.set(point, hand);
        }
    }
}
