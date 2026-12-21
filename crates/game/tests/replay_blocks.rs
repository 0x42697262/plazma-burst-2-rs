//! Replay blocks of `PlayerLogic` against the Chrome snapshots that
//! `tools/oracle/player-capture.sh` takes of the authored scenes with a
//! bot, a death and a dropped gun (`maps/test/README.md`). The sampler
//! records a block between its first statement and the first statement
//! that can follow it (`tools/oracle/physics-scope.ts`): every global and
//! `PlayerLogic` local the block names, and the properties it reads of the
//! objects they hold. Every recorded value is loaded by name and compared
//! by bits after the block; a recorded global or property this file does
//! not know fails the replay. Callees' writes to values the block does not
//! name are not recorded and not compared.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

use pb2_game::atom::World;
use pb2_game::contact::{Events, Player, State, Subject};
use pb2_game::integration::Gun;
use pb2_game::region::UseTarget;
use pb2_game::script_value::ScriptValue;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    error::Error,
    path::Path,
    process::Command,
};

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

/// `curwea` of a character holding no gun.
const NO_GUN: f64 = -1.0;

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
    eprint!("{}", String::from_utf8_lossy(&output.stderr));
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

fn is_undefined(value: &Value) -> bool {
    value == &json!(["undefined"])
}

fn number(value: &Value) -> ReplayResult<f64> {
    Ok(f64::from_bits(u64::from_str_radix(
        value
            .as_str()
            .ok_or_else(|| format!("expected binary64, got {value}"))?,
        16,
    )?))
}

fn flag(value: &Value) -> ReplayResult<bool> {
    value
        .as_bool()
        .ok_or_else(|| format!("expected boolean, got {value}").into())
}

fn script_value(value: &Value) -> ReplayResult<ScriptValue> {
    Ok(match value {
        Value::Null => ScriptValue::Null,
        Value::Bool(flag) => ScriptValue::Boolean(*flag),
        Value::String(_) => ScriptValue::Number(number(value)?),
        _ if is_undefined(value) => ScriptValue::Undefined,
        _ => return Err(format!("unexpected value {value}").into()),
    })
}

fn script_json(value: ScriptValue) -> Value {
    match value {
        ScriptValue::Null => Value::Null,
        ScriptValue::Undefined => json!(["undefined"]),
        ScriptValue::Boolean(flag) => json!(flag),
        ScriptValue::Number(number) => hex(number),
    }
}

fn list<Item>(
    value: &Value,
    read: impl Fn(&Value) -> ReplayResult<Item>,
) -> ReplayResult<Vec<Item>> {
    value
        .as_array()
        .ok_or_else(|| format!("expected array, got {value}"))?
        .iter()
        .map(read)
        .collect()
}

/// Stand-in for `undefined` in a number global: a NaN with a payload no
/// arithmetic produces, so an untouched global keeps its bits.
const UNDEFINED_NUMBER: u64 = 0x7ff8_dead_0000_0001;

fn number_or_undefined(value: &Value) -> ReplayResult<f64> {
    if is_undefined(value) {
        return Ok(f64::from_bits(UNDEFINED_NUMBER));
    }
    number(value)
}

fn hex_or_undefined(value: f64) -> Value {
    if value.to_bits() == UNDEFINED_NUMBER {
        return json!(["undefined"]);
    }
    hex(value)
}

fn hex(value: f64) -> Value {
    json!(format!("{:016x}", value.to_bits()))
}

fn hexes(values: &[f64]) -> Value {
    Value::Array(values.iter().copied().map(hex).collect())
}

fn index(value: f64) -> ReplayResult<usize> {
    pb2_game::atom::slot(value).ok_or_else(|| format!("bad index {value}").into())
}

