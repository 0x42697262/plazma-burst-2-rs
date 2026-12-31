//! The state a client sends every packet (`Multiplayer.send_state`): the
//! local player's body, health, aim, ready guns, held keys, weapon frame,
//! vehicle, limbs and fall, its projectiles, its clock and respawns as
//! the unreliable state; the properties that changed since the last
//! packet as a reliable message; the explosion damage report once the
//! server answered the last; and, once a second, which player sends the
//! state of each bot.
use crate::atom::{World, slot};
use crate::contact::{Events, State};
use crate::map_load::character::{CharacterRecord, CharacterValue, PartModels, character_value};
use crate::map_load::level::Level;
use crate::multiplayer::codec::{PART_SEPARATOR, encode_number, pack_flags};
use crate::multiplayer::{
    MessageType, NetworkClock, NetworkStop, NetworkValue, SendPart, StopKind,
};
use crate::script_value::ScriptValue;
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;
use pb2_js_number::{js_ceil, js_floor, js_round};

/// The factor of the speeds the network sends
/// (`multiplayer.network_speed_scale`).
pub const NETWORK_SPEED_SCALE: f64 = 5.0;

/// The stability written as a whole percent, and the one not sent.
const FULL_STABILITY: f64 = 100.0;

/// The atoms whose offsets a fallen body sends: all ten without a body,
/// else eight.
const LIMB_ATOMS: (f64, f64) = (10.0, 8.0);

/// The scale of the sit value.
const SIT_SCALE: f64 = 35.0;

/// The fall's codes: key down while dying, key down, dying, neither.
const FALL_CODES: (&str, &str, &str, &str) = ("3", "2", "1", "");

/// The first and last owned weapon slots (`multiplayer.first_owned_slot`
/// and `last_owned_slot`).
pub(crate) const OWNED_SLOTS: (f64, f64) = (0.0, 9.0);

/// A second, between two choices of the bots' owners.
const SECOND: f64 = 1000.0;

/// The distance within which a player may own a bot, over `game_scale`.
const OWNER_DISTANCE: f64 = 400.0;

/// Bots whose voice the client stops, picked at random.
const VOICE_PICKS: f64 = 5.0;

/// The digits of radix 36.
const RADIX_DIGITS: &str = "0123456789abcdefghijklmnopqrstuvwxyz";

/// The radix of the skin's part numbers.
const RADIX: f64 = 36.0;

/// The prefix of a custom part, and its sign in the snapshot.
const CUSTOM_PART: char = 'c';

/// The sign of a custom part in the snapshot.
const CUSTOM_SIGN: char = '-';

/// The names of the local player's properties the network keeps, in
/// order (`multiplayer.sent_properties_list`): the team, the skin, the
/// ten weapon slots and the gun in hand.
const PROPERTY_COUNT: usize = 13;

/// `multiplayer.queue_event(RELIABLE_EXEC_TRIGGER, trigger, region, "")`:
/// a region the local player used runs its trigger for the others; the
/// message waits for the next state ([`send_state`]), where a connection
/// exists (the player-hosted one or the match's) and the local player is
/// no spectator (a spectator may send only a few other messages). The
/// original throws on a message of another type, which this never is.
pub(crate) fn queue_exec_trigger(state: &mut State, trigger: f64, region: f64) {
    let multiplayer = &mut state.multiplayer;
    let has_connection =
        multiplayer.pending_connection.is_some() || multiplayer.lobby_connection.is_some();
    if !has_connection {
        return;
    }
    if state.mp_spectator {
        return;
    }
    multiplayer.queued_events.push(Vec::from([
        SendPart::Number(MessageType::ExecTrigger.number()),
        SendPart::Text(encode_number(trigger, false)),
        SendPart::Text(encode_number(region, false)),
        SendPart::Text(String::new()),
    ]));
}

