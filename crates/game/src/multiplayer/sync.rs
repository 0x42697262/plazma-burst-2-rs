//! The handler of the state the server sends every frame (`net_process`
//! of a client): its first field says whether the match is paused and
//! when the co-op state is next decided; then each slot the server sends
//! gives its player's health, ping, skill and reputation, and, for other
//! players, their position and body.
use crate::atom::{World, slot};
use crate::contact::{Events, State};
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::map_load::level::Level;
use crate::multiplayer::codec::{
    Escapes, FIELD_SEPARATOR, PART_SEPARATOR, decode_number, unescape,
};
use crate::multiplayer::{NetworkClock, NetworkStop, StopKind, decode_field};
use crate::placeholder_player::{
    HEALTH_KEY, PING_KEY, PlaceholderPlayer, REPUTATION_KEY, SKILL_KEY,
};
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_round;

/// The mark of a paused match before the first field, and of a match
/// that is not yet listed as joined when doubled.
const MARK: char = PART_SEPARATOR;

/// The overlay's opacity below which the chat layer stays hidden.
const OVERLAY_SHOWN: f64 = 0.2;

/// A second, which a paused match's co-op time is rounded up to.
const SECOND: f64 = 1000.0;

/// The divisor of the skill the server sends.
const SKILL_SCALE: f64 = 100.0;

/// `player[key]=number` on the stand-in at `placeholder_players[at]`.
fn set_on_stand_in(
    state: &mut State,
    at: usize,
    key: &str,
    number: f64,
) -> Result<(), NetworkStop> {
    state
        .main_timeline
        .level_start
        .placeholder_players
        .get_mut(at)
        .and_then(Option::as_mut)
        .ok_or(NetworkStop::new(StopKind::Callee, Site::SyncPlayer))?
        .set(key, SkinValue::Number(number))
        .map_err(|_| NetworkStop::new(StopKind::Untranslated, Site::SyncPlayer))
}

