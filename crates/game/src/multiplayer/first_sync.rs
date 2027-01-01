//! The server's first state of a player of the match, on a client
//! (`RELIABLE_FIRST_SYNC_RESPONSE`): a connected player's character comes
//! in, takes the properties the server keeps of it (its skin through the
//! skin setter, its weapon slots through their setters) and spawns; a
//! disconnected one goes out.
use crate::atom::{World, slot};
use crate::contact::{Events, Player, State};
use crate::level_variables::VariableValue;
use crate::map_load::character::CharacterRecord;
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::map_load::level::Level;
use crate::multiplayer::{NetworkClock, NetworkStop, StopKind, decode_field};
use crate::placeholder_player::{
    GUI_KEY, HEALTH_KEY, IO_KEY, LOGIN_KEY, NICKNAME_KEY, PlaceholderPlayer, VISIBLE_KEY,
};
use crate::region::UseTarget;
use crate::script_value::ScriptValue;
use crate::site::Site;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// The keys the handler adds to the logged message's details.
mod details {
    /// `login`, the player's login.
    pub(super) const LOGIN: &str = "login";
    /// `nickname`, the player's name.
    pub(super) const NICKNAME: &str = "nickname";
    /// `sync_type`.
    pub(super) const SYNC_TYPE: &str = "sync_type";
    /// The login and name before they are known.
    pub(super) const UNKNOWN: &str = "?";
    /// The sync type of a connected player.
    pub(super) const CONNECTED: &str = "connected";
    /// The sync type of a disconnected player.
    pub(super) const DISCONNECTED: &str = "disconnected";
}

/// The chat lines of the handler.
mod lines {
    /// A player connects into a character that is no player.
    pub(super) const ACTOR_SLOT: &str =
        "Error: Player connects into actor slot. Converting actor into player";
    /// The start of a line about a player.
    pub(super) const START: &str = "<font color=\"#929292\">";
    /// A player is spectating.
    pub(super) const SPECTATING: &str = " is spectating</font>";
    /// A player connected.
    pub(super) const CONNECTED: &str = " connected</font>";
    /// A player stopped spectating.
    pub(super) const NO_LONGER_SPECTATING: &str = " is no longer spectating</font>";
    /// A player left.
    pub(super) const LEFT: &str = " left the game</font>";
}

/// The weapon slots a player owns, `slot0` to `slot9`
/// (`first_owned_slot` to `last_owned_slot`).
const OWNED_SLOTS: usize = 10;

/// The start of a weapon slot's property name.
const SLOT_PREFIX: &str = "slot";

/// The trigger initiator of a spectator's connection.
const NO_INITIATOR: f64 = -1.0;

/// The trigger of none.
const NO_TRIGGER: f64 = -1.0;

/// Where the handler stopped: the exception a callee recorded (the
/// original throws there), else a callee that stopped.
fn stopped(state: &mut State) -> NetworkStop {
    match crate::thrown::catch(state) {
        Some(exception) => NetworkStop::new(StopKind::Throws, exception.site),
        None => NetworkStop::new(StopKind::Callee, Site::FirstSync),
    }
}

/// A callee that found no value it needs.
const CALLEE: NetworkStop = NetworkStop::new(StopKind::Callee, Site::FirstSync);

