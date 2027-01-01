//! The handler of a reliable message a client receives
//! (`Multiplayer.handle_message`): the reply to a request runs the
//! request's callback, the server's ping is answered, and the messages
//! of other players the server relays change the match.
use crate::atom::{World, slot};
use crate::contact::{Events, State};
use crate::main_timeline::FrameLabel;
use crate::map_load::level::Level;
use crate::multiplayer::codec::{Escapes, FIELD_SEPARATOR, decode_number, unescape};
use crate::multiplayer::connection::{Message, ReplyCallback, connection_mut, send};
use crate::multiplayer::decode_field;
use crate::multiplayer::{
    MessageLogEntry, MessageType, NetworkClock, NetworkStop, SendPart, StopKind,
};
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;

/// The age past which the tracked message log keeps only its newer half.
const LOG_AGE: f64 = 120_000.0;

/// The answer of a request, the handler's inner function: a reply carrying
/// the request's callback number and `args`; a second answer throws.
struct Answer {
    /// The handler answered already.
    answered: bool,
}

impl Answer {
    /// Send the reply of `callback` with `args`.
    fn answer(
        &mut self,
        state: &mut State,
        index: usize,
        callback: Option<&str>,
        args: &[String],
        clock: &mut impl NetworkClock,
    ) -> Result<(), NetworkStop> {
        if self.answered {
            if state.multiplayer.is_server {
                return Ok(());
            }
            return Err(NetworkStop::new(StopKind::Throws, Site::AnswerTwice));
        }
        self.answered = true;
        let Some(callback) = callback else {
            return Err(NetworkStop::new(StopKind::Throws, Site::AnswerTwice));
        };
        let mut parts = Vec::new();
        parts.push(SendPart::Number(MessageType::Response.number()));
        parts.push(SendPart::Text(String::from(callback)));
        for arg in args {
            parts.push(SendPart::Text(arg.clone()));
        }
        send(state, index, true, &parts, None, clock)
    }
}

