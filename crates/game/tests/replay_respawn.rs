//! Replay the frame's last callees against the Chrome snapshots of
//! `tools/oracle/player-capture.sh`: `damage_sound_logic` (frame2.js:
//! 4453–4491) from `target/scenes-frame-tail` and
//! `target/scenes-frame-whole`, and `handle_respawn_and_level_end`
//! (42163–43096) from `target/scenes-frame-whole`, whose samples hold the
//! clips' `_visible` field (`PB2_SCOPE=whole`). Every recorded global is
//! loaded by name or named here as one the call does not write and kept as
//! recorded; after the call the whole recording is compared by bits. A
//! recorded global this file does not know fails the replay.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, LevelEnd, Player, Sound, State};
use pb2_game::map_load::level::Level;
use serde_json::{Map, Value, json};
use std::{error::Error, path::Path, process::Command};

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

fn samples(line: u32) -> ReplayResult<Vec<Value>> {
    let output = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg("tools/oracle/replay-values.ts")
        .arg(line.to_string())
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout)?;
    rows.lines()
        .map(|row| Ok(serde_json::from_str(row)?))
        .collect()
}

fn field<'data>(object: &'data Value, key: &str) -> ReplayResult<&'data Value> {
    object
        .get(key)
        .ok_or_else(|| format!("missing {key}").into())
}

fn object(value: &Value) -> ReplayResult<&Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| format!("expected object, got {value}").into())
}

fn number(value: &Value) -> ReplayResult<f64> {
    Ok(f64::from_bits(u64::from_str_radix(
        value
            .as_str()
            .ok_or_else(|| format!("expected binary64, got {value}"))?,
        16,
    )?))
}

fn hex(value: f64) -> Value {
    json!(format!("{:016x}", value.to_bits()))
}

fn numbers(value: &Value) -> ReplayResult<Vec<f64>> {
    value
        .as_array()
        .ok_or_else(|| format!("expected array, got {value}"))?
        .iter()
        .map(number)
        .collect()
}

fn hexes(values: &[f64]) -> Value {
    Value::Array(values.iter().copied().map(hex).collect())
}

fn is_undefined(value: &Value) -> bool {
    value == &json!(["undefined"])
}

/// The sound objects of sounds.js that `damage_sound_logic` names and the
/// page never defines (recorded as `{}`): it passes them to
/// `play_sound_full`, whose calls are the events checked instead.
const DAMAGE_SOUNDS: [&str; 3] = ["$ОoАоA", "$pHеpe", "$pсМНl"];

/// `damage_sound_logic` with its argument `gspeed`. The cleared slot
/// `$IIlMM` reads `undefined` until the first call with hit sounds on
/// sets it to `null`.
#[test]
fn replay_damage_sound_logic() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut with_sounds = 0_usize;
    for sample in samples(4453)? {
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        if sample.get("complete") != Some(&json!(true)) {
            continue;
        }
        let input = object(field(field(&sample, "input")?, "globals")?)?;
        let expected = object(field(field(&sample, "output")?, "globals")?)?;
        let gspeed = number(
            field(field(&sample, "input")?, "args")?
                .get(0)
                .ok_or("no argument")?,
        )?;
        let mut state = State::default();
        let sounds = &mut state.hit_sound;
        for (key, value) in input {
            match key.as_str() {
                "HIT_SOUNDS" => sounds.hit_sounds = number(value)?,
                "hit_frags_timer" => sounds.hit_frags_timer = number(value)?,
                "hit_frags" => sounds.hit_frags = numbers(value)?,
                "hit_frame_damage" => sounds.hit_frame_damage = number(value)?,
                "$IIlMM" => {
                    sounds.cleared = match value {
                        found if is_undefined(found) => false,
                        Value::Null => true,
                        found => return Err(format!("{label}: $IIlMM {found}").into()),
                    };
                }
                found if DAMAGE_SOUNDS.contains(&found) => {}
                found => return Err(format!("{label}: unknown global {found}").into()),
            }
        }
        if state.hit_sound.hit_sounds > 0.0 {
            with_sounds += 1;
        }
        let mut events = Events::default();
        pb2_game::hit_sound::damage_sound_logic(&mut state, &mut events, gspeed);
        let sounds = &state.hit_sound;
        let mut actual = Map::new();
        for (key, value) in input {
            let dumped = match key.as_str() {
                "HIT_SOUNDS" => hex(sounds.hit_sounds),
                "hit_frags_timer" => hex(sounds.hit_frags_timer),
                "hit_frags" => hexes(&sounds.hit_frags),
                "hit_frame_damage" => hex(sounds.hit_frame_damage),
                "$IIlMM" if sounds.cleared => Value::Null,
                "$IIlMM" => json!(["undefined"]),
                _ => value.clone(),
            };
            actual.insert(key.clone(), dumped);
        }
        assert_eq!(&actual, expected, "{label}");
        let played = events
            .0
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    Event::PlaySoundFull(Sound::HitDamage | Sound::HitDamage2 | Sound::HitDamage3)
                        | Event::PlaySoundFullLater(Sound::HitFrag, _)
                )
            })
            .count();
        assert_eq!(played, events.0.len(), "{label}: other events");
        count += 1;
    }
    assert!(count > 0, "no samples");
    eprintln!("replay_damage_sound_logic: {count} samples, {with_sounds} with hit sounds on");
    Ok(())
}

