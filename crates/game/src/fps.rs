//! `get_fps`: the tick speeds from the time between two frames.
//!
//! The game moves by `gspeed` and `gspeed2`, the time since the last frame
//! in ticks of the match's frame rate `mp_fps`, smoothed over four frames
//! and capped; `WSPEED` is the same in ticks of 1/30 s. The time shift
//! slows them, and a lagging multiplayer match nearly stops `gspeed2`.
use crate::contact::State;
use crate::physics::get_lite_phys;

/// Milliseconds in a second.
///
/// Original: literal in `$HI1OH`, game/scripts/frame2.js:5549–5551
const MILLISECONDS: f64 = 1000.0;

/// The frame rate `WSPEED` counts ticks of.
///
/// Original: literal in `$HI1OH`, game/scripts/frame2.js:5551–5551
const WSPEED_RATE: f64 = 30.0;

/// Weight of the old speed against the new one, and their sum.
///
/// Original: literals in `$HI1OH`, game/scripts/frame2.js:5549–5551
const SMOOTHING: (f64, f64) = (3.0, 4.0);

/// `gspeed` and `gspeed2` factors of the time shift with
/// `CAMPAIGN_ABILITY` 1, and otherwise.
///
/// Original: literals in `$HI1OH`, game/scripts/frame2.js:5572–5579
const TIMESHIFT_FACTORS: ((f64, f64), (f64, f64)) = ((0.25, 0.5), (0.5, 1.0));

/// The `CAMPAIGN_ABILITY` whose time shift is the stronger one.
///
/// Original: literal in `$HI1OH`, game/scripts/frame2.js:5569–5569
const STRONG_TIMESHIFT: f64 = 1.0;

/// Caps of `gspeed` and `gspeed2` in multiplayer or with an unlimited
/// frame rate, and otherwise.
///
/// Original: literals in `$HI1OH`, game/scripts/frame2.js:5589–5618
const SPEED_CAPS: ((f64, f64), (f64, f64)) = ((4.0, 2.0), (2.0, 2.0));

/// Least `gspeed` and `gspeed2`.
///
/// Original: literal in `$HI1OH`, game/scripts/frame2.js:5622–5626
const LEAST_SPEED: f64 = 0.01;

/// Factor of `gspeed2` while a multiplayer match lags.
///
/// Original: literal in `$HI1OH`, game/scripts/frame2.js:5631–5631
const LAG_FACTOR: f64 = 0.0001;

/// The globals of `get_fps` besides the time stamps and the speeds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameRate {
    /// Milliseconds between the last two frames, `fps_delta` (`$HсOМe`):
    /// 0 where it is declared (frame2.js:4157).
    pub fps_delta: f64,
    /// The match's frame rate, `mp_fps` (`$MАTOc`): 30 where it is
    /// declared (frame2.js:2452), set by triggers and the match.
    pub mp_fps: f64,
    /// `sp_unlimit_framerate` (`$c0pAе`): `false` where it is declared
    /// (frame2.js:1133).
    pub sp_unlimit_framerate: bool,
    /// `CAMPAIGN_ABILITY`: 1 where it is declared (frame2.js:1141).
    pub campaign_ability: f64,
    /// The multiplayer match lags, `INLAG` (`$HАHcр`): `false` where it
    /// is declared (frame2.js:2381), set by the lag display (38362–38383).
    pub inlag: bool,
}

impl Default for FrameRate {
    fn default() -> Self {
        Self {
            fps_delta: 0.0,
            mp_fps: WSPEED_RATE,
            sp_unlimit_framerate: false,
            campaign_ability: STRONG_TIMESHIFT,
            inlag: false,
        }
    }
}

/// Take the time stamp `getTimer()` from `clock` and update the tick
/// speeds. `None` where a speed is NaN and the original throws.
///
/// Original: `$HI1OH`, game/scripts/frame2.js:5535–5637
/// Flash: `GetFPS`
#[expect(
    clippy::if_same_then_else,
    reason = "Keep both equal branches of the original's lite physics test"
)]
pub fn get_fps(state: &mut State, clock: &mut impl FnMut() -> f64) -> Option<()> {
    let (old_weight, total_weight) = SMOOTHING;
    state.fps_last = state.fps_now;
    state.fps_now = clock();
    state.frame_rate.fps_delta = state.fps_now - state.fps_last;
    let rate = &state.frame_rate;
    state.gspeed =
        (rate.fps_delta / (MILLISECONDS / rate.mp_fps) + state.gspeed * old_weight) / total_weight;
    state.gspeed2 =
        (rate.fps_delta / (MILLISECONDS / rate.mp_fps) + state.gspeed2 * old_weight) / total_weight;
    state.wspeed =
        (rate.fps_delta / (MILLISECONDS / WSPEED_RATE) + state.wspeed * old_weight) / total_weight;
    if state.gspeed.is_nan() {
        return None;
    }
    if state.gspeed2.is_nan() {
        return None;
    }
    if state.wspeed.is_nan() {
        return None;
    }
    if state.timeshift > 0.0 && state.allow_timeshift {
        let (strong, weak) = TIMESHIFT_FACTORS;
        if state.frame_rate.campaign_ability == STRONG_TIMESHIFT {
            state.gspeed *= strong.0;
            state.gspeed2 *= strong.1;
        } else {
            state.gspeed *= weak.0;
            state.gspeed2 *= weak.1;
        }
    }
    let (fast, slow) = SPEED_CAPS;
    if state.mp_mode || state.frame_rate.sp_unlimit_framerate {
        if get_lite_phys(state.lite_phys) {
            if state.gspeed > fast.0 {
                state.gspeed = fast.0;
            }
            if state.gspeed2 > fast.1 {
                state.gspeed2 = fast.1;
            }
        } else {
            if state.gspeed > fast.0 {
                state.gspeed = fast.0;
            }
            if state.gspeed2 > fast.1 {
                state.gspeed2 = fast.1;
            }
        }
    } else {
        if state.gspeed > slow.0 {
            state.gspeed = slow.0;
        }
        if state.gspeed2 > slow.1 {
            state.gspeed2 = slow.1;
        }
    }
    if state.gspeed < LEAST_SPEED {
        state.gspeed = LEAST_SPEED;
    }
    if state.gspeed2 < LEAST_SPEED {
        state.gspeed2 = LEAST_SPEED;
    }
    if state.frame_rate.inlag && state.mp_mode {
        state.gspeed2 *= LAG_FACTOR;
    }
    Some(())
}
