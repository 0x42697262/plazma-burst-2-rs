//! The last blocks of `LoadMap`: the snow shape (frame2.js:14256–14304),
//! the counts a restart restores, the flakes, the game timer, the
//! multiplayer handshake, the cheat warning, the match settings and the
//! triggers that run at the start (14306–14454), the `catch`
//! (14455–14551) and the end (14555–14564), with the small functions they
//! call.
#![expect(clippy::collapsible_if, reason = "Keep the original's nested tests")]
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::map_load::events::MapEvent;
use crate::map_load::level::Level;
use crate::map_load::lighting::LightEvent;
use crate::map_load::snow::gen_flakes;
use crate::map_load::{LoadError, LoadInput, UNTRANSLATED_FROM};
use crate::script_text::{trim, utf16_length};
use crate::script_value::ScriptValue;
use crate::weapon_bar::update_weps;
use alloc::vec::Vec;

/// The match settings whose key turns fall damage off: `no-impact`,
/// `no-impact-damage`, `noimpact`, `noimpactdamage`, `no-fall-damage`,
/// `nofalldamage`.
///
/// Original: `$cToOН`, `$1OAНс`, `$сMMpM`, `$AMАeМ`, `$МТ1pТ`, `$MleHо` in `$ееААT`, game/scripts/frame2.js:14418–14423
const NO_IMPACT_KEYS: [&str; 6] = [
    "no-impact",
    "no-impact-damage",
    "noimpact",
    "noimpactdamage",
    "no-fall-damage",
    "nofalldamage",
];

/// The separators of the match settings: between entries, and between a
/// key and its value.
///
/// Original: `$eерН`, `$ТМcA` in `$ееААT`, game/scripts/frame2.js:14408–14411
const SETTING_SEPARATORS: (&str, &str) = (",", "=");

/// The match setting that turns the April 2025 event on.
///
/// Original: `$oеHНТ` in `$ееААT`, game/scripts/frame2.js:14557–14557
const APRIL_2025_SETTING: &str = "APRIL_2025";

/// The local `$0рMOee` (Flash `POST_ERR_CODE`), the empty string where it
/// is declared (10562) and never assigned.
///
/// Original: `$0рMOee` in `$ееААT`, game/scripts/frame2.js:10562–10562
const POST_ERROR_CODE: &str = "";

/// The clock read `$IpOlАO` (Flash `traces_end`, 14256), never read again;
/// with snow, the front edge shape `$oАpеeМ` is added to the screen (its
/// result `$Tо1Hсе` is a local never read).
///
/// Original: `$ееААT`, game/scripts/frame2.js:14256–14304
pub(crate) fn add_snow_shape(
    level: &Level,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) {
    let _traces_end = date_now();
    if level.lighting.flakes_letitsnow {
        events.push(MapEvent::Light(LightEvent::SnowShapeAdded));
    }
}

/// The counts a restart restores, the multiplayer grenades, and, as
/// `POST_ERR_CODE` is always empty, the flakes, the game timer, the
/// multiplayer handshake or the cheat warning, the multiplayer match's
/// health and settings, the triggers run at the start, the collector's
/// pause and the frame clock. The `else` that throws `LAST_ERROR` (14449)
/// is a dead candidate.
///
/// # Errors
/// [`LoadError::Untranslated`] where a trigger runs at the start (the
/// trigger runner of actions.js is not translated) or queued network
/// messages are handled; [`LoadError::Thrown`] where the original throws;
/// [`LoadError::Unrepresentable`] where a value cannot be held.
///
/// Original: `$ееААT`, game/scripts/frame2.js:14306–14454
pub(crate) fn start_level(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    level.lighting.start_atotal = state.atotal;
    level.lighting.start_chtotal = world.chains.chtotal;
    if state.mp_mode {
        state.grenades_total = state.respawn.mp_start_grenades_count;
        state.grenades_port_total = state.respawn.mp_start_grenades_port_count;
        state.grenades_sh_total = state.respawn.mp_start_grenades_sh_count;
        state.respawn.grenade_refill_calls = 0.0;
    }
    if POST_ERROR_CODE.is_empty() {
        gen_flakes(state, world, &level.lighting, events)?;
        start_game_timer(events);
        if state.mp_mode {
            greet_server(state, world, level, input, events)?;
        } else if input.im_a_cheater {
            show_no_ach(state, events);
            play_sound_full(events);
        }
        if state.mp_mode {
            apply_match(state, world, input)?;
        }
        run_start_triggers(level)?;
        events.push(MapEvent::Simulation(Event::GcTime));
        start_frame_clock(state, date_now);
        Ok(())
    } else {
        Err(LoadError::Thrown(14449))
    }
}

/// In multiplayer: the local player's login name unless spectating, the
/// interface remade, the weapon bar for a spectator, the network messages
/// queued while loading handled, and the server told the client is ready
/// for the first synchronization.
///
/// # Errors
/// [`LoadError::Thrown`] where `mens[mp_myid]` does not exist (14351),
/// `update_weps` throws, or neither connection exists (14371);
/// [`LoadError::Untranslated`] where queued messages are handled by the
/// message handler `$c0рlc` (libs/flash.js:1864), which is not
/// translated.
///
/// Original: `$ееААT`, game/scripts/frame2.js:14345–14374
fn greet_server(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    if !state.mp_spectator {
        let at = slot(state.mp_myid)
            .filter(|at| *at < world.mens.len())
            .ok_or(LoadError::Thrown(14351))?;
        level
            .characters
            .get_mut(at)
            .ok_or(LoadError::Unrepresentable(14351))?
            .login_name
            .clone_from(&input.login_name);
    }
    events.push(MapEvent::HudReset);
    if state.mp_spectator {
        let mut called = Events(Vec::new());
        update_weps(state, world, &mut called).ok_or(LoadError::Thrown(14361))?;
        events.extend(called.0.into_iter().map(MapEvent::Simulation));
    }
    if input.queued_messages > 0 {
        return Err(LoadError::Untranslated(14366));
    }
    if !input.has_connection {
        return Err(LoadError::Thrown(14371));
    }
    events.push(MapEvent::Light(LightEvent::ReadyForFirstSync));
    level.lighting.ready_for_first_sync = true;
    Ok(())
}

