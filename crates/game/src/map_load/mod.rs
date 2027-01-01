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
pub mod box_edges;
pub mod char_props;
pub mod character;
pub mod create_player;
pub mod decor;
pub mod events;
pub mod finish;
pub mod first_pass;
pub mod grid;
pub mod gun;
pub mod gun_class;
pub mod gun_onmade;
pub mod gun_onmade_alien;
pub mod gun_onmade_darkstar;
pub mod gun_onmade_fanart;
pub mod gun_onmade_heavy;
pub mod gun_onmade_lazyrain;
pub mod gun_onmade_moonhawk_roxxar;
pub mod gun_onmade_phsc_ditzy;
pub mod gun_onmade_rifle;
pub mod gun_onmade_vehicle;
pub mod info;
pub mod lamp;
pub mod ledges;
pub mod level;
pub mod light_sprites;
pub mod lighting;
pub mod lightmap;
pub mod lights_setup;
pub mod prologue;
pub mod second_pass;
pub mod snow;
pub mod song;
pub mod stop_address;
pub mod surfaces;
pub mod third_pass;
pub mod top_edges;
pub mod uid;
pub mod vehicle;
pub mod voices;

use crate::atom::World;
use crate::contact::State;
use crate::map_load::events::MapEvent;
use crate::map_load::level::Level;
use crate::map_xml::XmlError;
use crate::site::Site;
use alloc::vec::Vec;

/// A statement of `LoadMap`'s `try` block at which [`load_map_to`]
/// returns: the places where the observer samples the original
/// (tools/oracle/load-map.ts).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checkpoint {
    /// The call before the second pass over the elements.
    SecondPass,
    /// The call after the second pass.
    AfterSecondPass,
    /// The first local of the third pass.
    ThirdPass,
    /// The loop that puts characters in vehicles.
    Vehicles,
    /// The call before the decorations' lamps.
    Decorations,
    /// The call before the light map's step.
    Lamps,
    /// The call before the box edges.
    BoxEdges,
    /// The call after the box edges.
    AfterBoxEdges,
    /// The call before the light block.
    Light,
    /// The first statement after the light block and the snow
    /// shape.
    AfterLight,
    /// The end of the loader: its `return true`. The `return false` of
    /// the `catch` is [`load_map`]'s, after [`load_map_to`] returns
    /// [`LoadError::Thrown`].
    Return,
}

/// Why [`load_map`] stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    /// The original throws at this place; its `catch` reports the error
    /// and returns `false`.
    Thrown(Site),
    /// The reader of the map text failed.
    Xml(XmlError),
    /// The original reaches this place, which is not translated yet.
    Untranslated(Site),
    /// A trigger that runs at the start reached an action the trigger
    /// runner does not translate: the action's case label and its place
    /// in the original.
    Trigger(Option<u32>, Site),
    /// The original writes a value at this place that this crate's types
    /// cannot hold, such as an array element at an index that is not an
    /// integer.
    Unrepresentable(Site),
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
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent globals and switches of the original"
)]
pub struct LoadInput {
    /// `root.packed_text`: the map text as received.
    pub map_text: alloc::string::String,
    /// `nickname`: the player's name.
    pub nickname: alloc::string::String,
    /// `stage.pb0` exists.
    pub has_blood_overlays: bool,
    /// `background_check`: declared `false` and never assigned, so the
    /// background branch that reads it is a dead candidate.
    pub background_check: bool,
    /// `debug_checks`: a `let` declared `false` and never assigned,
    /// so the regions' NaN tracking is a dead candidate.
    pub nan_tracking: bool,
    /// `skin_model`: the player's chosen characters, read by the
    /// `player` element and `update_char_props`.
    pub skin_model: Vec<crate::map_load::character::CharacterValue>,
    /// `armorA`, loaded from the save.
    pub armor_a: f64,
    /// `armorB`.
    pub armor_b: f64,
    /// `cur_loading`: the name of the level being loaded.
    pub cur_loading: alloc::string::String,
    /// The count of failed download attempts for the map being loaded.
    pub map_load_tries: f64,
    /// `match_settings`: the match settings, comma-separated
    /// `key=value` entries the server sends, read by the `gun` element
    /// in a server's match.
    pub match_settings: alloc::string::String,
    /// `inventoryA`: the first hero's guns, read by an `inf` element's
    /// `hero1_guns`.
    pub inventory_a: Vec<crate::map_load::info::InventoryItem>,
    /// `inventoryB`: the second hero's guns.
    pub inventory_b: Vec<crate::map_load::info::InventoryItem>,
    /// `IM_A_CHEATER`, set by the cheats; read at 14377.
    pub im_a_cheater: bool,
    /// `MP_login_name`, set by the lobby; read at 14351.
    pub login_name: alloc::string::String,
    /// `multiplayer.queued_messages.length`: the network messages
    /// queued while the map loads, handled at 14365–14366.
    pub queued_messages: usize,
    /// `multiplayer.pending_connection||multiplayer.connection` is an
    /// object: the connection the loader tells that it is ready.
    pub has_connection: bool,
    /// `multiplayer.match_details.force_player_health`; `None` where
    /// `multiplayer.match_details` is falsy.
    pub force_player_health: Option<crate::script_value::ScriptValue>,
}