/// A field of a recorded object by its Rust name.
#[derive(Debug)]
enum Slot<'object> {
    Number(&'object mut f64),
    Flag(&'object mut bool),
    Script(&'object mut ScriptValue),
}

fn player_slots(player: &mut Player) -> Vec<(&'static str, Slot<'_>)> {
    vec![
        ("inwater", Slot::Flag(&mut player.inwater)),
        (
            "position_horizontal",
            Slot::Number(&mut player.position_horizontal),
        ),
        (
            "position_vertical",
            Slot::Number(&mut player.position_vertical),
        ),
        ("scale", Slot::Number(&mut player.scale)),
        ("sit", Slot::Number(&mut player.sit)),
        ("tox", Slot::Number(&mut player.tox)),
        ("toy", Slot::Number(&mut player.toy)),
        ("mobility", Slot::Number(&mut player.mobility)),
        ("stability", Slot::Number(&mut player.stability)),
        ("isplayer", Slot::Flag(&mut player.isplayer)),
        ("hea", Slot::Number(&mut player.hea)),
        ("hp_body", Slot::Number(&mut player.hp_body)),
        ("hp_legs", Slot::Number(&mut player.hp_legs)),
        ("lastshotbygun", Slot::Number(&mut player.lastshotbygun)),
        ("act_movey", Slot::Number(&mut player.act_movey)),
        ("act_movex", Slot::Number(&mut player.act_movex)),
        ("jump_scale", Slot::Number(&mut player.jump_scale)),
        ("b_leg1", Slot::Number(&mut player.b_leg1)),
        ("b_leg2", Slot::Number(&mut player.b_leg2)),
        ("hp_head", Slot::Number(&mut player.hp_head)),
        ("stand", Slot::Flag(&mut player.stand)),
        ("armored", Slot::Number(&mut player.armored)),
        ("b_body", Slot::Number(&mut player.b_body)),
        ("b_toe", Slot::Number(&mut player.b_toe)),
        ("b_head_end", Slot::Number(&mut player.b_head_end)),
        ("b_head_start", Slot::Number(&mut player.b_head_start)),
        ("b_arm1", Slot::Number(&mut player.b_arm1)),
        ("b_arm2", Slot::Number(&mut player.b_arm2)),
        ("hp_arms", Slot::Number(&mut player.hp_arms)),
        ("incar", Slot::Number(&mut player.incar)),
        ("dead", Slot::Flag(&mut player.dead)),
        ("dying", Slot::Flag(&mut player.dying)),
        ("io", Slot::Flag(&mut player.io)),
        ("pressure", Slot::Number(&mut player.pressure)),
        ("curwea", Slot::Number(&mut player.curwea)),
        ("team", Slot::Number(&mut player.team)),
        ("regentim", Slot::Number(&mut player.regentim)),
        ("hmax", Slot::Number(&mut player.hmax)),
        ("brk_body", Slot::Flag(&mut player.brk_body)),
        ("notspawned", Slot::Flag(&mut player.notspawned)),
        ("real_hea", Slot::Number(&mut player.real_hea)),
        ("mp_controlled", Slot::Flag(&mut player.mp_controlled)),
        ("mp_x", Slot::Number(&mut player.mp_x)),
        ("mp_y", Slot::Number(&mut player.mp_y)),
        ("mp_x2", Slot::Script(&mut player.mp_x2)),
        ("mp_y2", Slot::Script(&mut player.mp_y2)),
        ("mp_tox", Slot::Number(&mut player.mp_tox)),
        ("mp_toy", Slot::Number(&mut player.mp_toy)),
        ("mp_tox2", Slot::Script(&mut player.mp_tox2)),
        ("mp_toy2", Slot::Script(&mut player.mp_toy2)),
        ("mp_time", Slot::Script(&mut player.mp_time)),
        ("ping", Slot::Number(&mut player.ping)),
        ("b_brk1", Slot::Number(&mut player.b_brk1)),
        ("b_brk2", Slot::Number(&mut player.b_brk2)),
        ("hunt", Slot::Number(&mut player.hunt)),
        ("botaction", Slot::Number(&mut player.botaction)),
        ("visible", Slot::Flag(&mut player.visible)),
        ("notseen", Slot::Flag(&mut player.notseen)),
        ("idd", Slot::Number(&mut player.idd)),
        ("side", Slot::Number(&mut player.side)),
        ("last_contact", Slot::Number(&mut player.last_contact)),
        ("is_ghost", Slot::Flag(&mut player.is_ghost)),
        ("alpha", Slot::Number(&mut player.alpha)),
        (
            "voice_quiet_until",
            Slot::Number(&mut player.voice_quiet_until),
        ),
        ("char", Slot::Number(&mut player.char)),
        ("act_fire", Slot::Flag(&mut player.act_fire)),
        ("tarx", Slot::Number(&mut player.tarx)),
        ("tary", Slot::Number(&mut player.tary)),
        (
            "voice_enemy_down_chance",
            Slot::Script(&mut player.voice_enemy_down_chance),
        ),
        ("brk_head", Slot::Flag(&mut player.brk_head)),
        ("brk_arms", Slot::Flag(&mut player.brk_arms)),
        ("brk_legs", Slot::Flag(&mut player.brk_legs)),
        ("deadtim", Slot::Number(&mut player.deadtim)),
        ("enemy_vis_tim", Slot::Number(&mut player.enemy_vis_tim)),
        ("rand", Slot::Number(&mut player.rand)),
        ("rand2", Slot::Number(&mut player.rand2)),
        ("rand3", Slot::Number(&mut player.rand3)),
        ("randtim", Slot::Number(&mut player.randtim)),
        ("arm1_psi_visible", Slot::Flag(&mut player.arm1_psi_visible)),
        ("arm2_psi_visible", Slot::Flag(&mut player.arm2_psi_visible)),
        ("wep_pause", Slot::Number(&mut player.wep_pause)),
        ("no_psi", Slot::Flag(&mut player.no_psi)),
        ("walk_x", Slot::Script(&mut player.walk_x)),
        ("walk_bug", Slot::Script(&mut player.walk_bug)),
        ("lastshotby", Slot::Number(&mut player.lastshotby)),
        ("whenlastshot", Slot::Number(&mut player.whenlastshot)),
        ("arm_nade", Slot::Script(&mut player.arm_nade)),
        ("ang", Slot::Number(&mut player.ang)),
        ("fire_pending", Slot::Flag(&mut player.fire_pending)),
        (
            "last_shoot_chance",
            Slot::Flag(&mut player.last_shoot_chance),
        ),
        ("can_drop_guns", Slot::Flag(&mut player.can_drop_guns)),
        (
            "sword_spam_strength",
            Slot::Number(&mut player.sword_spam_strength),
        ),
        (
            "mp_must_shoot_once",
            Slot::Script(&mut player.mp_must_shoot_once),
        ),
    ]
}

fn gun_slots(gun: &mut Gun) -> Vec<(&'static str, Slot<'_>)> {
    vec![
        ("picken_by", Slot::Number(&mut gun.picken_by)),
        ("io", Slot::Flag(&mut gun.io)),
        ("forcars", Slot::Flag(&mut gun.forcars)),
        ("stat_class", Slot::Number(&mut gun.stat_class)),
        ("wep", Slot::Number(&mut gun.wep)),
        ("ready", Slot::Flag(&mut gun.ready)),
        (
            "position_horizontal",
            Slot::Number(&mut gun.position_horizontal),
        ),
        (
            "position_vertical",
            Slot::Number(&mut gun.position_vertical),
        ),
        ("command", Slot::Number(&mut gun.command)),
        ("stat_power", Slot::Number(&mut gun.stat_power)),
        ("stat_count", Slot::Number(&mut gun.stat_count)),
        ("total_frames", Slot::Number(&mut gun.total_frames)),
        ("current_frame", Slot::Number(&mut gun.current_frame)),
        ("stat_averange", Slot::Number(&mut gun.stat_averange)),
        ("av", Slot::Number(&mut gun.av)),
        ("b_p1", Slot::Number(&mut gun.b_p1)),
        ("b_p2", Slot::Number(&mut gun.b_p2)),
        ("idd", Slot::Number(&mut gun.idd)),
    ]
}

/// Load every recorded property into `slots`; an unknown one is an error.
fn load_slots(
    label: &str,
    recorded: &Value,
    slots: Vec<(&'static str, Slot<'_>)>,
) -> ReplayResult<()> {
    let mut slots = slots;
    for (key, value) in object(recorded)? {
        let (_, slot) = slots
            .iter_mut()
            .find(|(name, _)| name == key)
            .ok_or_else(|| format!("{label}: unknown property {key}"))?;
        let loaded = match slot {
            Slot::Number(target) => number(value).map(|read| **target = read),
            Slot::Flag(target) => flag(value).map(|read| **target = read),
            Slot::Script(target) => script_value(value).map(|read| **target = read),
        };
        loaded.map_err(|error| format!("{label}: property {key}: {error}"))?;
    }
    Ok(())
}

/// The properties `recorded` holds, read back from `slots`.
fn produce_slots(recorded: &Value, slots: Vec<(&'static str, Slot<'_>)>) -> ReplayResult<Value> {
    let mut produced = Map::new();
    for (key, slot) in slots {
        if object(recorded)?.contains_key(key) {
            let value = match slot {
                Slot::Number(target) => hex(*target),
                Slot::Flag(target) => json!(*target),
                Slot::Script(target) => script_json(*target),
            };
            produced.insert(key.to_owned(), value);
        }
    }
    Ok(Value::Object(produced))
}

/// Clip scales, which this crate sets through a display event
/// (`redraw_clip_scales`), not in its state.
const DISPLAY_EVENT_KEYS: [&str; 2] = ["scale_x", "scale_y"];

/// Compare by bits; clip scales are left to the display event.
fn compare(label: &str, path: &str, expected: &Value, actual: &Value) {
    match (expected, actual) {
        (Value::Array(wanted), Value::Array(produced)) => {
            assert_eq!(wanted.len(), produced.len(), "{label} {path} length");
            for (position, (wanted, produced)) in wanted.iter().zip(produced).enumerate() {
                compare(label, &format!("{path}[{position}]"), wanted, produced);
            }
        }
        (Value::Object(wanted), Value::Object(produced)) => {
            for (key, wanted) in wanted {
                if DISPLAY_EVENT_KEYS.contains(&key.as_str()) {
                    continue;
                }
                let produced = produced.get(key).unwrap_or(&Value::Null);
                compare(label, &format!("{path}.{key}"), wanted, produced);
            }
        }
        _ => assert_eq!(
            expected, actual,
            "{label} {path} expected {expected}, actual {actual}"
        ),
    }
}

/// Properties of a character that are no plain field of [`Player`]: its
/// part clips (the arms' psi blades are read apart), its voice lists, its
/// death trigger, its clip frame and its methods.
fn is_kept_aside(key: &str, value: &Value) -> bool {
    matches!(key, "voice" | "ondeath" | "current_frame")
        || DISPLAY_EVENT_KEYS.contains(&key)
        || value.is_object()
        || value == &json!(["function"])
}

/// A recorded character stored at `position` in `mens`: `mc` at the loop
/// index `i` of `PlayerLogic`, `mc2` at its `idd`.
fn load_character(
    label: &str,
    recorded: &Value,
    world: &mut World,
    position: f64,
) -> ReplayResult<usize> {
    let character = character(label, recorded)?;
    let position = index(position)?;
    if world.mens.len() <= position {
        world.mens.resize_with(position + 1, Player::default);
    }
    *world.mens.get_mut(position).ok_or("missing character")? = character;
    Ok(position)
}

/// A recorded character: its plain fields, the number of lines of each
/// voice list and its death trigger.
fn character(label: &str, recorded: &Value) -> ReplayResult<Player> {
    let mut character = Player::default();
    let mut plain = object(recorded)?.clone();
    plain.retain(|key, value| !is_kept_aside(key, value));
    load_slots(label, &Value::Object(plain), player_slots(&mut character))?;
    if let Some(voice) = recorded.get("voice") {
        for (key, value) in object(voice)? {
            let lines = f64::from(u32::try_from(value.as_array().ok_or("voice list")?.len())?);
            match key.as_str() {
                "death" => character.voice_death_lines = lines,
                "hurt" => character.voice_hurt_lines = lines,
                "enemy_spotted" => character.voice_enemy_spotted_lines = lines,
                "enemy_down" => character.voice_enemy_down_lines = lines,
                "dying" => {}
                _ => return Err(format!("{label}: unknown voice list {key}").into()),
            }
        }
    }
    if let Some(ondeath) = recorded.get("ondeath") {
        character.ondeath = UseTarget::Index(number(ondeath)?);
    }
    if let Some(shown) = psi_visible(recorded.get("arm1"))? {
        character.arm1_psi_visible = shown;
    }
    if let Some(shown) = psi_visible(recorded.get("arm2"))? {
        character.arm2_psi_visible = shown;
    }
    Ok(character)
}

/// The psi blade clip's `visible` of an arm clip (`arm1.lower.psi`), which
/// [`Player`] keeps as `arm1_psi_visible` and `arm2_psi_visible`.
fn psi_visible(arm: Option<&Value>) -> ReplayResult<Option<bool>> {
    let shown = arm
        .and_then(|arm| arm.get("lower"))
        .and_then(|lower| lower.get("psi"))
        .and_then(|psi| psi.get("visible"));
    shown.map(flag).transpose()
}

/// An arm clip as it was before the block with the psi blade's visibility
/// of the character.
fn arm_json(before: &Value, shown: bool) -> Value {
    let mut arm = before.clone();
    if let Some(psi) = arm
        .get_mut("lower")
        .and_then(|lower| lower.get_mut("psi"))
        .and_then(Value::as_object_mut)
        && psi.contains_key("visible")
    {
        psi.insert("visible".to_owned(), json!(shown));
    }
    arm
}

/// A character after the block: the recorded plain fields read back, the
/// psi blades' visibility, and the other properties kept aside as they
/// were before the block, which the block must leave alone.
fn character_json(
    label: &str,
    before: &Value,
    after: &Value,
    player: &mut Player,
) -> ReplayResult<Value> {
    let mut produced = produce_slots(after, player_slots(player))?;
    let produced_fields = produced.as_object_mut().ok_or("character")?;
    for (key, value) in object(after)? {
        match key.as_str() {
            "arm1" => {
                produced_fields.insert(
                    key.clone(),
                    arm_json(field(before, key)?, player.arm1_psi_visible),
                );
            }
            "arm2" => {
                produced_fields.insert(
                    key.clone(),
                    arm_json(field(before, key)?, player.arm2_psi_visible),
                );
            }
            _ if DISPLAY_EVENT_KEYS.contains(&key.as_str()) => {}
            _ if is_kept_aside(key, value) => {
                assert_eq!(before.get(key), Some(value), "{label} {key} changed");
                produced_fields.insert(key.clone(), value.clone());
            }
            _ => {}
        }
    }
    if let Some(ondeath) = after.get("ondeath") {
        let UseTarget::Index(target) = player.ondeath else {
            return Err(format!("{label}: ondeath became a name").into());
        };
        let _: &Value = ondeath;
        produced_fields.insert("ondeath".to_owned(), hex(target));
    }
    Ok(produced)
}

fn load_gun(label: &str, recorded: &Value) -> ReplayResult<Gun> {
    let mut gun = Gun::default();
    load_slots(label, &without(recorded, &GUN_ASIDE)?, gun_slots(&mut gun))?;
    Ok(gun)
}

/// `mc2` is a gun or a character: one of `guns` with the same `idd`, or a
/// character: the element of the recorded `mens` it equals, else the one
/// at its `idd`. Anything else (a barrel, a gun of an earlier scene state)
/// is `None`, the value this crate keeps for an object it does not model.
fn load_subject(
    label: &str,
    recorded: &Value,
    mens: Option<&Value>,
    world: &mut World,
) -> ReplayResult<Option<Subject>> {
    if recorded.is_null() || is_undefined(recorded) {
        return Ok(None);
    }
    if object(recorded)?.contains_key("isplayer") {
        let same = mens
            .and_then(Value::as_array)
            .and_then(|mens| mens.iter().position(|other| other == recorded));
        if let Some(position) = same {
            return Ok(Some(Subject::Character(position)));
        }
        let position = number(field(recorded, "idd")?)?;
        return Ok(Some(Subject::Character(load_character(
            label, recorded, world, position,
        )?)));
    }
    let gun = load_gun(label, recorded)?;
    let position = world
        .guns
        .iter()
        .position(|candidate| candidate.idd.to_bits() == gun.idd.to_bits());
    Ok(position.map(Subject::Gun))
}

fn atom_arrays(world: &mut World) -> Vec<(&'static str, &mut Vec<f64>)> {
    let atoms = &mut world.atoms;
    vec![
        ("ax", &mut atoms.ax),
        ("ay", &mut atoms.ay),
        ("atox", &mut atoms.atox),
        ("atoy", &mut atoms.atoy),
    ]
}

/// `WakeUpAtom` (frame2.js:7065–7080), which the block calls, writes the
/// state and sleep timer of an atom; the block names neither, so they are
/// not recorded. Give every recorded atom a slot in both.
fn fill_unrecorded_atoms(world: &mut World) {
    let count = world.atoms.ax.len();
    world.atoms.aio.resize(count, ScriptValue::Boolean(true));
    world.atoms.atim.resize(count, 0.0);
}

/// The gun drop and the sword's recovery (frame2.js:35427–35509): every
/// sample of the authored scenes, including the tick the gun scene holds V.
#[test]
fn replay_prepare_shot() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut drops = 0_usize;
    for sample in samples(35427)? {
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        let input = object(field(field(&sample, "input")?, "globals")?)?;
        let output = object(field(field(&sample, "output")?, "globals")?)?;
        let mut state = State::default();
        let mut world = World::default();
        if let Some(guns) = input.get("guns") {
            world.guns = list(guns, |gun| load_gun(&label, gun))?;
        }
        for (key, value) in input {
            match key.as_str() {
                "mc" => {
                    let position = number(field(&Value::Object(input.clone()), "i")?)?;
                    state.mc = Some(load_character(&label, value, &mut world, position)?);
                }
                "mp_myid" => state.mp_myid = number(value)?,
                "mp_spectator" => state.mp_spectator = flag(value)?,
                "key_grab" => state.key_grab = flag(value)?,
                "mp_mode" => state.mp_mode = flag(value)?,
                "thispulspeed" => state.thispulspeed = number(value)?,
                "i" | "guns" | "mc2" => {}
                _ => {
                    let target = atom_arrays(&mut world)
                        .into_iter()
                        .find(|(name, _)| name == key)
                        .ok_or_else(|| format!("{label}: unknown global {key}"))?
                        .1;
                    *target = list(value, number)?;
                }
            }
        }
        fill_unrecorded_atoms(&mut world);
        state.mc2 = load_subject(
            &label,
            field(&Value::Object(input.clone()), "mc2")?,
            None,
            &mut world,
        )?;
        let player_index = number(field(&Value::Object(input.clone()), "i")?)?;
        let date_now = number(field(&sample, "clock")?)?;
        let held = world.mens.get(state.mc.ok_or("mc")?).ok_or("mc")?.curwea;
        let mut events = Events::default();
        pb2_game::gun_drop::prepare_shot(
            &mut state,
            &mut world,
            &mut events,
            player_index,
            date_now,
        )
        .ok_or_else(|| format!("{label}: the original would throw"))?;
        let character = state.mc.ok_or("mc")?;
        let is_unarmed = |gun: f64| gun.to_bits() == NO_GUN.to_bits();
        if !is_unarmed(held) && is_unarmed(world.mens.get(character).ok_or("mc")?.curwea) {
            drops += 1;
        }
        for (key, expected) in output {
            let actual = match key.as_str() {
                "mc" => character_json(
                    &label,
                    field(&Value::Object(input.clone()), "mc")?,
                    expected,
                    world.mens.get_mut(character).ok_or("mc")?,
                )?,
                "mc2" => match state.mc2 {
                    Some(Subject::Gun(gun)) => produce_aside(
                        &label,
                        field(&Value::Object(input.clone()), "mc2")?,
                        expected,
                        &GUN_ASIDE,
                        gun_slots(world.guns.get_mut(gun).ok_or("gun")?),
                    )?,
                    Some(Subject::Character(other)) => produce_slots(
                        expected,
                        player_slots(world.mens.get_mut(other).ok_or("character")?),
                    )?,
                    None => input.get("mc2").cloned().unwrap_or(Value::Null),
                },
                "guns" => Value::Array(
                    expected
                        .as_array()
                        .ok_or("guns is not an array")?
                        .iter()
                        .zip(
                            field(&Value::Object(input.clone()), "guns")?
                                .as_array()
                                .ok_or("guns")?,
                        )
                        .zip(world.guns.iter_mut())
                        .map(|((recorded, before), gun)| {
                            produce_aside(&label, before, recorded, &GUN_ASIDE, gun_slots(gun))
                        })
                        .collect::<ReplayResult<_>>()?,
                ),
                "mp_myid" => hex(state.mp_myid),
                "mp_spectator" => json!(state.mp_spectator),
                "key_grab" => json!(state.key_grab),
                "mp_mode" => json!(state.mp_mode),
                "thispulspeed" => hex(state.thispulspeed),
                "i" => hex(player_index),
                _ => hexes(
                    atom_arrays(&mut world)
                        .into_iter()
                        .find(|(name, _)| name == key)
                        .ok_or_else(|| format!("{label}: unknown global {key}"))?
                        .1,
                ),
            };
            compare(&label, key, expected, &actual);
        }
        count += 1;
    }
    assert!(count > 0, "no prepare_shot snapshots");
    assert!(drops > 0, "no snapshot drops a gun");
    eprintln!("replay_prepare_shot: {count} samples, {drops} drops");
    Ok(())
}

/// Number globals of the death block by snapshot name.
fn death_numbers(state: &mut State) -> Vec<(&'static str, &mut f64)> {
    vec![
        ("mp_myid", &mut state.mp_myid),
        ("pulscur", &mut state.pulscur),
        ("i4", &mut state.i4),
        ("playerstotal", &mut state.playerstotal),
        ("gspeed", &mut state.gspeed),
        ("xx", &mut state.xx),
        ("mp_enc_deaths", &mut state.mp_enc_deaths),
        ("mp_gbd", &mut state.mp_gbd),
        ("mp_kills_in_a_row", &mut state.mp_kills_in_a_row),
        ("mp_real_deaths", &mut state.mp_real_deaths),
        ("fun_eliminated", &mut state.fun_eliminated),
        (
            "trigger_player_initiator",
            &mut state.trigger_player_initiator,
        ),
        ("trigger_player_killer", &mut state.trigger_player_killer),
    ]
}

/// Boolean globals of the death block by snapshot name.
fn death_flags(state: &mut State) -> Vec<(&'static str, &mut bool)> {
    vec![
        ("mp_mode", &mut state.mp_mode),
        ("spawn", &mut state.spawn),
        ("mp_spectator", &mut state.mp_spectator),
        ("APRIL_2025", &mut state.april_2025),
        ("casual_mode", &mut state.casual_mode),
        ("ok", &mut state.ok),
        ("hints", &mut state.hints),
        ("mp_favor_the_shooter", &mut state.mp_favor_the_shooter),
        ("pro_bots", &mut state.pro_bots),
    ]
}

/// Display objects the death block names whose recorded properties this
/// crate keeps elsewhere or as events: they must come out as they went in,
/// except the view's position (`game_horizontal`, `game_vertical`) and the
/// darkness's alpha and visibility.
const DISPLAY_GLOBALS: [&str; 6] = [
    "new_active",
    "s_team_switch",
    "darkness",
    "game",
    "graphics_3d",
    "graphics_3d_front",
];

fn with_number(recorded: &Value, key: &str, value: f64) -> ReplayResult<Value> {
    let mut changed = object(recorded)?.clone();
    if changed.contains_key(key) {
        changed.insert(key.to_owned(), hex(value));
    }
    Ok(Value::Object(changed))
}

/// The death block (frame2.js:35007–35411) for every character of the
/// authored scenes in every sampled tick, with the death of the local
/// player to the bot's pistol and to its fall. Its random draws come from
/// the tick's draws at the block's four sites, in the order of the samples.
#[test]
fn replay_update_death() -> ReplayResult<()> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut count = 0_usize;
    let mut deaths = 0_usize;
    let mut owed = BTreeMap::<String, usize>::new();
    for sample in samples(35007)? {
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        let input = field(field(&sample, "input")?, "globals")?;
        let output = object(field(field(&sample, "output")?, "globals")?)?;
        let key = (
            field(&sample, "directory")?
                .as_str()
                .ok_or("directory")?
                .to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("tick")?,
        );
        let draws = field(&sample, "draws")?;
        let recorded_draws: VecDeque<f64> = if draws.is_null() {
            VecDeque::new()
        } else {
            list(draws, number)?.into()
        };
        let queue = queues.entry(key).or_insert(recorded_draws);
        let mut state = State::default();
        let mut world = World::default();
        if let Some(mens) = input.get("mens") {
            world.mens = list(mens, |recorded| character(&label, recorded))?;
        }
        for (key, value) in object(input)? {
            if let Some((_, target)) = death_numbers(&mut state)
                .into_iter()
                .find(|(name, _)| name == key)
            {
                *target = number_or_undefined(value)?;
                continue;
            }
            if let Some((_, target)) = death_flags(&mut state)
                .into_iter()
                .find(|(name, _)| name == key)
            {
                *target = flag(value)?;
                continue;
            }
            if let Some((_, target)) = atom_arrays(&mut world)
                .into_iter()
                .find(|(name, _)| name == key)
            {
                *target = list(value, number)?;
                continue;
            }
            match key.as_str() {
                "mc" => {
                    state.mc = Some(load_character(
                        &label,
                        value,
                        &mut world,
                        number(field(input, "i")?)?,
                    )?);
                }
                "puls" => {
                    for slot in value.as_array().ok_or("puls")? {
                        assert!(slot.is_null(), "{label}: a projectile slot is in use");
                        world.puls.push(None);
                    }
                }
                "game" => {
                    state.game_horizontal = number(field(value, "position_horizontal")?)?;
                    state.game_vertical = number(field(value, "position_vertical")?)?;
                }
                "darkness" => {
                    state.darkness_alpha = number(field(value, "alpha")?)?;
                    if let Some(shown) = value.get("visible") {
                        state.darkness_visible = flag(shown)?;
                    }
                }
                "i" | "mens" | "voice" | "error" => {}
                _ if DISPLAY_GLOBALS.contains(&key.as_str()) || key.starts_with('$') => {}
                _ => return Err(format!("{label}: unknown global {key}").into()),
            }
        }
        let player_index = number(field(input, "i")?)?;
        let date_now = number(field(&sample, "clock")?)?;
        state.draws = std::mem::take(queue);
        let mut events = Events::default();
        let was_dead = world.mens.get(state.mc.ok_or("mc")?).ok_or("mc")?.dead;
        let result = pb2_game::death::update_death(
            &mut state,
            &mut world,
            &mut events,
            player_index,
            date_now,
        );
        *queue = std::mem::take(&mut state.draws);
        result.ok_or_else(|| format!("{label}: the original would throw or run a trigger"))?;
        let character_slot = state.mc.ok_or("mc")?;
        if !was_dead && world.mens.get(character_slot).ok_or("mc")?.dead {
            deaths += 1;
        }
        for event in &events.0 {
            let name = format!("{event:?}");
            let kind = name.split('(').next().unwrap_or_default().to_owned();
            *owed.entry(kind).or_default() += 1;
        }
        let game_horizontal = state.game_horizontal;
        let game_vertical = state.game_vertical;
        let darkness_alpha = state.darkness_alpha;
        let darkness_visible = state.darkness_visible;
        for (key, expected) in output {
            let before = field(input, key)?;
            let numbers = death_numbers(&mut state);
            let found_number = numbers
                .into_iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| *value);
            let flags = death_flags(&mut state);
            let found_flag = flags
                .into_iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| *value);
            let found_array = atom_arrays(&mut world)
                .into_iter()
                .find(|(name, _)| name == key)
                .map(|(_, values)| hexes(values));
            let actual = match (found_number, found_flag, found_array) {
                (Some(value), _, _) => hex_or_undefined(value),
                (None, Some(value), _) => json!(value),
                (None, None, Some(values)) => values,
                (None, None, None) => match key.as_str() {
                    "mc" => character_json(
                        &label,
                        before,
                        expected,
                        world.mens.get_mut(character_slot).ok_or("mc")?,
                    )?,
                    "mens" => Value::Array(
                        expected
                            .as_array()
                            .ok_or("mens")?
                            .iter()
                            .zip(before.as_array().ok_or("mens")?)
                            .zip(world.mens.iter_mut())
                            .map(|((after, recorded), player)| {
                                character_json(&label, recorded, after, player)
                            })
                            .collect::<ReplayResult<_>>()?,
                    ),
                    "game" => with_number(
                        &with_number(before, "position_horizontal", game_horizontal)?,
                        "position_vertical",
                        game_vertical,
                    )?,
                    "darkness" => {
                        let mut darkness = with_number(before, "alpha", darkness_alpha)?;
                        if let Some(fields) = darkness.as_object_mut()
                            && fields.contains_key("visible")
                        {
                            fields.insert("visible".to_owned(), json!(darkness_visible));
                        }
                        darkness
                    }
                    "i" => hex(player_index),
                    _ => before.clone(),
                },
            };
            compare(&label, key, expected, &actual);
        }
        count += 1;
    }
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    assert!(count > 0, "no death block snapshots");
    assert!(deaths > 0, "no snapshot kills a character");
    eprintln!("replay_update_death: {count} samples, {deaths} deaths, owed events {owed:?}");
    Ok(())
}

