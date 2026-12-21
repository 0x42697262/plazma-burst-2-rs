use crate::desktop::stage::{Stage, exposed};
use flate2::read::ZlibDecoder;
use pb2_sim::{
    DrawSite, Level, Milliseconds, MovementInput, MovementKey, Offset, PhysicsQuality, Rate,
    RecordedDraw, World,
};
use serde_json::Value;
use std::{boxed::Box, error::Error, format, io::Read, vec::Vec};

type ResultOf<Output> = Result<Output, Box<dyn Error>>;
const MAGIC: &[u8] = b"PB2B02";
const WORD: u8 = 0xff;
const MAX_RECORD: u64 = 8 * 1024 * 1024;

fn block<'data>(bytes: &mut &'data [u8]) -> ResultOf<&'data [u8]> {
    let size = bytes.split_off(..4).ok_or("missing block size")?;
    let length = usize::try_from(u32::from_be_bytes(size.try_into()?))?;
    bytes
        .split_off(..length)
        .ok_or_else(|| "incomplete block".into())
}

fn decode(mut bytes: &[u8]) -> ResultOf<Value> {
    let mut json = Vec::with_capacity(bytes.len());
    while let Some(offset) = bytes.iter().position(|byte| *byte == WORD) {
        json.extend_from_slice(bytes.split_off(..offset).ok_or("text")?);
        bytes.split_off_first().ok_or("marker")?;
        let bits = bytes.split_off(..8).ok_or("short binary64")?;
        json.extend_from_slice(
            format!("\"{:016x}\"", u64::from_be_bytes(bits.try_into()?)).as_bytes(),
        );
    }
    json.extend_from_slice(bytes);
    Ok(serde_json::from_slice(&json)?)
}

const RADIX: u32 = 16;

fn draw(site: &str, word: &str) -> Result<RecordedDraw, std::boxed::Box<dyn std::error::Error>> {
    let site = match site {
        "scripts/frame2.js:36815:22" => DrawSite::Footstep,
        "scripts/frame2.js:24477:22" => DrawSite::Impact,
        "scripts/frame2.js:33902:27" => DrawSite::Target,
        _ => {
            let (line, column) = site
                .strip_prefix("scripts/frame2.js:")
                .and_then(|location| location.split_once(':'))
                .ok_or("unknown origin")?;
            DrawSite::Effect(line.parse()?, column.parse()?)
        }
    };
    Ok(RecordedDraw {
        site,
        value: f64::from_bits(u64::from_str_radix(word, RADIX)?),
    })
}

pub(crate) struct Replay {
    controls: Value,
    trace: Value,
    pub(crate) count: usize,
}

fn word(value: &Value) -> ResultOf<u64> {
    Ok(u64::from_str_radix(
        value.as_str().ok_or("binary64")?,
        RADIX,
    )?)
}

impl Replay {
    pub(crate) fn read(
        bytes: &[u8],
        rate: Rate,
        physics: PhysicsQuality,
    ) -> ResultOf<(Self, Stage)> {
        let mut records = bytes.strip_prefix(MAGIC).ok_or("Expected PB2B02 archive")?;
        let speed = match rate {
            Rate::Twenty => 1,
            Rate::Thirty => 2,
            Rate::Sixty => 3,
        };
        let lite = matches!(physics, PhysicsQuality::Lite);
        let mut selected = None;
        for index in 1..=3 {
            for quality in [false, true] {
                let data = block(&mut records)?;
                if speed == index && lite == quality {
                    selected = Some(data);
                }
            }
        }
        if !records.is_empty() {
            return Err("Extra records".into());
        }
        let compressed = selected.ok_or("Missing setting")?;
        let mut data = Vec::new();
        let mut decoder = ZlibDecoder::new(compressed);
        decoder.by_ref().take(MAX_RECORD).read_to_end(&mut data)?;
        if decoder.total_in() != u64::try_from(compressed.len())? {
            return Err("Invalid compressed length".into());
        }
        let mut record = data.as_slice();
        let source = std::str::from_utf8(block(&mut record)?)?;
        let level = Level::load(source).ok_or("Invalid parity map")?;
        let controls = decode(block(&mut record)?)?;
        let trace = decode(block(&mut record)?)?;
        let count = trace
            .pointer("/ticks")
            .ok_or("missing field")?
            .as_array()
            .ok_or("ticks")?
            .len();
        if !record.is_empty()
            || trace.pointer("/schema").ok_or("missing field")? != 2
            || trace.pointer("/initial/rate").ok_or("missing field")? != speed
            || trace.pointer("/initial/lite").ok_or("missing field")? != lite
            || trace.pointer("/build").ok_or("missing field")? != "v1769098419"
            || controls
                .pointer("/inputs")
                .ok_or("missing field")?
                .as_array()
                .ok_or("inputs")?
                .len()
                != count
        {
            return Err("Inconsistent replay header".into());
        }
        let stage = Stage {
            initial: World::from_level(&level)
                .ok_or("spawn")?
                .with_physics(physics),
            walls: level.walls().to_vec(),
            edges: exposed(level.walls()),
            backgrounds: Vec::new(),
            campaign: false,
            bottom: f64::INFINITY,
            omissions: String::new(),
        };
        Ok((
            Self {
                controls,
                trace,
                count: count + 1,
            },
            stage,
        ))
    }

