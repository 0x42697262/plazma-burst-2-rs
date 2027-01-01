//! Stand-in players (`placeholder_players`) and unknown first-sync keys
//! on regular characters:
//! - an unknown key in `RELIABLE_FIRST_SYNC_RESPONSE` on a regular
//!   character whose `list_only` is false throws (`StopKind::Throws`);
//! - a stand-in made non-`list_only` throws at `spawn_player_immediately`;
//! - `handle_sync` updates health and full body fields on a stand-in
//!   (including `list_only == false`, `extra[5]` atoms at `undefined`,
//!   `extra[9]` flags, limb health and `dying`).
#![cfg(feature = "physics")]

use pb2_game::atom::World;
use pb2_game::contact::{Events, Player, State};
use pb2_game::map_load::character::{CharacterRecord, CharacterValue, PartModels};
use pb2_game::map_load::first_pass::skin_properties::SkinValue;
use pb2_game::map_load::level::Level;
use pb2_game::multiplayer::codec::{FIELD_SEPARATOR, PART_SEPARATOR, encode_number};
use pb2_game::multiplayer::connection::{Connection, Message};
use pb2_game::multiplayer::reliable::handle_message;
use pb2_game::multiplayer::sync::handle_sync;
use pb2_game::multiplayer::{MatchDetails, MessageType, NetworkClock, StopKind};
use pb2_game::placeholder_player::{
    HEALTH_KEY, HORIZONTAL_KEY, PlaceholderPlayer, SIT_KEY, TARX_KEY, TARY_KEY, TOX_KEY, TOY_KEY,
    VERTICAL_KEY,
};
use pb2_game::site::Site;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Fixed clock for unit tests.
struct FixedClock {
    now: f64,
    timer: f64,
}

impl NetworkClock for FixedClock {
    fn date_now(&mut self) -> f64 {
        self.now
    }

    fn timer(&mut self) -> f64 {
        self.timer
    }

    fn performance_now(&mut self) -> f64 {
        self.timer
    }
}

fn match_state() -> (State, World, Level) {
    let mut state = State::default();
    state.multiplayer.connections.push(Connection::default());
    state.multiplayer.lobby_connection = Some(0);
    let mut details = MatchDetails::default();
    details.set("players_max", SkinValue::Number(8.0));
    state.multiplayer.match_details = Some(details);
    state.mp_myid = 0.0;
    let mut world = World::default();
    world.mens.push(Player {
        idd: 0.0,
        io: true,
        isplayer: true,
        hea: 100.0,
        hmax: 100.0,
        real_hea: 100.0,
        curwea: -1.0,
        models: PartModels::all(&CharacterValue::number(1.0)),
        ..Player::default()
    });
    let mut level = Level::default();
    level.characters.push(CharacterRecord::default());
    (state, world, level)
}

fn first_sync_message(slot: f64, payload: &str, announce: &str) -> Message {
    let parts = [
        encode_number(MessageType::FirstSyncResponse.number(), false),
        encode_number(slot, false),
        String::from(payload),
        String::from(announce),
    ];
    Message {
        uid: 0.0,
        data: parts.join(&FIELD_SEPARATOR.to_string()),
        time: 0.0,
    }
}

fn sync_packet(
    slot: f64,
    health: f64,
    extra: &[&str],
) -> Result<String, Box<dyn std::error::Error>> {
    let ratings = format!(
        "{}{PART_SEPARATOR}{}{PART_SEPARATOR}{}",
        encode_number(25.0, false),
        encode_number(150.0, false),
        encode_number(10.0, false),
    );
    let mut parts = vec![
        encode_number(0.0, false),
        encode_number(slot, false),
        encode_number(health, false),
        ratings,
        encode_number(f64::from(u32::try_from(extra.len())?), false),
    ];
    for field in extra {
        parts.push((*field).to_owned());
    }
    Ok(parts.join(&FIELD_SEPARATOR.to_string()))
}

fn stand_in_at(
    state: &State,
    index: usize,
) -> Result<&PlaceholderPlayer, Box<dyn std::error::Error>> {
    state
        .main_timeline
        .level_start
        .placeholder_players
        .get(index)
        .and_then(Option::as_ref)
        .ok_or_else(|| format!("missing stand-in at {index}").into())
}

fn stand_in_mut_at(
    state: &mut State,
    index: usize,
) -> Result<&mut PlaceholderPlayer, Box<dyn std::error::Error>> {
    state
        .main_timeline
        .level_start
        .placeholder_players
        .get_mut(index)
        .and_then(Option::as_mut)
        .ok_or_else(|| format!("missing stand-in at {index}").into())
}

