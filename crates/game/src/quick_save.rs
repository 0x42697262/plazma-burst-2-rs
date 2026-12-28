//! The quick save of single player, F5 and F9 with `QUICK_SAVE_ENABLED`
//! 2: the class `QuickSave`.
//!
//! The original saves by walking every object it can reach from
//! `globalThis` and `MovieClip` and keeping a shallow copy of each that
//! did not exist when the class was loaded (before the game's scripts);
//! it loads by writing each copy back into its object. What that leaves
//! out is what this module leaves out: a save ([`Snapshot`]) is the whole
//! game, and a load writes it back except for the values the walk cannot
//! reach or does not write ([`restore`]): top-level `let` and `const`
//! variables, closure variables, the statics of the classes `HUD` and
//! `QuickSave`, and every sound channel and sound transform and every
//! property that holds one.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, LevelEnd, Sound, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::{FrameLabel, PageTimeout, PageTimeoutCall};
use crate::map_load::level::Level;
use crate::map_load::song::SongChannel;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

/// Saves kept: the oldest goes when a sixth is made.
const MOST_SAVES: usize = 5;

/// The delay of the save's timer, in milliseconds.
const SAVE_DELAY: f64 = 0.0;

/// The delay of the load's timer, in milliseconds: F9 again within it
/// loads an earlier save.
const LOAD_DELAY: f64 = 500.0;

/// `mp_myid` of no local player.
const NO_PLAYER: f64 = -1.0;

/// The chat lines of the save and the load.
pub mod text {
    /// A save in a match.
    pub const SAVE_IN_MATCH: &str = "Can't save game in Multiplayer mode";
    /// A save on a map that forbids it.
    pub const SAVE_FORBIDDEN: &str = "Manual quick saving is not supported on this level";
    /// A save outside a level.
    pub const SAVE_OUTSIDE: &str = "Can't save outside of the game";
    /// A save with the local player dead or the level ending.
    pub const SAVE_ENDING: &str = "Can't save while game is ending";
    /// The first save of the page.
    pub const FIRST_SAVED: &str = "Game saved (save state is reset on game restart)";
    /// A later save.
    pub const SAVED: &str = "Game saved";
    /// The start of the line of F9 pressed again: the save's number.
    pub const LOADING_EARLIER: &str = "Loading earlier game save ( ";
    /// Between the save's number and the count.
    pub const OF: &str = " / ";
    /// The end of the line of F9 pressed again.
    pub const LOADING_EARLIER_END: &str = " )...";
    /// F9 pressed once.
    pub const LOADING_LAST: &str = "Loading last game save...";
    /// A load in a match.
    pub const LOAD_IN_MATCH: &str = "Can't load game in Multiplayer mode";
    /// A load with no save.
    pub const NO_SAVES: &str = "No recent game saves found";
    /// The start of the line of a load that caught an error.
    pub const LOADED_WITH_ERROR: &str = "Game loaded ( with error: ";
    /// The end of that line.
    pub const LOADED_WITH_ERROR_END: &str = " ) ";
    /// A load.
    pub const LOADED: &str = "Game loaded";
}

/// The quick save's state: the class's saves and the closure variables of
/// its block.
#[derive(Debug, Clone)]
pub struct QuickSave {
    /// `QuickSave.saves`, the saves, oldest first: an empty array where the
    /// class is set up. The class is left out of every save. A save never
    /// changes once made, so the copies of the game share it.
    pub saves: Vec<Arc<Snapshot>>,
    /// The block's `is_first_save`: `true` where it is declared, `false`
    /// after the first save.
    pub is_first_save: bool,
    /// The block's `load_timer` is not `null`: a load waits in its timer.
    pub is_load_pending: bool,
    /// The block's `load_index`: how many saves back the load goes, 0
    /// where it is declared.
    pub load_index: f64,
}

impl Default for QuickSave {
    fn default() -> Self {
        Self {
            saves: Vec::new(),
            is_first_save: true,
            is_load_pending: false,
            load_index: 0.0,
        }
    }
}

