//! The loader's first statements: resets before its `try`, the settings
//! and map text at the start of the `try`, the reader, and the counters
//! and deadline before the first pass.
use crate::contact::State;
use crate::map_load::events::MapEvent;
use crate::map_load::level::Level;
use crate::map_load::stop_address::{self, StopAddress};
use crate::map_load::{LoadError, LoadInput};
use crate::map_xml::unpack::{PACKED_PREFIX, unpack};
use crate::map_xml::{XmlElement, read_xml};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// Slots of `dm_slots_on_spawn` in the multiplayer app.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:10589–10589
const APP_SPAWN_SLOTS: [f64; 9] = [6.0, 1.0, 4.0, 2.0, 3.0, 8.0, 5.0, 9.0, 7.0];

/// Seconds the loader may take in multiplayer, and in single player.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:10695–10695
const DEADLINE_SECONDS: (f64, f64) = (11.0, 15.0);

/// Opening and closing tags the loader wraps the map in.
///
/// Original: `$MTep`, `$TOАТ` in `$ееААT`, game/scripts/frame2.js:10633–10633
const WRAPPER: (&str, &str) = ("<r>", "</r>");

/// `$oITOo` (libs/tools.js:117–126): open the protected arrays. Its
/// reload, taken only when a console runs it (`new Error().stack`
/// holding `at <anonymous>:`), is a dead candidate here.
///
/// Original: `$oITOo`, game/scripts/libs/tools.js:117–126
pub(crate) fn open_protected_arrays(level: &mut Level) {
    if !level.protected_arrays_open {
        level.protected_arrays_open = true;
    }
}

/// Resets before the `try`, with the local `$Мe0ТIp`, the stop address the
/// `catch` reports ([`crate::map_load::stop_address`]); the empty function
/// `$еАT1ее` it declares is [`crate::map_load::stop_address::note`].
///
/// Original: `$ееААT`, game/scripts/frame2.js:10517–10557
pub(crate) fn begin(state: &mut State, level: &mut Level) {
    open_protected_arrays(level);
    level.quicksave_flag = true;
    level.water_clips.clear();
    level.trigger_pair = Vec::from([-1.0, -1.0]);
    level.trigger_flag = true;
    state.fall_impact_height = 1.0;
    state.fall_impact_stability = true;
    state.kinetic_through_walls = false;
    state.kinetic_range = 750.0;
    level.reflect_distance = 30.0;
    state.global_collision = true;
    state.limb_breaking_allowed = true;
    level.trigger_sprites = Vec::new();
    level.overlay_sprite_made = true;
    level.frame_guard = false;
    level.timed_entries = Vec::new();
    level.error_log = Vec::new();
    level.load_count += 1.0;
    level.tnds = 10.0;
    level.stop_address = StopAddress::default();
    level.mxnds1 = 0.0;
    level.mxnds2 = 0.0;
    level.mxnds3 = 0.0;
    level.tnds = 10.0;
}