/// An unknown key in `RELIABLE_FIRST_SYNC_RESPONSE` on a regular
/// character whose `list_only` is false throws (`StopKind::Throws`),
/// while known character properties (like `hea` and `ping`) assign.
#[test]
fn unknown_first_sync_key_on_regular_character_throws() -> TestResult {
    let (mut state, mut world, mut level) = match_state();
    let mut events = Events::default();
    let mut clock = FixedClock {
        now: 1000.0,
        timer: 100.0,
    };
    let unknown = first_sync_message(0.0, r#"{"no_such_property":42}"#, "");
    let result = handle_message(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &unknown,
        0,
        &mut clock,
    );
    let Err(error) = result else {
        return Err("expected unknown key to throw".into());
    };
    assert_eq!(error.kind, StopKind::Throws);
    assert_eq!(error.site, Site::FirstSyncProperty);

    let known = first_sync_message(0.0, r#"{"hea":85,"ping":42}"#, "");
    handle_message(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &known,
        0,
        &mut clock,
    )
    .map_err(|error| format!("{error:?}"))?;
    let character = world.mens.first().ok_or("missing character 0")?;
    assert_eq!(character.hea.to_bits(), 85.0_f64.to_bits());
    assert_eq!(character.ping.to_bits(), 42.0_f64.to_bits());
    Ok(())
}

/// A stand-in player that `RELIABLE_FIRST_SYNC_RESPONSE` makes no longer
/// `list_only` throws a `TypeError` inside `spawn_player_immediately`.
#[test]
fn non_list_only_stand_in_throws_on_first_sync_spawn() -> TestResult {
    let (mut state, mut world, mut level) = match_state();
    let mut events = Events::default();
    let mut clock = FixedClock {
        now: 1000.0,
        timer: 100.0,
    };
    let payload = format!(r#"{{"{}":false}}"#, pb2_game::original_names::LIST_ONLY_KEY);
    let message = first_sync_message(8.0, &payload, "");
    let result = handle_message(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &message,
        0,
        &mut clock,
    );
    let Err(error) = result else {
        return Err("expected non-list-only stand-in spawn to throw".into());
    };
    assert_eq!(error.kind, StopKind::Throws);
    assert_eq!(error.site, Site::FirstSyncStandInSpawn);
    assert!(!stand_in_at(&state, 8)?.is_list_only());
    Ok(())
}

/// `handle_sync` on a non-`list_only` stand-in updates `hea` and
/// `real_hea`, sets `last_shoot_chance` on lethal drop, throws on
/// missing `effects` when reviving from `real_hea <= 0`, and throws at
/// `SyncPlayerSlot` when reviving with `dead == true`.
#[test]
fn sync_updates_and_throws_on_non_list_only_stand_in_health() -> TestResult {
    let (mut state, mut world, mut level) = match_state();
    let mut events = Events::default();
    let mut clock = FixedClock {
        now: 1000.0,
        timer: 200.0,
    };
    let mut stand_in = PlaceholderPlayer::new();
    stand_in
        .set(
            pb2_game::original_names::LIST_ONLY_KEY,
            SkinValue::Boolean(false),
        )
        .map_err(|error| format!("{error:?}"))?;
    stand_in
        .set(HEALTH_KEY, SkinValue::Number(100.0))
        .map_err(|error| format!("{error:?}"))?;
    stand_in
        .set(
            pb2_game::original_names::REAL_HEA_KEY,
            SkinValue::Number(100.0),
        )
        .map_err(|error| format!("{error:?}"))?;
    state.main_timeline.level_start.placeholder_players = vec![None, None, Some(stand_in)];

    let packet = sync_packet(2.0, 95.0, &[])?;
    handle_sync(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &packet,
        0,
        &mut clock,
    )
    .map_err(|error| format!("{error:?}"))?;
    let found = stand_in_at(&state, 2)?;
    assert_eq!(found.get(HEALTH_KEY), Some(SkinValue::Number(95.0)));
    assert_eq!(
        found.get(pb2_game::original_names::REAL_HEA_KEY),
        Some(SkinValue::Number(95.0))
    );

    let lethal = sync_packet(2.0, 0.0, &[])?;
    let hurt_result = handle_sync(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &lethal,
        0,
        &mut clock,
    );
    let Err(hurt_error) = hurt_result else {
        return Err("expected hurt on stand-in slot past mens to throw".into());
    };
    assert_eq!(hurt_error.kind, StopKind::Throws);
    assert_eq!(hurt_error.site, Site::SyncPlayer);
    assert_eq!(
        stand_in_at(&state, 2)?.get(pb2_game::original_names::LAST_SHOOT_CHANCE_KEY),
        Some(SkinValue::Boolean(true))
    );

    let stand_in_mut = stand_in_mut_at(&mut state, 2)?;
    stand_in_mut
        .set(
            pb2_game::original_names::REAL_HEA_KEY,
            SkinValue::Number(0.0),
        )
        .map_err(|error| format!("{error:?}"))?;
    stand_in_mut
        .set(HEALTH_KEY, SkinValue::Number(0.0))
        .map_err(|error| format!("{error:?}"))?;
    let revive = sync_packet(2.0, 100.0, &[])?;
    let effects_result = handle_sync(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &revive,
        0,
        &mut clock,
    );
    let Err(effects_error) = effects_result else {
        return Err("expected missing effects on revive to throw".into());
    };
    assert_eq!(effects_error.kind, StopKind::Throws);
    assert_eq!(effects_error.site, Site::SyncPlayer);

    let stand_in_mut = stand_in_mut_at(&mut state, 2)?;
    stand_in_mut
        .set("effects", SkinValue::Array(vec![SkinValue::Number(1.0)]))
        .map_err(|error| format!("{error:?}"))?;
    stand_in_mut
        .set(pb2_game::original_names::DEAD_KEY, SkinValue::Boolean(true))
        .map_err(|error| format!("{error:?}"))?;
    let slot_result = handle_sync(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &revive,
        0,
        &mut clock,
    );
    let Err(slot_error) = slot_result else {
        return Err("expected stand-in identity mismatch to throw".into());
    };
    assert_eq!(slot_error.kind, StopKind::Throws);
    assert_eq!(slot_error.site, Site::SyncPlayerSlot);
    let found = stand_in_at(&state, 2)?;
    assert_eq!(
        found.get(pb2_game::original_names::DEAD_KEY),
        Some(SkinValue::Boolean(false))
    );
    assert_eq!(found.get("effects"), Some(SkinValue::Array(Vec::new())));
    Ok(())
}

/// `handle_sync` applies a full 19-field body to a stand-in player:
/// position, velocity, aim, flags (skipping `slot<n> === curwea` when
/// both are `undefined`), limbs at `"undefined"` atom keys, limb health,
/// crouch, fall and `dying`.
#[test]
fn sync_applies_body_to_stand_in() -> TestResult {
    let (mut state, mut world, mut level) = match_state();
    let mut events = Events::default();
    let mut clock = FixedClock {
        now: 1000.0,
        timer: 300.0,
    };
    let stand_in = PlaceholderPlayer::new();
    state.main_timeline.level_start.placeholder_players = vec![None, None, Some(stand_in)];

    let stability = encode_number(80.0, false);
    let horizontal = encode_number(120.0, false);
    let vertical = encode_number(240.0, false);
    let tox = encode_number(100.0, false);
    let toy = encode_number(-50.0, false);
    let limbs = format!(
        "{}{PART_SEPARATOR}{}{PART_SEPARATOR}{}{PART_SEPARATOR}{}",
        encode_number(5.0, false),
        encode_number(-3.0, false),
        encode_number(20.0, false),
        encode_number(-10.0, false),
    );
    let aim_horizontal = encode_number(30.0, false);
    let aim_vertical = encode_number(-40.0, false);
    let flags = encode_number(f64::from(1_u32 << 10) + f64::from(1_u32 << 11), false);
    let limb_health = encode_number(50.0, false);
    let sit = encode_number(35.0, false);
    let extra = [
        stability.as_str(),
        horizontal.as_str(),
        vertical.as_str(),
        tox.as_str(),
        toy.as_str(),
        limbs.as_str(),
        "",
        aim_horizontal.as_str(),
        aim_vertical.as_str(),
        flags.as_str(),
        "",
        "",
        limb_health.as_str(),
        limb_health.as_str(),
        limb_health.as_str(),
        limb_health.as_str(),
        sit.as_str(),
        "2",
        "",
    ];
    let packet = sync_packet(2.0, 100.0, &extra)?;
    handle_sync(
        &mut state,
        &mut world,
        &mut level,
        &mut events,
        &packet,
        0,
        &mut clock,
    )
    .map_err(|error| format!("{error:?}"))?;

    let found = stand_in_at(&state, 2)?;
    assert_eq!(
        found.get(pb2_game::original_names::STABILITY_KEY),
        Some(SkinValue::Number(0.8))
    );
    assert_eq!(found.get(HORIZONTAL_KEY), Some(SkinValue::Number(120.0)));
    assert_eq!(found.get(VERTICAL_KEY), Some(SkinValue::Number(240.0)));
    assert_eq!(found.get(TOX_KEY), Some(SkinValue::Number(20.0)));
    assert_eq!(found.get(TOY_KEY), Some(SkinValue::Number(-10.0)));
    assert_eq!(found.get(TARX_KEY), Some(SkinValue::Number(150.0)));
    assert_eq!(found.get(TARY_KEY), Some(SkinValue::Number(200.0)));
    assert_eq!(
        found.get(pb2_game::original_names::ACT_FIRE_KEY),
        Some(SkinValue::Boolean(true))
    );
    assert_eq!(
        found.get(pb2_game::original_names::ACT_MOVEX_KEY),
        Some(SkinValue::Number(1.0))
    );
    assert_eq!(found.get(SIT_KEY), Some(SkinValue::Number(1.0)));
    assert_eq!(
        found.get(pb2_game::original_names::KEY_FALL_KEY),
        Some(SkinValue::Boolean(true))
    );
    assert_eq!(
        found.get(pb2_game::original_names::DYING_KEY),
        Some(SkinValue::Boolean(false))
    );
    assert_eq!(world.atoms.ax_at_undefined, Some(125.0));
    assert_eq!(world.atoms.ay_at_undefined, Some(237.0));
    assert_eq!(world.atoms.atox_at_undefined, Some(24.0));
    assert_eq!(world.atoms.atoy_at_undefined, Some(-12.0));
    Ok(())
}

/// A rating has no property until the periodic state has supplied it.
/// A name resembling a generated identifier is not enough to accept it.
#[test]
fn first_sync_checks_the_value_before_logging_the_write() -> TestResult {
    let (mut state, mut world, mut level) = match_state();
    state.track_mp_logs = 1.0;
    let mut clock = FixedClock {
        now: 15.0,
        timer: 2.0,
    };
    for key in ["skill", "reputation", "$unknown", "_slot10", "onEndReached"] {
        let message = first_sync_message(0.0, &format!(r#"{{"{key}":15}}"#), "");
        let failed = handle_message(
            &mut state,
            &mut world,
            &mut level,
            &mut Events::default(),
            &message,
            0,
            &mut clock,
        );
        assert!(
            matches!(failed, Err(stop) if stop.kind == StopKind::Throws && stop.site == Site::FirstSyncProperty),
            "{key}: {failed:?}"
        );
        let logged = state.multiplayer.message_log.last().ok_or("missing log")?;
        assert!(!logged.details.iter().any(|detail| detail.0 == key));
    }
    let record = level.characters.first_mut().ok_or("missing record")?;
    record.skill = Some(0.0);
    record.reputation = Some(0.0);
    let payload = format!(
        r#"{{"skill":5,"reputation":7,"_slot4":17,"{}":123,"{}":true}}"#,
        pb2_game::original_names::ALIVE_PING_KEY,
        pb2_game::original_names::IS_PLAYER_KEY
    );
    let message = first_sync_message(0.0, &payload, "");
    handle_message(
        &mut state,
        &mut world,
        &mut level,
        &mut Events::default(),
        &message,
        0,
        &mut clock,
    )
    .map_err(|stop| format!("{stop:?}"))?;
    let record = level.characters.first().ok_or("missing record")?;
    assert_eq!(record.skill, Some(5.0));
    assert_eq!(record.reputation, Some(7.0));
    assert_eq!(record.mp_aliveping.to_bits(), 123.0_f64.to_bits());
    assert_eq!(
        world
            .mens
            .first()
            .and_then(|player| player.weapon_slots.get(4)),
        Some(&Some(17.0))
    );
    Ok(())
}

/// The handler uses `for in`, not `Object.keys`: inherited properties
/// follow own ones, unless an own key shadows them.
#[test]
fn first_sync_sees_the_sprite_actions_enumerable_properties() -> TestResult {
    use pb2_game::level_variables::{VariableValue, store_object_prototype};
    let (mut state, mut world, mut level) = match_state();
    state.track_mp_logs = 1.0;
    store_object_prototype(&mut state.level_variables, "x", VariableValue::Number(18.0));
    store_object_prototype(&mut state.level_variables, "y", VariableValue::Number(28.0));
    let mut clock = FixedClock {
        now: 20.0,
        timer: 3.0,
    };
    let message = first_sync_message(0.0, r#"{"y":12}"#, "");
    handle_message(
        &mut state,
        &mut world,
        &mut level,
        &mut Events::default(),
        &message,
        0,
        &mut clock,
    )
    .map_err(|stop| format!("{stop:?}"))?;
    let logged = state.multiplayer.message_log.last().ok_or("missing log")?;
    assert!(logged.details.ends_with(&[
        ("y".to_owned(), SkinValue::Number(12.0)),
        ("x".to_owned(), SkinValue::Number(18.0))
    ]));
    Ok(())
}