/// The state of the local player sent on connection `index` before a
/// packet, when it is the connection the game talks to, the state is
/// not paused, the local player plays (not a spectator, alive in the
/// world) and its level started.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a fallen body with a
/// missing atom) or the translation ends: the server's state and a
/// custom fractional skin part.
///
/// # Incomplete
/// Not translated, so this stops where the original runs it: the
/// server's state.
#[expect(
    clippy::too_many_lines,
    clippy::float_cmp,
    reason = "One statement per line of the original; exact comparisons"
)]
pub fn send_state(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    index: usize,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let _ = events;
    let stop = |kind| NetworkStop::new(kind, Site::SendState);
    let is_server_side = state
        .multiplayer
        .connections
        .get(index)
        .is_some_and(|connection| connection.server_side);
    if is_server_side {
        return Err(stop(StopKind::Untranslated));
    }
    if state.multiplayer.pending_connection.is_some() {
        return Err(NetworkStop::new(
            StopKind::Untranslated,
            Site::PlayerHostedConnection,
        ));
    }
    let talking = state.multiplayer.lobby_connection;
    if state.multiplayer.sync_paused || talking != Some(index) {
        return Ok(());
    }
    let myid = state.mp_myid;
    let Some(me_index) = slot(myid).filter(|found| *found < world.mens.len()) else {
        return Ok(());
    };
    if state.mp_spectator {
        return Ok(());
    }
    let me = world
        .mens
        .get(me_index)
        .ok_or(stop(StopKind::Callee))?
        .clone();
    if !me.io || !state.main_timeline.mp_level_started {
        return Ok(());
    }
    let mut parts: Vec<SendPart> = Vec::new();
    let text = |value: f64| SendPart::Text(encode_number(value, false));
    let short = |value: f64| SendPart::Text(encode_number(value, true));
    let stability = js_round(me.stability * FULL_STABILITY);
    let speed_scale = NETWORK_SPEED_SCALE;
    if stability == FULL_STABILITY {
        parts.push(SendPart::Text(String::new()));
    } else {
        parts.push(text(stability));
    }
    parts.push(text(me.position_horizontal));
    parts.push(text(me.position_vertical));
    parts.push(short(me.tox * speed_scale));
    parts.push(short(me.toy * speed_scale));
    let mut limbs: Vec<String> = Vec::new();
    if stability < FULL_STABILITY {
        let (all, without_body) = LIMB_ATOMS;
        let count = if me.hp_body <= 0.0 {
            all
        } else {
            without_body
        };
        let mut local = 0.0;
        while local < count {
            let atom =
                crate::wave_damage::player_local_atom_id_toglobal_atom_id(world, local, me_index)
                    .ok_or(stop(StopKind::Callee))?;
            if atom == Some(-1.0) {
                return Err(NetworkStop::new(StopKind::Throws, Site::SendStateAtom));
            }
            let at = atom.and_then(slot);
            let atoms = &world.atoms;
            let value = |list: &[f64]| {
                at.and_then(|found| list.get(found).copied())
                    .unwrap_or(f64::NAN)
            };
            limbs.push(encode_number(
                value(&atoms.ax) - me.position_horizontal,
                false,
            ));
            limbs.push(encode_number(
                value(&atoms.ay) - me.position_vertical,
                false,
            ));
            limbs.push(encode_number(
                (value(&atoms.atox) - me.tox) * speed_scale,
                true,
            ));
            limbs.push(encode_number(
                (value(&atoms.atoy) - me.toy) * speed_scale,
                true,
            ));
            local += 1.0;
        }
    }
    parts.push(SendPart::Text(limbs.join(&String::from(PART_SEPARATOR))));
    parts.push(text(js_ceil(me.hea)));
    parts.push(text(me.tarx - me.position_horizontal));
    parts.push(text(me.tary - me.position_vertical));
    let (first_slot, last_slot) = OWNED_SLOTS;
    let slot_count = last_slot - first_slot + 1.0;
    let flags = pack_flags(
        |flag| {
            if flag < slot_count {
                let owned = slot(first_slot + flag)?;
                let Some(gun) = me.weapon_slots.get(owned).copied().flatten() else {
                    return Some(false);
                };
                let ready = world.guns.get(slot(gun)?)?.ready;
                return Some(!ready);
            }
            if flag == slot_count {
                return Some(me.act_fire);
            }
            if flag == slot_count + 1.0 {
                return Some(me.act_movex == 1.0);
            }
            if flag == slot_count + 2.0 {
                return Some(me.act_movex == -1.0);
            }
            if flag == slot_count + 3.0 {
                return Some(me.act_movey == 1.0);
            }
            if flag == slot_count + 4.0 {
                return Some(me.act_movey == -1.0);
            }
            Some(false)
        },
        slot_count + 5.0,
    )
    .ok_or(NetworkStop::new(StopKind::Throws, Site::SendStateFlags))?;
    parts.push(SendPart::Text(flags));
    let held = slot(me.curwea).and_then(|found| world.guns.get(found));
    match held {
        Some(gun) => parts.push(text(gun.floatframe)),
        None => parts.push(SendPart::Text(String::new())),
    }
    if me.holding_vehicle == -1.0 {
        parts.push(SendPart::Text(String::new()));
    } else {
        parts.push(text(me.holding_vehicle));
    }
    parts.push(text(js_ceil(me.hp_head)));
    parts.push(text(js_ceil(me.hp_body)));
    parts.push(text(js_ceil(me.hp_arms)));
    parts.push(text(js_ceil(me.hp_legs)));
    if me.hea > 0.0 {
        if me.sit > 0.0 {
            parts.push(text(me.sit * SIT_SCALE));
        } else {
            parts.push(SendPart::Text(String::new()));
        }
    } else {
        let cause = match me.lastshotbygun {
            crate::last_shot_by_gun::LastShotByGun::Number(number) => number,
            crate::last_shot_by_gun::LastShotByGun::Text(cause) => {
                crate::script_value::string_to_number(cause)
            }
        };
        parts.push(text(cause));
    }
    let (falling_dying, falling, dying, neither) = FALL_CODES;
    let fall = match (me.key_fall, me.dying) {
        (true, true) => falling_dying,
        (true, false) => falling,
        (false, true) => dying,
        (false, false) => neither,
    };
    parts.push(SendPart::Text(String::from(fall)));
    let entries = projectile_entries(world, myid, speed_scale);
    parts.push(SendPart::Text(entries.join(&String::from(PART_SEPARATOR))));
    let clock_now = clock.performance_now();
    parts.push(text(clock_now - state.multiplayer.sync_clock_base));
    parts.push(text(me.respawns));
    let record = level.characters.get(me_index).cloned().unwrap_or_default();
    let values = property_values(&me, &record)?;
    let mut changed: Vec<SendPart> = Vec::new();
    for (position, value) in values.into_iter().enumerate() {
        let kept = state
            .multiplayer
            .sent_properties
            .get(position)
            .cloned()
            .flatten()
            .unwrap_or_default();
        if value != kept {
            if value == NetworkValue::Undefined {
                continue;
            }
            let number = crate::atom::index_value(position).ok_or(stop(StopKind::Callee))?;
            changed.push(text(number));
            changed.push(SendPart::Text(json_text(&value)));
            let list = &mut state.multiplayer.sent_properties;
            while list.len() <= position {
                list.push(None);
            }
            if let Some(entry) = list.get_mut(position) {
                *entry = Some(value);
            }
        }
    }
    if !changed.is_empty() {
        let mut message = Vec::new();
        message.push(SendPart::Number(
            MessageType::MyPlayerPropertiesChanged.number(),
        ));
        message.extend(changed);
        crate::multiplayer::connection::send(state, index, true, &message, None, clock)?;
    }
    let queued = core::mem::take(&mut state.multiplayer.queued_events);
    let mut sent: Vec<&Vec<SendPart>> = Vec::new();
    for message in &queued {
        if queued.len() > 1 {
            if sent.contains(&message) {
                continue;
            }
            sent.push(message);
        }
        crate::multiplayer::connection::send(state, index, true, message, None, clock)?;
    }
    if state.main_timeline.level_start.network_report_allowed && !state.network_report.is_empty() {
        let message = report_message(&state.network_report, speed_scale);
        crate::multiplayer::connection::send(
            state,
            index,
            true,
            &message,
            Some(crate::multiplayer::connection::ReplyCallback::NetworkReport),
            clock,
        )?;
        state.network_report.clear();
        state.main_timeline.level_start.network_report_allowed = false;
    }
    let time = clock.date_now();
    if time > state.multiplayer.bot_owners_after {
        state.multiplayer.bot_owners_after = time + SECOND;
        choose_bot_owners(state, world, level);
    }
    let mut pick = 0.0;
    while pick < VOICE_PICKS {
        let count = crate::atom::index_value(world.mens.len()).ok_or(stop(StopKind::Callee))?;
        let random = state.random().ok_or(stop(StopKind::Callee))?;
        let picked = js_floor(random * count);
        let bot = slot(picked).and_then(|found| world.mens.get(found));
        if let Some(bot) = bot {
            let owner = level
                .characters
                .get(slot(picked).unwrap_or_default())
                .map_or(f64::NAN, |found| found.sync_owner);
            if !bot.isplayer && bot.io && owner == myid {
                let at = slot(picked).ok_or(stop(StopKind::Callee))?;
                send_bot_state(state, world, level, at, clock)?;
            }
        } else {
            return Err(NetworkStop::new(StopKind::Throws, Site::SendStateBotVoice));
        }
        pick += 1.0;
    }
    crate::multiplayer::connection::send(state, index, false, &parts, None, clock)
}

