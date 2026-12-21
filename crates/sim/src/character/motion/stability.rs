//! Offline stability for one dry, unarmed character.
use crate::{Offset, World, character::movement, skeleton::Point};
use core::f64::consts::FRAC_PI_2;
use pb2_js_number::{js_cos, js_sin, js_sqrt};

impl World {
    /// Starting balance and hard horizontal contacts from `game/scripts/frame2.js:23812–23820`
    /// and `flash/pb2_re34_fla/MainTimeline.as:22052–22058`.
    pub(super) fn horizontal_impact(&mut self) {
        const LIMIT: f64 = 14.;
        const LOSS: f64 = 0.2;
        let speed = self.player.across.abs();
        if speed > LIMIT {
            self.player.stability -= speed * LOSS;
        }
    }

    /// Upward and downward contacts from `game/scripts/frame2.js:23934–23947`
    /// and `flash/pb2_re34_fla/MainTimeline.as:22164–22178`.
    pub(super) fn vertical_impact(&mut self, normal: f64) {
        const CEILING: f64 = 12.;
        const LANDING: f64 = 17.;
        const HEAD_LOSS: f64 = 0.2;
        const FOOT_LOSS: f64 = 0.05;
        let speed = self.player.down.abs();
        if normal < 0. {
            if speed > CEILING {
                self.player.stability -= speed * HEAD_LOSS;
            }
        } else if speed > LANDING {
            self.player.stability -= speed * FOOT_LOSS;
            self.landing_damage(speed);
        }
    }

    /// Signed current balance of the local character.
    #[must_use]
    pub fn stability(&self) -> f64 {
        self.player.stability
    }

    /// Toe correction from `game/scripts/frame2.js:36386–36399` and
    /// `flash/pb2_re34_fla/MainTimeline.as:32570–32575`.
    pub(super) fn tuck_unsteady(&mut self) {
        const OFFSET: f64 = 10.;
        let toe = self.atoms.get(Point::Toe).position;
        self.player.sit = 1.;
        let balance = self.player.stability;
        self.player.horizontal = toe.horizontal * (1. - balance) + self.player.horizontal * balance;
        self.player.vertical = (toe.vertical + (movement::SIT_MAX + OFFSET)) * (1. - balance)
            + self.player.vertical * balance;
    }

    /// Uncontrolled pose from `game/scripts/frame2.js:36879–36886`
    /// and `flash/pb2_re34_fla/MainTimeline.as:32985–32989`.
    pub(super) fn follow_ragdoll(&mut self) {
        let toe = self.atoms.get(Point::Toe);
        let [first, second] = self.legs();
        self.player.horizontal = toe.position.horizontal;
        self.player.vertical = (first.position.vertical + second.position.vertical) * 0.5;
        self.player.sit = 1.;
        self.player.across = toe.velocity.horizontal;
        self.player.down = toe.velocity.vertical;
    }

    /// Clip a segment against static boxes. `game/scripts/frame2.js:18745–18838`
    /// and `flash/pb2_re34_fla/MainTimeline.as:33457–33463`.
    fn clear(&self, from: Offset, to: Offset) -> bool {
        const EPSILON: f64 = 0.000_000_1;
        !self.level.walls().iter().any(|wall| {
            let left = from.horizontal.min(to.horizontal).max(wall.left);
            let right = from
                .horizontal
                .max(to.horizontal)
                .min(wall.left + wall.width);
            if left > right {
                return false;
            }
            let delta = to.horizontal - from.horizontal;
            let mut start = from.vertical;
            let mut end = to.vertical;
            if delta.abs() > EPSILON {
                let slope = (end - start) / delta;
                let intercept = start - slope * from.horizontal;
                start = slope * left + intercept;
                end = slope * right + intercept;
            }
            start.min(end) <= wall.top + wall.height && start.max(end) >= wall.top
        })
    }

    /// Head orientation and rest recovery in `game/scripts/frame2.js:37290–37301,37423–37482`
    /// and `flash/pb2_re34_fla/MainTimeline.as:33337–33343,33438–33505`.
    pub(super) fn recover_stability(&mut self, speed: f64, horizontal: crate::Horizontal) {
        if self.player.stability <= 0. && self.player.stability > -1. {
            let angle = self.player.aim + FRAC_PI_2 * self.player.side;
            for (point, sign) in [(Point::Head, -1.), (Point::End, 1.)] {
                let mut atom = self.atoms.get(point);
                atom.velocity.horizontal += sign * js_sin(angle) * speed;
                atom.velocity.vertical += sign * js_cos(angle) * speed;
                self.atoms.set(point, atom);
            }
        }
        if self.limp() {
            self.go_limp(horizontal, speed);
        }
        self.recharge(speed);
        if self.player.stability < 0. {
            if !self.limp() {
                self.rest(speed);
            }
        } else if self.player.stability < 1. {
            self.player.stability += self.player.stability.max(0.1) * 0.1 * speed;
        }
        self.player.stability = self.player.stability.clamp(-0.5, 1.);
    }