/// Number globals of the bot control block by snapshot name.
fn bot_numbers(state: &mut State) -> Vec<(&'static str, &mut f64)> {
    vec![
        ("mp_gamestate", &mut state.mp_gamestate),
        ("mp_myid", &mut state.mp_myid),
        ("i2", &mut state.i2),
        ("i3", &mut state.i3),
        ("i4", &mut state.i4),
        ("pulsmax", &mut state.pulsmax),
        ("playerstotal", &mut state.playerstotal),
        ("gunstotal", &mut state.gunstotal),
        ("xx", &mut state.xx),
        ("yy", &mut state.yy),
        ("rx", &mut state.rx),
        ("ry", &mut state.ry),
        ("cx", &mut state.cx),
        ("pspeed", &mut state.pspeed),
        ("thispulspeed", &mut state.thispulspeed),
        ("gspeed", &mut state.gspeed),
        ("gspeed2", &mut state.gspeed2),
        ("game_scale", &mut state.game_scale),
        ("hunt_lost", &mut state.hunt_lost),
        ("hscreen_x", &mut state.hscreen_x),
        ("hscreen_y", &mut state.hscreen_y),
        ("screen_x", &mut state.screen_x),
        ("screen_y", &mut state.screen_y),
        ("mouse_x", &mut state.mouse_x),
        ("mouse_y", &mut state.mouse_y),
    ]
}