/// One save: the copies of the game's objects.
#[derive(Debug, Clone)]
pub struct Snapshot {
    /// The globals and the objects they hold, without the saves.
    pub state: Box<State>,
    /// The atoms, characters and objects.
    pub world: World,
    /// The level.
    pub level: Level,
}

/// `QuickSave.save()`, F5: the save runs in a timer of 0 ms; `true`, so
/// the key's default action is prevented.
pub fn request_save(state: &mut State) -> bool {
    let is_prevented = true;
    state.main_timeline.page_timeouts.push(PageTimeout {
        call: PageTimeoutCall::QuickSave,
        delay: SAVE_DELAY,
    });
    is_prevented
}

/// `QuickSave.load()`, F9: pressed while a load waits, the load goes one
/// save further back (to the oldest at most) and its timer starts over;
/// else it goes to the last save. The load runs in a timer of 500 ms.
/// `None` where the chat line stops.
pub fn request_load(state: &mut State, events: &mut Events) -> Option<()> {
    if state.quick_save.is_load_pending {
        state.quick_save.load_index += 1.0;
        let oldest = crate::atom::index_value(state.quick_save.saves.len())? - 1.0;
        if state.quick_save.load_index > oldest {
            state.quick_save.load_index = oldest;
        }
        state
            .main_timeline
            .cleared_timeouts
            .push(PageTimeoutCall::QuickLoad);
        state.quick_save.is_load_pending = false;
        let mut line = String::from(text::LOADING_EARLIER);
        line.push_str(&crate::number_text::number_to_string(
            state.quick_save.load_index + 1.0,
        ));
        line.push_str(text::OF);
        line.push_str(&crate::number_text::number_to_string(
            crate::atom::index_value(state.quick_save.saves.len())?,
        ));
        line.push_str(text::LOADING_EARLIER_END);
        crate::chat_message::chat_new_message(state, events, &line)?;
    } else {
        state.quick_save.load_index = 0.0;
        crate::chat_message::chat_new_message(state, events, text::LOADING_LAST)?;
    }
    state.quick_save.is_load_pending = true;
    state.main_timeline.page_timeouts.push(PageTimeout {
        call: PageTimeoutCall::QuickLoad,
        delay: LOAD_DELAY,
    });
    Some(())
}

/// The save's timer: in single player, on a map that allows it, in a
/// level whose local player lives and whose end has not come, the
/// settings screen and the confirm dialog close and the game is copied
/// into a new save (the oldest of six goes); a chat line says what
/// happened and the chat sound plays, inside the anti-tamper check.
/// `clock` is `getTimer()`. `None` where the original throws (the local
/// player is missing) or a callee stops.
pub fn save_now(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    crate::frame::var_change_prevent_start(state, world, level)?;
    let is_gaming = FrameLabel::from_frame(state.main_timeline_frame) == Some(FrameLabel::Gaming);
    if state.mp_mode {
        crate::chat_message::chat_new_message(state, events, text::SAVE_IN_MATCH)?;
    } else if !level.quick_save {
        crate::chat_message::chat_new_message(state, events, text::SAVE_FORBIDDEN)?;
    } else if !is_gaming {
        crate::chat_message::chat_new_message(state, events, text::SAVE_OUTSIDE)?;
    } else if is_ending(state, world)? {
        crate::chat_message::chat_new_message(state, events, text::SAVE_ENDING)?;
    } else {
        close_dialogs(state, events, clock)?;
        let saves = core::mem::take(&mut state.quick_save.saves);
        let snapshot = capture(state, world, level);
        state.quick_save.saves = saves;
        state.quick_save.saves.push(Arc::new(snapshot));
        if state.quick_save.saves.len() > MOST_SAVES {
            state.quick_save.saves.remove(0);
        }
        if state.quick_save.is_first_save {
            state.quick_save.is_first_save = false;
            crate::chat_message::chat_new_message(state, events, text::FIRST_SAVED)?;
        } else {
            crate::chat_message::chat_new_message(state, events, text::SAVED)?;
        }
    }
    crate::positioned_sound::play_sound_full(state, events, Sound::Chat)?;
    crate::frame::var_change_prevent_end(state, world, level, events)
}