    /// Offline X rotation from game/scripts/frame2.js:37374–37413,37431.
    /// See `flash/pb2_re34_fla/MainTimeline.as:33406–33447`.
    fn go_limp(&mut self, horizontal: crate::Horizontal, speed: f64) {
        const LIMIT: f64 = -0.1;
        const ROTATION: f64 = 4.;
        const PUSH: f64 = 2.;
        self.player.stability = self.player.stability.min(LIMIT);
        let direction = match horizontal {
            crate::Horizontal::Left => -1.,
            crate::Horizontal::Right => 1.,
            crate::Horizontal::Neutral => 0.,
        };
        let [toe, torso, _, _] = self.body();
        let angle = pb2_js_number::js_atan2(
            toe.position.horizontal - torso.position.horizontal,
            toe.position.vertical - torso.position.vertical,
        ) + FRAC_PI_2;
        let across = js_sin(angle) * direction / ROTATION;
        let down = js_cos(angle) * direction / ROTATION;
        for (point, sign) in [
            (Point::Head, 1.),
            (Point::End, 1.),
            (Point::Torso, 1.),
            (Point::Toe, -1.),
            (Point::First, -1.),
            (Point::Second, -1.),
        ] {
            let mut atom = self.atoms.get(point);
            let mut force = sign * across;
            if matches!(point, Point::Torso) {
                force += direction / PUSH;
            }
            atom.velocity.horizontal += force * speed;
            atom.velocity.vertical += sign * down * speed;
            self.atoms.set(point, atom);
        }
    }
    /// Clearance rays and grounded impulses in `game/scripts/frame2.js:37423–37469`
    /// and `flash/pb2_re34_fla/MainTimeline.as:33438–33490`.
    fn rest(&mut self, speed: f64) {
        let [toe, torso, _, _] = self.body();
        let [first, second] = self.legs();
        let mut factor = 1.;
        if (first.position.vertical + second.position.vertical) * 0.5
            > torso.position.vertical - 70.
        {
            factor = 2.;
        }
        let velocity = toe.velocity;
        if js_sqrt(
            velocity.horizontal * velocity.horizontal + velocity.vertical * velocity.vertical,
        ) >= 4. * factor
        {
            return;
        }
        self.player.stability += 0.02 * speed;
        let position = toe.position;
        let ray = |across, down| Offset {
            horizontal: position.horizontal + across,
            vertical: position.vertical + down,
        };
        if self.clear(position, ray(0., -20.))
            && (!self.clear(ray(30., 0.), ray(-30., 60.))
                || !self.clear(ray(-30., 0.), ray(60., 60.)))
        {
            self.player.stability += factor * 0.04 * speed;
            self.player.sit = 1.;
        }
        let supported =
            Point::ALL
                .into_iter()
                .zip(self.atoms.radius)
                .take(5)
                .any(|(point, radius)| {
                    let spot = self.atoms.get(point).position;
                    self.obstructed(spot.horizontal, spot.vertical + radius + 5.)
                });
        if supported && self.player.stability.to_bits() != (-0.1_f64).to_bits() {
            for (point, across, down) in [
                (Point::Toe, 0., -0.5),
                (Point::Torso, 0., -0.5),
                (Point::Front, 0., -1.),
                (Point::Back, 0., 1.),
                (Point::Head, 0., -1.),
                (Point::End, 0., -1.),
                (Point::First, -0.3, 0.5),
                (Point::Second, 0.3, 0.5),
            ] {
                let mut atom = self.atoms.get(point);
                atom.velocity.horizontal += across * speed;
                atom.velocity.vertical += down * speed;
                self.atoms.set(point, atom);
            }
        }
    }
}