/// A property the first state writes. Read the actual game field before
/// logging the incoming value: JavaScript compares that read with
/// `undefined`, not with a fixed list of names.
enum Field<'player> {
    Number(&'player mut f64),
    Flag(&'player mut bool),
    Text(&'player mut String),
    OptionalNumber(&'player mut Option<f64>),
    Script(&'player mut ScriptValue),
    Scale(&'player mut VariableValue),
    Slot(usize),
    SlotStorage(&'player mut Option<f64>),
    Skin,
    /// The read succeeds, but the value has no writable scalar field.
    Object,
    Missing,
}

impl Field<'_> {
    /// A missing atom or rating is `undefined`; an empty weapon slot
    /// reads the numeric sentinel for no gun and is still defined.
    fn is_undefined(&self) -> bool {
        matches!(
            self,
            Self::Missing
                | Self::OptionalNumber(None)
                | Self::Script(ScriptValue::Undefined)
                | Self::Scale(VariableValue::Undefined)
        )
    }
}

/// The keys used as text by the first state, and the build's names of
/// fields that the character constructor sets by identifier.
#[expect(clippy::too_many_lines, reason = "One binding per character property")]
fn field<'player>(
    player: &'player mut Player,
    record: &'player mut CharacterRecord,
    key: &str,
) -> Field<'player> {
    match key {
        "respawns" => Field::Number(&mut player.respawns),
        "kills" => Field::Number(&mut record.kills),
        "deaths" => Field::Number(&mut record.deaths),
        "nickname" => Field::Text(&mut record.nickname),
        "login" => Field::Text(&mut record.login_name),
        "auth_id" => Field::Number(&mut record.auth_id),
        "team" => Field::Number(&mut player.team),
        "curwea" => Field::Number(&mut player.curwea),
        "io" => Field::Flag(&mut player.io),
        "visible" | "_visible" => Field::Flag(&mut player.visible),
        "hea" => Field::Number(&mut player.hea),
        "hmax" => Field::Number(&mut player.hmax),
        "ping" => Field::Number(&mut player.ping),
        "scale" => Field::Scale(&mut player.scale),
        "stand" => Field::Flag(&mut player.stand),
        "x" => Field::Number(&mut player.position_horizontal),
        "y" => Field::Number(&mut player.position_vertical),
        "skill" => Field::OptionalNumber(&mut record.skill),
        "reputation" => Field::OptionalNumber(&mut record.reputation),
        "info" => Field::Script(&mut record.info),
        "sit" => Field::Number(&mut player.sit),
        "antigravity" => Field::Number(&mut player.antigravity),
        "tox" => Field::Number(&mut player.tox),
        "toy" => Field::Number(&mut player.toy),
        "tarx" => Field::Number(&mut player.tarx),
        "tary" => Field::Number(&mut player.tary),
        "armored" => Field::Number(&mut player.armored),
        "hunt" => Field::Number(&mut player.hunt),
        "botaction" => Field::Number(&mut player.botaction),
        "alpha" => Field::Number(&mut player.alpha),
        "pressure" => Field::Number(&mut player.pressure),
        "waiting" => Field::Number(&mut player.waiting),
        "rand" => Field::Number(&mut player.rand),
        "rand2" => Field::Number(&mut player.rand2),
        "rand3" => Field::Number(&mut player.rand3),
        "randtim" => Field::Number(&mut player.randtim),
        "char" => Field::Number(&mut player.char),
        "skin_snapshot" => Field::Skin,
        "effects" | "gui" | "voice" => Field::Object,
        crate::original_names::IS_PLAYER_KEY => Field::Flag(&mut player.isplayer),
        crate::original_names::IDD_KEY => Field::Number(&mut player.idd),
        crate::original_names::SKIN_ANIMATING_KEY => Field::Flag(&mut record.skin_animating),
        crate::original_names::SKIN_ANIMATION_TIME_KEY => {
            Field::Number(&mut record.skin_animation_time)
        }
        crate::original_names::NO_PSI_KEY => Field::Flag(&mut player.no_psi),
        crate::original_names::SWORD_LIFE_KEY => Field::Number(&mut player.sword_life),
        crate::original_names::FIRE_PENDING_KEY => Field::Flag(&mut player.fire_pending),
        crate::original_names::EXP_POTENTIAL_KEY => Field::Number(&mut record.exp_potential),
        crate::original_names::SIDE_KEY => Field::Number(&mut player.side),
        crate::original_names::REAL_HEA_KEY => Field::Number(&mut player.real_hea),
        crate::original_names::LAST_SHOOT_CHANCE_KEY => Field::Flag(&mut player.last_shoot_chance),
        crate::original_names::LIST_ONLY_KEY => Field::Flag(&mut player.list_only),
        crate::original_names::SYNC_OWNER_KEY => Field::Number(&mut record.sync_owner),
        crate::original_names::BOOST_KEY => Field::Number(&mut player.boost),
        crate::original_names::DEFIH_KEY => Field::Number(&mut player.defih),
        crate::original_names::VOICE_QUIET_UNTIL_KEY => {
            Field::Number(&mut player.voice_quiet_until)
        }
        crate::original_names::ANTIGRAVITY_RADIUS_KEY => {
            Field::Number(&mut player.antigravity_radius)
        }
        crate::original_names::CAN_BE_HIT_KEY => Field::Flag(&mut player.can_be_hit),
        crate::original_names::CAN_DROP_GUNS_KEY => Field::Flag(&mut player.can_drop_guns),
        crate::original_names::IS_GHOST_KEY => Field::Flag(&mut player.is_ghost),
        crate::original_names::JUMP_SCALE_KEY => Field::Number(&mut player.jump_scale),
        crate::original_names::SWORD_SPAM_STRENGTH_KEY => {
            Field::Number(&mut player.sword_spam_strength)
        }
        crate::original_names::MP_CONTROLLED_KEY => Field::Flag(&mut player.mp_controlled),
        crate::original_names::MP_PACKETS_KEY => Field::Number(&mut record.mp_packets),
        crate::original_names::ALIVE_PING_KEY => Field::Number(&mut record.mp_aliveping),
        crate::original_names::MP_X_KEY => Field::Number(&mut player.mp_x),
        crate::original_names::MP_Y_KEY => Field::Number(&mut player.mp_y),
        crate::original_names::MP_TOX_KEY => Field::Number(&mut player.mp_tox),
        crate::original_names::MP_TOY_KEY => Field::Number(&mut player.mp_toy),
        crate::original_names::MP_OFFSET_X_KEY => Field::Number(&mut player.mp_offset_x),
        crate::original_names::MP_OFFSET_Y_KEY => Field::Number(&mut player.mp_offset_y),
        crate::original_names::MP_MUST_SHOOT_ONCE_KEY => {
            Field::Script(&mut player.mp_must_shoot_once)
        }
        crate::original_names::LAST_CONTACT_KEY => Field::Number(&mut player.last_contact),
        crate::original_names::ENEMY_VIS_TIM_KEY => Field::Number(&mut player.enemy_vis_tim),
        crate::original_names::LASTSHOTBY_KEY => Field::Number(&mut player.lastshotby),
        crate::original_names::WHENLASTSHOT_KEY => Field::Number(&mut player.whenlastshot),
        crate::original_names::DEADTIM_KEY => Field::Number(&mut player.deadtim),
        crate::original_names::STEP_SOUND_PHASE_KEY => Field::Number(&mut player.step_sound_phase),
        crate::original_names::WEP_PAUSE_KEY => Field::Number(&mut player.wep_pause),
        crate::original_names::IDLE_PHASE_KEY => Field::Number(&mut player.idle_phase),
        crate::original_names::MOVING_SPEED_KEY => Field::Number(&mut player.moving_speed),
        crate::original_names::MELEE_ANI_KEY => Field::Number(&mut player.melee_ani),
        crate::original_names::MELEE_TIM_KEY => Field::Number(&mut player.melee_tim),
        crate::original_names::REGENTIM_KEY => Field::Number(&mut player.regentim),
        crate::original_names::MOBILITY_KEY => Field::Number(&mut player.mobility),
        crate::original_names::ACT_FIRE_KEY => Field::Flag(&mut player.act_fire),
        crate::original_names::ACT_MOVEX_KEY => Field::Number(&mut player.act_movex),
        crate::original_names::ACT_MOVEY_KEY => Field::Number(&mut player.act_movey),
        crate::original_names::KEY_FALL_KEY => Field::Flag(&mut player.key_fall),
        crate::original_names::LTOX_KEY => Field::Number(&mut record.ltox),
        crate::original_names::LTOY_KEY => Field::Number(&mut record.ltoy),
        crate::original_names::ANG_KEY => Field::Number(&mut player.ang),
        crate::original_names::INCAR_KEY => Field::Number(&mut player.incar),
        crate::original_names::HOLDING_VEHICLE_KEY => Field::Number(&mut player.holding_vehicle),
        crate::original_names::STABILITY_KEY => Field::Number(&mut player.stability),
        crate::original_names::INWATER_KEY => Field::Flag(&mut player.inwater),
        crate::original_names::DEAD_KEY => Field::Flag(&mut player.dead),
        crate::original_names::BLOOD_RED_KEY => Field::Number(&mut player.blood_red),
        crate::original_names::BLOOD_GREEN_KEY => Field::Number(&mut player.blood_green),
        crate::original_names::BLOOD_BLUE_KEY => Field::Number(&mut player.blood_blue),
        crate::original_names::HP_HEAD_KEY => Field::Number(&mut player.hp_head),
        crate::original_names::HP_BODY_KEY => Field::Number(&mut player.hp_body),
        crate::original_names::HP_LEGS_KEY => Field::Number(&mut player.hp_legs),
        crate::original_names::HP_ARMS_KEY => Field::Number(&mut player.hp_arms),
        crate::original_names::BRK_HEAD_KEY => Field::Flag(&mut player.brk_head),
        crate::original_names::BRK_BODY_KEY => Field::Flag(&mut player.brk_body),
        crate::original_names::BRK_LEGS_KEY => Field::Flag(&mut player.brk_legs),
        crate::original_names::BRK_ARMS_KEY => Field::Flag(&mut player.brk_arms),
        crate::original_names::DYING_KEY => Field::Flag(&mut player.dying),
        crate::original_names::NOT_SPAWNED_KEY => Field::Flag(&mut player.notspawned),
        crate::original_names::NOTSEEN_KEY => Field::Flag(&mut player.notseen),
        crate::original_names::ATOM_TOE_KEY => Field::OptionalNumber(&mut player.b_toe),
        crate::original_names::ATOM_LEG1_KEY => Field::OptionalNumber(&mut player.b_leg1),
        crate::original_names::ATOM_LEG2_KEY => Field::OptionalNumber(&mut player.b_leg2),
        crate::original_names::ATOM_ARM1_KEY => Field::OptionalNumber(&mut player.b_arm1),
        crate::original_names::ATOM_ARM2_KEY => Field::OptionalNumber(&mut player.b_arm2),
        crate::original_names::ATOM_BODY_KEY => Field::OptionalNumber(&mut player.b_body),
        crate::original_names::ATOM_BRK1_KEY => Field::OptionalNumber(&mut player.b_brk1),
        crate::original_names::ATOM_BRK2_KEY => Field::OptionalNumber(&mut player.b_brk2),
        crate::original_names::ATOM_HEAD_START_KEY => {
            Field::OptionalNumber(&mut player.b_head_start)
        }
        crate::original_names::ATOM_HEAD_END_KEY => Field::OptionalNumber(&mut player.b_head_end),
        crate::original_names::CH_LEG1_MAX_KEY => Field::Number(&mut player.ch_leg1_max),
        crate::original_names::CH_LEG2_MAX_KEY => Field::Number(&mut player.ch_leg2_max),
        crate::original_names::CH_LEG1_MIN_KEY => Field::Number(&mut record.ch_leg1_min),
        crate::original_names::CH_LEG2_MIN_KEY => Field::Number(&mut record.ch_leg2_min),
        crate::original_names::CH_LEG1_DAMP_KEY => Field::Number(&mut player.ch_leg1_damp),
        crate::original_names::CH_LEG2_DAMP_KEY => Field::Number(&mut player.ch_leg2_damp),
        crate::original_names::CH_ARM1_MAX_KEY => Field::Number(&mut record.ch_arm1_max),
        crate::original_names::CH_ARM2_MAX_KEY => Field::Number(&mut record.ch_arm2_max),
        crate::original_names::CH_ARM1_MIN_KEY => Field::Number(&mut record.ch_arm1_min),
        crate::original_names::CH_ARM2_MIN_KEY => Field::Number(&mut record.ch_arm2_min),
        crate::original_names::CH_BODY_KEY => Field::Number(&mut player.ch_body),
        crate::original_names::CH_SPINE_KEY => Field::Number(&mut player.ch_spine),
        crate::original_names::CH_SHOULDER_KEY => Field::Number(&mut record.ch_shoulder),
        crate::original_names::CH_HEAD_KEY => Field::Number(&mut record.ch_head),
        crate::original_names::CH_BODY_ANG1_KEY => Field::Number(&mut player.ch_body_ang1),
        crate::original_names::CH_BODY_ANG2_KEY => Field::Number(&mut player.ch_body_ang2),
        crate::original_names::CH_BODY_ANG3_KEY => Field::Number(&mut record.ch_body_ang3),
        crate::original_names::CH_BODY_ANG4_KEY => Field::Number(&mut record.ch_body_ang4),
        crate::original_names::CH_BODY_ANG4B_KEY => Field::Number(&mut record.ch_body_ang4b),
        crate::original_names::CH_BODY_ANG5_KEY => Field::Number(&mut record.ch_body_ang5),
        _ => {
            if let Some(index) = key.strip_prefix(SLOT_PREFIX).and_then(owned_slot) {
                return Field::Slot(index);
            }
            if let Some(index) = key.strip_prefix("_slot").and_then(owned_slot)
                && let Some(slot) = player.weapon_slots.get_mut(index)
            {
                return Field::SlotStorage(slot);
            }
            if crate::trigger::sprite_lookup::has_display_member(key)
                || crate::level_variables::is_inherited_name(key)
            {
                return Field::Object;
            }
            Field::Missing
        }
    }
}

/// The slot a slot property's digits name: `0` to `9`, written as
/// `String(i)` writes them.
fn owned_slot(digits: &str) -> Option<usize> {
    (0..OWNED_SLOTS).find(|index| format!("{index}") == digits)
}

/// The keys `for (prop in obj)` gives of a parsed value with its values:
/// an object's array indices in ascending order, then its other keys in
/// the order written; an array's and a text's indices. Enumerable
/// properties written by sprite actions follow unless shadowed. `null`
/// and `undefined` never enter the loop.
fn enumerated(
    value: SkinValue,
    variables: &crate::level_variables::LevelVariables,
) -> Vec<(String, SkinValue)> {
    if matches!(value, SkinValue::Null | SkinValue::Undefined) {
        return Vec::new();
    }
    let mut entries: Vec<(String, SkinValue)> = match value {
        SkinValue::Object(entries) => {
            let (mut indices, names): (Vec<_>, Vec<_>) = entries
                .into_iter()
                .partition(|(key, _)| array_index(key).is_some());
            indices.sort_by_key(|(key, _)| array_index(key));
            indices.into_iter().chain(names).collect()
        }
        SkinValue::Array(elements) => elements
            .into_iter()
            .enumerate()
            .map(|(index, element)| (format!("{index}"), element))
            .collect(),
        SkinValue::Text(text) => text
            .encode_utf16()
            .enumerate()
            .map(|(index, unit)| {
                let unit_text = String::from_utf16_lossy(&[unit]);
                (format!("{index}"), SkinValue::Text(unit_text))
            })
            .collect(),
        SkinValue::Undefined | SkinValue::Null | SkinValue::Boolean(_) | SkinValue::Number(_) => {
            Vec::new()
        }
    };
    for (name, value) in &variables.object_prototype {
        if let VariableValue::Number(number) = value
            && !entries.iter().any(|entry| &entry.0 == name)
        {
            entries.push((name.clone(), SkinValue::Number(*number)));
        }
    }
    entries
}

/// The array index a key is: the canonical text of an integer below
/// 2^32 - 1.
fn array_index(key: &str) -> Option<u32> {
    let number: u32 = key.parse().ok()?;
    let is_canonical = format!("{number}") == key && number != u32::MAX;
    is_canonical.then_some(number)
}

/// `RELIABLE_FIRST_SYNC_RESPONSE` on a client: the slot, the player's
/// properties as JSON (empty for a player that left) and whether to
/// announce it. The logged message gets the login, the name and the sync
/// type. A connected player's character is in the game and shown, made a
/// player (with a chat line) where it was none, takes each property
/// ([`assign`]) and spawns; announced, it is the trigger initiator (not
/// a spectator), a chat line says so and the map's connection trigger
/// runs. A player that left is out of the game, hidden and dead, with a
/// chat line.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a field missing, no match
/// details, a slot with no character, a value that is not JSON, a
/// property the character does not have) or a callee stops.
///
/// A slot past the players is a spectator's: its stand-in player
/// ([`stand_in_sync`]).
///
/// # Incomplete
/// An object-valued property or a value of another type than the
/// translated field stops after logging it.
#[expect(
    clippy::neg_cmp_op_on_partial_ord,
    reason = "A NaN slot is not below the players"
)]
pub(crate) fn first_sync_response(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    index: usize,
    parts: &[String],
    is_logged: bool,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    if crate::multiplayer::should_ignore_hosted_message(
        &state.multiplayer,
        index,
        crate::multiplayer::MessageType::FirstSyncResponse.number(),
        Site::FirstSyncDetails,
    )? {
        return Ok(());
    }
    let index = decode_field(parts.get(1).map(String::as_str))?;
    let missing = NetworkStop::new(StopKind::Throws, Site::FirstSyncParts);
    let is_connected = !parts.get(2).ok_or(missing)?.is_empty();
    let is_announced = !parts.get(3).ok_or(missing)?.is_empty();
    let players_max = state
        .multiplayer
        .match_details
        .as_ref()
        .ok_or(NetworkStop::new(StopKind::Throws, Site::FirstSyncDetails))?
        .players_max();
    if !(index < players_max) {
        let at = placeholder_player(state, index)?;
        log_sync_type(state, is_connected, is_logged)?;
        let flags = SyncFlags {
            is_connected,
            is_announced,
            is_logged,
        };
        return stand_in_sync(
            state,
            world,
            level,
            events,
            (index, at),
            parts,
            flags,
            clock,
        );
    }
    let player = slot(index).filter(|at| *at < world.mens.len());
    log_sync_type(state, is_connected, is_logged)?;
    let Some(at) = player else {
        return Err(NetworkStop::new(StopKind::Throws, Site::FirstSyncPlayer));
    };
    if !is_connected {
        return leave(state, world, level, events, at, is_logged);
    }
    let character = world.mens.get_mut(at).ok_or(CALLEE)?;
    character.io = true;
    character.visible = true;
    if !character.isplayer {
        crate::chat_message::chat_new_message(state, events, lines::ACTOR_SLOT)
            .ok_or_else(|| stopped(state))?;
        world.mens.get_mut(at).ok_or(CALLEE)?.isplayer = true;
    }
    let text = parts.get(2).ok_or(missing)?;
    let parsed = crate::map_load::first_pass::skin_properties::parse_json(text)
        .ok_or(NetworkStop::new(StopKind::Throws, Site::FirstSyncJson))?;
    for (key, value) in enumerated(parsed, &state.level_variables) {
        assign(
            state,
            world,
            level,
            events,
            (at, is_logged),
            (&key, value),
            clock,
        )?;
    }
    crate::spawn::spawn_player_immediately(state, world, events, index)
        .ok_or_else(|| stopped(state))?;
    if is_announced {
        announce(state, world, level, events, (index, at), clock)?;
    }
    Ok(())
}

/// The logged message's login and name, unknown yet, and its sync type.
fn log_sync_type(
    state: &mut State,
    is_connected: bool,
    is_logged: bool,
) -> Result<(), NetworkStop> {
    if !is_logged {
        return Ok(());
    }
    let sync_type = if is_connected {
        details::CONNECTED
    } else {
        details::DISCONNECTED
    };
    let entry = state.multiplayer.message_log.last_mut().ok_or(CALLEE)?;
    entry.set_detail(
        details::LOGIN,
        SkinValue::Text(String::from(details::UNKNOWN)),
    );
    entry.set_detail(
        details::NICKNAME,
        SkinValue::Text(String::from(details::UNKNOWN)),
    );
    entry.set_detail(details::SYNC_TYPE, SkinValue::Text(String::from(sync_type)));
    Ok(())
}

/// `get_placeholder_player(i)`: the stand-in of slot `index`, made
/// ([`PlaceholderPlayer::new`]) where `placeholder_players` holds none;
/// its place in the list.
///
/// # Errors
/// A slot that is no array index, or a list that cannot grow to it, stops
/// as untranslated.
fn placeholder_player(state: &mut State, index: f64) -> Result<usize, NetworkStop> {
    let untranslated = NetworkStop::new(StopKind::Untranslated, Site::FirstSyncPlaceholder);
    let at = slot(index).ok_or(untranslated)?;
    let list = &mut state.main_timeline.level_start.placeholder_players;
    if list.len() <= at {
        list.try_reserve(at + 1 - list.len())
            .map_err(|_| untranslated)?;
        list.resize(at + 1, None);
    }
    let held = list.get_mut(at).ok_or(untranslated)?;
    if held.is_none() {
        *held = Some(PlaceholderPlayer::new());
    }
    Ok(at)
}

/// The three flags of a first state: the player is connected, its
/// connection is announced, the message is logged.
#[derive(Debug, Clone, Copy)]
struct SyncFlags {
    /// The properties are not empty.
    is_connected: bool,
    /// The announce part is not empty.
    is_announced: bool,
    /// The message is logged.
    is_logged: bool,
}

/// The stand-in at `placeholder_players[at]`.
fn stand_in(state: &mut State, at: usize) -> Result<&mut PlaceholderPlayer, NetworkStop> {
    state
        .main_timeline
        .level_start
        .placeholder_players
        .get_mut(at)
        .and_then(Option::as_mut)
        .ok_or(CALLEE)
}

/// `player[key]=value` on a stand-in.
///
/// # Errors
/// A key a plain object would not keep in its order stops as
/// untranslated.
fn set_on_stand_in(
    state: &mut State,
    at: usize,
    key: &str,
    value: SkinValue,
) -> Result<(), NetworkStop> {
    stand_in(state, at)?
        .set(key, value)
        .map_err(|_| NetworkStop::new(StopKind::Untranslated, Site::FirstSyncProperty))
}

/// The first state of a spectator, slot `index` past the players, on its
/// stand-in `placeholder_players[at]`, a plain object: connected, it is
/// in the game and shown (made a player, with a chat line, where it is
/// none), takes every property the state names (the stand-in is
/// list-only, so none is missing; the skin has no setter on a plain
/// object, which throws) and spawns, which a list-only player skips;
/// announced, the trigger initiator is none, a chat line names it and the
/// map's connection trigger runs. Disconnected, it is out of the game,
/// hidden and dead, with a chat line.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a value that is not JSON,
/// a missing property of a stand-in the state made no longer list-only,
/// the skin's setter) or a callee stops; a key a plain object does not
/// keep in its order, the spawn of a stand-in that is no longer
/// list-only and a speaker whose name is no text stop as untranslated.
#[expect(
    clippy::too_many_arguments,
    reason = "The handler's state, its slot, its parts, its flags and its clock"
)]
fn stand_in_sync(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (index, at): (f64, usize),
    parts: &[String],
    flags: SyncFlags,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    if !flags.is_connected {
        return stand_in_leaves(state, events, at, flags.is_logged);
    }
    set_on_stand_in(state, at, IO_KEY, SkinValue::Boolean(true))?;
    set_on_stand_in(state, at, VISIBLE_KEY, SkinValue::Boolean(true))?;
    if !stand_in(state, at)?.is_player() {
        crate::chat_message::chat_new_message(state, events, lines::ACTOR_SLOT)
            .ok_or_else(|| stopped(state))?;
        set_on_stand_in(
            state,
            at,
            crate::original_names::IS_PLAYER_KEY,
            SkinValue::Boolean(true),
        )?;
    }
    let missing = NetworkStop::new(StopKind::Throws, Site::FirstSyncParts);
    let text = parts.get(2).ok_or(missing)?;
    let parsed = crate::map_load::first_pass::skin_properties::parse_json(text)
        .ok_or(NetworkStop::new(StopKind::Throws, Site::FirstSyncJson))?;
    for (key, value) in enumerated(parsed, &state.level_variables) {
        let inherited =
            crate::level_variables::object_prototype_number(&state.level_variables, &key).is_some();
        let held = stand_in(state, at)?;
        let is_missing =
            held.get(&key) == Some(SkinValue::Undefined) && !inherited && !held.is_list_only();
        if is_missing {
            return Err(NetworkStop::new(StopKind::Throws, Site::FirstSyncProperty));
        }
        if flags.is_logged {
            let entry = state.multiplayer.message_log.last_mut().ok_or(CALLEE)?;
            entry.set_detail(&key, value.clone());
        }
        if key == "skin_snapshot" {
            return Err(NetworkStop::new(
                StopKind::Throws,
                Site::FirstSyncSkinSetter,
            ));
        }
        set_on_stand_in(state, at, &key, value)?;
    }
    spawn_stand_in(stand_in(state, at)?)?;
    if flags.is_announced {
        state.trigger_player_initiator = NO_INITIATOR;
        let held = stand_in(state, at)?;
        let name = held.get(NICKNAME_KEY).ok_or(CALLEE)?.to_text();
        let is_list_only = held.is_list_only();
        if is_list_only {
            let line = format!("{}{name}{}", lines::START, lines::SPECTATING);
            crate::chat_message::chat_new_message(state, events, &line)
                .ok_or_else(|| stopped(state))?;
        } else {
            let line = format!("{}{name}{}", lines::START, lines::CONNECTED);
            crate::chat_message::chat_new_message(state, events, &line)
                .ok_or_else(|| stopped(state))?;
            state.trigger_player_initiator = index;
        }
        run_connection_trigger(state, world, level, events, clock)?;
    }
    Ok(())
}