/// The delays between two states of a bot, in milliseconds: alive, and
/// dead.
const BOT_STATE_DELAYS: (f64, f64) = (100.0, 3000.0);

/// The scale of a bot's random timers in its state.
const RANDOM_SCALE: f64 = 1000.0;

/// The bot's `stop_voice`, which sends its state: where the delay since
/// its last state passed (100 ms, 3 s while it has no health),
/// `RELIABLE_AI_STATE_SYNC` with its number and, while it has health,
/// its health rounded up, its place, its speed scaled for the network,
/// its target, its hunt, its action and its random timers; else with 0.
/// The time of the last state is the closure's own local, kept by the
/// character ([`crate::map_load::character::CharacterRecord`]).
///
/// # Errors
/// [`NetworkStop`] where the bot is missing or the send stops.
fn send_bot_state(
    state: &mut State,
    world: &World,
    level: &mut Level,
    at: usize,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let missing = NetworkStop::new(StopKind::Callee, Site::SendStateBotVoice);
    let bot = world.mens.get(at).ok_or(missing)?;
    let (alive_delay, dead_delay) = BOT_STATE_DELAYS;
    let mut delay = alive_delay;
    if bot.hea <= 0.0 {
        delay = dead_delay;
    }
    let time = clock.date_now();
    let record = level.characters.get(at).ok_or(missing)?;
    if time <= record.voice_stop_time + delay {
        return Ok(());
    }
    let kind = SendPart::Number(MessageType::AiStateSync.number());
    let encoded = crate::multiplayer::encoded;
    let message = if bot.hea > 0.0 {
        Vec::from([
            kind,
            encoded(bot.idd),
            encoded(js_ceil(bot.hea)),
            encoded(bot.position_horizontal),
            encoded(bot.position_vertical),
            encoded(bot.tox * NETWORK_SPEED_SCALE),
            encoded(bot.toy * NETWORK_SPEED_SCALE),
            encoded(bot.tarx),
            encoded(bot.tary),
            encoded(bot.hunt),
            encoded(bot.botaction),
            encoded(bot.rand * RANDOM_SCALE),
            encoded(bot.rand2 * RANDOM_SCALE),
            encoded(bot.rand3 * RANDOM_SCALE),
            encoded(bot.randtim),
        ])
    } else {
        Vec::from([kind, encoded(bot.idd), encoded(0.0)])
    };
    crate::multiplayer::event(state, &message, clock)?;
    level.characters.get_mut(at).ok_or(missing)?.voice_stop_time = time;
    Ok(())
}

