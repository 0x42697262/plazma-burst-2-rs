use crate::{Horizontal, Milliseconds, Vertical, World, character::movement};
use core::fmt::Write;

/// Selector for the two sound banks used by walking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Armor {
    /// All armor codes other than two.
    Standard,
    /// Original armored field equals two.
    Robotic,
}

/// Sound playback request at the footstep's world location.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Footstep {
    /// Original sound resource identifier.
    pub sound: &'static str,
    /// Coordinates supplied to the positional audio adapter.
    pub position: (f64, f64),
}

/// The only draw in the isolated walk is the footstep selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawError {
    /// No recorded value was available on a sound phase crossing.
    Missing,
    /// A value was provided without a matching request.
    Unused,
    /// The recorded value is outside the generator's half-open range.
    Invalid,
}

/// Port of game/scripts/sounds.js:51–54 and game/scripts/frame2.js:36832–36842.
const STANDARD: [&str; 4] = ["step1", "step2", "step3", "step4"];
/// Port of game/scripts/sounds.js:56–59 and game/scripts/frame2.js:36816–36828.
const ROBOTIC: [&str; 4] = ["robo_step1", "robo_step2", "robo_step3", "robo_step4"];

/// Only the leading digit is consumed by parseInt on an exponential string.
#[derive(Default)]
struct LeadingDigit(Option<u8>);

impl Write for LeadingDigit {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        if self.0.is_none() {
            self.0 = text.bytes().next().and_then(|byte| byte.checked_sub(b'0'));
        }
        Ok(())
    }
}

/// Port of game/scripts/frame2.js:36815–36843.
/// # Quirk
/// For tiny positive numbers parseInt stops at the decimal point or exponent.
/// A leading digit above three consumes the draw without playing a sound.
fn select(draw: f64, armor: Armor) -> Option<&'static str> {
    let bank = match armor {
        Armor::Standard => STANDARD,
        Armor::Robotic => ROBOTIC,
    };
    let scaled = draw * movement::STEP_VARIANTS;
    if scaled > 0. && scaled < movement::EXPONENTIAL {
        let mut digit = LeadingDigit::default();
        write!(digit, "{scaled:e}").ok()?;
        return bank.get(usize::from(digit.0?)).copied();
    }
    let [first, second, third, fourth] = bank;
    if scaled < 1. {
        return Some(first);
    }
    if scaled < movement::THIRD_VARIANT {
        return Some(second);
    }
    if scaled < movement::FOURTH_VARIANT {
        return Some(third);
    }
    Some(fourth)
}

impl World {
    /// Advance a recorded player step and resolve the footstep sound if requested.
    /// Port of game/scripts/frame2.js:36804–36846.
    /// Flash counterpart at `flash/pb2_re34_fla/MainTimeline.as:32904–32948`.
    ///
    /// # Errors
    /// A missing, invalid or unused draw leaves the player and clock unchanged.
    pub fn replay_step(
        &mut self,
        elapsed: Milliseconds,
        horizontal: Horizontal,
        vertical: Vertical,
        armor: Armor,
        draw: Option<f64>,
    ) -> Result<Option<Footstep>, DrawError> {
        let mut next = self.clone();
        let requested = next.advance(elapsed, horizontal, vertical);
        let event = next.sound_event(requested, draw, armor)?;
        *self = next;
        Ok(event)
    }
    /// Offline camera and motion in game/scripts/frame2.js:38330–38334,38641–38645.
    /// `flash/pb2_re34_fla/MainTimeline.as:34218–34222,34544–34545`.
    /// Only the audible footstep requires a local draw.
    ///
    /// # Errors
    /// A missing, invalid or unused sound draw leaves motion unchanged.
    pub fn local_step(
        &mut self,
        elapsed: Milliseconds,
        horizontal: Horizontal,
        vertical: Vertical,
        pointer: crate::Offset,
        draw: Option<f64>,
    ) -> Result<Option<Footstep>, DrawError> {
        let mut next = self.clone();
        let requested = next.advance_pointer(elapsed, horizontal, vertical, pointer);
        let event = next.sound_event(requested, draw, Armor::Standard)?;
        *self = next;
        Ok(event)
    }

    fn sound_event(
        &self,
        requested: bool,
        draw: Option<f64>,
        armor: Armor,
    ) -> Result<Option<Footstep>, DrawError> {
        let event = match (requested, draw) {
            (false, None) => None,
            (false, Some(_)) => return Err(DrawError::Unused),
            (true, None) => return Err(DrawError::Missing),
            (true, Some(value)) => {
                if !(0.0..1.0).contains(&value) {
                    return Err(DrawError::Invalid);
                }
                select(value, armor).map(|sound| Footstep {
                    sound,
                    position: self.position(),
                })
            }
        };
        Ok(event)
    }
}

#[test]
fn selector_at_quarters_and_decimal_notation_cutoff() {
    let [first, second, third, fourth] = STANDARD;
    let cutoff = movement::EXPONENTIAL / movement::STEP_VARIANTS;
    for (draw, expected) in [
        (0., Some(first)),
        (cutoff / 10., Some(second)),
        (cutoff.next_down(), None),
        (cutoff, Some(first)),
        (0.25, Some(second)),
        (0.5, Some(third)),
        (0.75, Some(fourth)),
    ] {
        assert_eq!(select(draw, Armor::Standard), expected);
    }
}