/// The handler of the reliable message `message` of connection `index`
/// on a client: its fields are unescaped and its type read; the message
/// is logged while the game tracks the log. A reply runs and forgets its
/// callback; the server's ping is answered; a player-hosted match's
/// disconnection does nothing on a client; a player's first state
/// ([`crate::multiplayer::first_sync::first_sync_response`]) and a
/// player's death ([`crate::multiplayer::player_dies::player_dies`]) are
/// applied. The other messages the
/// server relays from a player wait while the level is not shown; then
/// their player is the slot they carry, and a respawn or resurrection
/// sets its player's count of respawns; another player's also places
/// and heals it ([`respawn_other`]).
///
/// # Errors
/// [`NetworkStop`] where the original throws (a respawn of a slot with no
/// player) or the translation ends.
///
/// # Incomplete
/// The server's handling and every other message type are not
/// translated: they stop.
#[expect(clippy::float_cmp, reason = "The original compares types exactly")]
pub fn handle_message(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    message: &Message,
    index: usize,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let mut answer = Answer { answered: false };
    let is_server_side = connection_mut(state, index)?.server_side;
    let time = clock.date_now();
    let mut parts: Vec<String> = message
        .data
        .split(FIELD_SEPARATOR)
        .map(|part| unescape(part, Escapes::Both))
        .collect();
    let kind = decode_number(parts.first().map_or("", String::as_str));
    if let Some(first) = parts.first_mut() {
        *first = crate::number_text::number_to_string(kind);
    }
    if is_server_side {
        return Err(NetworkStop::new(
            StopKind::Untranslated,
            Site::ServerMessage,
        ));
    }
    let is_hosted = state
        .multiplayer
        .pending_connection
        .as_ref()
        .and_then(|pending| pending.index)
        == Some(index);
    let entry = MessageLogEntry {
        received: true,
        kind,
        parts: parts.clone(),
        time,
        is_hosted,
        details: Vec::new(),
    };
    let is_tracked = state.track_mp_logs != 0.0 && !state.track_mp_logs.is_nan();
    if is_tracked {
        let log = &mut state.multiplayer.message_log;
        log.push(entry);
        if log.first().is_some_and(|first| first.time < time - LOG_AGE) {
            let half = log.len() / 2;
            log.drain(..half);
        }
    }
    let part = |parts: &[String], at: usize| parts.get(at).cloned();
    match MessageType::of(kind) {
        Some(MessageType::Response) => {
            let number = decode_field(parts.get(1).map(String::as_str))?;
            let connection = connection_mut(state, index)?;
            let found = connection
                .callbacks
                .iter()
                .position(|(key, _)| *key == number);
            if let Some(at) = found {
                let (_, callback) = connection.callbacks.remove(at);
                let args: Vec<String> = parts.get(2..).map(<[String]>::to_vec).unwrap_or_default();
                run_callback(state, level, events, callback, &args, clock)?;
            }
            Ok(())
        }
        Some(MessageType::Ping) => {
            let callback = part(&parts, 1);
            answer.answer(state, index, callback.as_deref(), &[], clock)
        }
        Some(MessageType::P2pDisconnect) => Ok(()),
        Some(MessageType::FirstSyncResponse) => {
            crate::multiplayer::first_sync::first_sync_response(
                state, world, level, events, index, &parts, is_tracked, clock,
            )
        }
        Some(MessageType::ServiceMessage) => {
            crate::multiplayer::server_messages::service_message(state, events, index, &parts)
        }
        Some(MessageType::PlayerScoreUpdate) => {
            crate::multiplayer::server_messages::update_score(state, level, index, &parts)
        }
        Some(MessageType::YouAreStillDead) => {
            crate::multiplayer::server_messages::still_dead(state, world, index)
        }
        Some(MessageType::PlaySound) => {
            crate::multiplayer::server_messages::play_sound(state, events, index, &parts)
        }
        Some(MessageType::MatchInfoPartialUpdate) => {
            crate::multiplayer::match_update::match_info_partial_update(
                state, world, level, events, &parts, clock,
            )
        }
        Some(MessageType::PlayerDies) => crate::multiplayer::player_dies::player_dies(
            state, world, level, events, &parts, is_tracked, clock,
        ),
        Some(
            MessageType::Authenticate
            | MessageType::GetMatchList
            | MessageType::CreateMatch
            | MessageType::ReportUser
            | MessageType::EndorseUser
            | MessageType::KickUser
            | MessageType::BanUser
            | MessageType::JoinMatch
            | MessageType::P2pPlayerSlotChanged
            | MessageType::P2pRequireHostersConnectionInfo
            | MessageType::P2pClientsConnectionInfoReply
            | MessageType::MapChunk
            | MessageType::MatchJoinResponse
            | MessageType::ClientReadyForFirstSync
            | MessageType::P2pChatAdminCommand
            | MessageType::P2pMapChanged
            | MessageType::Task
            | MessageType::TaskAsync
            | MessageType::EnterRespawnQueue,
        ) => Err(NetworkStop::new(
            StopKind::Untranslated,
            Site::ClientMessage,
        )),
        Some(
            MessageType::MyPlayerPropertiesChanged
            | MessageType::ExecTrigger
            | MessageType::Respawn
            | MessageType::GrenadeThrow
            | MessageType::HitPlayer
            | MessageType::DamagePlayersViaExplosion
            | MessageType::HealPlayer
            | MessageType::ProjectileCreate
            | MessageType::ProjectileRemove
            | MessageType::Barrel
            | MessageType::ThrowGun
            | MessageType::HitGrenade
            | MessageType::HitShield
            | MessageType::Chat
            | MessageType::ListMeAsHost
            | MessageType::Resurrect
            | MessageType::SwordAttack
            | MessageType::VarSync
            | MessageType::FlowAt
            | MessageType::AiStateSync
            | MessageType::AiHealthSync,
        )
        | None => relayed(
            state,
            world,
            level,
            events,
            message,
            (index, kind),
            &mut parts,
            clock,
        ),
    }
}