/// No local player, a local player without health, or a level end on its
/// way. `None` where the original throws: the local player's slot holds
/// no character.
fn is_ending(state: &State, world: &World) -> Option<bool> {
    if state.mp_myid == NO_PLAYER {
        return Some(true);
    }
    if world.mens.get(slot(state.mp_myid)?)?.hea <= 0.0 {
        return Some(true);
    }
    Some(state.level_end_force != LevelEnd::Continue)
}

/// `QuickSave.close_dialogs()`: the settings screen closes
/// ([`crate::esc_menu::dispose_settings`]) and the confirm dialog with it
/// (`HUD.close_confirm`).
///
/// # Errors
/// `None` where the settings screen's close stops.
pub fn close_dialogs(
    state: &mut State,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    crate::esc_menu::dispose_settings(state, events, clock)?;
    close_confirm(state, events);
    Some(())
}

/// `HUD.close_confirm()`: the confirm dialog's input is forgotten, the
/// dialog is no longer open and leaves the stage
/// ([`ScreenEvent::CloseConfirm`]).
pub fn close_confirm(state: &mut State, events: &mut Events) {
    state.esc_menu.confirm_shown = false;
    events.push(Event::Screen(ScreenEvent::CloseConfirm));
}

/// The walk of a save, `QuickSave.walk(root, SAVE)` from `globalThis` and
/// `MovieClip`: a copy of the game. The saves, whose class the walk
/// leaves out, are taken out of `state` before.
#[must_use]
pub fn capture(state: &State, world: &World, level: &Level) -> Snapshot {
    Snapshot {
        state: Box::new(state.clone()),
        world: world.clone(),
        level: level.clone(),
    }
}

/// The values the load's walk does not write back, taken from the game
/// as it is before the load.
#[derive(Debug)]
struct Kept {
    /// The game before the load.
    state: Box<State>,
    /// Its world.
    world: World,
    /// Its level.
    level: Level,
}

/// The load's walk over `save`: every copy is written back into its
/// object, and the game becomes the save, except for what the original
/// cannot reach or does not write:
/// - the class `QuickSave` and its block's variables, and
///   `QuickSave.loading`, which the load sets around the walk;
/// - the statics of `HUD`, a class the walk does not reach: the settings
///   screen's and the confirm dialog's flags;
/// - closure variables: the menu panel's variables loop and the settings
///   screen's kind, each character's position report time and health
///   report timer, each gun's owner of the `picken_by` setter, and the
///   page guard's time of its last setup;
/// - top-level `let` variables: the chat boxes, the decorations to
///   interpolate, the light map's cache and its key, and
///   `protected_arrays_open`;
/// - every sound channel and sound transform, and every property that
///   holds one: the channels of the gravitator, the music, the beep, the
///   talker and the vehicles' voices keep their state, and a custom song
///   keeps its channel only where the save had one too;
/// - the inputs of this crate that the original has no object for: the
///   random draws and clock reads to come, the exception being carried,
///   the record of the stores V8 keeps a NaN's bits in, and the page's
///   timeouts to hand over.
///
/// The `picken_by` property of a gun is an accessor: where the save's
/// value differs from the gun's, its setter runs
/// ([`crate::gun_pickup::set_picken_by`]) with `QuickSave.loading` set,
/// after the characters took their saved weapon slots.
///
/// A global whose saved value is `undefined` keeps the value it has
/// ([`keep_undefined_globals`]).
///
/// The load writes the copies back in the order the walk met the objects,
/// depth first from `globalThis`: its own properties (the globals) first,
/// then `stage` and the display tree, where `game`'s children hold the
/// characters' clips before the guns', which the loader adds at the end of
/// `game`: every character is written back before a
/// gun's setter runs (target/quicksave-order-gun: the player at 680, the
/// pistol at 1751 of 8729 objects).
///
/// # Incomplete
/// The walk is not translated object by object: this crate's state is not
/// a graph of the original's objects. A global whose saved value is
/// `undefined` keeps its value in the original (a property of `globalThis`
/// is never deleted): of the globals this crate holds as `Option`s or
/// script values that keep it, the ones [`keep_undefined_globals`] lists;
/// a global this crate holds as a number before its first assignment is
/// restored from the save. A gun or a
/// character made after the characters' clips (by a trigger) is met in its
/// place in `game`'s children, here as if the map made it. A value a
/// `strict` write cannot change (an accessor without a setter, a property
/// that cannot be deleted) records the first such error in the original,
/// whose load then says "Game loaded ( with error: … )"; no value of this
/// crate is one, so the load says "Game loaded".
///
/// `None` where a gun's setter stops.
pub fn restore(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    save: &Snapshot,
) -> Option<()> {
    let kept = Kept {
        state: Box::new(core::mem::take(state)),
        world: core::mem::take(world),
        level: core::mem::take(level),
    };
    *state = (*save.state).clone();
    *world = save.world.clone();
    *level = save.level.clone();
    keep_unreached(state, world, level, &kept);
    run_gun_setters(state, world, events, save)
}

