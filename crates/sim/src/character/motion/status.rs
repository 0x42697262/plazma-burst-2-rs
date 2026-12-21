//! Unarmed player counters and undamaged limb health.

/// game/scripts/frame2.js:7713–7717,7769–7772,7783,19746 and
/// `flash/pb2_re34_fla/MainTimeline.as:9870–9876,9895–9908,18263`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Status {
    pub(crate) elapsed: f64,
    pub(crate) pain: Option<f64>,
    pub(crate) landed: bool,
    pub(crate) landing_injury: bool,
    pub(crate) health: f64,
    pub(crate) previous_health: f64,
    pub(crate) regeneration: f64,
    /// Accumulated squeeze from game/scripts/frame2.js:7691,25718–25728.
    pub(crate) pressure: f64,
    pub(crate) unseen: bool,
    pub(crate) pause: f64,
    pub(crate) head: f64,
    pub(crate) legs: f64,
    pub(crate) arms: f64,
}

impl Default for Status {
    fn default() -> Self {
        const HEALTH: f64 = 100.;
        const HEAD_AND_ARMS: f64 = 0.4;
        const LEGS: f64 = 0.5;
        Self {
            elapsed: 0.,
            pain: None,
            landed: false,
            landing_injury: false,
            health: HEALTH,
            previous_health: HEALTH,
            regeneration: 0.,
            pressure: 0.,
            unseen: true,
            pause: 1.,
            head: HEALTH * HEAD_AND_ARMS,
            legs: HEALTH * LEGS,
            arms: HEALTH * HEAD_AND_ARMS,
        }
    }
}

#[cfg(test)]
impl crate::World {
    pub(crate) fn status(&self) -> Status {
        self.player.status
    }
}

impl Status {
    /// Offline arcade player in game/scripts/frame2.js:380,33278–33360 and
    /// `flash/pb2_re34_fla/MainTimeline.as:29696–29757`.
    pub(super) fn regenerate(&mut self, speed: f64) {
        const DELAY: f64 = 180.;
        const START: f64 = 30.;
        const SECOND: f64 = 60.;
        const THIRD: f64 = 90.;
        const MAXIMUM: f64 = 100.;
        if self.health > 0. && self.regeneration * speed < DELAY {
            self.regeneration += 1.;
        }
        let elapsed = self.regeneration * speed;
        if self.health > 0. && self.health < MAXIMUM && elapsed > START {
            let mut gain = 1.;
            if elapsed >= THIRD {
                gain = 4.;
            } else if elapsed >= SECOND {
                gain = 2.;
            }
            self.health = (self.health + gain).min(MAXIMUM);
        }
        self.previous_health = self.health;
    }

    /// Non-firing branch in game/scripts/frame2.js:35906–35910 and
    /// `flash/pb2_re34_fla/MainTimeline.as:32101–32105`.
    pub(super) fn idle(&mut self, speed: f64) {
        const RATE: f64 = 0.4;
        if self.pause > 0. {
            self.pause -= RATE * speed;
        }
    }

    /// Friendly, healthy local player in game/scripts/frame2.js:37005–37011
    /// and `flash/pb2_re34_fla/MainTimeline.as:33104–33110`.
    pub(super) fn recover(&mut self) {
        let minimum = self.health * 0.9 - 30.;
        self.head = self.head.max(minimum);
        self.legs = self.legs.max(minimum);
        self.arms = self.arms.max(minimum);
    }

    /// game/scripts/frame2.js:37485–37487 and `flash/pb2_re34_fla/MainTimeline.as:33508–33510`.
    pub(super) fn reveal(&mut self) {
        if self.unseen {
            self.unseen = false;
        }
    }
}