/// A spectator that left: its stand-in is out of the game, hidden and
/// dead; the logged message gets its login and name; a chat line says it
/// stopped spectating or left.
fn stand_in_leaves(
    state: &mut State,
    events: &mut Events,
    at: usize,
    is_logged: bool,
) -> Result<(), NetworkStop> {
    set_on_stand_in(state, at, IO_KEY, SkinValue::Boolean(false))?;
    set_on_stand_in(state, at, VISIBLE_KEY, SkinValue::Boolean(false))?;
    set_on_stand_in(state, at, HEALTH_KEY, SkinValue::Number(0.0))?;
    set_on_stand_in(
        state,
        at,
        crate::original_names::DEAD_KEY,
        SkinValue::Boolean(true),
    )?;
    let held = stand_in(state, at)?;
    let login = held.get(LOGIN_KEY).ok_or(CALLEE)?;
    let name = held.get(NICKNAME_KEY).ok_or(CALLEE)?;
    let is_list_only = held.is_list_only();
    if is_logged {
        let entry = state.multiplayer.message_log.last_mut().ok_or(CALLEE)?;
        entry.set_detail(details::LOGIN, login);
        entry.set_detail(details::NICKNAME, name.clone());
    }
    let name = name.to_text();
    let line = if is_list_only {
        format!("{}{name}{}", lines::START, lines::NO_LONGER_SPECTATING)
    } else {
        format!("{}{name}{}", lines::START, lines::LEFT)
    };
    crate::chat_message::chat_new_message(state, events, &line).ok_or_else(|| stopped(state))
}

