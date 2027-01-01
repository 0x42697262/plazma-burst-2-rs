//! The region switch clips (`switchh`, `switchh_red`, `switchh_blue`)
//! inserted at the bottom of `game` for regions whose `use_on` is 1, 9
//! or 10.
//!
//! Each switch shows a frame of `Symbol 40`, `Symbol 40 red` or
//! `Symbol 40 blue`, cycling frames 1 to 30 while enabled (`switch_state`
//! 1) and advancing from 31 to 40 when disabled, behind an occlusion test.
use crate::desktop::game::display::decors::effects::PartOf;
use crate::desktop::game::display::{Clip, bounds};
use pb2_game::contact::State;
use pb2_game::page::Game;
use std::collections::BTreeMap;

/// The sprite sheet parts region switch clips draw.
pub(crate) const SWITCH_PARTS: [&str; 3] = ["Symbol 40", "Symbol 40 red", "Symbol 40 blue"];

/// Occlusion key offset for switch clips, disjoint from decorations and
/// falkok ships.
pub(crate) const SWITCH_KEY_OFFSET: usize = usize::MAX / 4;

/// `use_on` values for plain, red and blue switches.
const SWITCH_KINDS: (f64, f64, f64) = (1.0, 9.0, 10.0);

/// Loop end frame for enabled switches, start and end frames for
/// disabled switches.
const SWITCH_FRAMES: (f64, f64, f64) = (30.0, 31.0, 40.0);

/// Sprite sheet part name for a switch's `use_on`.
#[expect(clippy::float_cmp, reason = "The page compares with `==`")]
fn part_name(use_on: f64) -> Option<&'static str> {
    let (plain, red, blue) = SWITCH_KINDS;
    if use_on == plain {
        return Some("Symbol 40");
    }
    if use_on == red {
        return Some("Symbol 40 red");
    }
    if use_on == blue {
        return Some("Symbol 40 blue");
    }
    None
}

/// Per-switch animation state.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SwitchState {
    /// Accumulated animation timer, `float_frame`.
    float_frame: f64,
    /// Active state: 1 loops frames 1..=30, anything else plays 31..=40.
    mode: f64,
    /// Current shown frame (1 to 40).
    current_frame: f64,
}

impl Default for SwitchState {
    fn default() -> Self {
        Self {
            float_frame: 0.0,
            mode: 1.0,
            current_frame: 1.0,
        }
    }
}

/// All region switches' animation state.
#[derive(Debug, Default)]
pub(crate) struct SwitchLooks {
    /// State by region index.
    switches: BTreeMap<usize, SwitchState>,
}

impl SwitchLooks {
    /// Register a new switch clip for region `slot`.
    pub(crate) fn insert(&mut self, slot: usize) {
        self.switches.insert(slot, SwitchState::default());
    }

    /// Reset a switch to `state` (`RegionButton`).
    #[expect(clippy::float_cmp, reason = "The page compares with `===`")]
    pub(crate) fn set_state(&mut self, slot: usize, state: f64) {
        let (_, disabled_start, _) = SWITCH_FRAMES;
        let frame = if state == 1.0 {
            1.0
        } else {
            disabled_start
        };
        self.switches.insert(
            slot,
            SwitchState {
                float_frame: 0.0,
                mode: state,
                current_frame: frame,
            },
        );
    }

    /// Advance switch `slot` by `gspeed` (`AnimateRegionButton`), updating
    /// its frame only while `is_on_screen` (`last_occlusion_result`).
    /// Returns whether `current_frame` changed.
    #[expect(clippy::float_cmp, reason = "The page compares with `===` and `!==`")]
    pub(crate) fn animate(&mut self, slot: usize, gspeed: f64, is_on_screen: bool) -> bool {
        let entry = self.switches.entry(slot).or_default();
        entry.float_frame += gspeed;
        if entry.float_frame > 1.0 {
            entry.float_frame -= 1.0;
            let (loop_end, _, disabled_end) = SWITCH_FRAMES;
            let mut next = entry.current_frame + 1.0;
            if entry.mode == 1.0 {
                if next > loop_end {
                    next = 1.0;
                }
            } else if next > disabled_end {
                return false;
            }
            if is_on_screen && entry.current_frame != next {
                entry.current_frame = next.clamp(1.0, disabled_end);
                return true;
            }
        }
        false
    }

    /// Build the display [`Clip`] for region `slot`'s switch, with its
    /// occlusion test result.
    pub(crate) fn clip(
        &self,
        game: &Game,
        slot: usize,
        part_of: &PartOf<'_>,
        kept_radius: Option<f64>,
    ) -> Option<(Clip, f64)> {
        let switch = game.level.regions.get(slot)?.switch.as_ref()?;
        let part = part_of(part_name(switch.use_on)?)?;
        let frame = self
            .switches
            .get(&slot)
            .map_or(1.0, |found| found.current_frame);
        let graphics = part.frame_graphics(frame, 1.0);
        let radius = kept_radius.unwrap_or_else(|| {
            let (left, top, right, bottom) = bounds(graphics.as_deref().unwrap_or_default());
            let corners = [
                (left * left + top * top).sqrt(),
                (right * right + top * top).sqrt(),
                (right * right + bottom * bottom).sqrt(),
                (left * left + bottom * bottom).sqrt(),
            ];
            corners
                .into_iter()
                .fold(0.0_f64, crate::desktop::game::display::decors::js_max)
        });
        let is_on_screen = is_visible_on_screen(
            &game.state,
            (switch.position_horizontal, switch.position_vertical),
            radius,
        );
        let clip = Clip {
            horizontal: switch.position_horizontal,
            vertical: switch.position_vertical,
            graphics,
            occlusion: Some((SWITCH_KEY_OFFSET + slot, is_on_screen)),
            ..Clip::default()
        };
        Some((clip, radius))
    }
}

/// Occlusion check for an unscaled, unrotated switch clip.
fn is_visible_on_screen(state: &State, (horizontal, vertical): (f64, f64), radius: f64) -> bool {
    horizontal > state.screen_min_x - radius
        && horizontal < state.screen_max_x + radius
        && vertical > state.screen_min_y - radius
        && vertical < state.screen_max_y + radius
}