    pub(crate) fn step(&self, index: usize, player: &mut World) -> ResultOf<()> {
        let mut draws = Vec::new();
        let (input, expected) = if let Some(prior) = index.checked_sub(1) {
            let input = self
                .controls
                .pointer(&format!("/inputs/{prior}"))
                .ok_or("missing field")?;
            let expected = self
                .trace
                .pointer(&format!("/ticks/{prior}/expected"))
                .ok_or("missing field")?;
            let sites = expected
                .pointer("/origins")
                .ok_or("missing field")?
                .as_array()
                .ok_or("origins")?;
            let values = input
                .pointer("/draws")
                .ok_or("missing field")?
                .as_array()
                .ok_or("draws")?;
            if values.len() != sites.len() {
                return Err("Draw count".into());
            }
            for (site, value) in sites.iter().zip(values) {
                draws.push(draw(
                    site.as_str().ok_or("site")?,
                    value.as_str().ok_or("bits")?,
                )?);
            }
            (input, expected.pointer("/world").ok_or("missing field")?)
        } else {
            let offset = usize::try_from(
                self.trace
                    .pointer("/start/loaded/drawCounter")
                    .ok_or("missing field")?
                    .as_u64()
                    .ok_or("offset")?,
            )?;
            for event in self
                .controls
                .pointer("/startup")
                .ok_or("missing field")?
                .as_array()
                .and_then(|items| items.get(offset..))
                .ok_or("startup")?
            {
                draws.push(draw(
                    event
                        .pointer("/site")
                        .ok_or("missing field")?
                        .as_str()
                        .ok_or("site")?,
                    event
                        .pointer("/bits")
                        .ok_or("missing field")?
                        .as_str()
                        .ok_or("bits")?,
                )?);
            }
            (
                self.controls
                    .pointer("/firstInput")
                    .ok_or("missing field")?,
                self.trace.pointer("/start/world").ok_or("missing field")?,
            )
        };
        let mut controls = MovementInput::default();
        if let Some(keys) = input.get("keys").and_then(Value::as_array) {
            for key in keys {
                let action = match key.as_str() {
                    Some("X") => MovementKey::Limp,
                    Some("C") => MovementKey::Kinetic,
                    Some("Z") => MovementKey::Toggle,
                    Some("PageUp") => MovementKey::Enable,
                    Some("PageDown") => MovementKey::Disable,
                    Some("A" | "ArrowLeft") => MovementKey::Left,
                    Some("D" | "ArrowRight") => MovementKey::Right,
                    Some("S" | "ArrowDown") => MovementKey::Crouch,
                    Some("W" | "ArrowUp" | "Space") => MovementKey::Jump,
                    _ => return Err("key".into()),
                };
                controls.set(action, true);
                if input
                    .get("released")
                    .and_then(Value::as_array)
                    .is_some_and(|released| released.contains(key))
                {
                    controls.set(action, false);
                }
            }
        }
        player.attack(
            input
                .get("primary")
                .and_then(Value::as_bool)
                .unwrap_or_default(),
        );
        player.controls(controls);
        let (across, vertical) = controls.sample();
        let elapsed = Milliseconds(u32::try_from(
            input
                .pointer("/elapsed")
                .ok_or("missing field")?
                .as_u64()
                .ok_or("elapsed")?,
        )?);
        let pointer = Offset {
            horizontal: f64::from_bits(word(input.pointer("/pointer/0").ok_or("missing field")?)?),
            vertical: f64::from_bits(word(input.pointer("/pointer/1").ok_or("missing field")?)?),
        };
        player
            .tick(elapsed, across, vertical, pointer, &draws)
            .map_err(|error| format!("draw {error:?}"))?;
        compare(expected, player)
    }
}

