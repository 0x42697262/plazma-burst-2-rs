mod tuning;

use crate::time::tuning::{HISTORY, INITIAL, INTERVAL, MAXIMUM, MINIMUM, TOTAL};

/// Whole milliseconds measured since the previous tick.
#[derive(Clone, Copy, Debug)]
pub struct Milliseconds(pub u32);

/// Independent world and player speeds. The fixed-base clock is unclamped.
#[derive(Clone, Copy, Debug)]
pub struct OfflineTime {
    speed: f64,
    world: f64,
    fixed_base: f64,
}

impl Default for OfflineTime {
    /// Port of game/scripts/frame2.js:2439–2441.
    fn default() -> Self {
        Self {
            speed: INITIAL,
            world: INITIAL,
            fixed_base: INITIAL,
        }
    }
}

impl OfflineTime {
    /// Advance once even for a zero elapsed interval.
    /// Port of game/scripts/frame2.js:5549–5551,5614–5626.
    /// Flash counterpart at `flash/pb2_re34_fla/MainTimeline.as:8585–8644`.
    pub fn advance(&mut self, elapsed: Milliseconds) {
        self.advance_scaled(elapsed, false);
    }
    /// Independent world clock from game/scripts/frame2.js:5549–5551.
    #[must_use]
    pub fn world_speed(self) -> f64 {
        self.world
    }
    /// Default campaign ability in game/scripts/frame2.js:5549–5551,5567–5575,5614–5626.
    /// See `flash/pb2_re34_fla/MainTimeline.as:8585–8644`.
    pub(crate) fn advance_scaled(&mut self, elapsed: Milliseconds, shifted: bool) {
        const WORLD_FACTOR: f64 = 0.25;
        const LOCAL_FACTOR: f64 = 0.5;
        let sample = f64::from(elapsed.0) / INTERVAL;
        self.speed = (sample + self.speed * HISTORY) / TOTAL;
        self.world = (sample + self.world * HISTORY) / TOTAL;
        if shifted {
            self.speed *= LOCAL_FACTOR;
            self.world *= WORLD_FACTOR;
        }
        self.speed = self.speed.clamp(MINIMUM, MAXIMUM);
        self.world = self.world.clamp(MINIMUM, MAXIMUM);
        self.fixed_base = (sample + self.fixed_base * HISTORY) / TOTAL;
    }

    /// Shared GSPEED and GSPEED2 for an ordinary offline tick.
    #[must_use]
    pub fn speed(self) -> f64 {
        self.speed
    }

    /// WSPEED retains its own history after the other clocks reach a limit.
    #[must_use]
    pub fn fixed_base(self) -> f64 {
        self.fixed_base
    }
}

#[cfg(all(test, feature = "trace-tests", feature = "player-motion"))]
mod audit;