/// The settings the `try` starts with, the badge timer, and the map text:
/// packed text is unpacked in place. The stop address records the first
/// three characters of the text, whether it is packed, the synonym count
/// of the unpacker (`$реTOр`, libs/xml.js:148, 83 after the page's
/// calls at 180–262) and each step.
///
/// # Errors
/// [`LoadError::Unrepresentable`] at 10609 where the text's third UTF-16
/// unit is the first half of a pair: `slice(0,3)` then ends in a lone
/// surrogate, which a Rust string cannot hold.
///
/// Original: `$ееААT`, game/scripts/frame2.js:10561–10632
pub(crate) fn start(
    state: &mut State,
    level: &mut Level,
    input: &LoadInput,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    state.optimalupd = true;
    level.cur_music_volume = 0.0;
    level.music_colddown = 100.0;
    stop_address::set(&mut level.stop_address, 1.0);
    stop_address::note("L-map 1");
    stop_address::set(&mut level.stop_address, 1001.0);
    level.show_frag_messages = true;
    state.level_variables = crate::level_variables::LevelVariables::default();
    level.dm_slots_on_spawn = Vec::new();
    level.dm_max_guns_on_spawn = 3.0;
    level.user_says_trigger = -1.0;
    level.on_user_connected_trigger = -1.0;
    if state.mp_mode && state.mp_app {
        level.multiplayer_repsawn_timer_speed = 1.5;
    } else {
        level.multiplayer_repsawn_timer_speed = 1.0;
    }
    level.enable_level_logic_errors = false;
    if state.mp_app {
        level.dm_slots_on_spawn = Vec::from(APP_SPAWN_SLOTS);
    }
    events.push(MapEvent::MouseVisible(state.mp_spectator));
    state
        .main_timeline
        .page_timeouts
        .push(crate::main_timeline::PageTimeout {
            call: crate::main_timeline::PageTimeoutCall::AwardLevelBadge,
            delay: crate::badge::LEVEL_BADGE_DELAY,
        });
    level.map_text.clone_from(&input.map_text);
    let head =
        utf16_prefix(&level.map_text, PREFIX_UNITS).ok_or(LoadError::Unrepresentable(10609))?;
    stop_address::append(&mut level.stop_address, &format!("{SEPARATOR}{head}"));
    let is_packed = head == PACKED_PREFIX;
    stop_address::append(&mut level.stop_address, &format!("{SEPARATOR}{is_packed}"));
    if is_packed {
        stop_address::append(&mut level.stop_address, "; eq qp");
        level.map_text = unpack(&level.map_text);
        level.unpack_index = Some(-1.0);
        stop_address::append(&mut level.stop_address, "; unqp ok");
    }
    let synonyms = crate::number_text::number_to_string(synonym_count());
    stop_address::append(&mut level.stop_address, &format!("; qp is {synonyms}"));
    stop_address::append(&mut level.stop_address, "; pass qp eq tst");
    state.firstframe = true;
    stop_address::append(&mut level.stop_address, "; bfr parse");
    Ok(())
}

/// `"; "`, the separator of the stop address's notes (`$АMсpT`).
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:10609–10610
const SEPARATOR: &str = "; ";

/// `slice(0,3)` of the map text.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:10609–10612
const PREFIX_UNITS: usize = 3;

/// `$реTOр`: the synonym pairs the unpacker's table holds, one per call
/// of `$HМ1OТТ` or `$oНоeH1` when the page loads (libs/xml.js:148–262).
fn synonym_count() -> f64 {
    let count = u32::try_from(crate::map_xml::unpack::PAIRS.len()).unwrap_or(u32::MAX);
    f64::from(count)
}

/// The first `units` UTF-16 code units of `text`; `None` where they end
/// inside a surrogate pair.
fn utf16_prefix(text: &str, units: usize) -> Option<String> {
    let mut taken = 0_usize;
    let mut prefix = String::new();
    for letter in text.chars() {
        if taken >= units {
            break;
        }
        taken += letter.len_utf16();
        if taken > units {
            return None;
        }
        prefix.push(letter);
    }
    Some(prefix)
}

/// `new $сАеMО("<r>"+root.$НМcрТр+"</r>")`, then the stop address 1004.
///
/// Original: `$ееААT`, game/scripts/frame2.js:10633–10634
pub(crate) fn parse(level: &mut Level) -> Result<Vec<XmlElement>, LoadError> {
    let wrapped: String = format!("{}{}{}", WRAPPER.0, level.map_text, WRAPPER.1);
    let elements = read_xml(&wrapped)?;
    stop_address::set(&mut level.stop_address, 1004.0);
    Ok(elements)
}

/// The frame `gotoAndStop` sends the screen edges `pb0` up to, not
/// including, `pb<edges>` to, which the caller shows: the loader as
/// [`MapEvent::BloodOverlayFrame`], the level end as one display event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct OverlayFrames {
    /// How many edges, from `pb0`, go to [`OverlayFrames::frame`].
    pub(crate) edges: f64,
    /// The frame.
    pub(crate) frame: f64,
}

/// The screen edges `pb0` to `pb4`: each goes to the blood mode's frame,
/// returned for the caller to show, and a shown one becomes transparent
/// and hidden, in [`State::screen_edges`]; in the soft modes the overlay
/// `pb4` is hidden too. The global `i4` is the loop variable.
/// `has_blood_overlays` is whether `stage.pb0` exists; without it
/// nothing happens and `None` is returned, as for a blood mode the
/// function does not test. `psychoblood_mode` is the blood mode.
///
/// Original: `$HAoТAl`, game/scripts/frame2.js:20532–20566
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn reset_blood_overlays(
    state: &mut State,
    has_blood_overlays: bool,
    psychoblood_mode: f64,
) -> Option<OverlayFrames> {
    if !has_blood_overlays {
        return None;
    }
    let mode = psychoblood_mode;
    if mode == 1.0 || mode == 3.0 {
        let frame = if mode == 3.0 {
            2.0
        } else {
            1.0
        };
        state.i4 = 0.0;
        while state.i4 < 4.0 {
            hide_edge(state, state.i4);
            state.i4 += 1.0;
        }
        if let Some(overlay) = state.screen_edges.edges.get_mut(OVERLAY) {
            overlay.alpha = 0.0;
            overlay.visible = false;
        }
        return Some(OverlayFrames { edges: 4.0, frame });
    } else if mode == 2.0 {
        state.i4 = 0.0;
        while state.i4 < 5.0 {
            hide_edge(state, state.i4);
            state.i4 += 1.0;
        }
        return Some(OverlayFrames {
            edges: 5.0,
            frame: mode,
        });
    }
    None
}