/// Boolean globals of the bot control block by snapshot name.
fn bot_flags(state: &mut State) -> Vec<(&'static str, &mut bool)> {
    vec![
        ("mp_half_bot", &mut state.mp_half_bot),
        ("debug_mode", &mut state.debug_mode),
        ("bugs", &mut state.bugs),
        ("injured", &mut state.injured),
        ("easy_mode", &mut state.easy_mode),
        ("casual_mode", &mut state.casual_mode),
        ("mp_mode", &mut state.mp_mode),
        ("auto_revive", &mut state.auto_revive),
        ("pro_bots", &mut state.pro_bots),
        ("ok", &mut state.ok),
        ("ok2", &mut state.ok2),
        ("low_hps", &mut state.low_hps),
        ("force_custom_map", &mut state.force_custom_map),
        ("key_up", &mut state.key_up),
        ("key_down", &mut state.key_down),
        ("key_left", &mut state.key_left),
        ("key_right", &mut state.key_right),
        ("mp_favor_the_shooter", &mut state.mp_favor_the_shooter),
    ]
}

/// Gun properties this crate does not keep: the clip's fade and visibility.
const GUN_ASIDE: [&str; 3] = ["deadtim", "alpha", "visible"];

/// Vehicle properties this crate does not keep: its clip and driver.
const VEHICLE_ASIDE: [&str; 8] = [
    "visible",
    "master",
    "current_frame",
    "alpha",
    "side",
    "hmax",
    "position_horizontal",
    "position_vertical",
];