/// Validate the old value before the log write, then assign the new one.
/// Only the public weapon slots and the skin call setters.
fn assign(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (at, is_logged): (usize, bool),
    (key, value): (&str, SkinValue),
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let player = world.mens.get_mut(at).ok_or(CALLEE)?;
    let list_only = player.list_only;
    let record = level.characters.get_mut(at).ok_or(CALLEE)?;
    let found = field(player, record, key);
    if found.is_undefined() && !list_only {
        return Err(NetworkStop::new(StopKind::Throws, Site::FirstSyncProperty));
    }
    if is_logged {
        let entry = state.multiplayer.message_log.last_mut().ok_or(CALLEE)?;
        entry.set_detail(key, value.clone());
    }
    match (found, value) {
        (Field::Number(place), SkinValue::Number(number)) => *place = number,
        (Field::Flag(place), SkinValue::Boolean(flag)) => *place = flag,
        (Field::Text(place), SkinValue::Text(text)) => *place = text,
        (Field::OptionalNumber(place), SkinValue::Number(number)) => *place = Some(number),
        (Field::Script(place), SkinValue::Number(number)) => *place = ScriptValue::Number(number),
        (Field::Script(place), SkinValue::Boolean(flag)) => *place = ScriptValue::Boolean(flag),
        (Field::Script(place), SkinValue::Null) => *place = ScriptValue::Null,
        (Field::Scale(place), SkinValue::Number(number)) => *place = VariableValue::Number(number),
        (Field::Scale(place), SkinValue::Text(text)) => *place = VariableValue::Text(text),
        (Field::Skin, value) => {
            crate::part_models::set_part_models(state, world, level, events, (at, &value), true)?;
        }
        (Field::Slot(owned), SkinValue::Number(number)) => {
            crate::multiplayer::relayed::set_weapon_slot(
                state,
                world,
                events,
                (at, owned),
                number,
                clock,
            )?;
        }
        (Field::SlotStorage(place), SkinValue::Number(number)) => {
            *place = (number != crate::gun_pickup::NOBODY).then_some(number);
        }
        _ => {
            return Err(NetworkStop::new(
                StopKind::Untranslated,
                Site::FirstSyncProperty,
            ));
        }
    }
    Ok(())
}