/// The entries of the local player's projectiles, at most 16: each
/// projectile of the list that is on the stage (a slot that holds one: a
/// projectile leaves the stage as its slot empties), numbered for the
/// network, shown and fired by the local player gives its number, its
/// place and speed (its atom's for one riding an atom), its turn and ten
/// times its power.
fn projectile_entries(world: &World, myid: f64, speed_scale: f64) -> Vec<String> {
    let mut entries: Vec<String> = Vec::new();
    let mut count = 0.0;
    for projectile in world.puls.iter().flatten() {
        let is_skipped = projectile.network_id == ScriptValue::Undefined
            || !projectile.visible
            || !same_number(projectile.master, myid);
        if is_skipped {
            continue;
        }
        entries.push(encode_number(projectile.network_id.to_number(), false));
        let attached = projectile.attached;
        if same_number(attached, -1.0) {
            entries.push(encode_number(projectile.position_horizontal, false));
            entries.push(encode_number(projectile.position_vertical, false));
            entries.push(encode_number(projectile.spx * speed_scale, true));
            entries.push(encode_number(projectile.spy * speed_scale, true));
        } else {
            let at = slot(attached);
            let value = |list: &[f64]| {
                at.and_then(|found| list.get(found).copied())
                    .unwrap_or(f64::NAN)
            };
            let atoms = &world.atoms;
            entries.push(encode_number(value(&atoms.ax), false));
            entries.push(encode_number(value(&atoms.ay), false));
            entries.push(encode_number(value(&atoms.atox) * speed_scale, false));
            entries.push(encode_number(value(&atoms.atoy) * speed_scale, false));
        }
        entries.push(encode_number(projectile.rotation, false));
        entries.push(encode_number(projectile.power * POWER_SCALE, false));
        count += 1.0;
        if count >= PROJECTILE_ENTRIES {
            break;
        }
    }
    entries
}

