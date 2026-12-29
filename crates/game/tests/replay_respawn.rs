//! Replay the frame's last callees against the Chrome snapshots of
//! `tools/oracle/player-capture.sh`: `damage_sound_logic` from
//! `target/scenes-frame-tail` and `target/scenes-frame-whole`, and
//! `handle_respawn_and_level_end` from `target/scenes-frame-whole`, whose
//! samples hold the clips' `_visible` field (`PB2_SCOPE=whole`). Every
//! recorded global is loaded by name or named here as one the call does
//! not write and kept as recorded; after the call the whole recording is
//! compared by bits. A recorded global this file does not know fails the
//! replay.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

mod evidence;
mod names;

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, LevelEnd, Player, Sound, State};
use pb2_game::gravitator_sound::{LoopSound, LoopSoundAction, SoundTransform};
use pb2_game::map_load::level::Level;
use serde_json::{Map, Value, json};
use std::{error::Error, path::Path, process::Command};

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

fn samples(root: &str) -> ReplayResult<Vec<Value>> {
    let output = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg("tools/oracle/replay-values.ts")
        .arg(root)
        .output()?;
    if evidence::is_missing(&output)? {
        return Ok(Vec::new());
    }
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = String::from_utf8(output.stdout)?;
    rows.lines()
        .map(|row| Ok(names::readable(serde_json::from_str(row)?)?))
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

/// The sound objects of the original that `damage_sound_logic` names and
/// the page never defines (recorded as `{}`): it passes them to
/// `play_sound_full`, whose calls are the events checked instead.
const DAMAGE_SOUNDS: [&str; 3] = ["@hit_dmg3", "@hit_dmg2", "@hit_dmg"];

/// `damage_sound_logic` with its argument `gspeed`. The cleared slot
/// `cleared` reads `undefined` until the first call with hit sounds
/// on sets it to `null`.
#[test]
fn replay_damage_sound_logic() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut with_sounds = 0_usize;
    for sample in samples("damage_sound_logic")? {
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
                "@cleared" => {
                    sounds.cleared = match value {
                        found if is_undefined(found) => false,
                        Value::Null => true,
                        found => return Err(format!("{label}: @cleared {found}").into()),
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
        assert!(pb2_game::hit_sound::damage_sound_logic(&mut state, &mut events, gspeed).is_some());
        let sounds = &state.hit_sound;
        let mut actual = Map::new();
        for (key, value) in input {
            let dumped = match key.as_str() {
                "HIT_SOUNDS" => hex(sounds.hit_sounds),
                "hit_frags_timer" => hex(sounds.hit_frags_timer),
                "hit_frags" => hexes(&sounds.hit_frags),
                "hit_frame_damage" => hex(sounds.hit_frame_damage),
                "@cleared" if sounds.cleared => Value::Null,
                "@cleared" => json!(["undefined"]),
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
                    Event::PlaySoundFull(
                        Sound::HitDamage | Sound::HitDamage2 | Sound::HitDamage3,
                        _
                    ) | Event::PlaySoundFullLater(Sound::HitFrag, _)
                )
            })
            .count();
        assert_eq!(played, events.0.len(), "{label}: other events");
        count += 1;
    }
    assert!(count > 0 || evidence::skipped(), "no samples");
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

/// `level_end_force` from its text.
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
    "@frame_guard",
    "@load_count",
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

/// The texts of the original the function names (level ends, frame
/// labels, the server's message and field names) and the property names
/// it reads by a computed key: constants.
const RESPAWN_TEXTS: &[&str] = &[
    "@\"\"#2",
    "@\"credits\"",
    "@\"complete\"",
    "@\"exit\"",
    "@\"match_details\"",
    "@\"respawn_model\"",
    "@\"v2\"",
    "@\"RELIABLE_ENTER_RESPAWN_QUEUE\"",
    "@\"L2()\"",
    "@\"MPLobby\"",
    "@\"campaign\"",
    "@\"restart\"",
    "@\"loading\"#2",
    "@\"failed\"",
    "@\"main\"",
    "@\"channel\"",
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
        "@menu_panel" => state.frame_close.menu_shown = clip(value)?.1,
        "darkness" => (state.darkness_alpha, state.darkness_visible) = clip(value)?,
        "@fade_clip" => (state.respawn.fade_alpha, state.respawn.fade_visible) = clip(value)?,
        "@whitness" => (state.whitness_alpha, state.whitness_visible) = clip(value)?,
        "mens" => {
            found.world.mens = value
                .as_array()
                .ok_or("mens")?
                .iter()
                .map(|recorded| {
                    Ok(Player {
                        dead: flag(field(recorded, "dead")?)?,
                        b_toe: Some(0.0),
                        b_body: Some(0.0),
                        b_arm1: Some(0.0),
                        b_arm2: Some(0.0),
                        b_leg1: Some(0.0),
                        b_leg2: Some(0.0),
                        b_head_start: Some(0.0),
                        b_head_end: Some(0.0),
                        b_brk1: Some(0.0),
                        b_brk2: Some(0.0),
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
        "@room_players" => state.respawn.room_players = number(value)?,
        "system_non_stop" => state.system_non_stop = flag(value)?,
        "@death_cam" => state.death_cam = number(value)?,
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
        "@menu_panel" => clip_json(recorded, (clip(recorded)?.0, state.frame_close.menu_shown))?,
        "darkness" => clip_json(recorded, (state.darkness_alpha, state.darkness_visible))?,
        "@fade_clip" => clip_json(
            recorded,
            (state.respawn.fade_alpha, state.respawn.fade_visible),
        )?,
        "@whitness" => clip_json(recorded, (state.whitness_alpha, state.whitness_visible))?,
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
        "@room_players" => hex(state.respawn.room_players),
        "system_non_stop" => json!(state.system_non_stop),
        "@death_cam" => hex(state.death_cam),
        "level_end_force" => level_end_json(state.level_end_force),
        "music_volume" => hex(state.sound_mix.music_volume),
        "fx_volume" => hex(state.sound_mix.fx_volume),
        _ => recorded.clone(),
    })
}

/// `handle_respawn_and_level_end` with the recorded clock as `getTimer()`
/// and `Date.now()` (one clock in the page). The samples record the
/// clips' `_visible` field, which the menu, the death screen, the fade
/// and the white flash are shown by.
#[test]
fn replay_respawn() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut darkened = 0_usize;
    for sample in samples("handle_respawn_and_level_end")? {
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
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_respawn: {count} samples, {darkened} darkening");
    Ok(())
}

/// A recorded `SoundTransform`: the data fields behind its getters.
fn transform(value: &Value) -> ReplayResult<SoundTransform> {
    Ok(SoundTransform {
        volume: number(field(value, "_volume")?)?,
        left_to_left: number(field(value, "_leftToLeft")?)?,
        left_to_right: number(field(value, "_leftToRight")?)?,
        right_to_left: number(field(value, "_rightToLeft")?)?,
        right_to_right: number(field(value, "_rightToRight")?)?,
    })
}

fn transform_json(found: &SoundTransform) -> Value {
    json!({
        "_volume": hex(found.volume),
        "_leftToLeft": hex(found.left_to_left),
        "_leftToRight": hex(found.left_to_right),
        "_rightToLeft": hex(found.right_to_left),
        "_rightToRight": hex(found.right_to_right),
    })
}

/// The channel global each looping sound plays on.
fn channel_name(sound: LoopSound) -> &'static str {
    match sound {
        LoopSound::Gravitator => "gravitatorch",
        LoopSound::Music => "musch",
        LoopSound::AmbientWind => "@wind_channel",
        LoopSound::AmbientBase => "@base_channel",
        LoopSound::MainSong => "main_song_ch",
    }
}

/// Globals `update_gravitator_vol` reads and never writes: the sounds it
/// plays (`play` only), `Event`, the label `"gaming"` and the property
/// names it reads by a computed key; kept as recorded.
const GRAVITATOR_KEPT: &[&str] = &[
    "@gravitator2",
    "@gameplay_song",
    "@am_wind",
    "@am_base",
    "@main_song",
    "Event",
    "@\"gaming\"#2",
    "position_horizontal",
    "position_vertical",
    "hunt",
    "team",
];

/// The main timeline's frame of the label `gaming`.
const GAMING_FRAME: f64 = 18.0;

/// One sample's state for `update_gravitator_vol`.
#[derive(Default)]
struct Mixed {
    state: State,
    world: World,
    level: Level,
}

fn load_mix(found: &mut Mixed, key: &str, value: &Value) -> ReplayResult<bool> {
    let state = &mut found.state;
    let mix = &mut state.sound_mix;
    match key {
        "nonmute" => mix.nonmute = flag(value)?,
        "grav_working" => mix.grav_working = flag(value)?,
        "mus_working" => mix.mus_working = flag(value)?,
        "am_wind_working" => mix.am_wind_working = flag(value)?,
        "am_base_working" => mix.am_base_working = flag(value)?,
        "main_song_working" => mix.main_song_working = flag(value)?,
        "@no_wind" => mix.no_wind = flag(value)?,
        "wind_base" => mix.wind_base = number(value)?,
        "music_volume" => mix.music_volume = number(value)?,
        "fx_volume" => mix.fx_volume = number(value)?,
        "custom_songs" => {
            if !value.as_array().ok_or("custom_songs")?.is_empty() {
                return Err("recorded custom songs are not loaded yet".into());
            }
        }
        "smod" => mix.smod = optional(value)?,
        "smod2" => mix.smod2 = optional(value)?,
        "@main_song_started" => mix.main_song_started = optional(value)?,
        "vol" => mix.master_volume = number(field(value, "_volume")?)?,
        "gravitator_transform" => mix.gravitator_transform = transform(value)?,
        "mus_transform" => mix.mus_transform = transform(value)?,
        "am_base_transform" => mix.am_base_transform = transform(value)?,
        "am_wind_transform" => mix.am_wind_transform = transform(value)?,
        "main_song_transform" => mix.main_song_transform = transform(value)?,
        "gravitatorch" => mix.has_gravitator_channel = !value.is_null() && !is_undefined(value),
        "musch" => mix.has_music_channel = !value.is_null() && !is_undefined(value),
        "main_song_ch" | "@wind_channel" | "@base_channel" => {}
        "@gravitator_decors" => {
            let members = field(value, "values")?
                .as_array()
                .ok_or("@gravitator_decors")?;
            if !members.is_empty() {
                return Err(
                    "a gravitator decoration, which these samples record without decors".into(),
                );
            }
            found.level.gravitator_decors.clear();
        }
        "currentFrameLabel" => {
            if value != &json!("gaming") {
                return Err(format!("currentFrameLabel {value}").into());
            }
            state.main_timeline_frame = GAMING_FRAME;
        }
        "xx" => state.xx = number(value)?,
        "yy" => state.yy = number(value)?,
        "xx2" => state.xx2 = number(value)?,
        "yy2" => state.yy2 = number(value)?,
        "ok" => state.ok = flag(value)?,
        "ok2" => state.ok2 = flag(value)?,
        "i" => state.loop_index = number(value)?,
        "mp_myid" => state.mp_myid = number(value)?,
        "playerstotal" => state.playerstotal = number(value)?,
        "dist_to_face" => state.dist_to_face = number(value)?,
        "game_scale" => state.game_scale = number(value)?,
        "game" => {
            state.game_horizontal = number(field(value, "position_horizontal")?)?;
            state.game_vertical = number(field(value, "position_vertical")?)?;
        }
        "darkness" => state.darkness_alpha = number(field(value, "alpha")?)?,
        "music_colddown" => found.level.music_colddown = number(value)?,
        "cur_music_volume" => found.level.cur_music_volume = number(value)?,
        "mens" => {
            found.world.mens = value
                .as_array()
                .ok_or("mens")?
                .iter()
                .map(|recorded| {
                    Ok(Player {
                        dead: flag(field(recorded, "dead")?)?,
                        dying: flag(field(recorded, "dying")?)?,
                        io: flag(field(recorded, "io")?)?,
                        hunt: number(field(recorded, "hunt")?)?,
                        team: number(field(recorded, "team")?)?,
                        position_horizontal: number(field(recorded, "position_horizontal")?)?,
                        position_vertical: number(field(recorded, "position_vertical")?)?,
                        b_toe: Some(0.0),
                        b_body: Some(0.0),
                        b_arm1: Some(0.0),
                        b_arm2: Some(0.0),
                        b_leg1: Some(0.0),
                        b_leg2: Some(0.0),
                        b_head_start: Some(0.0),
                        b_head_end: Some(0.0),
                        b_brk1: Some(0.0),
                        b_brk2: Some(0.0),
                        ..Player::default()
                    })
                })
                .collect::<ReplayResult<_>>()?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn optional(value: &Value) -> ReplayResult<Option<f64>> {
    if is_undefined(value) {
        return Ok(None);
    }
    Ok(Some(number(value)?))
}

fn optional_json(value: Option<f64>) -> Value {
    value.map_or_else(|| json!(["undefined"]), hex)
}

fn dump_mix(
    found: &Mixed,
    channels: &Map<String, Value>,
    key: &str,
    recorded: &Value,
) -> ReplayResult<Value> {
    let state = &found.state;
    let mix = &state.sound_mix;
    if let Some(channel) = channels.get(key) {
        return Ok(channel.clone());
    }
    Ok(match key {
        "nonmute" => json!(mix.nonmute),
        "grav_working" => json!(mix.grav_working),
        "mus_working" => json!(mix.mus_working),
        "am_wind_working" => json!(mix.am_wind_working),
        "am_base_working" => json!(mix.am_base_working),
        "main_song_working" => json!(mix.main_song_working),
        "@no_wind" => json!(mix.no_wind),
        "wind_base" => hex(mix.wind_base),
        "music_volume" => hex(mix.music_volume),
        "fx_volume" => hex(mix.fx_volume),
        "smod" => optional_json(mix.smod),
        "smod2" => optional_json(mix.smod2),
        "@main_song_started" => optional_json(mix.main_song_started),
        "vol" => {
            let mut fields = object(recorded)?.clone();
            fields.insert("_volume".to_owned(), hex(mix.master_volume));
            Value::Object(fields)
        }
        "gravitator_transform" => transform_json(&mix.gravitator_transform),
        "mus_transform" => transform_json(&mix.mus_transform),
        "am_base_transform" => transform_json(&mix.am_base_transform),
        "am_wind_transform" => transform_json(&mix.am_wind_transform),
        "main_song_transform" => transform_json(&mix.main_song_transform),
        "xx" => hex(state.xx),
        "yy" => hex(state.yy),
        "xx2" => hex(state.xx2),
        "yy2" => hex(state.yy2),
        "ok" => json!(state.ok),
        "ok2" => json!(state.ok2),
        "i" => hex(state.loop_index),
        "darkness" => {
            let mut fields = object(recorded)?.clone();
            fields.insert("alpha".to_owned(), hex(state.darkness_alpha));
            Value::Object(fields)
        }
        "music_colddown" => hex(found.level.music_colddown),
        "cur_music_volume" => hex(found.level.cur_music_volume),
        _ => recorded.clone(),
    })
}

/// `update_gravitator_vol` with the recorded clock. A channel's
/// `soundTransform` after the call is the transform of its last
/// [`Event::LoopSound`] mix or play (a stop leaves the channel's), and
/// the call plays or stops no channel the recording does not show.
#[test]
fn replay_update_gravitator_vol() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut mixed = 0_usize;
    for sample in samples("update_gravitator_vol")? {
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        if sample.get("complete") != Some(&json!(true)) {
            continue;
        }
        let input = object(field(field(&sample, "input")?, "globals")?)?;
        let expected = object(field(field(&sample, "output")?, "globals")?)?;
        let mut found = Mixed::default();
        for (key, value) in input {
            if GRAVITATOR_KEPT.contains(&key.as_str()) {
                continue;
            }
            if !load_mix(&mut found, key, value)? {
                return Err(format!("{label}: unknown global {key}").into());
            }
        }
        let clock_value = number(field(&sample, "clock")?)?;
        let mut events = Events::default();
        pb2_game::gravitator_sound::update_gravitator_vol(
            &mut found.state,
            &found.world,
            &mut found.level,
            &mut events,
            &mut || clock_value,
        )
        .ok_or_else(|| format!("{label}: returned None"))?;
        let mut channels = Map::new();
        for event in &events.0 {
            let Event::LoopSound(sound, action) = event else {
                return Err(format!("{label}: event {event:?}").into());
            };
            let name = channel_name(*sound);
            let recorded = input
                .get(name)
                .ok_or_else(|| format!("{label}: no {name}"))?;
            let mut channel = channels
                .get(name)
                .cloned()
                .unwrap_or_else(|| recorded.clone());
            match action {
                LoopSoundAction::Stop => {}
                LoopSoundAction::Play(mix) | LoopSoundAction::Mix(mix) => {
                    channel
                        .as_object_mut()
                        .ok_or_else(|| format!("{label}: {name} is not an object"))?
                        .insert("sound_transform".to_owned(), transform_json(mix));
                    mixed += 1;
                }
            }
            channels.insert(name.to_owned(), channel);
        }
        let mut actual = Map::new();
        for (key, value) in input {
            actual.insert(key.clone(), dump_mix(&found, &channels, key, value)?);
        }
        assert_eq!(&actual, expected, "{label}");
        count += 1;
    }
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_update_gravitator_vol: {count} samples, {mixed} channel mixes");
    Ok(())
}