/// `spawn_player_immediately(stand_in)` on a stand-in player: a
/// list-only stand-in returns at once; one that is no longer list-only
/// throws a `TypeError` when `notspawned` calls `gotoAndStop` on the
/// plain object or when its missing `gui` clip is dereferenced.
///
/// # Errors
/// [`NetworkStop`] with [`StopKind::Throws`] where `spawn_player_immediately`
/// throws on a plain object, or [`StopKind::Untranslated`] if a custom
/// plain `gui` object was supplied.
pub(crate) fn spawn_stand_in(stand_in: &PlaceholderPlayer) -> Result<(), NetworkStop> {
    if stand_in.is_list_only() {
        return Ok(());
    }
    if stand_in.truth(crate::original_names::NOT_SPAWNED_KEY) {
        return Err(NetworkStop::new(
            StopKind::Throws,
            Site::FirstSyncStandInSpawn,
        ));
    }
    if !matches!(stand_in.get(GUI_KEY), Some(SkinValue::Object(_))) {
        return Err(NetworkStop::new(
            StopKind::Throws,
            Site::FirstSyncStandInSpawn,
        ));
    }
    Err(NetworkStop::new(
        StopKind::Untranslated,
        Site::FirstSyncStandInSpawn,
    ))
}

/// An announced connection: a spectator's leaves no trigger initiator, a
/// player's makes it the initiator; a chat line names it; the map's
/// connection trigger runs where it is set.
fn announce(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (index, at): (f64, usize),
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    state.trigger_player_initiator = NO_INITIATOR;
    let name = level.characters.get(at).ok_or(CALLEE)?.nickname.clone();
    if world.mens.get(at).ok_or(CALLEE)?.list_only {
        let line = format!("{}{name}{}", lines::START, lines::SPECTATING);
        crate::chat_message::chat_new_message(state, events, &line)
            .ok_or_else(|| stopped(state))?;
    } else {
        let line = format!("{}{name}{}", lines::START, lines::CONNECTED);
        crate::chat_message::chat_new_message(state, events, &line)
            .ok_or_else(|| stopped(state))?;
        state.trigger_player_initiator = index;
    }
    run_connection_trigger(state, world, level, events, clock)
}