/// `first === second` of two numbers.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn same_number(first: f64, second: f64) -> bool {
    first == second
}

/// The projectiles a state sends at most (`multiplayer.max_projectiles_per_sync`).
pub(crate) const PROJECTILE_ENTRIES: f64 = 16.0;

/// The factor of a projectile's power in its entry.
pub(crate) const POWER_SCALE: f64 = 10.0;

/// The message of the damage report: its type, the reply callback's
/// place, then for each character in key order its key, the explosion's
/// point, its pushes and stability damage, its health and limb damage,
/// what made it, its respawns and its atoms, each atom with its key,
/// pushes and blood speeds.
fn report_message(
    report: &[crate::multiplayer::report::ReportEntry],
    speed_scale: f64,
) -> Vec<SendPart> {
    let text = |value: f64| SendPart::Text(encode_number(value, false));
    let short = |value: f64| SendPart::Text(encode_number(value, true));
    let key_number = crate::script_value::string_to_number;
    let mut message = Vec::new();
    message.push(SendPart::Number(
        MessageType::DamagePlayersViaExplosion.number(),
    ));
    message.push(SendPart::CallbackSlot);
    let order =
        crate::multiplayer::report::key_order(report.iter().map(|entry| entry.key.as_str()));
    for position in order {
        let Some(entry) = report.get(position) else {
            continue;
        };
        let source = match entry.thisis {
            Some(crate::last_shot_by_gun::LastShotByGun::Number(number)) => number,
            Some(crate::last_shot_by_gun::LastShotByGun::Text(cause)) => key_number(cause),
            None => f64::NAN,
        };
        message.push(text(key_number(&entry.key)));
        message.push(text(entry.explosion_x.unwrap_or(f64::NAN)));
        message.push(text(entry.explosion_y.unwrap_or(f64::NAN)));
        message.push(short(entry.tox * speed_scale));
        message.push(short(entry.toy * speed_scale));
        message.push(short(entry.stability_damage * FULL_STABILITY));
        message.push(text(entry.hea_damage));
        message.push(short(entry.hp_head_damage));
        message.push(short(entry.hp_arms_damage));
        message.push(short(entry.hp_legs_damage));
        message.push(short(entry.hp_body_damage));
        message.push(text(source));
        message.push(text(entry.respawns));
        let count = u32::try_from(entry.affected_atoms.len()).map_or(f64::MAX, f64::from);
        message.push(text(count));
        let atoms = crate::multiplayer::report::key_order(
            entry.affected_atoms.iter().map(|(key, _)| key.as_str()),
        );
        for at in atoms {
            let Some((key, atom)) = entry.affected_atoms.get(at) else {
                continue;
            };
            message.push(text(key_number(key)));
            message.push(short(atom.tox * speed_scale));
            message.push(short(atom.toy * speed_scale));
            message.push(short(atom.particles_tox * speed_scale));
            message.push(short(atom.particles_toy * speed_scale));
        }
    }
    message
}