impl World {
    /// Single offline landing and pain response from `game/scripts/frame2.js:384–386,23958–24006,16730–16745,16875–16905,6811–6823`
    /// and `flash/pb2_re34_fla/MainTimeline.as:22179–22214,16421–16590`.
    fn landing_damage(&mut self, speed: f64) {
        const LIMB_DAMAGE: f64 = 0.1;
        const HEALTH_DAMAGE: f64 = 0.2;
        const LIMB_SCALE: f64 = 0.5;
        let status = &mut self.player.status;
        status.landed = true;
        status.landing_injury = true;
        status.regeneration = 0.;
        status.pain = Some(status.elapsed);
        status.legs -= speed * speed * LIMB_DAMAGE * LIMB_SCALE;
        status.health -= speed * speed * HEALTH_DAMAGE;
        for (point, across, down) in [
            (Point::End, 1., 0.),
            (Point::Head, -1., 0.),
            (Point::Toe, -2., 0.),
            (Point::Front, -1., 1.),
            (Point::Back, -2., 2.),
            (Point::First, 2., 0.),
            (Point::Second, -1., 0.),
        ] {
            let mut atom = self.atoms.get(point);
            atom.velocity.horizontal += self.player.side * across;
            atom.velocity.vertical += down;
            self.atoms.set(point, atom);
        }
    }
}

#[test]
fn slanted_recovery_rays_are_clipped_to_both_wall_edges() -> Result<(), &'static str> {
    use crate::{Equipment, Rectangle, WallGrid};
    const WALL: Rectangle = Rectangle {
        left: 100.,
        top: 0.,
        width: 60.,
        height: 100.,
    };
    let grid = WallGrid::new(WALL, 1).ok_or("grid")?;
    let world = World::new(grid, WALL, (0., -150.), Equipment::EmptyHands).ok_or("spawn")?;
    for (start, end, clear) in [
        (-245., 55., true),
        (60., 360., true),
        (-140., 160., false),
        (-220., 80., false),
    ] {
        let from = Offset {
            horizontal: 50.,
            vertical: start,
        };
        let to = Offset {
            horizontal: 200.,
            vertical: end,
        };
        assert_eq!(world.clear(from, to), clear);
        assert_eq!(world.clear(to, from), clear);
    }
    Ok(())
}

#[test]
fn either_diagonal_supports_recovery_below_the_toe() -> Result<(), &'static str> {
    use crate::{Equipment, Rectangle, WallGrid};
    const BALANCE: f64 = -0.4;
    const REST: f64 = 0.02;
    const SUPPORT: f64 = 0.08;
    for left in [-45., 20.] {
        let wall = Rectangle {
            left,
            top: 0.,
            width: 25.,
            height: 100.,
        };
        let grid = WallGrid::new(wall, 1).ok_or("grid")?;
        let mut world = World::new(grid, wall, (0., -40.), Equipment::EmptyHands).ok_or("spawn")?;
        let mut toe = world.atoms.get(Point::Toe);
        toe.position = Offset {
            horizontal: 0.,
            vertical: -40.,
        };
        world.atoms.set(Point::Toe, toe);
        world.player.stability = BALANCE;
        world.rest(1.);
        assert_eq!(
            world.stability().to_bits(),
            (BALANCE + REST + SUPPORT).to_bits()
        );
        assert_eq!(world.player.sit.to_bits(), 1_f64.to_bits());
    }
    Ok(())
}

#[test]
fn epsilon_ray_keeps_the_full_vertical_interval() -> Result<(), &'static str> {
    use crate::{Equipment, Rectangle, WallGrid};
    const DELTA: f64 = 0.000_000_1;
    const WALL: Rectangle = Rectangle {
        left: DELTA,
        top: 0.,
        width: 100.,
        height: 100.,
    };
    let grid = WallGrid::new(WALL, 1).ok_or("grid")?;
    let world = World::new(grid, WALL, (0., -150.), Equipment::EmptyHands).ok_or("spawn")?;
    assert!(!world.clear(
        Offset {
            horizontal: 0.,
            vertical: 50.
        },
        Offset {
            horizontal: DELTA,
            vertical: 150.
        }
    ));
    Ok(())
}

#[test]
fn supported_rest_skips_impulses_at_negative_one_tenth() -> Result<(), &'static str> {
    use crate::{Equipment, Rectangle, WallGrid};
    const FLOOR: Rectangle = Rectangle {
        left: -100.,
        top: 0.,
        width: 200.,
        height: 100.,
    };
    let grid = WallGrid::new(FLOOR, 1).ok_or("grid")?;
    let mut world = World::new(grid, FLOOR, (0., -40.), Equipment::EmptyHands).ok_or("spawn")?;
    let mut toe = world.atoms.get(Point::Toe);
    toe.position.vertical = -3.;
    world.atoms.set(Point::Toe, toe);
    world.player.stability = -0.225;
    world.rest(1.25);
    assert_eq!(world.stability().to_bits(), (-0.1_f64).to_bits());
    assert_eq!(
        world.atoms.get(Point::Toe).velocity.vertical.to_bits(),
        toe.velocity.vertical.to_bits()
    );
    Ok(())
}