/// Write back into the restored game the values [`restore`] lists as not
/// reached.
fn keep_unreached(state: &mut State, world: &mut World, level: &mut Level, kept: &Kept) {
    let before = &kept.state;
    state.quick_save.clone_from(&before.quick_save);
    state.quicksave_loading = before.quicksave_loading;
    state.respawn.settings_shown = before.respawn.settings_shown;
    state.esc_menu.confirm_shown = before.esc_menu.confirm_shown;
    state.esc_menu.variables_loop_running = before.esc_menu.variables_loop_running;
    state.esc_menu.settings_kind = before.esc_menu.settings_kind;
    state.chat.chat_boxes.clone_from(&before.chat.chat_boxes);
    state
        .render_frame_starts
        .clone_from(&before.render_frame_starts);
    state
        .song_player
        .fades
        .clone_from(&before.song_player.fades);
    state
        .chat_input
        .clipboard_calls
        .clone_from(&before.chat_input.clipboard_calls);
    state.song_player.next_handle = before.song_player.next_handle;
    state
        .interpolated_decors
        .clone_from(&before.interpolated_decors);
    state.lightmap_cache = before.lightmap_cache;
    state
        .light_map
        .lightmap_cache_key
        .clone_from(&before.light_map.lightmap_cache_key);
    level.protected_arrays_open = kept.level.protected_arrays_open;
    keep_channels(state, level, kept);
    keep_undefined_globals(state, before);
    keep_inputs(state, before);
    for (index, record) in level.characters.iter_mut().enumerate() {
        if let Some(earlier) = kept.level.characters.get(index) {
            record.position_sent_at = earlier.position_sent_at;
            record.health_report_pending = earlier.health_report_pending;
        }
    }
    for (index, gun) in world.guns.iter_mut().enumerate() {
        if let Some(earlier) = kept.world.guns.get(index) {
            gun.picken_by = earlier.picken_by;
            gun.clip.owner = earlier.clip.owner;
            gun.clip.owner_slot = earlier.clip.owner_slot;
        }
    }
}