/// In multiplayer: the match's forced health on every player character
/// unless it is `null`, and fall damage off when a match setting's key
/// asks for it. The locals `i`, `$HАeOIH`, `$ТHрIIТ` and `$ТМ1H1е` are
/// the loops'.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where the forced health is not a
/// number, which a character's health cannot hold.
///
/// Original: `$ееААT`, game/scripts/frame2.js:14393–14431
fn apply_match(state: &mut State, world: &mut World, input: &LoadInput) -> Result<(), LoadError> {
    if let Some(health) = input.force_player_health {
        if health != ScriptValue::Null {
            for player in &mut world.mens {
                if player.isplayer {
                    let ScriptValue::Number(value) = health else {
                        return Err(LoadError::Unrepresentable(14403));
                    };
                    player.hmax = value;
                    player.hea = value;
                }
            }
        }
    }
    let (entries, pair) = SETTING_SEPARATORS;
    for entry in input.match_settings.split(entries) {
        let key = trim(entry).split(pair).next().unwrap_or_default();
        if NO_IMPACT_KEYS.contains(&key) {
            state.global_fall_sensitivity_mult = 0.0;
        }
    }
    Ok(())
}

/// Each trigger marked to run at the start runs.
///
/// # Errors
/// [`LoadError::Thrown`] where a trigger below `triggerstotal` does not
/// exist; [`LoadError::Untranslated`] where one runs, as the trigger
/// runner `$pАTIТ` (game/scripts/actions.js:47–6504) is not translated.
///
/// Original: `$ееААT`, game/scripts/frame2.js:14434–14438
fn run_start_triggers(level: &Level) -> Result<(), LoadError> {
    let mut index = 0.0;
    while index < level.triggerstotal {
        let trigger = slot(index)
            .and_then(|at| level.triggers.get(at))
            .ok_or(LoadError::Thrown(14436))?;
        if trigger.execute {
            return Err(LoadError::Untranslated(UNTRANSLATED_FROM));
        }
        index += 1.0;
    }
    Ok(())
}

/// `StartGameTimer`: the frame loop and the right mouse button listener
/// start.
///
/// Original: `$НОHAM`, game/scripts/frame2.js:1028–1041
fn start_game_timer(events: &mut Vec<MapEvent>) {
    events.push(MapEvent::Light(LightEvent::GameTimerStarted));
}

/// `ShowNoAch`: unless a custom map is forced, two chat lines warn that
/// cheats disable achievements.
///
/// Original: `$ОlcТе`, game/scripts/frame2.js:3624–3631
fn show_no_ach(state: &State, events: &mut Vec<MapEvent>) {
    if !state.force_custom_map {
        events.push(MapEvent::Light(LightEvent::CheatWarning));
    }
}

/// `play_sound_full(s_chat)`: with sound on, outside play or while the
/// game is shown, the chat sound plays on the next of the sound channels,
/// both ears full. It writes only the sound globals (`s_channel`,
/// `vol3d`, `last_channel`), which only sound code reads.
///
/// Original: `$Аоео0`, game/scripts/frame2.js:3723–3765
fn play_sound_full(events: &mut Vec<MapEvent>) {
    events.push(MapEvent::Light(LightEvent::ChatSound));
}

/// The frame clock starts: `fps_last` and `fps_now` are now.
///
/// Original: `$poННAо`, game/scripts/frame2.js:14566–14569
fn start_frame_clock(state: &mut State, date_now: &mut dyn FnMut() -> f64) {
    let now = date_now();
    state.fps_now = now;
    state.fps_last = now;
}

/// The end after the `try`: the gun count a restart restores, the April
/// 2025 event when the match settings name it, and the protected arrays
/// closed.
///
/// Original: `$ееААT`, game/scripts/frame2.js:14555–14562
pub(crate) fn end(
    state: &mut State,
    level: &mut Level,
    input: &LoadInput,
    events: &mut Vec<MapEvent>,
) {
    level.lighting.mp_start_guns_total = state.gunstotal;
    if input.match_settings.contains(APRIL_2025_SETTING) {
        state.april_2025 = true;
    }
    close_protected_arrays(level, events);
}

/// `$oIeeol`: the protected arrays may no longer change, and the integrity
/// check copies them. Its reload, taken only when a console runs it
/// (`new Error().stack` holding `at <anonymous>:`), is a dead candidate
/// here, as in `open_protected_arrays`.
///
/// Original: `$oIeeol`, game/scripts/libs/tools.js:140–155
fn close_protected_arrays(level: &mut Level, events: &mut Vec<MapEvent>) {
    if level.protected_arrays_open {
        level.protected_arrays_open = false;
        events.push(MapEvent::Light(LightEvent::ProtectedArraysCopied));
    }
}

/// The `catch`: the error is traced and reported, and `LAST_ERROR`
/// composed for the alert screen; `LoadMap` then returns `false`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:14455–14551
pub(crate) fn report_error(level: &Level, line: u32, events: &mut Vec<MapEvent>) {
    events.push(MapEvent::Light(LightEvent::LoadFailed {
        line,
        map_length: utf16_length(&level.map_text),
    }));
}