/// Once a second: each bot's owner is the nearest living player within
/// 400 units over the zoom (or hunting it), -1 for none.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn choose_bot_owners(state: &State, world: &World, level: &mut Level) {
    for (bot_index, bot) in world.mens.iter().enumerate() {
        if bot.isplayer {
            continue;
        }
        let mut owner = -1.0;
        let mut nearest = f64::INFINITY;
        let mut candidate = 0.0;
        while candidate < state.slots_total {
            let player = slot(candidate).and_then(|found| world.mens.get(found));
            if let Some(player) = player
                && player.io
                && player.isplayer
                && player.hea > 0.0
            {
                let distance = crate::physics::dist2_d(
                    player.position_horizontal,
                    player.position_vertical,
                    bot.position_horizontal,
                    bot.position_vertical,
                );
                if (distance < OWNER_DISTANCE / state.game_scale || player.hunt == candidate)
                    && distance < nearest
                {
                    nearest = distance;
                    owner = candidate;
                }
            }
            candidate += 1.0;
        }
        if let Some(record) = level.characters.get_mut(bot_index) {
            record.sync_owner = owner;
        }
    }
}

/// The values of the kept properties, in order: `team`, `skin_snapshot`,
/// `slot0` to `slot9` (their getters return the slot's gun, -1 for none)
/// and `curwea`.
fn property_values(
    me: &crate::contact::Player,
    record: &CharacterRecord,
) -> Result<Vec<NetworkValue>, NetworkStop> {
    let mut values = Vec::with_capacity(PROPERTY_COUNT);
    values.push(NetworkValue::Number(me.team));
    values.push(NetworkValue::Text(skin_snapshot(me, record)?));
    for gun in me.weapon_slots {
        values.push(NetworkValue::Number(gun.unwrap_or(-1.0)));
    }
    values.push(NetworkValue::Number(me.curwea));
    Ok(values)
}

/// `JSON.stringify` of a kept value.
fn json_text(value: &NetworkValue) -> String {
    match value {
        NetworkValue::Undefined => String::new(),
        NetworkValue::Null => String::from("null"),
        NetworkValue::Boolean(flag) => String::from(boolean_text(*flag)),
        NetworkValue::Number(number) => json_number(*number),
        NetworkValue::Text(text) => json_string(text),
    }
}

/// `JSON.stringify` of a number: `null` for NaN and the infinities.
fn json_number(number: f64) -> String {
    if number.is_finite() {
        crate::number_text::number_to_string(number)
    } else {
        String::from("null")
    }
}

/// `String(flag)`.
const fn boolean_text(flag: bool) -> &'static str {
    if flag {
        "true"
    } else {
        "false"
    }
}