/// The overlay clip `pb4`.
///
/// Original: literal in `$HAoТAl`, game/scripts/frame2.js:20550–20551
const OVERLAY: usize = 4;

/// `if(edge.visible){edge.alpha=0; edge.visible=false;}`.
///
/// Original: `$HAoТAl`, game/scripts/frame2.js:20543–20547
fn hide_edge(state: &mut State, index: f64) {
    let edge = crate::atom::slot(index).and_then(|at| state.screen_edges.edges.get_mut(at));
    if let Some(edge) = edge.filter(|edge| edge.visible) {
        edge.alpha = 0.0;
        edge.visible = false;
    }
}

/// `stage["pb"+i].alpha=0` for the five edges.
///
/// # Errors
/// [`LoadError::Thrown`] without the clips, whose `alpha` the original
/// sets on `undefined`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:10664–10665
fn fade_edges(state: &mut State, input: &LoadInput) -> Result<(), LoadError> {
    if !input.has_blood_overlays {
        return Err(LoadError::Thrown(10665));
    }
    for edge in &mut state.screen_edges.edges {
        edge.alpha = 0.0;
    }
    Ok(())
}

/// The blood overlays, the counters, the background shapes and the
/// deadline; returns the deadline `$TcAТсA`.
///
/// # Errors
/// As `fade_edges`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:10635–10695
pub(crate) fn prepare(
    state: &mut State,
    level: &mut Level,
    input: &LoadInput,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<f64, LoadError> {
    stop_address::set(&mut level.stop_address, 1005.0);
    let frames = reset_blood_overlays(
        state,
        input.has_blood_overlays,
        state.hurt_feedback.psychoblood_mode,
    );
    if let Some(OverlayFrames { edges, frame }) = frames {
        let mut edge = 0.0;
        while edge < edges {
            events.push(MapEvent::BloodOverlayFrame { edge, frame });
            edge += 1.0;
        }
    }
    stop_address::set(&mut level.stop_address, 1006.0);
    fade_edges(state, input)?;
    stop_address::set(&mut level.stop_address, 1007.0);
    state.boxestotal = 0.0;
    state.doorstotal = 0.0;
    state.regionstotal = 0.0;
    state.lampstotal = 0.0;
    state.gunstotal = 0.0;
    state.pushstotal = 0.0;
    level.backgrounds_total = 0.0;
    stop_address::set(&mut level.stop_address, 1008.0);
    events.push(MapEvent::BackgroundShapesMade);
    stop_address::set(&mut level.stop_address, 2.0);
    stop_address::note("L-map 2");
    let started = date_now();
    let seconds = if state.mp_mode {
        DEADLINE_SECONDS.0
    } else {
        DEADLINE_SECONDS.1
    };
    Ok(started + seconds * 1000.0)
}

/// `$р1оOAT`: throw once `Date.now()` passes the deadline, closing the
/// connection first in multiplayer.
///
/// # Errors
/// [`LoadError::Thrown`] at frame2.js:10712.
///
/// Original: `$р1оOAT` in `$ееААT`, game/scripts/frame2.js:10697–10715
pub(crate) fn check_deadline(
    state: &State,
    deadline: f64,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let now = date_now();
    if now > deadline {
        let is_late = true;
        if is_late {
            if state.mp_mode {
                events.push(MapEvent::Disconnect);
            }
            return Err(LoadError::Thrown(DEADLINE_LINE));
        }
    }
    Ok(())
}

/// The `throw` of the deadline check.
///
/// Original: `$р1оOAT` in `$ееААT`, game/scripts/frame2.js:10712–10712
const DEADLINE_LINE: u32 = 10712;
