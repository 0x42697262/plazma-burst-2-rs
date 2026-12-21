use crate::DrawError;
use core::f64::consts::{PI, TAU};

/// Original bank in game/scripts/sounds.js:272–274.
pub const SWINGS: [&str; 3] = ["sou_blade_swing1", "sou_blade_swing2", "sou_blade_swing3"];
/// Offline cooldown in game/scripts/frame2.js:35502.
const RECHARGE: f64 = 0.65;
/// Audio phase increment in game/scripts/frame2.js:35803.
const RATE: f64 = 0.4;
/// Choice threshold in game/scripts/frame2.js:35815–35836.
const HALF: f64 = 0.5;

#[derive(Debug, Clone, Copy)]
enum Variant {
    First,
    Second,
    Third,
}

/// Empty-hand audio has a separate phase from the animated arms.
#[derive(Debug, Clone, Copy)]
pub struct BladeSounds {
    ready: f64,
    phase: f64,
    next: Variant,
}

impl Default for BladeSounds {
    /// Port of game/scripts/frame2.js:4042,7557,7713.
    fn default() -> Self {
        Self {
            ready: 1.,
            phase: 0.,
            next: Variant::First,
        }
    }
}

impl BladeSounds {
    /// Empty-hand selection at game/scripts/frame2.js:35813–35836 and
    /// `flash/pb2_re34_fla/MainTimeline.as:32010–32044`.
    pub(crate) fn origin(self) -> crate::DrawSite {
        let line = match self.next {
            Variant::First => 35816,
            Variant::Second => 35825,
            Variant::Third => 35833,
        };
        crate::DrawSite::Effect(line, 9)
    }

    #[cfg(test)]
    pub(crate) fn counters(self) -> (f64, f64) {
        (self.ready, self.phase)
    }

    /// Port of game/scripts/frame2.js:35492–35503,35803–35837,35899,35907.
    ///
    /// # Errors
    /// Returns a draw error for missing, unused or out-of-range samples.
    /// A rejected draw leaves the state available for retry.
    pub fn replay(
        &mut self,
        speed: f64,
        held: bool,
        draw: Option<f64>,
    ) -> Result<Option<&'static str>, DrawError> {
        let ready = (self.ready + speed * RECHARGE).min(1.);
        let mut phase = TAU + 1.;
        if held {
            phase = self.phase + RATE * speed;
        }
        if !held || phase <= PI || ready < 1. {
            if draw.is_some() {
                return Err(DrawError::Unused);
            }
            self.phase = phase;
            self.ready = ready;
            return Ok(None);
        }
        let choice = draw.ok_or(DrawError::Missing)?;
        if !(0. ..1.).contains(&choice) {
            return Err(DrawError::Invalid);
        }
        let [first, second, third] = SWINGS;
        let (sound, high, low) = match self.next {
            Variant::First => (first, Variant::Second, Variant::Third),
            Variant::Second => (second, Variant::First, Variant::Third),
            Variant::Third => (third, Variant::First, Variant::Second),
        };
        self.next = low;
        if choice > HALF {
            self.next = high;
        }
        self.ready = 0.;
        self.phase = 0.;
        Ok(Some(sound))
    }
}

#[test]
fn half_selects_the_low_variant() {
    let [first, _, third] = SWINGS;
    let mut sounds = BladeSounds::default();
    let cycle = TAU / RATE;
    assert_eq!(sounds.replay(cycle, true, Some(HALF)), Ok(Some(first)));
    assert_eq!(sounds.replay(cycle, true, Some(HALF)), Ok(Some(third)));
}