/// `if(on_user_connected_trigger!==-1) exec_trigger(...)`: the map's
/// connection trigger runs where it is set.
fn run_connection_trigger(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let target = match &level.on_user_connected_trigger {
        VariableValue::Number(number) if *number == NO_TRIGGER => return Ok(()),
        VariableValue::Number(number) => UseTarget::Index(*number),
        VariableValue::Text(text) => UseTarget::Name(text.clone()),
        _ => {
            return Err(NetworkStop::new(
                StopKind::Untranslated,
                Site::FirstSyncTrigger,
            ));
        }
    };
    let shared = core::cell::RefCell::new(clock);
    let read = || shared.borrow_mut().timer();
    let performance = || shared.borrow_mut().performance_now();
    let ran = crate::trigger::exec_trigger(
        &mut crate::trigger::Game {
            state,
            world,
            level,
            events,
            clock: crate::trigger::Clock(&read, Some(&performance)),
        },
        &target,
    );
    if ran.is_none() {
        return Err(stopped(state));
    }
    Ok(())
}

/// A player that left: its character is out of the game, hidden and
/// dead; the logged message gets its login and name; a chat line says
/// it stopped spectating or left.
fn leave(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Events,
    at: usize,
    is_logged: bool,
) -> Result<(), NetworkStop> {
    let character = world.mens.get_mut(at).ok_or(CALLEE)?;
    character.io = false;
    character.visible = false;
    character.hea = 0.0;
    character.dead = true;
    let list_only = character.list_only;
    let record = level.characters.get(at).ok_or(CALLEE)?;
    if is_logged {
        let entry = state.multiplayer.message_log.last_mut().ok_or(CALLEE)?;
        entry.set_detail(details::LOGIN, SkinValue::Text(record.login_name.clone()));
        entry.set_detail(details::NICKNAME, SkinValue::Text(record.nickname.clone()));
    }
    let name = &record.nickname;
    let line = if list_only {
        format!("{}{name}{}", lines::START, lines::NO_LONGER_SPECTATING)
    } else {
        format!("{}{name}{}", lines::START, lines::LEFT)
    };
    crate::chat_message::chat_new_message(state, events, &line).ok_or_else(|| stopped(state))
}
