//! When the page runs a tick: on each animation frame, once the clock has
//! reached the next tick time, which then moves on by one tick of the
//! chosen frame rate.
use num_traits::ToPrimitive;
use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds in a second.
///
/// Original: literal, game/scripts/main.js:140–142
const SECOND: f64 = 1000.0;

/// Ticks per second for the frame rate settings 1, 2 and others.
///
/// Original: literals, game/scripts/main.js:140–142
const RATES: (f64, f64, f64) = (20.0, 30.0, 60.0);

/// `$e0cо0` (`framerate`): 1 where it is declared.
///
/// Original: declaration, game/scripts/frame2.js:1138
pub(crate) const DECLARED_FRAMERATE: u8 = 1;

/// `Date.now()`: whole milliseconds since 1970.
pub(crate) fn date_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| elapsed.as_millis().to_f64())
        .unwrap_or_default()
}

/// The tick timer of the page.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Schedule {
    /// `$OOeрcc`: the time of the next tick, 0 where it is declared
    /// (main.js:62).
    next: f64,
    /// `$e0cо0`: the frame rate setting, 1 for 20, 2 for 30, else 60
    /// ticks per second; the options screen sets 1, 2 or 3
    /// (frame18.js:642–644).
    pub(crate) framerate: u8,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            next: 0.0,
            framerate: DECLARED_FRAMERATE,
        }
    }
}

impl Schedule {
    /// Whether the animation frame at `time` runs a tick; when it does,
    /// the next tick time moves past `time` by whole ticks, and not from
    /// more than a second back.
    ///
    /// Original: block in `$T0MМAT`, game/scripts/main.js:91
    /// Original: block in `$T0MМAT`, game/scripts/main.js:139–149
    pub(crate) fn poll(&mut self, time: f64) -> bool {
        if time < self.next {
            return false;
        }
        let (slow, middle, fast) = RATES;
        let rate = match self.framerate {
            1 => slow,
            2 => middle,
            _ => fast,
        };
        let delay = SECOND / rate;
        if self.next < time - SECOND {
            self.next = time - SECOND;
        }
        while self.next <= time {
            self.next += delay;
        }
        true
    }
}