fn flag(value: &Value) -> ReplayResult<bool> {
    value
        .as_bool()
        .ok_or_else(|| format!("expected boolean, got {value}").into())
}

/// A recorded clip's `alpha` and its `_visible` field.
fn clip(value: &Value) -> ReplayResult<(f64, bool)> {
    Ok((
        number(field(value, "alpha")?)?,
        flag(field(value, "_visible")?)?,
    ))
}

/// The recorded clip with the replayed `alpha` and `_visible`.
fn clip_json(recorded: &Value, (alpha, visible): (f64, bool)) -> ReplayResult<Value> {
    let mut fields = object(recorded)?.clone();
    fields.insert("alpha".to_owned(), hex(alpha));
    fields.insert("_visible".to_owned(), json!(visible));
    Ok(Value::Object(fields))
}

/// `level_end_force` from its text (game/_strings.js).
fn level_end(value: &Value) -> ReplayResult<LevelEnd> {
    Ok(match value.as_str() {
        Some("") => LevelEnd::Continue,
        Some("exit") => LevelEnd::Exit,
        Some("complete") => LevelEnd::Complete,
        Some("failed") => LevelEnd::Failed,
        Some("restart") => LevelEnd::Restart,
        Some("credits") => LevelEnd::Credits,
        _ => return Err(format!("level_end_force {value}").into()),
    })
}

fn level_end_json(value: LevelEnd) -> Value {
    json!(match value {
        LevelEnd::Continue => "",
        LevelEnd::Exit => "exit",
        LevelEnd::Complete => "complete",
        LevelEnd::Failed => "failed",
        LevelEnd::Restart => "restart",
        LevelEnd::Credits => "credits",
    })
}

/// Globals of `handle_respawn_and_level_end` that only its multiplayer
/// respawn and its level end read, or that no path writes: kept as
/// recorded, so a change the original makes to one fails the replay.
const RESPAWN_KEPT: &[&str] = &[
    "$0рAОТ1",
    "$pcОсlH",
    "g_minx",
    "g_maxx",
    "g_miny",
    "g_maxy",
    "ok2",
    "i5",
    "playerstotal",
    "gunstotal",
    "guns",
    "i2",
    "watertotal",
    "wax",
    "waw",
    "way",
    "wah",
    "pushstotal",
    "pushx",
    "pushw",
    "pushy",
    "pushh",
    "talkerch",
    "fun_time_spend",
    "ExternalInterface",
    "last_error",
];

/// The texts of game/_strings.js the function names (level ends, frame
/// labels, the server's message and field names) and the property names
/// it reads by a computed key: constants.
const RESPAWN_TEXTS: &[&str] = &[
    "$Аcle",
    "$Аo1O",
    "$c0еТ",
    "$е1cA",
    "$OpНpp",
    "$TA1Т1",
    "$НОНАМ",
    "$AoHoМ",
    "$AoООА",
    "$0сp1",
    "$OрHAH",
    "$АТОТ",
    "$ОcMТ",
    "$соOO",
    "$НcОoН",
    "$cpeT",
    "team",
    "hunt",
    "position_horizontal",
    "position_vertical",
    "stat_power",
    "tarx",
    "tary",
];

/// One sample's state.
#[derive(Default)]
struct Respawned {
    state: State,
    world: World,
    level: Level,
}

fn load_respawn(found: &mut Respawned, key: &str, value: &Value) -> ReplayResult<bool> {
    let state = &mut found.state;
    match key {
        "respawn_logic_last_addr" => state.respawn.respawn_logic_last_addr = number(value)?,
        "$TeIOl" => state.frame_close.menu_shown = clip(value)?.1,
        "darkness" => (state.darkness_alpha, state.darkness_visible) = clip(value)?,
        "$A1Hpe" => (state.respawn.fade_alpha, state.respawn.fade_visible) = clip(value)?,
        "$eMpсp" => (state.whitness_alpha, state.whitness_visible) = clip(value)?,
        "mens" => {
            found.world.mens = value
                .as_array()
                .ok_or("mens")?
                .iter()
                .map(|recorded| {
                    Ok(Player {
                        dead: flag(field(recorded, "dead")?)?,
                        ..Player::default()
                    })
                })
                .collect::<ReplayResult<_>>()?;
        }
        "mp_myid" => state.mp_myid = number(value)?,
        "mp_spectator" => state.mp_spectator = flag(value)?,
        "mp_mode" => state.mp_mode = flag(value)?,
        "mp_fps" => state.frame_rate.mp_fps = number(value)?,
        "wspeed" => state.wspeed = number(value)?,
        "gspeed" => state.gspeed = number(value)?,
        "last_badge" => state.respawn.last_badge = number(value)?,
        "spawn" => state.spawn = flag(value)?,
        "multiplayer_repsawn_timer_speed" => {
            found.level.multiplayer_repsawn_timer_speed = number(value)?;
        }
        "game_mode" => state.game_mode = number(value)?,
        "$HHcМlH" => state.respawn.room_players = number(value)?,
        "system_non_stop" => state.system_non_stop = flag(value)?,
        "$ОMOTе" => state.death_cam = number(value)?,
        "level_end_force" => state.level_end_force = level_end(value)?,
        "music_volume" => state.sound_mix.music_volume = number(value)?,
        "fx_volume" => state.sound_mix.fx_volume = number(value)?,
        _ => return Ok(false),
    }
    Ok(true)
}