fn without(recorded: &Value, aside: &[&str]) -> ReplayResult<Value> {
    let mut plain = object(recorded)?.clone();
    plain.retain(|key, _| !aside.contains(&key.as_str()));
    Ok(Value::Object(plain))
}

/// The recorded properties after the block: those of `slots`, and those
/// set aside as they were before, which the block must leave alone.
fn produce_aside(
    label: &str,
    before: &Value,
    after: &Value,
    aside: &[&str],
    slots: Vec<(&'static str, Slot<'_>)>,
) -> ReplayResult<Value> {
    let mut produced = produce_slots(after, slots)?;
    let fields = produced.as_object_mut().ok_or("object")?;
    for key in aside {
        if let Some(value) = after.get(*key) {
            assert_eq!(before.get(*key), Some(value), "{label} {key} changed");
            fields.insert((*key).to_owned(), value.clone());
        }
    }
    Ok(produced)
}

fn vehicle_slots(vehicle: &mut pb2_game::atom::Vehicle) -> Vec<(&'static str, Slot<'_>)> {
    vec![
        ("hea", Slot::Number(&mut vehicle.hea)),
        ("dead", Slot::Flag(&mut vehicle.dead)),
        ("io", Slot::Flag(&mut vehicle.io)),
        ("ecosystem", Slot::Flag(&mut vehicle.ecosystem)),
    ]
}