fn compare(expected: &Value, player: &World) -> ResultOf<()> {
    let check = |path: &str, value: f64| -> ResultOf<()> {
        let reference = word(
            expected
                .pointer(path)
                .ok_or_else(|| format!("Missing {path}"))?,
        )?;
        let actual = value.to_bits();
        if actual != reference {
            return Err(format!("{path} expected {reference:016x} actual {actual:016x}").into());
        }
        Ok(())
    };
    for (path, value) in [
        ("/player/x", player.position().0),
        ("/player/y", player.position().1),
        ("/player/tox", player.velocity().0),
        ("/player/toy", player.velocity().1),
        ("/player/sit", player.sit()),
        ("/player/waiting", player.waiting()),
        ("/clock/3", player.time().world_speed()),
        ("/clock/5", player.time().fixed_base()),
        ("/pointer/0", player.pointer().horizontal),
        ("/pointer/1", player.pointer().vertical),
        ("/pointer/2", player.camera().horizontal),
        ("/pointer/3", player.camera().vertical),
    ] {
        check(path, value)?;
    }
    if expected.pointer("/player/stand").ok_or("missing field")? != player.is_standing() {
        return Err("player.stand".into());
    }
    let atoms = player.atoms();
    for (name, values) in [
        ("ax", atoms.horizontal),
        ("ay", atoms.vertical),
        ("lax", atoms.previous_horizontal),
        ("lay", atoms.previous_vertical),
        ("atox", atoms.speed_horizontal),
        ("atoy", atoms.speed_vertical),
    ] {
        for (index, value) in values.iter().enumerate() {
            check(&format!("/atoms/{name}/{index}"), *value)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn changed_bit() -> ResultOf<()> {
    const FLOOR_RECORDING: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/sim/tests/fixtures/whole/floor-entry.pb2"
    ));
    let bytes = FLOOR_RECORDING;
    let (mut replay, stage) = Replay::read(bytes, Rate::Sixty, PhysicsQuality::Full)?;
    let mut world = stage.initial.clone();
    for index in 0..replay.count {
        replay.step(index, &mut world)?;
    }
    let value = replay
        .trace
        .pointer_mut("/ticks/0/expected/world/player/y")
        .ok_or("y")?;
    *value = Value::String(format!("{:016x}", word(value)? ^ 1));
    let mut world = stage.initial;
    replay.step(0, &mut world)?;
    let error = replay
        .step(1, &mut world)
        .err()
        .ok_or("changed bit accepted")?;
    assert!(error.to_string().starts_with("/player/y expected"));
    Ok(())
}

#[cfg(test)]
#[test]
fn replay_matrix() -> ResultOf<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/sim/tests/fixtures/whole");
    let mut total = 0;
    for entry in std::fs::read_dir(root)? {
        let path = entry?.path();
        if path.extension().is_none_or(|extension| extension != "pb2") {
            continue;
        }
        let bytes = std::fs::read(&path)?;
        for rate in [Rate::Twenty, Rate::Thirty, Rate::Sixty] {
            for physics in [PhysicsQuality::Full, PhysicsQuality::Lite] {
                let (replay, stage) = Replay::read(&bytes, rate, physics)?;
                let mut player = stage.initial;
                for index in 0..replay.count {
                    replay.step(index, &mut player).map_err(|error| {
                        format!(
                            "{} {rate:?} {physics:?} tick {} {error}",
                            path.display(),
                            index + 1
                        )
                    })?;
                }
                total += 1;
            }
        }
    }
    assert_eq!(total, 162);
    Ok(())
}