/// The globals whose saved value is `undefined`: the load leaves a
/// property of `globalThis` it would delete as it is, so each keeps the
/// value it has now.
fn keep_undefined_globals(state: &mut State, before: &State) {
    keep_if_undefined(&mut state.trans, before.trans.as_ref());
    keep_if_undefined(&mut state.minus_trans, before.minus_trans.as_ref());
    keep_if_undefined(&mut state.offset_balance, before.offset_balance.as_ref());
    keep_if_undefined(&mut state.temp_coef, before.temp_coef.as_ref());
    keep_if_undefined(&mut state.atom_near_boxes, before.atom_near_boxes.as_ref());
    keep_if_undefined(&mut state.str_value, before.str_value.as_ref());
    keep_if_undefined(&mut state.color_filter, before.color_filter.as_ref());
    keep_if_undefined(&mut state.sound_mix.smod, before.sound_mix.smod.as_ref());
    keep_if_undefined(&mut state.sound_mix.smod2, before.sound_mix.smod2.as_ref());
    if state.action_atom_index == crate::script_value::ScriptValue::Undefined {
        state.action_atom_index = before.action_atom_index;
    }
    if state.user_says_id == crate::level_variables::VariableValue::Undefined {
        state.user_says_id = before.user_says_id.clone();
    }
    if state.user_says_text == crate::level_variables::VariableValue::Undefined {
        state.user_says_text = before.user_says_text.clone();
    }
}

/// A global restored as `undefined` keeps its value from before the load.
fn keep_if_undefined<Value: Clone>(restored: &mut Option<Value>, before: Option<&Value>) {
    if restored.is_none() {
        *restored = before.cloned();
    }
}

/// The sound channels and transforms the walk skips.
fn keep_channels(state: &mut State, level: &mut Level, kept: &Kept) {
    let before = &kept.state;
    let mix = &mut state.sound_mix;
    mix.has_gravitator_channel = before.sound_mix.has_gravitator_channel;
    mix.has_music_channel = before.sound_mix.has_music_channel;
    mix.gravitator_transform = before.sound_mix.gravitator_transform;
    mix.mus_transform = before.sound_mix.mus_transform;
    mix.am_base_transform = before.sound_mix.am_base_transform;
    mix.am_wind_transform = before.sound_mix.am_wind_transform;
    mix.main_song_transform = before.sound_mix.main_song_transform;
    state.hurt_feedback.has_beep_channel = before.hurt_feedback.has_beep_channel;
    state.respawn.has_talkerch = before.respawn.has_talkerch;
    for (index, vehicle) in level.vehicles.iter_mut().enumerate() {
        if let Some(earlier) = kept.level.vehicles.get(index) {
            vehicle.voice_channel_null = earlier.voice_channel_null;
        }
    }
    for (index, song) in level.custom_songs.iter_mut().enumerate() {
        let had_channel = kept
            .level
            .custom_songs
            .get(index)
            .is_some_and(|earlier| earlier.channel == SongChannel::Playing);
        if !had_channel {
            song.channel = SongChannel::Silent;
        }
    }
}

/// The inputs and records of this crate that are not the original's
/// objects.
fn keep_inputs(state: &mut State, before: &State) {
    state.draws.clone_from(&before.draws);
    state
        .performance_reads
        .clone_from(&before.performance_reads);
    state.exception = before.exception;
    state
        .element_store_sites
        .clone_from(&before.element_store_sites);
    state
        .variable_store_caches
        .clone_from(&before.variable_store_caches);
    state
        .main_timeline
        .page_timeouts
        .clone_from(&before.main_timeline.page_timeouts);
    state
        .main_timeline
        .cleared_timeouts
        .clone_from(&before.main_timeline.cleared_timeouts);
    state.main_timeline.page_guard_started_at = before.main_timeline.page_guard_started_at;
}

/// The `picken_by` setter of each gun whose saved value differs from its
/// own (`!==`).
#[expect(clippy::float_cmp, reason = "The original compares with `===`")]
fn run_gun_setters(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    save: &Snapshot,
) -> Option<()> {
    for (index, saved) in save.world.guns.iter().enumerate() {
        let current = world.guns.get(index)?.picken_by;
        if current != saved.picken_by {
            crate::gun_pickup::set_picken_by(state, world, events, index, saved.picken_by)?;
        }
    }
    Some(())
}