/// The boxes, doors and atom slots the first `trace_line` call of the tick
/// read (frame2.js:18745), which the bot's line traces need.
fn load_trace_world(
    label: &str,
    sample: &Value,
    state: &mut State,
    world: &mut World,
) -> ReplayResult<()> {
    let trace = field(sample, "trace")?;
    if trace.is_null() {
        return Ok(());
    }
    let globals = field(field(trace, "input")?, "globals")?;
    for (key, value) in object(globals)? {
        match key.as_str() {
            "boxestotal" => state.boxestotal = number(value)?,
            "doorstotal" => state.doorstotal = number(value)?,
            "boxx" => state.spatial.boxx = list(value, number)?,
            "boxy" => state.spatial.boxy = list(value, number)?,
            "boxw" => state.spatial.boxw = list(value, number)?,
            "boxh" => state.spatial.boxh = list(value, number)?,
            "doors" => {
                assert!(
                    value.as_array().is_some_and(Vec::is_empty),
                    "{label}: doors"
                );
            }
            "atotal" => state.atotal = number(value)?,
            "aio" => world.atoms.aio = list(value, script_value)?,
            "aof" => world.atoms.aof = list(value, number)?,
            "owner_base_vehicles" => state.owner_base_vehicles = number(value)?,
            "owner_range" => state.owner_range = number(value)?,
            _ => {}
        }
    }
    Ok(())
}

