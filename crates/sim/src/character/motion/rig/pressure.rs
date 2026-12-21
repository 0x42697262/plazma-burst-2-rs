//! Opposing contacts on a living player before crushing damage.
use crate::{World, character::motion::surface::Face, skeleton::Point};

/// Per-atom flags in game/scripts/frame2.js:25559–25561,25669–25679.
/// See `flash/pb2_re34_fla/MainTimeline.as:23411–23423`.
#[derive(Default)]
pub(super) struct Faces {
    horizontal: [bool; 2],
    vertical: [bool; 2],
}

impl Faces {
    /// Opposite surfaces in game/scripts/frame2.js:24835–24854,24893–24924.
    pub(super) fn add(&mut self, face: Option<Face>) {
        match face {
            Some(Face::Left) => self.horizontal[0] = true,
            Some(Face::Right) => self.horizontal[1] = true,
            Some(Face::Top) => self.vertical[0] = true,
            Some(Face::Bottom) => self.vertical[1] = true,
            None => {}
        }
    }
}

impl World {
    /// Living offline player before crushing damage in game/scripts/frame2.js:25669–25682,25716–25728.
    /// First squeeze resets regeneration and requests pain audio at game/scripts/frame2.js:16730–16745,16873–16875,6811–6823.
    /// See `flash/pb2_re34_fla/MainTimeline.as:23411–23469`.
    pub(super) fn pressure(&mut self, faces: &Faces) {
        const LIMIT: f64 = 10.;
        const GAIN: f64 = 4.;
        const RELEASE: f64 = 2.;
        const UNSTEADY: f64 = -0.1;
        if self.player.stability > 0.
            || (faces.horizontal == [false; 2] && faces.vertical == [false; 2])
        {
            return;
        }
        let speed = self.clock.world_speed();
        let status = &mut self.player.status;
        if faces.horizontal == [true; 2] || faces.vertical == [true; 2] {
            self.player.stability = self.player.stability.min(UNSTEADY);
            if status.pressure <= LIMIT {
                if status.pressure == 0. {
                    status.regeneration = 0.;
                    status.pain = Some(status.elapsed);
                    self.impacts.pain_after = Some(self.impacts.requests);
                    if !status.landing_injury {
                        self.first_pressure_impulse();
                    }
                }
                self.player.status.pressure -= pb2_js_number::js_floor(-GAIN * speed);
            }
        } else if status.pressure > 0. {
            status.pressure += pb2_js_number::js_floor(-RELEASE * speed);
        }
    }
}

impl World {
    /// Initial lastshot is the empty string at game/scripts/frame2.js:7616 and game/_strings.js:1.
    /// Loose equality with zero at game/scripts/frame2.js:4797,16877–16887 selects the head response.
    /// See `flash/pb2_re34_fla/MainTimeline.as:16421–16458`.
    fn first_pressure_impulse(&mut self) {
        for (point, across, down) in [
            (Point::End, -4., 0.),
            (Point::Head, -3., 0.),
            (Point::Front, 0., -3.),
            (Point::Back, 0., -2.),
            (Point::First, 3., -2.),
        ] {
            let mut atom = self.atoms.get(point);
            atom.velocity.horizontal += self.player.side * across;
            atom.velocity.vertical += down;
            self.atoms.set(point, atom);
        }
    }
}
