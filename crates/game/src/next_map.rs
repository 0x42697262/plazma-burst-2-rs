//! Going to another map by its name, `goto_map`: the map's name and the
//! loading banner are set, then a map the page holds (the campaign's,
//! `cached_maps`) becomes the level's map at once (`use_loaded_map_data`),
//! which restarts the level on it; any other is requested from the server
//! ([`Event::MapRequest`]).
use crate::atom::World;
use crate::contact::{Event, Events, LevelEnd, State};
use crate::main_timeline::FrameLabel;
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::Level;
use crate::number_text::number_to_string;
use alloc::string::String;

/// The start of the name of a custom map or a match's map.
const CUSTOM_MAP_NAME: &str = "Custom Map: ";

/// The start of the name of a campaign level.
const LEVEL_NAME: &str = "Level: ";

/// `mp_myid` after a map is taken: the first character.
const FIRST_CHARACTER: f64 = 0.0;

/// `mp_fps` after a map is taken.
const LOADED_FPS: f64 = 30.0;

/// `chat_lastid` after a map is taken: no chat line seen.
pub const NO_CHAT_LINE: f64 = -1.0;

/// The darkness's opacity after a map is taken.
const FULL_DARKNESS: f64 = 1.0;

/// The trace of a requested map with `debug_mode`, before its name.
const FORCED_TRACE: &str = "Forced to change map to ";

/// The own property every array has besides its elements.
const LENGTH_NAME: &str = "length";

/// The methods an array inherits from `Array.prototype` in the pinned V8.
///
/// Original: ECMA-262 `Array.prototype`
const ARRAY_METHODS: [&str; 38] = [
    "at",
    "concat",
    "copyWithin",
    "entries",
    "every",
    "fill",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "forEach",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "map",
    "pop",
    "push",
    "reduce",
    "reduceRight",
    "reverse",
    "shift",
    "slice",
    "some",
    "sort",
    "splice",
    "toLocaleString",
    "toReversed",
    "toSorted",
    "toSpliced",
    "unshift",
    "values",
    "with",
    "toString",
];

/// Whether `cached_maps[name]` reads a property every array has (its
/// `length` or a method of `Array.prototype` or `Object.prototype`)
/// rather than a map.
fn is_array_property(name: &str) -> bool {
    name == LENGTH_NAME
        || ARRAY_METHODS.contains(&name)
        || crate::level_variables::is_inherited_name(name)
}

/// `cached_maps[name]`: the map text the page holds under `name`, `None`
/// for `undefined`.
fn cached_map(state: &State, name: &str) -> Option<String> {
    state
        .cached_maps
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, text)| text.clone())
}

/// `goto_map(name)`: the map's name `mp_map_name` (a custom map's id, or
/// the campaign level's number), `next_map_temp` and `cur_loading` take
/// `name`, the loading banner shows and plays from its start; a map the
/// page holds under `name` is taken ([`use_loaded_map_data`]), any other
/// is requested with the saved login ([`Event::MapRequest`]).
///
/// `None` where the name reads a property of the array (a number or a
/// function would become the map), or where taking the map stops.
///
/// # Incomplete
/// The request's answer is a task of the page that is not translated:
/// its completion (the map taken, or the "Map is not published" alert)
/// and its failure (`goto_map_failed`, which tries again up to 15
/// times); a requested map never arrives.
pub fn goto_map(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    name: &str,
    clock: &mut dyn FnMut() -> f64,
) -> Option<()> {
    if state.force_custom_map || state.mp_mode {
        let mut map_name = String::from(CUSTOM_MAP_NAME);
        map_name.push_str(&state.map_id);
        state.mp_map_name = map_name;
    } else {
        let mut map_name = String::from(LEVEL_NAME);
        map_name.push_str(&number_to_string(state.campaign.cmpg_this_level + 1.0));
        state.mp_map_name = map_name;
    }
    state.next_map_temp = Some(String::from(name));
    state.main_timeline.load_input.cur_loading = String::from(name);
    events.push(Event::Screen(ScreenEvent::ShowLevelTitle));
    events.push(Event::Screen(ScreenEvent::PlayLevelTitle));
    let loading = state.main_timeline.load_input.cur_loading.clone();
    if is_array_property(&loading) {
        return None;
    }
    if let Some(text) = cached_map(state, &loading) {
        return use_loaded_map_data(state, world, level, events, text, clock);
    }
    if state.debug_mode {
        let mut line = String::from(FORCED_TRACE);
        line.push_str(name);
        events.push(Event::Trace(line));
    }
    events.push(Event::MapRequest(String::from(name)));
    Some(())
}

/// `use_loaded_map_data(text)`: on the difficulty, menu or credits screen
/// or in a level, the map text `root.packed_text` becomes `text`, the
/// match ends (`mp_mode` false, `mp_myid` 0, `mp_fps` 30, `chat_lastid`
/// -1), `level_end_force` becomes `"restart"` and the darkness covers the
/// stage; outside a level the stage then goes to `loading`.
///
/// `None` where the frame change stops.
pub fn use_loaded_map_data(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    text: String,
    clock: &mut dyn FnMut() -> f64,
) -> Option<()> {
    let label = FrameLabel::from_frame(state.main_timeline_frame);
    let is_screen = matches!(
        label,
        Some(FrameLabel::Difficulty | FrameLabel::Menu | FrameLabel::Credits)
    );
    let is_level = label == Some(FrameLabel::Gaming);
    if is_screen || is_level {
        state.main_timeline.load_input.map_text = text;
        state.mp_mode = false;
        state.mp_myid = FIRST_CHARACTER;
        state.frame_rate.mp_fps = LOADED_FPS;
        state.chat_lastid = NO_CHAT_LINE;
        state.level_end_force = LevelEnd::Restart;
        state.darkness_visible = true;
        state.darkness_alpha = FULL_DARKNESS;
        if is_screen {
            crate::main_timeline::go_to_and_stop(
                state,
                world,
                level,
                events,
                FrameLabel::Loading,
                &mut || clock(),
            )?;
        }
    }
    Some(())
}