/// The bot control block (frame2.js:33948–34992) for every character of
/// the authored scenes in every sampled tick, the bot of the bot scene
/// above all. Its draws are the tick's draws at the block's sites and in
/// `random_element` (7261), in sample order.
#[test]
fn replay_control_bot() -> ReplayResult<()> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut count = 0_usize;
    let mut owed = BTreeMap::<String, usize>::new();
    for sample in samples(33949)? {
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        let input = field(field(&sample, "input")?, "globals")?;
        let output = object(field(field(&sample, "output")?, "globals")?)?;
        let key = (
            field(&sample, "directory")?
                .as_str()
                .ok_or("directory")?
                .to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("tick")?,
        );
        let draws = field(&sample, "draws")?;
        let recorded_draws: VecDeque<f64> = if draws.is_null() {
            VecDeque::new()
        } else {
            list(draws, number)?.into()
        };
        let queue = queues.entry(key).or_insert(recorded_draws);
        let mut state = State::default();
        let mut world = World::default();
        load_trace_world(&label, &sample, &mut state, &mut world)?;
        if let Some(mens) = input.get("mens") {
            world.mens = list(mens, |recorded| character(&label, recorded))?;
        }
        if let Some(guns) = input.get("guns") {
            world.guns = list(guns, |recorded| load_gun(&label, recorded))?;
        }
        if let Some(vehicles) = input.get("vehicles") {
            world.vehicles = list(vehicles, |recorded| {
                let mut vehicle = pb2_game::atom::Vehicle::default();
                load_slots(
                    &label,
                    &without(recorded, &VEHICLE_ASIDE)?,
                    vehicle_slots(&mut vehicle),
                )?;
                Ok(vehicle)
            })?;
        }
        let player_index = number(field(input, "i")?)?;
        let mut was_firing = false;
        for (key, value) in object(input)? {
            if let Some((_, target)) = bot_numbers(&mut state)
                .into_iter()
                .find(|(name, _)| name == key)
            {
                *target = number_or_undefined(value)?;
                continue;
            }
            if let Some((_, target)) = bot_flags(&mut state)
                .into_iter()
                .find(|(name, _)| name == key)
            {
                *target = flag(value)?;
                continue;
            }
            if let Some((_, target)) = atom_arrays(&mut world)
                .into_iter()
                .find(|(name, _)| name == key)
            {
                *target = list(value, number)?;
                continue;
            }
            match key.as_str() {
                "mc" => state.mc = Some(load_character(&label, value, &mut world, player_index)?),
                "arad" => world.atoms.arad = list(value, number)?,
                "puls" => {
                    for slot in value.as_array().ok_or("puls")? {
                        assert!(slot.is_null(), "{label}: a projectile slot is in use");
                        world.puls.push(None);
                    }
                }
                "game" => {
                    state.game_horizontal = number(field(value, "position_horizontal")?)?;
                    state.game_vertical = number(field(value, "position_vertical")?)?;
                }
                "was_firing" => {
                    if !is_undefined(value) {
                        was_firing = flag(value)?;
                    }
                }
                "i" | "mc2" | "mens" | "guns" | "vehicles" | "sight_atoms" | "MP_custom_events" => {
                }
                _ if key.starts_with('$') => {}
                _ => return Err(format!("{label}: unknown global {key}").into()),
            }
        }
        state.mc2 = load_subject(&label, field(input, "mc2")?, input.get("mens"), &mut world)?;
        state.draws = std::mem::take(queue);
        let mut events = Events::default();
        let result = pb2_game::bot_control::control_bot(
            &mut state,
            &mut world,
            &mut events,
            player_index,
            &mut was_firing,
        );
        *queue = std::mem::take(&mut state.draws);
        result.ok_or_else(|| format!("{label}: the original would throw"))?;
        for event in &events.0 {
            let name = format!("{event:?}");
            let kind = name.split('(').next().unwrap_or_default().to_owned();
            *owed.entry(kind).or_default() += 1;
        }
        let character_slot = state.mc.ok_or("mc")?;
        let (game_horizontal, game_vertical) = (state.game_horizontal, state.game_vertical);
        for (key, expected) in output {
            let before = field(input, key)?;
            let found_number = bot_numbers(&mut state)
                .into_iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| *value);
            let found_flag = bot_flags(&mut state)
                .into_iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| *value);
            let found_array = atom_arrays(&mut world)
                .into_iter()
                .find(|(name, _)| name == key)
                .map(|(_, values)| hexes(values));
            let actual = match (found_number, found_flag, found_array) {
                (Some(value), _, _) => hex_or_undefined(value),
                (None, Some(value), _) => json!(value),
                (None, None, Some(values)) => values,
                (None, None, None) => match key.as_str() {
                    "mc" => character_json(
                        &label,
                        before,
                        expected,
                        world.mens.get_mut(character_slot).ok_or("mc")?,
                    )?,
                    "mens" => Value::Array(
                        expected
                            .as_array()
                            .ok_or("mens")?
                            .iter()
                            .zip(before.as_array().ok_or("mens")?)
                            .zip(world.mens.iter_mut())
                            .map(|((after, recorded), player)| {
                                character_json(&label, recorded, after, player)
                            })
                            .collect::<ReplayResult<_>>()?,
                    ),
                    "guns" => Value::Array(
                        expected
                            .as_array()
                            .ok_or("guns")?
                            .iter()
                            .zip(before.as_array().ok_or("guns")?)
                            .zip(world.guns.iter_mut())
                            .map(|((after, recorded), gun)| {
                                produce_aside(&label, recorded, after, &GUN_ASIDE, gun_slots(gun))
                            })
                            .collect::<ReplayResult<_>>()?,
                    ),
                    "vehicles" => Value::Array(
                        expected
                            .as_array()
                            .ok_or("vehicles")?
                            .iter()
                            .zip(before.as_array().ok_or("vehicles")?)
                            .zip(world.vehicles.iter_mut())
                            .map(|((after, recorded), vehicle)| {
                                produce_aside(
                                    &label,
                                    recorded,
                                    after,
                                    &VEHICLE_ASIDE,
                                    vehicle_slots(vehicle),
                                )
                            })
                            .collect::<ReplayResult<_>>()?,
                    ),
                    "mc2" => match state.mc2 {
                        Some(Subject::Gun(gun)) => produce_aside(
                            &label,
                            before,
                            expected,
                            &GUN_ASIDE,
                            gun_slots(world.guns.get_mut(gun).ok_or("gun")?),
                        )?,
                        Some(Subject::Character(other)) => character_json(
                            &label,
                            expected,
                            expected,
                            world.mens.get_mut(other).ok_or("character")?,
                        )?,
                        None => before.clone(),
                    },
                    "arad" => hexes(&world.atoms.arad),
                    "game" => with_number(
                        &with_number(before, "position_horizontal", game_horizontal)?,
                        "position_vertical",
                        game_vertical,
                    )?,
                    "was_firing" => json!(was_firing),
                    "i" => hex(player_index),
                    _ => before.clone(),
                },
            };
            compare(&label, key, expected, &actual);
        }
        count += 1;
    }
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    assert!(count > 0, "no bot control snapshots");
    eprintln!("replay_control_bot: {count} samples, owed events {owed:?}");
    Ok(())
}