/// The handler of an unreliable state `data` on a client, connection
/// `index`. `Date.now()` is read first, then `mp_ping1` takes
/// `getTimer()`.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a field read past the
/// state's end) or the translation ends.
///
/// A spectator's slot past the players holds its stand-in player
/// ([`crate::placeholder_player::PlaceholderPlayer`]), which takes its
/// ping, skill, reputation and the time of the state.
///
/// # Incomplete
/// Not translated, so this stops where the original runs them: the
/// server's branch and the scoreboard's refresh. Another player's health
/// and return to life ([`other_health`]), a player's body
/// ([`crate::multiplayer::remote_body::apply_remote_body`]) and a
/// stand-in player's health and body are translated.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub fn handle_sync(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    data: &str,
    index: usize,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let _ = events;
    let time = clock.date_now();
    let parts: Vec<String> = data
        .split(FIELD_SEPARATOR)
        .map(|part| unescape(part, Escapes::Both))
        .collect();
    let is_server_side = state
        .multiplayer
        .connections
        .get(index)
        .is_some_and(|connection| connection.server_side);
    if is_server_side {
        return Err(NetworkStop::new(StopKind::Untranslated, Site::ServerSync));
    }
    state.mp_ping1 = clock.timer();
    let mut pointer = 0;
    let next = |pointer: &mut usize| {
        let part = parts.get(*pointer).cloned();
        *pointer += 1;
        part
    };
    let Some(mut first) = next(&mut pointer) else {
        return Err(NetworkStop::new(StopKind::Throws, Site::SyncMissingField));
    };
    let starts_with = |text: &str, at: usize, wanted: bool| {
        let found = text.encode_utf16().nth(at);
        let mark = u16::try_from(u32::from(MARK)).ok();
        (found == mark) == wanted
    };
    if starts_with(&first, 0, true) && starts_with(&first, 1, true) {
        first = utf16_from(&first, 2);
        if state.hud_layer_chat_shown.is_some() {
            if !state.overlay_visible {
                state.overlay_alpha = 0.0;
            }
            state.overlay_visible = true;
            if state.overlay_alpha > OVERLAY_SHOWN {
                state.hud_layer_chat_shown = Some(true);
            }
        }
    } else if state.hud_layer_chat_shown.is_some() {
        state.overlay_visible = false;
        state.hud_layer_chat_shown = Some(false);
    }
    if starts_with(&first, 0, true) && starts_with(&first, 1, false) {
        first = utf16_from(&first, 1);
        if state.hud_layer_bars_shown.is_some() && state.system_non_stop {
            state.system_non_stop = false;
            state.hud_layer_bars_shown = Some(true);
        }
    } else if state.hud_layer_bars_shown.is_some() && !state.system_non_stop {
        state.system_non_stop = true;
        state.hud_layer_bars_shown = Some(false);
    }
    let mut rethink = decode_number(&first);
    if let Some(details) = state.multiplayer.match_details.as_mut() {
        if !state.system_non_stop {
            rethink = js_round(rethink / SECOND + 0.5) * SECOND;
        }
        let rethink_after = if rethink == 0.0 {
            f64::INFINITY
        } else {
            rethink + time
        };
        details.set_coop_state_rethink_after(rethink_after);
    }
    while pointer < parts.len() {
        let player_slot = decode_field(next(&mut pointer).as_deref())?;
        let health = decode_field(next(&mut pointer).as_deref())?;
        let Some(ratings) = next(&mut pointer) else {
            return Err(NetworkStop::new(StopKind::Throws, Site::SyncMissingField));
        };
        let ratings: Vec<&str> = ratings.split(MARK).collect();
        let count = decode_field(next(&mut pointer).as_deref())?;
        let mut extra: Vec<Option<String>> = Vec::new();
        let mut extra_index = 0.0;
        while extra_index < count {
            extra.push(next(&mut pointer));
            extra_index += 1.0;
        }
        let stand_in = slot(player_slot).filter(|found| {
            state
                .main_timeline
                .level_start
                .placeholder_players
                .get(*found)
                .is_some_and(Option::is_some)
        });
        if let Some(at) = stand_in {
            let rating = |index: usize| decode_field(ratings.get(index).copied());
            let ping = rating(0)?;
            set_on_stand_in(state, at, PING_KEY, ping)?;
            let skill = rating(1)? / SKILL_SCALE;
            set_on_stand_in(state, at, SKILL_KEY, skill)?;
            let reputation = rating(2)?;
            set_on_stand_in(state, at, REPUTATION_KEY, reputation)?;
            let is_other = player_slot != state.mp_myid || state.mp_spectator;
            let is_list_only = state
                .main_timeline
                .level_start
                .placeholder_players
                .get(at)
                .and_then(Option::as_ref)
                .is_some_and(PlaceholderPlayer::is_list_only);
            if is_other && !is_list_only {
                stand_in_other_health(state, world, events, (player_slot, at), health, clock)?;
            }
            let timer = clock.timer();
            set_on_stand_in(state, at, crate::original_names::ALIVE_PING_KEY, timer)?;
            if !extra.is_empty() {
                crate::multiplayer::remote_body::apply_stand_in_body(
                    state,
                    world,
                    level,
                    events,
                    (player_slot, at),
                    (health, &extra),
                    clock,
                )?;
            }
            continue;
        }
        let Some(player_index) = slot(player_slot).filter(|found| *found < world.mens.len()) else {
            continue;
        };
        let rating = |at: usize| decode_field(ratings.get(at).copied());
        let ping = rating(0)?;
        if let Some(player) = world.mens.get_mut(player_index) {
            player.ping = ping;
        }
        let skill = rating(1)? / SKILL_SCALE;
        if let Some(record) = level.characters.get_mut(player_index) {
            record.skill = Some(skill);
        }
        let reputation = rating(2)?;
        if let Some(record) = level.characters.get_mut(player_index) {
            record.reputation = Some(reputation);
        }
        let is_other = player_slot != state.mp_myid || state.mp_spectator;
        if is_other {
            let list_only = world
                .mens
                .get(player_index)
                .is_some_and(|player| player.list_only);
            if !list_only {
                other_health(
                    state,
                    world,
                    events,
                    (player_slot, player_index),
                    health,
                    clock,
                )?;
            }
        }
        let timer = clock.timer();
        if let Some(record) = level.characters.get_mut(player_index) {
            record.mp_aliveping = timer;
        }
        if !extra.is_empty() {
            crate::multiplayer::remote_body::apply_remote_body(
                state,
                world,
                level,
                events,
                (player_slot, player_index),
                (health, &extra),
                clock,
            )?;
        }
    }
    if state.frame_close.panel_shown {
        return Err(NetworkStop::new(
            StopKind::Untranslated,
            Site::SyncScoreboard,
        ));
    }
    Ok(())
}