/// A reply's callback with the reply's fields after its number.
fn run_callback(
    state: &mut State,
    level: &mut Level,
    events: &mut Events,
    callback: ReplyCallback,
    args: &[String],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    match callback {
        ReplyCallback::LeaveMatch => crate::multiplayer::leave::answer(state, events, args, clock)?,
        ReplyCallback::RespawnQueue { load_count } => {
            crate::respawn::queue::answer_respawn_queue(
                state,
                level,
                load_count,
                args.first().map(String::as_str),
                &mut || clock.date_now(),
            );
        }
        ReplyCallback::Nothing => {}
        ReplyCallback::NetworkReport => {
            state.main_timeline.level_start.network_report_allowed = true;
        }
    }
    Ok(())
}

/// The sender's part of a relayed message: `parts.splice(1,1)[0]`, or
/// `parts[1]` where the message keeps it (a player's properties).
fn sender_part(parts: &mut Vec<String>, is_kept: bool) -> Option<String> {
    if is_kept {
        return parts.get(1).cloned();
    }
    if parts.len() > 1 {
        return Some(parts.remove(1));
    }
    None
}

/// The messages the server relays from a player, on a client, after the
/// hosted-match connection check.
#[expect(clippy::float_cmp, reason = "The original compares types exactly")]
fn relayed(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    message: &Message,
    (index, kind): (usize, f64),
    parts: &mut Vec<String>,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    if crate::multiplayer::should_ignore_hosted_message(
        &state.multiplayer,
        index,
        kind,
        Site::RelayedMatchDetails,
    )? {
        return Ok(());
    }
    if FrameLabel::from_frame(state.main_timeline_frame) != Some(FrameLabel::Gaming) {
        state
            .multiplayer
            .queued_messages
            .push((message.clone(), index));
        return Ok(());
    }
    let is_properties = kind == MessageType::MyPlayerPropertiesChanged.number();
    let removed = sender_part(parts, is_properties);
    let sender = decode_field(removed.as_deref())?;
    let is_placeholder = slot(sender)
        .and_then(|found| {
            state
                .main_timeline
                .level_start
                .placeholder_players
                .get(found)
                .map(Option::is_some)
        })
        .unwrap_or(false);
    if kind == MessageType::Chat.number() {
        let Some(at) = slot(sender).filter(|found| is_placeholder || *found < world.mens.len())
        else {
            return Err(NetworkStop::new(StopKind::Throws, Site::RelayedSender));
        };
        return crate::multiplayer::relayed::chat(
            state,
            world,
            level,
            events,
            (sender, at),
            parts,
            clock,
        );
    }
    if is_placeholder {
        return Err(NetworkStop::new(
            StopKind::Untranslated,
            Site::RelayedMessage,
        ));
    }
    let Some(player_index) = slot(sender).filter(|found| *found < world.mens.len()) else {
        return Err(NetworkStop::new(StopKind::Throws, Site::RelayedSender));
    };
    if is_properties {
        return crate::multiplayer::relayed::properties_changed(
            state,
            world,
            level,
            events,
            player_index,
            parts,
            clock,
        );
    }
    let is_respawn =
        kind == MessageType::Respawn.number() || kind == MessageType::Resurrect.number();
    if !is_respawn {
        let sender_idd = world
            .mens
            .get(player_index)
            .map_or(f64::NAN, |player| player.idd);
        return match MessageType::of(kind) {
            Some(MessageType::ProjectileCreate) => crate::multiplayer::relayed::projectile_create(
                state,
                world,
                events,
                (sender, player_index),
                parts,
                clock,
            ),
            Some(MessageType::HitPlayer) => crate::multiplayer::relayed::hit_player(
                state, world, level, events, sender, parts, clock,
            ),
            Some(MessageType::ProjectileRemove) => {
                crate::multiplayer::relayed::projectile_remove(state, world, sender_idd, parts)
            }
            Some(MessageType::Barrel) => {
                crate::multiplayer::relayed::barrel(state, world, events, sender, parts, clock)
            }
            Some(MessageType::ExecTrigger) => crate::multiplayer::relayed::exec_trigger(
                state, world, level, events, sender, parts, clock,
            ),
            Some(MessageType::AiStateSync) => {
                crate::multiplayer::relayed::bot_state(state, world, events, parts, clock)
            }
            Some(MessageType::DamagePlayersViaExplosion) => {
                crate::multiplayer::relayed::damage_via_explosion(
                    state, world, events, sender, parts, clock,
                )
            }
            _ => Err(NetworkStop::new(
                StopKind::Untranslated,
                Site::RelayedMessage,
            )),
        };
    }
    let field = |at: usize| decode_field(parts.get(at).map(String::as_str));
    let horizontal = field(1)?;
    let vertical = field(2)?;
    let respawns = field(4)?;
    if let Some(player) = world.mens.get_mut(player_index) {
        player.respawns = respawns;
    }
    let health = field(3)?;
    let is_other = sender != state.mp_myid || state.mp_spectator;
    if is_other {
        respawn_other(
            state,
            world,
            events,
            (sender, player_index),
            kind,
            (horizontal, vertical, health),
            clock,
        )?;
    }
    Ok(())
}