/// Load the map text of [`LoadInput::map_text`]. `date_now` returns
/// `Date.now()` (and `getTimer()`, the same clock) each time the original
/// reads it; random draws come from [`State`]'s queue. Returns whether
/// the map loaded, as the original's `return true` and `return false`.
///
/// # Errors
/// [`LoadError::Untranslated`] where the original reaches code not
/// translated yet, [`LoadError::Unrepresentable`] where it writes a value
/// this crate cannot hold, and [`LoadError::Xml`] where the reader fails.
///
/// # Incomplete
/// Translated: `load_map`, every block of the `try`, the `catch`
/// and the end. Not translated, so this returns
/// [`LoadError::Untranslated`] where the original reaches it:
/// - a `barrel` or `vehicle` whose model matches no class: the
///   original then writes the element's properties on whatever object
///   the global `mc` holds, so one object would sit in two of this
///   crate's lists;
/// - a trigger that runs at the start and reaches an action
///   [`crate::trigger::exec_trigger`] does not translate
///   ([`LoadError::Trigger`]);
/// - in multiplayer, the network messages queued while loading,
///   which the message handler `handle_message` handles.
///
/// The local stop address `stop_address` is
/// [`level::Level::stop_address`], set at each step as the original
/// sets it, and the empty function `note` is [`stop_address::note`],
/// called at each of its sites ([`stop_address`]). The `Original:` line
/// below cites the declaration only; each translated block cites its
/// own lines.
///
/// The `catch` is translated here: where [`load_map_to`] returns
/// [`LoadError::Thrown`], the error is reported
/// ([`crate::map_load::lighting::LightEvent::LoadFailed`]) and this
/// returns `Ok(false)`, the original's `return false`; its
/// `return true` is `Ok(true)`. Other errors are this crate's, not the
/// original's, and are returned.
pub fn load_map(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<bool, LoadError> {
    let result = load_map_to(
        state,
        world,
        level,
        input,
        (&mut *date_now, &mut *events),
        Checkpoint::Return,
    );
    match result {
        Ok(()) => Ok(true),
        Err(LoadError::Thrown(line)) => {
            finish::report_error(level, line, events);
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

/// [`load_map`] up to the statement `stop`, where it returns `Ok`: its
/// `try` block, without the `catch`. The stop addresses set just before
/// a checkpoint's statement are set here, so a stop there finds them
/// set as the original's does.
///
/// # Errors
/// As [`load_map`], for what runs before `stop`, and
/// [`LoadError::Thrown`] where the original throws inside its `try`.
pub fn load_map_to(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    (date_now, events): (&mut dyn FnMut() -> f64, &mut Vec<MapEvent>),
    stop: Checkpoint,
) -> Result<(), LoadError> {
    prologue::begin(state, level);
    prologue::start(state, level, input, events)?;
    let elements = prologue::parse(level)?;
    let deadline = prologue::prepare(state, level, input, date_now, events)?;
    first_pass::first_pass(
        state, world, level, input, &elements, deadline, date_now, events,
    )?;
    grid::size_grid(state, level, deadline, date_now, events)?;
    ledges::place_box_ledges(state, world, level, events)?;
    ledges::place_door_ledges(state, world, level, events)?;
    ledges::fix_grid(state, level);
    if stop == Checkpoint::SecondPass {
        return Ok(());
    }
    let colors = second_pass::second_pass(
        state, world, level, input, &elements, deadline, date_now, events,
    )?;
    if stop == Checkpoint::AfterSecondPass {
        return Ok(());
    }
    third_pass::after_second_pass(state, level, events);
    if stop == Checkpoint::ThirdPass {
        return Ok(());
    }
    third_pass::third_pass(state, world, level, &elements, (deadline, date_now), events)?;
    stop_address::set(&mut level.stop_address, 5019.0);
    if stop == Checkpoint::Vehicles {
        return Ok(());
    }
    third_pass::place_in_vehicles(state, world, level, events)?;
    stop_address::set(&mut level.stop_address, 6.0);
    if stop == Checkpoint::Decorations {
        return Ok(());
    }
    lights_setup::add_decor_lamps(state, level)?;
    lights_setup::add_flares(state, world, level, events)?;
    stop_address::set(&mut level.stop_address, 8.0);
    if stop == Checkpoint::Lamps {
        return Ok(());
    }
    lights_setup::set_bounds(state, level, events);
    surfaces::bind_attachments(state, world, level, (deadline, date_now), events)?;
    surfaces::show_water(state, world, level, &colors, (deadline, date_now), events)?;
    surfaces::add_textures(state, level, (deadline, date_now), events)?;
    stop_address::set(&mut level.stop_address, 10.0);
    if stop == Checkpoint::BoxEdges {
        return Ok(());
    }
    box_edges::draw_box_edges(state, level, (deadline, date_now), events)?;
    stop_address::set(&mut level.stop_address, 11.0);
    if stop == Checkpoint::AfterBoxEdges {
        return Ok(());
    }
    top_edges::set_snow_flag(state, level);
    top_edges::draw_top_edges(state, world, level, (deadline, date_now), events)?;
    level.edge_panels = box_edges::edge_panels(events);
    level.background_fills = first_pass::background_fills(events);
    stop_address::set(&mut level.stop_address, 13.0);
    if stop == Checkpoint::Light {
        return Ok(());
    }
    lighting::light(state, level, (deadline, date_now), events)?;
    finish::add_snow_shape(level, date_now, events);
    if stop == Checkpoint::AfterLight {
        return Ok(());
    }
    finish::start_level(state, world, level, input, date_now, events)?;
    finish::end(state, level, input, events);
    Ok(())
}
