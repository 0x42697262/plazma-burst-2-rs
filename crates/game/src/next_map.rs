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

/// The answer the server sends when a requested map is not published.
const NOT_PUBLISHED: &str = "<not_published />";

/// The trace prefix of a failed map download retry with `debug_mode`.
const RETRY_TRACE_START: &str = "Loading map ";

/// The trace suffix of a failed map download retry with `debug_mode`.
const RETRY_TRACE_TRY: &str = "... try";

/// The trace when a failed map download falls back to a cached copy.
const CACHED_FALLBACK_TRACE: &str = "this map is cached! Loading from cache...";

/// The retry count below which a failed map download retries before
/// checking the cache.
const CACHE_FALLBACK_TRIES: f64 = 3.0;

/// The retry count at which a failed map download stops retrying and
/// hides the loading banner.
const MAX_LOAD_TRIES: f64 = 15.0;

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
/// is requested with the saved login ([`Event::MapRequest`]). The
/// request's completion runs [`goto_map_complete`] and its failure runs
/// [`goto_map_failed`].
///
/// `None` where the name reads a property of the array (a number or a
/// function would become the map), or where taking the map stops.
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
    state.main_timeline.map_request_listening = true;
    events.push(Event::MapRequest(String::from(name)));
    Some(())
}

/// Failure handler of a map download request (`goto_map_failed`): on the
/// difficulty or menu screen, logs the attempt when `debug_mode` is set,
/// increments the retry counter, retries immediately before three tries,
/// falls back to a cached map from three tries onward, retries up to
/// fifteen tries, and otherwise hides and rewinds the loading banner.
///
/// `None` where a retry or cache lookup stops.
pub fn goto_map_failed(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut dyn FnMut() -> f64,
) -> Option<()> {
    state.main_timeline.map_request_listening = false;
    let label = FrameLabel::from_frame(state.main_timeline_frame);
    if matches!(label, Some(FrameLabel::Difficulty | FrameLabel::Menu)) {
        if state.debug_mode {
            let mut line = String::from(RETRY_TRACE_START);
            line.push_str(&state.main_timeline.load_input.cur_loading);
            line.push_str(RETRY_TRACE_TRY);
            line.push(' ');
            line.push_str(&number_to_string(
                state.main_timeline.load_input.map_load_tries,
            ));
            events.push(Event::Trace(line));
        }
        state.main_timeline.load_input.map_load_tries += 1.0;
        let tries = state.main_timeline.load_input.map_load_tries;
        let next = state
            .next_map_temp
            .clone()
            .unwrap_or_else(|| String::from("undefined"));
        if tries < CACHE_FALLBACK_TRIES {
            return goto_map(state, world, level, events, &next, clock);
        }
        let loading = state.main_timeline.load_input.cur_loading.clone();
        if is_array_property(&loading) {
            return None;
        }
        if let Some(text) = cached_map(state, &loading) {
            events.push(Event::Trace(String::from(CACHED_FALLBACK_TRACE)));
            return use_loaded_map_data(state, world, level, events, text, clock);
        }
        if tries < MAX_LOAD_TRIES {
            return goto_map(state, world, level, events, &next, clock);
        }
        events.push(Event::Screen(ScreenEvent::HideLevelTitle));
        events.push(Event::Screen(ScreenEvent::RewindLevelTitle));
    }
    Some(())
}

/// Completion handler of a map download request (`goto_map_complete`):
/// when the response is `<not_published />`, goes to the custom map
/// screen and opens the alert restoring the requested map name;
/// otherwise passes the response text to [`use_loaded_map_data`].
///
/// `None` where the screen change stops.
pub fn goto_map_complete(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    response: &str,
    clock: &mut dyn FnMut() -> f64,
) -> Option<()> {
    state.main_timeline.map_request_listening = false;
    if response == NOT_PUBLISHED {
        crate::main_timeline::go_to_and_stop(
            state,
            world,
            level,
            events,
            FrameLabel::Custom,
            &mut || clock(),
        )?;
        events.push(Event::Screen(ScreenEvent::MapNotPublishedAlert));
        return Some(());
    }
    use_loaded_map_data(state, world, level, events, String::from(response), clock)
}

/// The map loader dispatches one of its two events. Both callbacks
/// unregister both listeners before they handle the result. A retry can
/// register them again; an event without listeners changes nothing.
/// `None` as the response represents an I/O failure.
pub fn dispatch_map_answer(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    response: Option<&str>,
    clock: &mut dyn FnMut() -> f64,
) -> Option<()> {
    if !state.main_timeline.map_request_listening {
        return Some(());
    }
    match response {
        Some(text) => goto_map_complete(state, world, level, events, text, clock),
        None => goto_map_failed(state, world, level, events, clock),
    }
}

/// The confirmation callback of the unpublished-map alert. It reads the
/// requested name at confirmation time, not when the alert opens. `None`
/// if the custom map field has already been disposed of.
pub fn confirm_map_not_published(state: &mut State) -> Option<()> {
    let input = state.main_timeline.custom_map_input.as_mut()?;
    input.clone_from(&state.main_timeline.load_input.cur_loading);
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
