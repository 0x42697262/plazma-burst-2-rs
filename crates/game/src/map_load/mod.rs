//! The map loader `LoadMap`, translated in source order.
//!
//! The function is split into private functions, one per contiguous block
//! of the original, each citing its line range; [`load_map`] calls them in
//! order. Globals the simulation reads go to [`State`] and [`World`]
//! where those already hold them, and to [`Level`] otherwise. Objects that
//! exist only on screen become [`MapEvent`]s, with the properties the
//! loader writes on them kept in [`Level`].
pub mod attributes;
pub mod barrel;
pub mod events;
pub mod first_pass;
pub mod grid;
pub mod ledges;
pub mod level;
pub mod prologue;
pub mod vehicle;

use crate::atom::World;
use crate::contact::State;
use crate::map_load::events::MapEvent;
use crate::map_load::level::Level;
use crate::map_xml::XmlError;
use alloc::vec::Vec;

/// Line of the first statement not yet translated: the call
/// `$еАT1ее("L-map 4")` before the second pass over the elements
/// (frame2.js:11659); the empty call and the stop address before it
/// change nothing the loader keeps.
pub const UNTRANSLATED_FROM: u32 = 11659;

/// Why [`load_map`] stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    /// The original throws at this line; its `catch` (frame2.js:14455–14551)
    /// reports the error and returns `false`.
    Thrown(u32),
    /// The reader of the map text failed.
    Xml(XmlError),
    /// The original reaches this line, which is not translated yet.
    Untranslated(u32),
    /// The original writes a value at this line that this crate's types
    /// cannot hold, such as an array element at an index that is not an
    /// integer.
    Unrepresentable(u32),
}

impl From<XmlError> for LoadError {
    fn from(error: XmlError) -> Self {
        match error {
            XmlError::NotAFunction => Self::Thrown(first_pass::ELEMENT_NAME_LINE),
            XmlError::NeverEnds => Self::Xml(error),
        }
    }
}

/// What the loader reads besides [`State`]: the map text, the clock, the
/// player's name and the switches the loader tests that this crate does
/// not otherwise hold.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoadInput {
    /// `root.$НМcрТр`: the map text as received.
    pub map_text: alloc::string::String,
    /// `$1еT1Н`: the player's name (frame2.js:2393).
    pub nickname: alloc::string::String,
    /// `psychoblood_mode`, read by the blood overlays (frame2.js:20538).
    pub psychoblood_mode: f64,
    /// `stage.pb0` exists (frame2.js:20535).
    pub has_blood_overlays: bool,
    /// `$Аlоoe` (frame1.js:476): declared `false` and never assigned, so
    /// the background branch that reads it is a dead candidate.
    pub background_check: bool,
    /// `$p1TоА` (frame2.js:8): a `let` declared `false` and never
    /// assigned, so the regions' NaN tracking is a dead candidate.
    pub nan_tracking: bool,
}

/// Load the map text of [`LoadInput::map_text`]. `date_now` returns
/// `Date.now()` each time the original reads it; random draws come from
/// [`State`]'s queue.
///
/// # Errors
/// [`LoadError::Thrown`] where the original throws inside its `try`, and
/// [`LoadError::Untranslated`] where it reaches code not translated yet.
///
/// # Incomplete
/// Translated: frame2.js:10515–11658, the prologue, the first pass over
/// the elements, the box grid and the hand holders at box and door
/// corners. Not translated, so this
/// returns [`LoadError::Untranslated`] where the original reaches it:
/// - an `image` element (10781–10785), which calls `$НcpОc`
///   (frame2.js:403–691);
/// - a `vehicle` element (11357–11435), which calls the vehicle
///   constructor `$lTHМTM` (frame2.js:15158–15578);
/// - a `bg` element whose material names a custom image (10941–10987),
///   which calls `find_custom_image_object` (frame2.js:692–702);
/// - a `barrel` whose model is not one of the three barrels (11329–11349):
///   the original then writes the barrel's properties on whatever object
///   the global `mc` holds and makes that object a barrel;
/// - a vehicle kind other than the hand holder in `create_vehicle`
///   (frame2.js:15183–15455, 15472–15498);
/// - everything from frame2.js:11659 to 14454, the rest of the `try`;
/// - the `catch` block (14455–14551) and the end (14555–14564).
///
/// The local stop address `$Мe0ТIp` and the calls of the empty function
/// `$еАT1ее` are only read by the untranslated `catch`, which reports the
/// stop address; they are not kept. The `Original:` line below cites the
/// declaration only; each translated block cites its own lines.
///
/// Original: `$ееААT`, game/scripts/frame2.js:10515–10516
/// Flash: `LoadMap`, `flash/pb2_re34_fla/MainTimeline.as:12238`
pub fn load_map(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    prologue::begin(state, level);
    prologue::start(state, level, input, events);
    let elements = prologue::parse(level)?;
    let deadline = prologue::prepare(state, level, input, date_now, events);
    first_pass::first_pass(
        state, world, level, input, &elements, deadline, date_now, events,
    )?;
    grid::size_grid(state, level, deadline, date_now, events)?;
    ledges::place_box_ledges(state, world, level, events)?;
    ledges::place_door_ledges(state, world, level, events)?;
    ledges::fix_grid(state, level);
    Err(LoadError::Untranslated(UNTRANSLATED_FROM))
}
