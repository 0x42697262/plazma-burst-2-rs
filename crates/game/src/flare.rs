//! The lens flares of the game loop (frame2.js:41202–41264) and the steps
//! after them (41266–41274). A flare is a clip `load_map` puts at each lamp
//! with a flare (12887–12902); on screen it fades in to its power and its
//! five ghosts `f2`–`f6` line up with the screen's center, off screen it
//! fades out and hides. Only the display reads the flares, but the loop
//! leaves the frame's `i` at `flarestotal` and the global `mc` at the last
//! flare.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::frame::FrameLocals;
use crate::interpolation::record_atom_interpolation;
use crate::map_load::level::ClipRef;

/// Ghosts of a flare, `f2` to `f6`.
pub const GHOSTS: usize = 5;

/// How far each ghost lies along the line from the flare to the screen's
/// center, `f2` to `f6`.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41227–41240
const GHOST_REACH: [f64; GHOSTS] = [0.4, 0.8, 1.4, 1.8, 1.5];

/// Opacity under which a fading flare hides.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41218–41218
const HIDDEN_BELOW: f64 = 0.05;

/// The opacity a flare keeps of its last one each tick: halves.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41211, 41217
const FADE_DIVISOR: f64 = 2.0;

/// A ghost clip of a flare, `f2` to `f6`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlareGhost {
    /// Horizontal position relative to the flare, the property `x`.
    pub position_horizontal: f64,
    /// Vertical position relative to the flare, the property `y`.
    pub position_vertical: f64,
    /// The property `visible`.
    pub visible: bool,
}

impl Default for FlareGhost {
    fn default() -> Self {
        Self {
            position_horizontal: 0.0,
            position_vertical: 0.0,
            visible: true,
        }
    }
}

/// A `lens_flare` clip, an element of `flare` (`$Alcсe`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flare {
    /// Horizontal position, the property `x`.
    pub position_horizontal: f64,
    /// Vertical position, the property `y`.
    pub position_vertical: f64,
    /// The property `alpha`.
    pub alpha: f64,
    /// The property `visible`.
    pub visible: bool,
    /// The ghosts `f2` to `f6`.
    pub ghosts: [FlareGhost; GHOSTS],
}

impl Default for Flare {
    fn default() -> Self {
        Self {
            position_horizontal: 0.0,
            position_vertical: 0.0,
            alpha: 1.0,
            visible: true,
            ghosts: [FlareGhost::default(); GHOSTS],
        }
    }
}

/// The flares of the level.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Flares {
    /// `flarestotal` (`$IАccH`).
    pub flarestotal: f64,
    /// `flare` (`$Alcсe`).
    pub flare: alloc::vec::Vec<Flare>,
    /// `flare_power` (`$рHoеH`): the opacity each flare fades in to.
    pub flare_power: alloc::vec::Vec<f64>,
}

/// Fade each flare in or out and line its ghosts up; the loop variable
/// is the frame's local `i`, the flare the global `mc`. `frame_time` is
/// the frame's time stamp `$оIeHeТ`, given to the ghosts' interpolation
/// ([`Event::FlareInterpolation`]). `None` where a flare is missing and
/// the original throws.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41202–41264
#[expect(clippy::collapsible_else_if, reason = "Keep the original nested tests")]
pub fn update_flares(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    frame_time: f64,
) -> Option<()> {
    let mut index = 0.0;
    locals.loop_index = Some(index);
    while index < world.flares.flarestotal {
        let flare_slot = slot(index)?;
        state.mc = ClipRef::Flare(flare_slot);
        let power = world
            .flares
            .flare_power
            .get(flare_slot)
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        let flare = world.flares.flare.get_mut(flare_slot)?;
        if is_on_screen(state, flare) {
            flare.alpha = (flare.alpha + power) / FADE_DIVISOR;
            if !flare.visible {
                flare.visible = true;
            }
        } else {
            flare.alpha /= FADE_DIVISOR;
            if flare.visible && flare.alpha < HIDDEN_BELOW {
                flare.visible = false;
            }
        }
        if flare.visible {
            if state.hq || state.super_computer {
                let to_center = (
                    -state.game_horizontal + state.hscreen_x - flare.position_horizontal,
                    -state.game_vertical + state.hscreen_y - flare.position_vertical,
                );
                for (ghost, reach) in flare.ghosts.iter_mut().zip(GHOST_REACH) {
                    let (horizontal, vertical) = to_center;
                    ghost.position_horizontal = horizontal * reach;
                    ghost.position_vertical = vertical * reach;
                }
                events.push(Event::FlareInterpolation(index, frame_time));
            } else {
                if flare.ghosts.first()?.visible {
                    for ghost in &mut flare.ghosts {
                        ghost.visible = false;
                    }
                }
            }
        }
        index += 1.0;
        locals.loop_index = Some(index);
    }
    Some(())
}

/// `mc` within the screen: `x` and `y` strictly inside the view in world
/// units.
///
/// Original: condition in `$cHIIH`, game/scripts/frame2.js:41206–41209
fn is_on_screen(state: &State, flare: &Flare) -> bool {
    let scale = state.game_scale;
    flare.position_horizontal > -state.game_horizontal / scale
        && flare.position_horizontal < (-state.game_horizontal + state.screen_x) / scale
        && flare.position_vertical > -state.game_vertical / scale
        && flare.position_vertical < (-state.game_vertical + state.screen_y) / scale
}

/// The clips triggers asked to interpolate
/// ([`State::interpolated_decors`], filled at actions.js:3941) take the
/// frame's time stamp, a display step
/// ([`Event::InterpolateTriggerClips`]), and the set is emptied; then the
/// atoms' interpolation samples are recorded, and the fading clip copies
/// of `$0oоАlc` (17036–17052) fade by `gspeed`, a display step
/// ([`Event::FadeClipCopies`]).
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41266–41274
pub fn record_interpolation(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    frame_time: f64,
) -> Option<()> {
    events.push(Event::InterpolateTriggerClips(frame_time));
    state.interpolated_decors.clear();
    record_atom_interpolation(state, world, frame_time)?;
    events.push(Event::FadeClipCopies(state.gspeed));
    Some(())
}
