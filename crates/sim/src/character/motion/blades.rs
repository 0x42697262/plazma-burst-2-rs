use crate::skeleton::Point;
use crate::{Equipment, Offset, World};
use core::f64::consts::{FRAC_PI_2, PI, TAU};
use pb2_js_number::{js_cos, js_sin};

/// Port of game/scripts/frame2.js:35756.
const THRUST: f64 = 0.33;
/// Port of game/scripts/frame2.js:35761.
const COST: f64 = 0.45;
/// Port of game/scripts/frame2.js:35764.
const DOUBLE: f64 = 2.;
/// Port of game/scripts/frame2.js:35802.
const RATE: f64 = 0.4;
/// Port of game/scripts/frame2.js:37420.
const RECOVERY: f64 = 0.4;
/// Port of game/scripts/frame2.js:37261.
const GAIN: f64 = 0.6;
/// Port of game/scripts/frame2.js:37271–37272.
const LENGTH: f64 = 25.;
/// Port of game/scripts/frame2.js:37271–37272.
const SWING: f64 = 20.;
/// Port of game/scripts/frame2.js:37275–37278.
const MAXIMUM: f64 = 30.;
/// Port of game/scripts/frame2.js:37279–37280.
const SEPARATION: f64 = 0.1;
/// Port of game/scripts/frame2.js:37279–37280.
const ARC: f64 = 0.3;

impl World {
    /// Set the empty-hand attack flag for the next movement samples.
    /// The primary button on the active canvas sets and releases the firing flag.
    /// See game/scripts/frame2.js:27839–27860,28108–28112.
    /// Port of game/scripts/frame2.js:33884–33900,35510–35512.
    pub fn attack(&mut self, held: bool) {
        self.player.attacking = held && self.player.equipment == Equipment::EmptyHands;
    }

    /// Weapon pause gate in game/scripts/frame2.js:35510,35803,35906–35910.
    /// See `flash/pb2_re34_fla/MainTimeline.as:32010–32044,32101–32105`.
    pub(super) fn swinging(&self) -> bool {
        self.player.attacking && self.player.status.pause <= 0.
    }

    /// Local sound draw for game/scripts/frame2.js:35803–35837.
    ///
    /// # Errors
    /// A missing or invalid draw leaves the audio phase unchanged.
    pub fn swing_sound(
        &mut self,
        draw: Option<f64>,
    ) -> Result<Option<&'static str>, crate::DrawError> {
        self.swings
            .replay(self.time().speed(), self.swinging(), draw)
    }

    /// Ground charge and current arm cycle from game/scripts/frame2.js:7539,7712.
    #[must_use]
    pub fn blades(&self) -> (f64, f64) {
        (self.player.charge, self.player.swing)
    }

    /// Port of game/scripts/frame2.js:389–391,35510,35737–35807,35906.
    /// The thrust uses the previous aim and the torso velocity after constraints.
    /// Direct impulses on individual points have zero gain in both modes.
    pub(super) fn blade_motion(&mut self, speed: f64) {
        if !self.swinging() {
            self.player.swing += FRAC_PI_2;
            self.player.status.idle(speed);
            return;
        }
        let [_, torso, _, _] = self.body();
        if !self.player.stand && torso.velocity.vertical < 0. && self.player.charge > 0. {
            let angle = self.player.aim + PI;
            let strength = THRUST * self.player.charge;
            self.player.charge = (self.player.charge - COST * speed * strength).max(0.);
            let impulse = strength * DOUBLE;
            self.player.across -= js_sin(angle) * impulse * speed;
            self.player.down -= js_cos(angle) * impulse * speed;
        }
        self.player.swing += RATE * speed;
        if self.player.swing > TAU {
            self.player.swing -= TAU;
        }
    }

    /// Port of game/scripts/frame2.js:37418–37421 and `flash/pb2_re34_fla/MainTimeline.as:33433–33438`.
    pub(super) fn recharge(&mut self, speed: f64) {
        if self.player.stand {
            self.player.charge = (self.player.charge + RECOVERY * speed).min(self.player.stability);
        }
    }

    /// Port of game/scripts/frame2.js:37259–37281 with blades visible.
    /// The second hand uses cosine for the horizontal arc and sine for vertical.
    pub(super) fn strike_pose(&mut self, speed: f64) {
        let [_, torso, _, _] = self.body();
        let sine = js_sin(self.player.swing);
        let near = (LENGTH + sine * SWING).min(MAXIMUM);
        let far = (LENGTH - sine * SWING).min(MAXIMUM);
        let front = self.player.aim - SEPARATION + sine * ARC;
        let back = self.player.aim + SEPARATION;
        let velocity = Offset {
            horizontal: self.player.across,
            vertical: self.player.down,
        };
        let targets = [
            Offset {
                horizontal: torso.position.horizontal + js_sin(front) * near,
                vertical: torso.position.vertical + js_cos(front) * near,
            },
            Offset {
                horizontal: torso.position.horizontal
                    + js_sin(back + js_cos(self.player.swing) * ARC) * far,
                vertical: torso.position.vertical + js_cos(back + sine * ARC) * far,
            },
        ];
        for (point, target) in [Point::Front, Point::Back].into_iter().zip(targets) {
            let mut hand = self.atoms.get(point);
            hand.turn_bone(target, velocity, GAIN, speed, self.quality);
            self.atoms.set(point, hand);
        }
    }
}