/// Another player's health the server sends: a living player sent dead
/// gets its last shot's chance; its health is held within its kept health
/// and a fall of more than 10 hurts it; a dead one sent alive loses its
/// effects; its real health is the sent one, and a dead player sent alive
/// lives again with its psi blade redrawn.
///
/// # Errors
/// [`NetworkStop`] where the original throws (the player is not the
/// character its number names) or a translated callee stops.
fn other_health(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (player_slot, player_index): (f64, usize),
    health: f64,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::SyncPlayer);
    let clock = core::cell::RefCell::new(clock);
    let read = || clock.borrow_mut().timer();
    let player = world.mens.get_mut(player_index).ok_or(callee)?;
    if player.real_hea > 0.0 && health <= 0.0 {
        player.last_shoot_chance = true;
    }
    let before = player.hea;
    let held = crate::heal::adjust_to_player_allowed_hp(state, world, player_slot, health, &read)
        .ok_or(callee)?;
    world.mens.get_mut(player_index).ok_or(callee)?.hea = held;
    if held < before - HURT_FALL {
        crate::hurt::hurt(
            state,
            world,
            events,
            player_slot,
            crate::hurt::DEFAULT_HURT_POWER,
            &read,
        )
        .ok_or(callee)?;
    }
    let player = world.mens.get_mut(player_index).ok_or(callee)?;
    if player.real_hea <= 0.0 && health > 0.0 {
        player.effects.clear();
    }
    player.real_hea = health;
    if player.real_hea > 0.0 && player.dead {
        player.dead = false;
        let own = player.idd;
        let is_itself = slot(own) == Some(player_index);
        if !is_itself {
            return Err(NetworkStop::new(StopKind::Throws, Site::SyncPlayerSlot));
        }
        crate::weapon::redraw_psi(state, world, events, own).ok_or(callee)?;
    }
    Ok(())
}

/// [`other_health`] on a stand-in player `placeholder_players[at]` that
/// is no longer `list_only`: no lowered-HP entry ever matches a plain
/// stand-in by identity, so `adjust_to_player_allowed_hp` returns
/// `health` unchanged; a drop past [`HURT_FALL`] calls `hurt(slot)` (which
/// throws where `slot` has no character); returning from dead clears
/// `effects` (throwing where absent) and clears `dead`, then throws at
/// the identity check against `mens[idd]`, which a stand-in never passes.
fn stand_in_other_health(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (player_slot, at): (f64, usize),
    health: f64,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::SyncPlayer);
    let stand_in = state
        .main_timeline
        .level_start
        .placeholder_players
        .get_mut(at)
        .and_then(Option::as_mut)
        .ok_or(callee)?;
    let real_hea = stand_in.number(crate::original_names::REAL_HEA_KEY);
    if real_hea > 0.0 && health <= 0.0 {
        stand_in
            .set(
                crate::original_names::LAST_SHOOT_CHANCE_KEY,
                SkinValue::Boolean(true),
            )
            .map_err(|_| callee)?;
    }
    let before = stand_in.number(HEALTH_KEY);
    stand_in
        .set(HEALTH_KEY, SkinValue::Number(health))
        .map_err(|_| callee)?;
    if health < before - HURT_FALL {
        let clock = core::cell::RefCell::new(&mut *clock);
        let read = || clock.borrow_mut().timer();
        if crate::hurt::hurt(
            state,
            world,
            events,
            player_slot,
            crate::hurt::DEFAULT_HURT_POWER,
            &read,
        )
        .is_none()
        {
            let kind = if slot(player_slot).is_some_and(|index| index < world.mens.len()) {
                StopKind::Callee
            } else {
                StopKind::Throws
            };
            return Err(NetworkStop::new(kind, Site::SyncPlayer));
        }
    }
    let stand_in = state
        .main_timeline
        .level_start
        .placeholder_players
        .get_mut(at)
        .and_then(Option::as_mut)
        .ok_or(callee)?;
    let real_hea = stand_in.number(crate::original_names::REAL_HEA_KEY);
    if real_hea <= 0.0 && health > 0.0 && !stand_in.clear_effects() {
        return Err(NetworkStop::new(StopKind::Throws, Site::SyncPlayer));
    }
    stand_in
        .set(
            crate::original_names::REAL_HEA_KEY,
            SkinValue::Number(health),
        )
        .map_err(|_| callee)?;
    if health > 0.0 && stand_in.truth(crate::original_names::DEAD_KEY) {
        stand_in
            .set(crate::original_names::DEAD_KEY, SkinValue::Boolean(false))
            .map_err(|_| callee)?;
        return Err(NetworkStop::new(StopKind::Throws, Site::SyncPlayerSlot));
    }
    Ok(())
}

/// A fall of another player's health past which it is hurt.
const HURT_FALL: f64 = 10.0;

/// `text.substring(from)` in UTF-16 units.
fn utf16_from(text: &str, from: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().skip(from).collect();
    String::from_utf16_lossy(&units)
}