fn dump_respawn(found: &Respawned, key: &str, recorded: &Value) -> ReplayResult<Value> {
    let state = &found.state;
    Ok(match key {
        "respawn_logic_last_addr" => hex(state.respawn.respawn_logic_last_addr),
        "$TeIOl" => clip_json(recorded, (clip(recorded)?.0, state.frame_close.menu_shown))?,
        "darkness" => clip_json(recorded, (state.darkness_alpha, state.darkness_visible))?,
        "$A1Hpe" => clip_json(
            recorded,
            (state.respawn.fade_alpha, state.respawn.fade_visible),
        )?,
        "$eMpсp" => clip_json(recorded, (state.whitness_alpha, state.whitness_visible))?,
        "mens" => {
            let mut list = recorded.as_array().ok_or("mens")?.clone();
            for (entry, player) in list.iter_mut().zip(&found.world.mens) {
                entry["dead"] = json!(player.dead);
            }
            Value::Array(list)
        }
        "mp_myid" => hex(state.mp_myid),
        "mp_spectator" => json!(state.mp_spectator),
        "mp_mode" => json!(state.mp_mode),
        "mp_fps" => hex(state.frame_rate.mp_fps),
        "wspeed" => hex(state.wspeed),
        "gspeed" => hex(state.gspeed),
        "last_badge" => hex(state.respawn.last_badge),
        "spawn" => json!(state.spawn),
        "multiplayer_repsawn_timer_speed" => hex(found.level.multiplayer_repsawn_timer_speed),
        "game_mode" => hex(state.game_mode),
        "$HHcМlH" => hex(state.respawn.room_players),
        "system_non_stop" => json!(state.system_non_stop),
        "$ОMOTе" => hex(state.death_cam),
        "level_end_force" => level_end_json(state.level_end_force),
        "music_volume" => hex(state.sound_mix.music_volume),
        "fx_volume" => hex(state.sound_mix.fx_volume),
        _ => recorded.clone(),
    })
}

/// `handle_respawn_and_level_end` with the recorded clock as `getTimer()`
/// and `Date.now()` (one clock in the page, flash.js:3625). The samples
/// record the clips' `_visible` field, which the menu, the death screen,
/// the fade and the white flash are shown by.
#[test]
fn replay_respawn() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut darkened = 0_usize;
    for sample in samples(42163)? {
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        if sample.get("complete") != Some(&json!(true)) {
            continue;
        }
        let input = object(field(field(&sample, "input")?, "globals")?)?;
        let expected = object(field(field(&sample, "output")?, "globals")?)?;
        let mut found = Respawned::default();
        for (key, value) in input {
            if RESPAWN_KEPT.contains(&key.as_str()) {
                continue;
            }
            if RESPAWN_TEXTS.contains(&key.as_str()) {
                if !value.is_string() {
                    return Err(format!("{label}: {key} is not a text").into());
                }
                continue;
            }
            if !load_respawn(&mut found, key, value)? {
                return Err(format!("{label}: unknown global {key}").into());
            }
        }
        let clock_value = number(field(&sample, "clock")?)?;
        let mut events = Events::default();
        pb2_game::respawn::handle_respawn_and_level_end(
            &mut found.state,
            &mut found.world,
            &mut found.level,
            &mut events,
            &mut || clock_value,
            &mut || clock_value,
        )
        .ok_or_else(|| format!("{label}: returned None"))?;
        if found.state.respawn.respawn_logic_last_addr >= 2.0 {
            darkened += 1;
        }
        let mut actual = Map::new();
        for (key, value) in input {
            actual.insert(key.clone(), dump_respawn(&found, key, value)?);
        }
        assert_eq!(&actual, expected, "{label}");
        assert!(events.0.is_empty(), "{label}: events {:?}", events.0);
        count += 1;
    }
    assert!(count > 0, "no samples");
    eprintln!("replay_respawn: {count} samples, {darkened} darkening");
    Ok(())
}