/// Another player's respawn or resurrection the server relays: its
/// clips are copied to fade; a respawn shows its effect and puts each of
/// its ten atoms at the point, still, bloodless and with no interpolation
/// or kept position; then its kept health is forgotten, its health and
/// each limb's take the sent health, and its broken limbs are mended or
/// broken by that health (`hurt_nopain`).
///
/// # Errors
/// [`NetworkStop`] where a translated callee stops, and where an atom of
/// the player is `-1` or `undefined` (the original writes the arrays'
/// properties of that name, which this crate does not keep).
#[expect(clippy::float_cmp, reason = "The original compares types exactly")]
fn respawn_other(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (sender, player_index): (f64, usize),
    kind: f64,
    (horizontal, vertical, health): (f64, f64, f64),
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::RelayedRespawn);
    events.push(crate::contact::Event::CopyCharacterClip(sender));
    if kind == MessageType::Respawn.number() {
        let (effect_kind, first, second) = crate::respawn::respawn_at::RESPAWN_EFFECT;
        crate::effect::effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            effect_kind,
            first,
            second,
        )
        .ok_or(callee)?;
        let mut local = 0.0;
        while local < CHARACTER_ATOMS {
            let atom = crate::wave_damage::player_local_atom_id_toglobal_atom_id(
                world,
                local,
                player_index,
            )
            .ok_or(callee)?;
            let Some(index) = atom
                .and_then(slot)
                .filter(|found| *found < world.atoms.ax.len())
            else {
                return Err(NetworkStop::new(
                    StopKind::Untranslated,
                    Site::RelayedRespawnAtom,
                ));
            };
            let atoms = &mut world.atoms;
            for (list, value) in [
                (&mut atoms.ax, horizontal),
                (&mut atoms.ay, vertical),
                (&mut atoms.lax, horizontal),
                (&mut atoms.lay, vertical),
                (&mut atoms.atox, 0.0),
                (&mut atoms.atoy, 0.0),
                (&mut atoms.ablood, 0.0),
            ] {
                *list.get_mut(index).ok_or(callee)? = value;
            }
            crate::interpolation::clear_atom_interpolation(world, atom).ok_or(callee)?;
            let buffer = &mut world.atom_pos_buffer;
            if index >= buffer.len() {
                buffer.resize(index.checked_add(1).ok_or(callee)?, None);
            }
            *buffer.get_mut(index).ok_or(callee)? = None;
            local += 1.0;
        }
    }
    crate::heal::forget_kept_health(state, sender);
    let player = world.mens.get_mut(player_index).ok_or(callee)?;
    player.hea = health;
    player.hp_head = player.hea;
    player.hp_body = player.hea;
    player.hp_arms = player.hea;
    player.hp_legs = player.hea;
    let clock = core::cell::RefCell::new(clock);
    let read = || clock.borrow_mut().timer();
    crate::limb_break::hurt_nopain(state, world, events, sender, &read).ok_or(callee)
}

/// The atoms of a character a respawn places.
const CHARACTER_ATOMS: f64 = 10.0;