/// `JSON.stringify` of a text: quoted, with `"`, `\` and the control
/// characters escaped.
fn json_string(text: &str) -> String {
    let mut written = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => written.push_str("\\\""),
            '\\' => written.push_str("\\\\"),
            '\u{8}' => written.push_str("\\b"),
            '\u{c}' => written.push_str("\\f"),
            '\n' => written.push_str("\\n"),
            '\r' => written.push_str("\\r"),
            '\t' => written.push_str("\\t"),
            control if u32::from(control) < 0x20 => {
                let _ = write!(written, "\\u{:04x}", u32::from(control));
            }
            other => written.push(other),
        }
    }
    written.push('"');
    written
}

/// The skin's text the getter `skin_snapshot` builds: the palette, the
/// voice's name, then the character and each part model in radix 36, a
/// custom part `c<number>` as `-<number in radix 36>`.
///
/// # Errors
/// Where the original throws (an `undefined` part) or the translation
/// ends (a part that is not a whole number).
pub fn skin_snapshot(
    me: &crate::contact::Player,
    record: &CharacterRecord,
) -> Result<String, NetworkStop> {
    let mut fields: Vec<String> = Vec::new();
    fields.push(record.palette.concat());
    fields.push(String::from(record.voice));
    let models: &PartModels = &me.models;
    let parts = [
        character_value(me),
        models.head.clone(),
        models.leg1_upper.clone(),
        models.leg1_middle.clone(),
        models.leg1_lower.clone(),
        models.leg2_upper.clone(),
        models.leg2_middle.clone(),
        models.leg2_lower.clone(),
        models.arm1_upper.clone(),
        models.arm1_lower.clone(),
        models.arm2_upper.clone(),
        models.arm2_lower.clone(),
        models.toe.clone(),
        models.body.clone(),
    ];
    for part in parts {
        fields.push(part_text(&part)?);
    }
    Ok(fields.join(&String::from(PART_SEPARATOR)))
}

/// One part of [`skin_snapshot`].
fn part_text(part: &CharacterValue) -> Result<String, NetworkStop> {
    match part {
        CharacterValue::Text(text) if text.starts_with(CUSTOM_PART) => {
            let number = crate::script_text::parse_int(text.get(1..).unwrap_or_default());
            let mut written = String::from(CUSTOM_SIGN);
            written.push_str(&radix_text(number)?);
            Ok(written)
        }
        CharacterValue::Text(text) => Ok(text.clone()),
        CharacterValue::Script(ScriptValue::Number(number)) => radix_text(*number),
        CharacterValue::Script(ScriptValue::Boolean(flag)) => Ok(String::from(boolean_text(*flag))),
        CharacterValue::Script(ScriptValue::Undefined | ScriptValue::Null) => {
            Err(NetworkStop::new(StopKind::Throws, Site::SkinSnapshot))
        }
    }
}

/// `number.toString(36)` of a whole number (and of NaN and the
/// infinities).
#[expect(clippy::float_cmp, reason = "A whole number is its own floor")]
fn radix_text(number: f64) -> Result<String, NetworkStop> {
    if number.is_nan() {
        return Ok(String::from("NaN"));
    }
    if number.is_infinite() {
        let text = if number > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        };
        return Ok(String::from(text));
    }
    if js_floor(number) != number {
        return Err(NetworkStop::new(StopKind::Untranslated, Site::SkinSnapshot));
    }
    let digits: Vec<char> = RADIX_DIGITS.chars().collect();
    let mut rest = if number < 0.0 {
        -number
    } else {
        number
    };
    let mut written = String::new();
    loop {
        let digit = rest % RADIX;
        let character = slot(digit)
            .and_then(|found| digits.get(found).copied())
            .ok_or(NetworkStop::new(StopKind::Callee, Site::SkinSnapshot))?;
        written.insert(0, character);
        rest = js_floor(rest / RADIX);
        if rest <= 0.0 {
            break;
        }
    }
    if number < 0.0 {
        written.insert(0, '-');
    }
    Ok(written)
}
