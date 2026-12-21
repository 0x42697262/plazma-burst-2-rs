//! Replay authored floor captures beginning with dispatch one.
extern crate std;
use crate::{DrawSite, Level, RecordedDraw};
use serde_json::Value;
use std::{env, format, fs, path::PathBuf, vec::Vec};

const RADIX: u32 = 16;

fn decode(site: &str, word: &str) -> Result<RecordedDraw, std::boxed::Box<dyn std::error::Error>> {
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

/// Player creation in game/scripts/frame2.js:7317–7320,7741–7743,12294
/// and `flash/pb2_re34_fla/MainTimeline.as:9766–9773,9878–9880,13627`.
/// The map replaces the random facing direction before dispatch one.
fn spawn_draws(trace: &Value) -> Result<usize, std::boxed::Box<dyn std::error::Error>> {
    let startup = trace
        .pointer("/start/startup")
        .and_then(Value::as_array)
        .ok_or("startup")?;
    let sites = [
        ("scripts/frame2.js:7317:9", None),
        ("scripts/frame2.js:7741:22", Some("rand")),
        ("scripts/frame2.js:7742:22", Some("rand2")),
        ("scripts/frame2.js:7743:22", Some("rand3")),
    ];
    let begin = startup
        .iter()
        .position(|draw| {
            draw.get("site").and_then(Value::as_str) == Some("scripts/frame2.js:7317:9")
        })
        .ok_or("missing player creation")?;
    let end = begin + sites.len();
    let player = trace
        .pointer("/start/loaded/player")
        .ok_or("loaded player")?;
    for (draw, (site, field)) in startup
        .get(begin..end)
        .ok_or("short spawn stream")?
        .iter()
        .zip(sites)
    {
        if draw.get("site").and_then(Value::as_str) != Some(site) {
            return Err(format!("missing spawn draw {site}").into());
        }
        let bits = draw
            .get("bits")
            .and_then(Value::as_str)
            .ok_or("spawn bits")?;
        let value = f64::from_bits(u64::from_str_radix(bits, RADIX)?);
        if !(0.0..1.0).contains(&value) {
            return Err(format!("invalid spawn draw {site}").into());
        }
        if let Some(key) = field
            && player.get(key).and_then(Value::as_str) != Some(bits)
        {
            return Err(format!(
                "tick 0 player.{key} expected {:?} actual {bits}",
                player.get(key)
            )
            .into());
        }
    }
    assert_eq!(
        trace
            .pointer("/start/loaded/drawCounter")
            .and_then(Value::as_u64),
        Some(u64::try_from(end)?)
    );
    Ok(end)
}

fn recorded_draws(
    trace: &Value,
    tick: Option<&Value>,
) -> Result<Vec<RecordedDraw>, std::boxed::Box<dyn std::error::Error>> {
    if let Some(record) = tick {
        let sites = record
            .pointer("/expected/origins")
            .and_then(Value::as_array)
            .ok_or("origins")?;
        let words = record
            .pointer("/input/draws")
            .and_then(Value::as_array)
            .ok_or("draws")?;
        assert_eq!(sites.len(), words.len());
        return sites
            .iter()
            .zip(words)
            .map(|(site, word)| decode(site.as_str().ok_or("site")?, word.as_str().ok_or("word")?))
            .collect();
    }
    let startup = trace
        .pointer("/start/startup")
        .and_then(Value::as_array)
        .ok_or("startup")?;
    let offset = spawn_draws(trace)?;
    startup
        .get(offset..)
        .ok_or("invalid offset")?
        .iter()
        .map(|draw| {
            decode(
                draw.get("site").and_then(Value::as_str).ok_or("site")?,
                draw.get("bits").and_then(Value::as_str).ok_or("bits")?,
            )
        })
        .collect()
}
#[cfg(feature = "player-motion")]
#[test]
#[ignore = "requires a local floor entry recording"]
fn observed_fall() -> Result<(), std::boxed::Box<dyn std::error::Error>> {
    let root = PathBuf::from(env::var("PB2_FALL")?);
    let maps = PathBuf::from(env::var("PB2_MAPS")?);
    let source = fs::read_to_string(maps.join("floor.xml"))?;
    let mut trace: Value = serde_json::from_slice(&fs::read(root.join("entry.pb2trace"))?)?;
    compare(&trace, &source)?;
    reject_changed_bit(&mut trace, &source)
}

pub(crate) fn reject_changed_bit(
    trace: &mut Value,
    source: &str,
) -> Result<(), std::boxed::Box<dyn std::error::Error>> {
    let word = trace
        .pointer_mut("/ticks/0/expected/world/player/y")
        .ok_or("player vertical")?;
    let bits = u64::from_str_radix(word.as_str().ok_or("player word")?, RADIX)?;
    *word = Value::String(format!("{:016x}", bits ^ 1));
    let error = compare(trace, source)
        .err()
        .ok_or("one-bit change was accepted")?;
    assert_eq!(
        format!("{error}"),
        format!(
            "tick 2 player.y expected {:016x} actual {bits:016x}",
            bits ^ 1
        )
    );
    Ok(())
}

pub(crate) fn compare(
    trace: &Value,
    source: &str,
) -> Result<(), std::boxed::Box<dyn std::error::Error>> {
    observe(trace, source, |_, _| {})
}

#[derive(Clone)]
pub(crate) struct Dispatch {
    pub(crate) elapsed: crate::Milliseconds,
    pub(crate) across: crate::Horizontal,
    pub(crate) vertical: crate::Vertical,
    pub(crate) pointer: crate::Offset,
    pub(crate) draws: Vec<RecordedDraw>,
}

impl Dispatch {
    pub(crate) fn apply(&self, world: &mut crate::World) -> Result<(), crate::OrderError> {
        world.tick(
            self.elapsed,
            self.across,
            self.vertical,
            self.pointer,
            &self.draws,
        )
    }
}

pub(crate) fn observe(
    trace: &Value,
    source: &str,
    mut visit: impl FnMut(&crate::World, &Dispatch),
) -> Result<(), std::boxed::Box<dyn std::error::Error>> {
    use crate::{Milliseconds, Offset, World};
    if trace.get("schema").and_then(Value::as_u64) != Some(2) {
        return Err("expected schema 2".into());
    }
    let level = Level::load(source).ok_or("invalid map")?;
    let spawn = level.spawn();
    let loaded = trace.pointer("/start/loaded").ok_or("loaded")?;
    crate::level::tests::compare_slots(spawn, loaded)?;
    let mut motion = World::from_level(&level).ok_or("spawn")?;
    if trace
        .pointer("/initial/lite")
        .and_then(serde_json::Value::as_bool)
        .ok_or("lite")?
    {
        motion = motion.with_physics(crate::PhysicsQuality::Lite);
    }
    let read = |bits: &serde_json::Value| -> Result<f64, std::boxed::Box<dyn std::error::Error>> {
        Ok(f64::from_bits(u64::from_str_radix(
            bits.as_str().ok_or("expected bits")?,
            RADIX,
        )?))
    };
    let initial = trace.pointer("/start/world").ok_or("start")?;
    let ticks = trace
        .get("ticks")
        .and_then(serde_json::Value::as_array)
        .ok_or("ticks")?;
    let first_input = trace.pointer("/start/firstInput").ok_or("input")?;
    let startup = spawn_draws(trace)?;
    let mut now = read(loaded.pointer("/clock/1").ok_or("timer origin")?)?;
    assert_eq!(loaded.get("counter").and_then(Value::as_u64), Some(0));
    for (path, value) in [
        ("/clock/0", now),
        ("/clock/2", 0.),
        ("/clock/3", motion.time().world_speed()),
        ("/clock/4", motion.time().speed()),
        ("/clock/5", motion.time().fixed_base()),
        ("/clock/6", 30.),
        ("/pointer/0", 0.),
        ("/pointer/1", 0.),
        ("/pointer/2", motion.camera().horizontal),
        ("/pointer/3", motion.camera().vertical),
        ("/pointer/4", 1.),
    ] {
        assert_eq!(
            value.to_bits(),
            read(loaded.pointer(path).ok_or("initial camera or clock")?)?.to_bits(),
            "tick 0 {path}"
        );
    }
    let grid = crate::level::fields::grid(&level)?;
    assert_eq!(loaded.get("grid"), Some(&grid));
    crate::level::fields::fixed(&motion, &level, loaded, loaded)?;
    crate::level::fields::cells(&motion, loaded)?;
    crate::level::fields::contacts(&motion, loaded, false)?;
    check_body(
        &motion,
        loaded,
        crate::Horizontal::Neutral,
        crate::Vertical::Neutral,
    )?;
    for (index, record) in core::iter::once(None)
        .chain(ticks.iter().map(Some))
        .enumerate()
    {
        let (world, input) = match record {
            None => (initial, first_input),
            Some(tick) => (
                tick.pointer("/expected/world").ok_or("world")?,
                tick.get("input").ok_or("input")?,
            ),
        };
        let counter = world.get("counter").ok_or("counter")?;
        assert_eq!(counter.as_u64(), Some(u64::try_from(index + 1)?));
        assert_eq!(world.get("grid"), Some(&grid), "tick {counter} grid");
        let pointer = Offset {
            horizontal: read(input.pointer("/pointer/0").ok_or("pointer")?)?,
            vertical: read(input.pointer("/pointer/1").ok_or("pointer")?)?,
        };
        let elapsed = u32::try_from(
            input
                .get("elapsed")
                .and_then(serde_json::Value::as_u64)
                .ok_or("elapsed")?,
        )?;
        let draws = recorded_draws(trace, record)?;
        let mut controls = crate::MovementInput::default();
        if let Some(keys) = input.get("keys").and_then(Value::as_array) {
            for key in keys {
                let binding = match key.as_str() {
                    Some("X") => crate::MovementKey::Limp,
                    Some("C") => crate::MovementKey::Kinetic,
                    Some("Z") => crate::MovementKey::Toggle,
                    Some("PageUp") => crate::MovementKey::Enable,
                    Some("PageDown") => crate::MovementKey::Disable,
                    Some("A" | "ArrowLeft") => crate::MovementKey::Left,
                    Some("D" | "ArrowRight") => crate::MovementKey::Right,
                    Some("S" | "ArrowDown") => crate::MovementKey::Crouch,
                    Some("W" | "ArrowUp" | "Space") => crate::MovementKey::Jump,
                    _ => return Err("unknown input".into()),
                };
                controls.set(binding, true);
                if input
                    .get("released")
                    .and_then(Value::as_array)
                    .is_some_and(|released| released.contains(key))
                {
                    controls.set(binding, false);
                }
            }
        }
        motion.attack(
            input
                .get("primary")
                .and_then(Value::as_bool)
                .unwrap_or_default(),
        );
        motion.controls(controls);
        let (across, vertical) = controls.sample();
        if draws
            .iter()
            .zip(draws.iter().rev())
            .any(|(left, right)| left.site != right.site)
        {
            let mut reordered = draws.clone();
            reordered.reverse();
            let mut candidate = motion.clone();
            assert!(
                candidate
                    .tick(Milliseconds(elapsed), across, vertical, pointer, &reordered)
                    .is_err()
            );
        }
        let mut rejected = motion.clone();
        if !draws.is_empty() {
            let missing = rejected.tick(Milliseconds(elapsed), across, vertical, pointer, &[]);
            assert!(missing.is_err(), "missing draw accepted at {counter}");
        }
        let mut extra = draws.clone();
        extra.push(RecordedDraw {
            site: DrawSite::Target,
            value: 0.,
        });
        assert!(
            rejected
                .tick(Milliseconds(elapsed), across, vertical, pointer, &extra)
                .is_err(),
            "extra draw accepted at {counter}"
        );
        let dispatch = Dispatch {
            elapsed: Milliseconds(elapsed),
            across,
            vertical,
            pointer,
            draws,
        };
        visit(&motion, &dispatch);
        dispatch
            .apply(&mut motion)
            .map_err(|error| format!("tick {counter} {error:?}"))?;
        let draw_count = startup + motion.draw_count();
        assert_eq!(
            world.get("drawCounter").and_then(Value::as_u64),
            Some(u64::try_from(draw_count)?),
            "tick {counter} drawCounter"
        );
        crate::level::fields::fixed(&motion, &level, world, loaded)?;
        crate::level::fields::cells(&motion, world)?;
        crate::level::fields::contacts(&motion, world, record.is_some())?;
        let camera = motion.camera();
        for (path, value) in [
            ("/clock/0", now),
            ("/clock/1", now + f64::from(elapsed)),
            ("/clock/2", f64::from(elapsed)),
            ("/clock/6", 30.0),
            ("/pointer/0", motion.pointer().horizontal),
            ("/pointer/1", motion.pointer().vertical),
            ("/pointer/4", 1.0),
            ("/clock/3", motion.time().world_speed()),
            ("/clock/4", motion.time().speed()),
            ("/clock/5", motion.time().fixed_base()),
            ("/pointer/2", camera.horizontal),
            ("/pointer/3", camera.vertical),
        ] {
            assert_eq!(
                value.to_bits(),
                read(world.pointer(path).ok_or("clock or camera")?)?.to_bits(),
                "tick {counter} {path}"
            );
        }
        now += f64::from(elapsed);
        check_body(&motion, world, across, vertical)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires local movement captures"]
fn observed_movement() -> Result<(), std::boxed::Box<dyn std::error::Error>> {
    let scene = env::var("PB2_SCENE")?;
    let (map, sequence) = match scene.as_str() {
        "walk" | "jump" | "crouch" => ("corridor", scene.as_str()),
        "blade" | "clock" | "tap" | "aliases" | "limp" | "slow" | "kinetic" => {
            (scene.as_str(), scene.as_str())
        }
        "wall" => ("wall", "wall"),
        "ceiling" => ("ceiling", "jump"),
        "rebound" => ("rebound", "jump"),
        "deep" | "tie" | "lip" | "shelves" | "stagger" | "pointer" | "pinch" | "squeeze"
        | "strike" | "headhit" | "overlap" => (scene.as_str(), "entry"),
        "edge" | "corner" => (scene.as_str(), "walk"),
        _ => return Err("unsupported movement scene".into()),
    };
    let root = PathBuf::from(env::var("PB2_MOVEMENT")?);
    let maps = PathBuf::from(env::var("PB2_MAPS")?);
    let source = fs::read_to_string(maps.join(format!("{map}.xml")))?;
    let trace: Value = serde_json::from_slice(&fs::read(
        root.join(&scene).join(format!("{sequence}.pb2trace")),
    )?)?;
    assert_eq!(
        trace.get("scene"),
        Some(&Value::String(format!("{map}-{sequence}")))
    );
    compare(&trace, &source)
}
fn check_body(
    motion: &crate::World,
    world: &Value,
    across: crate::Horizontal,
    vertical: crate::Vertical,
) -> Result<(), std::boxed::Box<dyn std::error::Error>> {
    let counter = world.get("counter").ok_or("counter")?;
    let target = motion.target().ok_or("missing player target")?;
    let read = |bits: &serde_json::Value| -> Result<f64, std::boxed::Box<dyn std::error::Error>> {
        Ok(f64::from_bits(u64::from_str_radix(
            bits.as_str().ok_or("expected bits")?,
            RADIX,
        )?))
    };
    let [toe, torso, head, end] = motion.body();
    let [first, second] = motion.legs();
    let [front, back] = motion.hands();
    assert_eq!(
        Some(motion.is_standing()),
        world
            .pointer("/player/stand")
            .and_then(serde_json::Value::as_bool),
        "tick {counter} stand"
    );
    for (key, value) in [
        ("x", motion.position().0),
        ("y", motion.position().1),
        ("tox", motion.velocity().0),
        ("toy", motion.velocity().1),
        ("sit", motion.sit()),
        ("waiting", motion.waiting()),
        (
            "$AМIМ1",
            match across {
                crate::Horizontal::Left => -1.,
                crate::Horizontal::Right => 1.,
                crate::Horizontal::Neutral => 0.,
            },
        ),
        (
            "$TНесe",
            match vertical {
                crate::Vertical::Jump => -1.,
                crate::Vertical::Crouch => 1.,
                crate::Vertical::Neutral => 0.,
            },
        ),
        ("$AА11с", motion.gait()),
        ("$ееоАН", motion.side()),
        ("$pМсМе", motion.aim()),
        ("tarx", target.horizontal),
        ("tary", target.vertical),
        ("$еМIMО", motion.moving_speed()),
        ("$сlОI0", motion.step_phase()),
    ] {
        let expected = read(
            world
                .get("player")
                .and_then(|player| player.get(key))
                .ok_or("player")?,
        )?;
        if value.to_bits() != expected.to_bits() {
            return Err(format!(
                "tick {counter} player.{key} expected {:016x} actual {:016x}",
                expected.to_bits(),
                value.to_bits()
            )
            .into());
        }
    }
    for (index, atom) in [toe, first, second, front, back, torso, head, end]
        .iter()
        .enumerate()
    {
        for (key, value) in [
            ("ax", atom.position.horizontal),
            ("ay", atom.position.vertical),
            ("lax", atom.previous.horizontal),
            ("lay", atom.previous.vertical),
            ("atox", atom.velocity.horizontal),
            ("atoy", atom.velocity.vertical),
        ] {
            let expected = read(
                world
                    .pointer(&format!("/atoms/{key}/{index}"))
                    .ok_or("atom")?,
            )?;
            assert_eq!(
                value.to_bits(),
                expected.to_bits(),
                "tick {counter} {key} {index}: {value} expected {expected}"
            );
        }
    }
    Ok(())
}
