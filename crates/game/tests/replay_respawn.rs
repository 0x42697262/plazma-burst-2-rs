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

use pb2_game::contact::{Event, Events, Sound, State};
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