/// Replay a callee of the gun drop that takes a character index:
/// `mens`, `mp_myid`, `easy_mode` and `no_psi` are its globals.
fn replay_character_callee(
    line: u32,
    call: fn(&State, &mut World, &mut Events, f64) -> Option<()>,
) -> ReplayResult<usize> {
    let mut count = 0_usize;
    for sample in samples(line)? {
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        let input = field(field(&sample, "input")?, "globals")?;
        let output = object(field(field(&sample, "output")?, "globals")?)?;
        let mut state = State::default();
        let mut world = World::default();
        for (key, value) in object(input)? {
            match key.as_str() {
                "mens" => world.mens = list(value, |recorded| character(&label, recorded))?,
                "mp_myid" => state.mp_myid = number(value)?,
                "easy_mode" => state.easy_mode = flag(value)?,
                "no_psi" => state.no_psi = flag(value)?,
                _ => return Err(format!("{label}: unknown global {key}").into()),
            }
        }
        let index = number(
            field(field(&sample, "input")?, "args")?
                .get(0)
                .ok_or("missing index")?,
        )?;
        let mut events = Events::default();
        call(&state, &mut world, &mut events, index)
            .ok_or_else(|| format!("{label}: the original would throw"))?;
        for (key, expected) in output {
            let before = field(input, key)?;
            let actual = match key.as_str() {
                "mens" => Value::Array(
                    expected
                        .as_array()
                        .ok_or("mens")?
                        .iter()
                        .zip(before.as_array().ok_or("mens")?)
                        .zip(world.mens.iter_mut())
                        .map(|((after, recorded), player)| {
                            character_json(&label, recorded, after, player)
                        })
                        .collect::<ReplayResult<_>>()?,
                ),
                _ => before.clone(),
            };
            compare(&label, key, expected, &actual);
        }
        count += 1;
    }
    Ok(count)
}

/// `redraw_psi` after a pickup, a drop or a death in the authored scenes.
#[test]
fn replay_redraw_psi() -> ReplayResult<()> {
    let count = replay_character_callee(19680, pb2_game::weapon::redraw_psi)?;
    assert!(count > 0, "no redraw_psi snapshots");
    eprintln!("replay_redraw_psi: {count} samples");
    Ok(())
}

/// `changed_gun` after a pickup or a drop in the authored scenes. The
/// psi blades it redraws are not among its recorded properties.
#[test]
fn replay_changed_gun() -> ReplayResult<()> {
    let count = replay_character_callee(19739, pb2_game::weapon::changed_gun)?;
    assert!(count > 0, "no changed_gun snapshots");
    eprintln!("replay_changed_gun: {count} samples");
    Ok(())
}
