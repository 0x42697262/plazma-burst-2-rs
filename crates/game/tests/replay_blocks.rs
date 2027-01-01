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

mod evidence;
mod names;
mod sample_reader;
mod scripts;

use pb2_game::antigravity::Separation;
use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Hit, Player, State, Subject};
use pb2_game::firing_sound::FiringSound;
use pb2_game::gun_script::CanShootScript;
use pb2_game::integration::Gun;
use pb2_game::last_shot_by_gun::LastShotByGun;
use pb2_game::map_load::level::ClipRef;
use pb2_game::player_logic::Center;
use pb2_game::region::UseTarget;
use pb2_game::script_value::ScriptValue;
use sample_reader::Samples;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    error::Error,
};

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

/// `curwea` of a character holding no gun.
const NO_GUN: f64 = -1.0;

fn samples(root: &str) -> ReplayResult<Samples> {
    Ok(Samples::spawn(
        sample_reader::command(&[root]),
        names::readable,
    )?)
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
    MaybeNumber(&'object mut Option<f64>),
    Flag(&'object mut bool),
    Script(&'object mut ScriptValue),
    Text(&'object mut String),
    Target(&'object mut UseTarget),
    Hit(&'object mut Hit),
    LastGun(&'object mut LastShotByGun),
    /// A gun's rotation, recorded as a number.
    Rotation(&'object mut pb2_game::integration::GunRotation),
    /// A value a level variable can hold that is no array or object:
    /// `undefined`, a number or a text.
    Plain(&'object mut pb2_game::level_variables::VariableValue),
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
        ("scale", Slot::Plain(&mut player.scale)),
        ("sit", Slot::Number(&mut player.sit)),
        ("tox", Slot::Number(&mut player.tox)),
        ("toy", Slot::Number(&mut player.toy)),
        ("mobility", Slot::Number(&mut player.mobility)),
        ("stability", Slot::Number(&mut player.stability)),
        ("isplayer", Slot::Flag(&mut player.isplayer)),
        ("hea", Slot::Number(&mut player.hea)),
        ("hp_body", Slot::Number(&mut player.hp_body)),
        ("hp_legs", Slot::Number(&mut player.hp_legs)),
        ("lastshotbygun", Slot::LastGun(&mut player.lastshotbygun)),
        ("act_movey", Slot::Number(&mut player.act_movey)),
        ("act_movex", Slot::Number(&mut player.act_movex)),
        ("jump_scale", Slot::Number(&mut player.jump_scale)),
        ("b_leg1", Slot::MaybeNumber(&mut player.b_leg1)),
        ("b_leg2", Slot::MaybeNumber(&mut player.b_leg2)),
        ("hp_head", Slot::Number(&mut player.hp_head)),
        ("stand", Slot::Flag(&mut player.stand)),
        ("armored", Slot::Number(&mut player.armored)),
        ("b_body", Slot::MaybeNumber(&mut player.b_body)),
        ("b_toe", Slot::MaybeNumber(&mut player.b_toe)),
        ("b_head_end", Slot::MaybeNumber(&mut player.b_head_end)),
        ("b_head_start", Slot::MaybeNumber(&mut player.b_head_start)),
        ("b_arm1", Slot::MaybeNumber(&mut player.b_arm1)),
        ("b_arm2", Slot::MaybeNumber(&mut player.b_arm2)),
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
        ("blood_red", Slot::Number(&mut player.blood_red)),
        ("blood_green", Slot::Number(&mut player.blood_green)),
        ("blood_blue", Slot::Number(&mut player.blood_blue)),
        ("ch_leg1_max", Slot::Number(&mut player.ch_leg1_max)),
        ("ch_leg2_max", Slot::Number(&mut player.ch_leg2_max)),
        ("ch_leg1_damp", Slot::Number(&mut player.ch_leg1_damp)),
        ("ch_leg2_damp", Slot::Number(&mut player.ch_leg2_damp)),
        ("ch_body_ang1", Slot::Number(&mut player.ch_body_ang1)),
        ("ch_body_ang2", Slot::Number(&mut player.ch_body_ang2)),
        ("ch_body", Slot::Number(&mut player.ch_body)),
        ("ch_spine", Slot::Number(&mut player.ch_spine)),
        ("ch_brk1", Slot::Number(&mut player.ch_brk1)),
        ("ch_brk2", Slot::Number(&mut player.ch_brk2)),
        ("list_only", Slot::Flag(&mut player.list_only)),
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
        ("b_brk1", Slot::MaybeNumber(&mut player.b_brk1)),
        ("b_brk2", Slot::MaybeNumber(&mut player.b_brk2)),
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
        ("boost", Slot::Number(&mut player.boost)),
        ("melee_ani", Slot::Number(&mut player.melee_ani)),
        ("melee_tim", Slot::Number(&mut player.melee_tim)),
        ("sword_life", Slot::Number(&mut player.sword_life)),
        ("mp_offset_x", Slot::Number(&mut player.mp_offset_x)),
        ("mp_offset_y", Slot::Number(&mut player.mp_offset_y)),
        ("can_be_hit", Slot::Flag(&mut player.can_be_hit)),
        ("respawns", Slot::Number(&mut player.respawns)),
        ("defih", Slot::Number(&mut player.defih)),
        ("lastshot", Slot::Hit(&mut player.lastshot)),
        ("waiting", Slot::Number(&mut player.waiting)),
        ("idle_phase", Slot::Number(&mut player.idle_phase)),
        ("moving_speed", Slot::Number(&mut player.moving_speed)),
        (
            "step_sound_phase",
            Slot::Number(&mut player.step_sound_phase),
        ),
        ("key_fall", Slot::Flag(&mut player.key_fall)),
        ("antigravity", Slot::Number(&mut player.antigravity)),
        (
            "antigravity_radius",
            Slot::Number(&mut player.antigravity_radius),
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
        ("command", Slot::Script(&mut gun.command)),
        ("stat_power", Slot::Number(&mut gun.stat_power)),
        ("stat_count", Slot::Number(&mut gun.stat_count)),
        ("total_frames", Slot::Number(&mut gun.total_frames)),
        ("current_frame", Slot::Number(&mut gun.current_frame)),
        ("stat_averange", Slot::Number(&mut gun.stat_averange)),
        ("av", Slot::Number(&mut gun.av)),
        ("b_p1", Slot::MaybeNumber(&mut gun.b_p1)),
        ("b_p2", Slot::MaybeNumber(&mut gun.b_p2)),
        ("idd", Slot::Number(&mut gun.idd)),
        ("onshot", Slot::Target(&mut gun.onshot)),
        (
            "stat_averange_add",
            Slot::Number(&mut gun.stat_averange_add),
        ),
        ("rotation", Slot::Rotation(&mut gun.rotation)),
        ("stat_bullets", Slot::Plain(&mut gun.stat_bullets)),
        (
            "recoil_multiplier",
            Slot::Number(&mut gun.recoil_multiplier),
        ),
        ("projectile_scale", Slot::Number(&mut gun.projectile_scale)),
        ("custom_life", Slot::Number(&mut gun.custom_life)),
        ("custom_speed", Slot::Number(&mut gun.custom_speed)),
        (
            "knockback_multiplier",
            Slot::Plain(&mut gun.knockback_multiplier),
        ),
        ("model", Slot::Text(&mut gun.model)),
        ("speed_multiplier", Slot::Number(&mut gun.speed_multiplier)),
        ("floatframe", Slot::Number(&mut gun.floatframe)),
        ("shots_left", Slot::Number(&mut gun.shots_left)),
        ("xpos1", Slot::Number(&mut gun.xpos1)),
        ("xpos2", Slot::Number(&mut gun.xpos2)),
    ]
}

/// A recorded `lastshotbygun`: a number in hex, or an explosion's
/// source text. The text lives as long as the test.
fn last_gun(value: &Value) -> ReplayResult<LastShotByGun> {
    match value {
        Value::String(text)
            if !text.chars().all(|digit| digit.is_ascii_hexdigit()) || text.len() != 16 =>
        {
            Ok(LastShotByGun::Text(Box::leak(
                text.clone().into_boxed_str(),
            )))
        }
        _ => number(value).map(LastShotByGun::Number),
    }
}

fn last_gun_json(value: LastShotByGun) -> Value {
    match value {
        LastShotByGun::Number(number) => hex(number),
        LastShotByGun::Text(text) => json!(text),
    }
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
            Slot::MaybeNumber(target) if is_undefined(value) => {
                **target = None;
                Ok(())
            }
            Slot::MaybeNumber(target) => number(value).map(|read| **target = Some(read)),
            Slot::Flag(target) => flag(value).map(|read| **target = read),
            Slot::Script(target) => script_value(value).map(|read| **target = read),
            Slot::Text(target) => value
                .as_str()
                .map(|read| read.clone_into(*target))
                .ok_or_else(|| format!("expected text, got {value}").into()),
            Slot::Target(target) => number(value).map(|read| **target = UseTarget::Index(read)),
            Slot::Hit(target) => match value {
                Value::String(text)
                    if !text.chars().all(|digit| digit.is_ascii_hexdigit()) || text.len() != 16 =>
                {
                    **target = Hit::Name(text.clone());
                    Ok(())
                }
                _ => number(value).map(|read| **target = Hit::Number(read)),
            },
            Slot::LastGun(target) => last_gun(value).map(|read| **target = read),
            Slot::Plain(target) => match value {
                found if is_undefined(found) => {
                    **target = pb2_game::level_variables::VariableValue::Undefined;
                    Ok(())
                }
                Value::String(text)
                    if !text.chars().all(|digit| digit.is_ascii_hexdigit()) || text.len() != 16 =>
                {
                    **target = pb2_game::level_variables::VariableValue::Text(text.clone());
                    Ok(())
                }
                _ => number(value).map(|read| {
                    **target = pb2_game::level_variables::VariableValue::Number(read);
                }),
            },
            Slot::Rotation(target) => number(value).map(|read| {
                **target = pb2_game::integration::GunRotation(
                    pb2_game::level_variables::VariableValue::Number(read),
                );
            }),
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
                Slot::MaybeNumber(target) => target.map_or_else(|| json!(["undefined"]), hex),
                Slot::Flag(target) => json!(*target),
                Slot::Script(target) => script_json(*target),
                Slot::Text(target) => json!(target),
                Slot::Target(target) => match target {
                    UseTarget::Index(index) => hex(*index),
                    UseTarget::Name(name) => json!(name),
                },
                Slot::Hit(target) => match target {
                    Hit::Number(index) => hex(*index),
                    Hit::Name(name) => json!(name),
                },
                Slot::LastGun(target) => last_gun_json(*target),
                Slot::Plain(target) => match &*target {
                    pb2_game::level_variables::VariableValue::Number(found) => hex(*found),
                    pb2_game::level_variables::VariableValue::Undefined => json!(["undefined"]),
                    pb2_game::level_variables::VariableValue::Text(found) => json!(found),
                    other => json!(format!("{other:?}")),
                },
                Slot::Rotation(target) => match &target.0 {
                    pb2_game::level_variables::VariableValue::Number(found) => hex(*found),
                    other => json!(format!("{other:?}")),
                },
            };
            produced.insert(key.to_owned(), value);
        }
    }
    Ok(Value::Object(produced))
}

/// Clip scales, which this crate sets through a display event
/// (`redraw_clip_scales`), not in its state, a clip's display parent,
/// whose children change as bullet clips are added, and what only the
/// display reads and writes through the appearance's events: the health
/// bar clip `gui` (`RedrawCharacter`, `UpdateHealthBar`) and the skin
/// animation's parts, time and flag (`animated_parts`,
/// `skin_animation_time`, `skin_animating`, `AnimateSkin`).
const DISPLAY_EVENT_KEYS: [&str; 7] = [
    "scale_x",
    "scale_y",
    "parent",
    "gui",
    "@animated_parts",
    "@skin_animation_time",
    "@skin_animating",
];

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

/// Properties of a character the samples record that are no field of
/// [`Player`]: its blood colors, joints, models, names and display data,
/// which the block's callees read or write through events or not at
/// all. A replay in which a callee changed one fails on it.
const SPAWN_ASIDE: [&str; 21] = [
    "info",
    "palette",
    "mdl_leg1_upper",
    "mdl_leg1_middle",
    "mdl_leg1_lower",
    "mdl_leg2_upper",
    "mdl_leg2_middle",
    "mdl_leg2_lower",
    "mdl_arm1_upper",
    "mdl_arm1_lower",
    "mdl_arm2_upper",
    "mdl_arm2_lower",
    "mdl_toe",
    "mdl_body",
    "mdl_head",
    "blending",
    "graphics",
    "nickname",
    "login",
    "voice_channel",
    "transform",
];

/// Properties of a character that are no plain field of [`Player`]: its part clips
/// (the arms' psi blades are read apart), its voice lists, its death trigger, its
/// clip frame and display data, its methods, what only its spawn writes
/// ([`SPAWN_ASIDE`]) and the time stamp of `say` (`last_say_sound`, which only
/// `say` reads).
fn is_kept_aside(key: &str, value: &Value) -> bool {
    matches!(
        key,
        "voice"
            | "last_say_sound"
            | "ondeath"
            | "current_frame"
            | "effects"
            | "num_children"
            | "total_frames"
            | "rotation"
            | "userData"
    ) || DISPLAY_EVENT_KEYS.contains(&key)
        || SPAWN_ASIDE.contains(&key)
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
                "dying" => character.voice_dying_lines = lines,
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

/// A recorded gun's `sou`: its recorded `resource_name` directly. A
/// capture made before the samples recorded `resource_name` holds a
/// source without it: there the source is the one the `onmade` script of
/// the class of the gun's model gives, and an error says where it gives
/// none.
fn recorded_firing_sound(model: &str, recorded: Option<&Value>) -> ReplayResult<FiringSound> {
    let Some(sound) = recorded else {
        return Ok(FiringSound::Undefined);
    };
    if sound.is_null() {
        return Ok(FiringSound::Null);
    }
    if is_undefined(sound) {
        return Ok(FiringSound::Undefined);
    }
    if let Some(name) = sound.get("resource_name").and_then(Value::as_str) {
        let custom_volume = match sound.get("custom_volume") {
            Some(volume) => number(volume)?,
            None => pb2_game::sound_library::DEFAULT_CUSTOM_VOLUME,
        };
        return Ok(FiringSound::Defined(name.to_owned(), custom_volume));
    }
    let class = pb2_game::map_load::gun_class::class_of(model)
        .ok_or_else(|| format!("no class makes a gun of model {model}"))?;
    let mut scratch = Gun::default();
    let mut record = pb2_game::map_load::gun::GunRecord {
        class,
        ..pb2_game::map_load::gun::GunRecord::default()
    };
    pb2_game::map_load::gun_onmade::onmade_unlisted(&State::default(), &mut scratch, &mut record)
        .map_err(|error| format!("onmade of {class}: {error:?}"))?;
    if !scratch.sou.is_set() {
        return Err(format!("the recorded sou of a {model} has no source in its class").into());
    }
    Ok(scratch.sou)
}

/// A recorded gun: its plain fields, its `sou` and the
/// `CanShoot` script of its model when it has one.
fn load_gun(label: &str, recorded: &Value) -> ReplayResult<Gun> {
    let mut gun = Gun::default();
    load_slots(label, &without(recorded, &GUN_ASIDE)?, gun_slots(&mut gun))?;
    gun.sou = recorded_firing_sound(&gun.model, recorded.get("sou"))?;
    if recorded.get("can_shoot") == Some(&json!(["function"])) {
        gun.can_shoot = Some(match gun.model.as_str() {
            "lazyrain_alien_laser_rifle" => CanShootScript::LazyrainAlienLaserRifle,
            "lazyrain_alien_laser_rifle2" => CanShootScript::LazyrainAlienLaserRifle2,
            "darkstar_1_owo_rl" => CanShootScript::Darkstar1OwoRl,
            "ditzy_focus_beam" => CanShootScript::DitzyFocusBeam,
            other => return Err(format!("{label}: CanShoot of {other}").into()),
        });
    }
    Ok(gun)
}

/// `mc2` is a gun or a character: one of `guns` with the same `idd`, or a
/// character: the element of the recorded `mens` it equals, else the one
/// at its `idd`. Anything else (a barrel, which alone of the three has
/// `hea` without `isplayer`, or a gun of an earlier scene state) is `None`,
/// the value this crate keeps for an object it does not model.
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
    if object(recorded)?.contains_key("hea") {
        return Ok(None);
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

/// `WakeUpAtom`, which the block calls, writes the state and sleep timer
/// of an atom; the block names neither, so they are not recorded. Give
/// every recorded atom a slot in both.
fn fill_unrecorded_atoms(world: &mut World) {
    let count = world.atoms.ax.len();
    world.atoms.aio.resize(count, ScriptValue::Boolean(true));
    world.atoms.atim.resize(count, ScriptValue::Number(0.0));
}

/// The gun drop and the sword's recovery: every sample of the authored
/// scenes, including the tick the gun scene holds V.
#[test]
fn replay_prepare_shot() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut drops = 0_usize;
    let mut stream = samples("prepare_shot")?;
    for sample in &mut stream {
        let sample = sample?;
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
                    state.mc =
                        ClipRef::Character(load_character(&label, value, &mut world, position)?);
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
        let held = world
            .mens
            .get(state.mc.character().ok_or("mc")?)
            .ok_or("mc")?
            .curwea;
        let mut events = Events::default();
        pb2_game::gun_drop::prepare_shot(
            &mut state,
            &mut world,
            &mut events,
            player_index,
            &|| date_now,
        )
        .ok_or_else(|| format!("{label}: the original would throw"))?;
        let character = state.mc.character().ok_or("mc")?;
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
                    Some(Subject::Barrel(_)) => {
                        return Err(format!("{label}: mc2 became a barrel").into());
                    }
                    Some(Subject::Vehicle(_)) => {
                        return Err(format!("{label}: mc2 became a vehicle").into());
                    }
                    Some(Subject::Decor(_)) => {
                        return Err(format!("{label}: mc2 became a decoration").into());
                    }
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
    stream.finish()?;
    assert!(
        count > 0 || evidence::skipped(),
        "no prepare_shot snapshots"
    );
    assert!(drops > 0 || evidence::skipped(), "no snapshot drops a gun");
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

/// The death block for every character of the authored scenes in every
/// sampled tick, with the death of the local player to the bot's pistol and
/// to its fall. Its random draws come from the tick's draws at the block's
/// four sites, in the order of the samples.
#[test]
fn replay_update_death() -> ReplayResult<()> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut count = 0_usize;
    let mut deaths = 0_usize;
    let mut owed = BTreeMap::<String, usize>::new();
    let mut stream = samples("update_death")?;
    for sample in &mut stream {
        let sample = sample?;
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
                    state.mc = ClipRef::Character(load_character(
                        &label,
                        value,
                        &mut world,
                        number(field(input, "i")?)?,
                    )?);
                }
                "puls" => world.puls = list(value, |recorded| load_projectile(&label, recorded))?,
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
                _ if DISPLAY_GLOBALS.contains(&key.as_str()) || is_original(key) => {}
                "mp_gamestate" => seed_mp_gamestate(&mut state, value)?,
                _ => return Err(format!("{label}: unknown global {key}").into()),
            }
        }
        let player_index = number(field(input, "i")?)?;
        let date_now = number(field(&sample, "clock")?)?;
        state.draws = std::mem::take(queue);
        let mut events = Events::default();
        let was_dead = world
            .mens
            .get(state.mc.character().ok_or("mc")?)
            .ok_or("mc")?
            .dead;
        let result = pb2_game::death::update_death(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| date_now,
            player_index,
        );
        *queue = std::mem::take(&mut state.draws);
        result.ok_or_else(|| format!("{label}: the original would throw or run a trigger"))?;
        let character_slot = state.mc.character().ok_or("mc")?;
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
                    "puls" => {
                        let wanted = expected.as_array().ok_or("puls")?;
                        world.puls.resize(wanted.len(), None);
                        Value::Array(
                            wanted
                                .iter()
                                .zip(world.puls.iter_mut())
                                .map(|(after, bullet)| projectile_json(&label, after, bullet))
                                .collect::<ReplayResult<_>>()?,
                        )
                    }
                    "i" => hex(player_index),
                    _ => before.clone(),
                },
            };
            compare(&label, key, expected, &actual);
        }
        count += 1;
    }
    stream.finish()?;
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    assert!(count > 0 || evidence::skipped(), "no death block snapshots");
    assert!(
        deaths > 0 || evidence::skipped(),
        "no snapshot kills a character"
    );
    eprintln!("replay_update_death: {count} samples, {deaths} deaths, owed events {owed:?}");
    Ok(())
}

/// Number globals of the bot control block by snapshot name.
fn bot_numbers(state: &mut State) -> Vec<(&'static str, &mut f64)> {
    vec![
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

/// Gun properties this crate does not keep: the clip's fade, visibility,
/// blending, transform, graphics, display data, children and methods, the
/// sound object and the `CanShoot` script, which [`load_gun`] reads apart.
const GUN_ASIDE: [&str; 18] = [
    "deadtim",
    "alpha",
    "visible",
    "sou",
    "num_children",
    "goto_and_stop",
    "add_child_at",
    "remove_child",
    "runOwnEvents",
    "can_shoot",
    "addEventListener",
    "add_child",
    "blending",
    "goto_and_play",
    "graphics",
    "transform",
    "clearMCInterpolationData",
    "userData",
];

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
    plain.retain(|key, _| {
        !aside.contains(&key.as_str()) && !DISPLAY_EVENT_KEYS.contains(&key.as_str())
    });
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
/// read, which the bot's line traces need.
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

/// The bot control block for every character of the authored scenes in
/// every sampled tick, the bot of the bot scene above all. Its draws are
/// the tick's draws at the block's sites and in `random_element`, in
/// sample order.
#[test]
fn replay_control_bot() -> ReplayResult<()> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut count = 0_usize;
    let mut owed = BTreeMap::<String, usize>::new();
    let mut stream = samples("control_bot")?;
    for sample in &mut stream {
        let sample = sample?;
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
        let mut center = Center::default();
        for (key, value) in object(input)? {
            if key == "cx" {
                center.horizontal = script_value(value)?;
                continue;
            }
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
                "mc" => {
                    state.mc = ClipRef::Character(load_character(
                        &label,
                        value,
                        &mut world,
                        player_index,
                    )?);
                }
                "arad" => world.atoms.arad = list(value, number)?,
                "puls" => world.puls = list(value, |recorded| load_projectile(&label, recorded))?,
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
                _ if is_original(key) => {}
                "mp_gamestate" => seed_mp_gamestate(&mut state, value)?,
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
            &mut center,
            &|| 0.0,
        );
        *queue = std::mem::take(&mut state.draws);
        result.ok_or_else(|| format!("{label}: the original would throw"))?;
        for event in &events.0 {
            let name = format!("{event:?}");
            let kind = name.split('(').next().unwrap_or_default().to_owned();
            *owed.entry(kind).or_default() += 1;
        }
        let character_slot = state.mc.character().ok_or("mc")?;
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
                    "cx" => script_json(center.horizontal),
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
                        Some(Subject::Barrel(_)) => {
                            return Err(format!("{label}: mc2 became a barrel").into());
                        }
                        Some(Subject::Vehicle(_)) => {
                            return Err(format!("{label}: mc2 became a vehicle").into());
                        }
                        Some(Subject::Decor(_)) => {
                            return Err(format!("{label}: mc2 became a decoration").into());
                        }
                        None => before.clone(),
                    },
                    "arad" => hexes(&world.atoms.arad),
                    "game" => with_number(
                        &with_number(before, "position_horizontal", game_horizontal)?,
                        "position_vertical",
                        game_vertical,
                    )?,
                    "was_firing" => json!(was_firing),
                    "puls" => {
                        let wanted = expected.as_array().ok_or("puls")?;
                        world.puls.resize(wanted.len(), None);
                        Value::Array(
                            wanted
                                .iter()
                                .zip(world.puls.iter_mut())
                                .map(|(after, bullet)| projectile_json(&label, after, bullet))
                                .collect::<ReplayResult<_>>()?,
                        )
                    }
                    "i" => hex(player_index),
                    _ => before.clone(),
                },
            };
            compare(&label, key, expected, &actual);
        }
        count += 1;
    }
    stream.finish()?;
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    assert!(count > 0 || evidence::skipped(), "no bot control snapshots");
    eprintln!("replay_control_bot: {count} samples, owed events {owed:?}");
    Ok(())
}

/// Replay a callee of the gun drop that takes a character index:
/// `mens`, `mp_myid`, `easy_mode` and `no_psi` are its globals.
fn replay_character_callee(
    root: &str,
    call: fn(&mut State, &mut World, &mut Events, f64) -> Option<()>,
) -> ReplayResult<usize> {
    let mut count = 0_usize;
    let mut stream = samples(root)?;
    for sample in &mut stream {
        let sample = sample?;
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
                "mp_gamestate" => seed_mp_gamestate(&mut state, value)?,
                _ => return Err(format!("{label}: unknown global {key}").into()),
            }
        }
        let index = number(
            field(field(&sample, "input")?, "args")?
                .get(0)
                .ok_or("missing index")?,
        )?;
        let mut events = Events::default();
        call(&mut state, &mut world, &mut events, index)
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
    stream.finish()?;
    Ok(count)
}

/// `redraw_psi` after a pickup, a drop or a death in the authored scenes.
#[test]
fn replay_redraw_psi() -> ReplayResult<()> {
    let count = replay_character_callee("redraw_psi", |state, world, events, index| {
        pb2_game::weapon::redraw_psi(state, world, events, index)
    })?;
    assert!(count > 0 || evidence::skipped(), "no redraw_psi snapshots");
    eprintln!("replay_redraw_psi: {count} samples");
    Ok(())
}

/// `changed_gun` after a pickup or a drop in the authored scenes. The
/// psi blades it redraws are not among its recorded properties.
#[test]
fn replay_changed_gun() -> ReplayResult<()> {
    let count = replay_character_callee("changed_gun", pb2_game::weapon::changed_gun)?;
    assert!(count > 0 || evidence::skipped(), "no changed_gun snapshots");
    eprintln!("replay_changed_gun: {count} samples");
    Ok(())
}

/// `make_dying` of the characters the authored death scenes hurt below
/// `dying_after`: its argument is the character, loaded into slot 0 of
/// `mens`. It reads no global; its draw is taken only with a dying
/// line, which no sampled character has.
#[test]
fn replay_make_dying() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut stream = samples("make_dying")?;
    for sample in &mut stream {
        let sample = sample?;
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        let input = field(&sample, "input")?;
        let output = field(&sample, "output")?;
        assert!(
            object(field(input, "globals")?)?.is_empty(),
            "{label}: make_dying names a global"
        );
        let before = field(input, "args")?.get(0).ok_or("missing character")?;
        let after = field(output, "args")?.get(0).ok_or("missing character")?;
        let mut state = State::default();
        let draws = field(&sample, "draws")?;
        if !draws.is_null() {
            state.draws = list(draws, number)?.into();
        }
        let mut world = World {
            mens: vec![character(&label, before)?],
            ..World::default()
        };
        let mut events = Events::default();
        let date_now = number(field(&sample, "clock")?)?;
        pb2_game::heal::make_dying(&mut state, &mut world, &mut events, 0.0, &|| date_now)
            .ok_or_else(|| format!("{label}: the original would throw"))?;
        assert!(state.draws.is_empty(), "{label} left draws");
        let player = world.mens.get_mut(0).ok_or("mens")?;
        let produced = character_json(&label, before, after, player)?;
        compare(&label, "character", after, &produced);
        count += 1;
    }
    stream.finish()?;
    assert!(count > 0 || evidence::skipped(), "no make_dying snapshots");
    eprintln!("replay_make_dying: {count} samples");
    Ok(())
}

/// `p_alert` of the authored scenes: a hard landing or a shot alerts the
/// bots around a point. Its globals are `alert_i5`, `playerstotal`,
/// `mens`, `alert_tes` and `screen_x`.
#[test]
fn replay_p_alert() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut stream = samples("p_alert")?;
    for sample in &mut stream {
        let sample = sample?;
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        let input = field(field(&sample, "input")?, "globals")?;
        let output = object(field(field(&sample, "output")?, "globals")?)?;
        let mut state = State::default();
        let mut world = World::default();
        for (key, value) in object(input)? {
            match key.as_str() {
                "mens" => world.mens = list(value, |recorded| character(&label, recorded))?,
                "alert_i5" => state.alert_i5 = number_or_undefined(value)?,
                "alert_tes" => state.alert_tes = number_or_undefined(value)?,
                "playerstotal" => state.playerstotal = number(value)?,
                "screen_x" => state.screen_x = number(value)?,
                "mp_gamestate" => seed_mp_gamestate(&mut state, value)?,
                _ => return Err(format!("{label}: unknown global {key}").into()),
            }
        }
        let arguments = field(field(&sample, "input")?, "args")?;
        let horizontal = number(arguments.get(0).ok_or("missing horizontal")?)?;
        let vertical = number(arguments.get(1).ok_or("missing vertical")?)?;
        pb2_game::alert::p_alert(&mut state, &mut world, horizontal, vertical)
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
                "alert_i5" => hex_or_undefined(state.alert_i5),
                "alert_tes" => hex_or_undefined(state.alert_tes),
                "playerstotal" => hex(state.playerstotal),
                "screen_x" => hex(state.screen_x),
                _ => before.clone(),
            };
            compare(&label, key, expected, &actual);
        }
        count += 1;
    }
    stream.finish()?;
    assert!(count > 0 || evidence::skipped(), "no p_alert snapshots");
    eprintln!("replay_p_alert: {count} samples");
    Ok(())
}

/// `var atom_hash_cell_size=200`, never assigned again; `create_point`
/// reads it through `atom_hash_key`, which the samples do not name.
const ATOM_HASH_CELL_SIZE: f64 = 200.0;

/// Number globals of the fire block and its callees by snapshot name.
fn fire_numbers(state: &mut State) -> Vec<(&'static str, &mut f64)> {
    vec![
        ("mp_myid", &mut state.mp_myid),
        (
            "trigger_player_initiator",
            &mut state.trigger_player_initiator,
        ),
        ("horizontal_contact", &mut state.horizontal_contact),
        ("xx", &mut state.xx),
        ("cinetic_target", &mut state.cinetic_target),
        ("owner_base_guns", &mut state.owner_base_guns),
        ("kinetic_range", &mut state.kinetic_range),
        ("yy", &mut state.yy),
        ("xx2", &mut state.xx2),
        ("i3", &mut state.i3),
        ("i5", &mut state.i5),
        ("playerstotal", &mut state.playerstotal),
        ("thispulspeed", &mut state.thispulspeed),
        ("boost_mult", &mut state.boost_mult),
        ("boost_low_physics", &mut state.boost_low_physics),
        ("boost_high_physics", &mut state.boost_high_physics),
        ("last_psi", &mut state.last_psi),
        ("pulscur", &mut state.pulscur),
        ("pulsmax", &mut state.pulsmax),
        ("nextpuli", &mut state.nextpuli),
        ("c_sim_rt2", &mut state.c_sim_rt2),
        ("mp_ping2", &mut state.mp_ping2),
        ("boxestotal", &mut state.boxestotal),
        ("doorstotal", &mut state.doorstotal),
        ("fun_spent_bullets", &mut state.fun_spent_bullets),
        (
            "mp_last_clear_shot_time",
            &mut state.mp_last_clear_shot_time,
        ),
        ("maxbulletlife", &mut state.maxbulletlife),
        ("pspeed", &mut state.pspeed),
        ("plasma_speed_mult", &mut state.plasma_speed_mult),
        ("rocket_speed_mult", &mut state.rocket_speed_mult),
        ("grenade_speed_mult", &mut state.grenade_speed_mult),
        ("owner_base_projectiles", &mut state.owner_base_projectiles),
        ("owner_base_vehicles", &mut state.owner_base_vehicles),
        ("owner_range", &mut state.owner_range),
        ("alert_i5", &mut state.alert_i5),
        ("alert_tes", &mut state.alert_tes),
        ("hurt_x4", &mut state.hurt_x4),
        ("hurt_y4", &mut state.hurt_y4),
        ("hurt_xx2", &mut state.hurt_xx2),
        ("hurt_yy2", &mut state.hurt_yy2),
        ("screen_x", &mut state.screen_x),
        ("atotal", &mut state.atotal),
        ("cr_i4", &mut state.cr_i4),
        ("crjoint_cycle", &mut state.crjoint_cycle),
        ("watertotal", &mut state.watertotal),
        (
            "projectile_sync_counter",
            &mut state.projectile_sync_counter,
        ),
        ("fun_time_spend", &mut state.fun_time_spend),
        ("tracer_i4", &mut state.tracer_i4),
        ("a_rectangle_min_x", &mut state.a_rectangle_min_x),
        ("a_rectangle_min_y", &mut state.a_rectangle_min_y),
        ("a_rectangle_max_x", &mut state.a_rectangle_max_x),
        ("a_rectangle_max_y", &mut state.a_rectangle_max_y),
        ("min_x", &mut state.min_x),
        ("max_x", &mut state.max_x),
        ("min_y", &mut state.min_y),
        ("max_y", &mut state.max_y),
        ("a", &mut state.slope),
        ("b", &mut state.intercept),
        ("tmp2", &mut state.tmp2),
        ("mp_myspecials_total", &mut state.mp_myspecials_total),
        ("body_hit", &mut state.body_hit),
        ("head_hit", &mut state.head_hit),
        ("arms_hit", &mut state.arms_hit),
        ("legs_hit", &mut state.legs_hit),
        ("dying_after", &mut state.dying_after),
        ("fps_last", &mut state.fps_last),
        ("g_maxy", &mut state.g_maxy),
        ("g_miny", &mut state.g_miny),
        ("g_minx", &mut state.g_minx),
        ("g_maxx", &mut state.g_maxx),
        ("pushstotal", &mut state.pushstotal),
        ("i2", &mut state.i2),
        ("vertical_contact", &mut state.vertical_contact),
        ("game_scale", &mut state.game_scale),
        ("gravity", &mut state.gravity),
        ("sitmax", &mut state.sitmax),
        ("normal_spine_length", &mut state.normal_spine_length),
        ("u2", &mut state.u2),
        ("normal_shoulder_length", &mut state.normal_shoulder_length),
        ("player_width", &mut state.player_width),
        ("fall_impact_height", &mut state.fall_impact_height),
        (
            "global_fall_sensitivity_mult",
            &mut state.global_fall_sensitivity_mult,
        ),
        (
            "global_fall_damage_mult",
            &mut state.global_fall_damage_mult,
        ),
        (
            "global_fall_damage_mult_limbs",
            &mut state.global_fall_damage_mult_limbs,
        ),
        ("global_regen_delay", &mut state.global_regen_delay),
        ("global_regen_speed", &mut state.global_regen_speed),
        ("game_mode", &mut state.game_mode),
        ("wall_hit", &mut state.wall_hit),
        ("gspeed", &mut state.gspeed),
        ("gspeed2", &mut state.gspeed2),
        ("retux", &mut state.retux),
        ("retuy", &mut state.retuy),
        ("rx", &mut state.rx),
        ("ry", &mut state.ry),
        ("x4", &mut state.x4),
        ("y4", &mut state.y4),
        ("yy2", &mut state.yy2),
        ("i4", &mut state.i4),
        ("vehiclestotal", &mut state.vehiclestotal),
        ("barrelstotal", &mut state.barrelstotal),
        ("owner_base_players", &mut state.owner_base_players),
        ("screen_y", &mut state.screen_y),
        ("near_box_bsp_left", &mut state.spatial.near_box_bsp_left),
        ("near_box_bsp_top", &mut state.spatial.near_box_bsp_top),
        (
            "near_box_bsp_stepsize",
            &mut state.spatial.near_box_bsp_stepsize,
        ),
        ("near_box_bsp_width", &mut state.spatial.near_box_bsp_width),
        (
            "near_box_bsp_height",
            &mut state.spatial.near_box_bsp_height,
        ),
    ]
}

/// Boolean globals of the fire block and its callees by snapshot name.
fn fire_flags(state: &mut State) -> Vec<(&'static str, &mut bool)> {
    vec![
        ("mp_mode", &mut state.mp_mode),
        ("global_collision", &mut state.global_collision),
        ("mp_spectator", &mut state.mp_spectator),
        ("mp_favor_the_shooter", &mut state.mp_favor_the_shooter),
        ("nextpulf", &mut state.nextpulf),
        ("mp_app", &mut state.mp_app),
        ("anonymous_mode", &mut state.anonymous_mode),
        ("plazma_game", &mut state.plazma_game),
        (
            "mp_allow_client_side_kills",
            &mut state.mp_allow_client_side_kills,
        ),
        ("easy_mode", &mut state.easy_mode),
        ("no_psi", &mut state.no_psi),
        ("pro_bots", &mut state.pro_bots),
        ("apply_remote_impulses", &mut state.apply_remote_impulses),
        ("disposing_atom", &mut state.disposing_atom),
        ("open_top", &mut state.open_top),
        ("casual_mode", &mut state.casual_mode),
        ("violence", &mut state.violence),
        ("limb_breaking_allowed", &mut state.limb_breaking_allowed),
        ("strict_mode", &mut state.strict_mode),
        ("ok", &mut state.ok),
        ("ok2", &mut state.ok2),
        ("ok3", &mut state.ok3),
        ("hup", &mut state.hup),
        ("fall_impact_stability", &mut state.fall_impact_stability),
        ("lite_phys", &mut state.lite_phys),
        ("force_custom_map", &mut state.force_custom_map),
        ("hints", &mut state.hints),
        ("key_kinetic", &mut state.key_kinetic),
        ("kinetic_through_walls", &mut state.kinetic_through_walls),
        ("key_fall", &mut state.key_fall),
        ("super_computer", &mut state.super_computer),
        ("hq", &mut state.hq),
        ("c_sim_stress", &mut state.c_sim_stress),
        ("meat_mode", &mut state.meat_mode),
    ]
}

/// Number arrays of the atoms, boxes and water by snapshot name.
fn fire_arrays<'world>(
    state: &'world mut State,
    world: &'world mut World,
) -> Vec<(&'static str, &'world mut Vec<f64>)> {
    let atoms = &mut world.atoms;
    vec![
        ("ax", &mut atoms.ax),
        ("ay", &mut atoms.ay),
        ("atox", &mut atoms.atox),
        ("atoy", &mut atoms.atoy),
        ("lax", &mut atoms.lax),
        ("lay", &mut atoms.lay),
        ("arad", &mut atoms.arad),
        ("amat", &mut atoms.amat),
        ("aof", &mut atoms.aof),
        ("ablood", &mut atoms.ablood),
        ("ainwater_shape", &mut atoms.ainwater_shape),
        ("atom_hash_keys", &mut world.atom_hash.atom_hash_keys),
        ("ch_p", &mut world.chains.ch_p),
        ("ch_c", &mut world.chains.ch_c),
        ("chdef", &mut world.chains.chdef),
        ("chdamp", &mut world.chains.chdamp),
        ("chtypa", &mut world.chains.chtypa),
        ("boxx", &mut state.spatial.boxx),
        ("boxy", &mut state.spatial.boxy),
        ("boxw", &mut state.spatial.boxw),
        ("boxh", &mut state.spatial.boxh),
        ("wax", &mut world.water.wax),
        ("way", &mut world.water.way),
        ("waw", &mut world.water.waw),
        ("wah", &mut world.water.wah),
        ("pushx", &mut world.pushers.pushx),
        ("pushy", &mut world.pushers.pushy),
        ("pushw", &mut world.pushers.pushw),
        ("pushh", &mut world.pushers.pushh),
        ("pushtox", &mut world.pushers.pushtox),
        ("pushtoy", &mut world.pushers.pushtoy),
        ("pushstab", &mut world.pushers.pushstab),
        ("pushdamage", &mut world.pushers.pushdamage),
        ("wadamage", &mut world.water.wadamage),
        ("lamps_x", &mut state.lamps_x),
        ("lamps_y", &mut state.lamps_y),
        ("lamps_power2", &mut state.lamps_power2),
    ]
}

/// Script value arrays of the atoms and chains by snapshot name.
fn fire_values(world: &mut World) -> Vec<(&'static str, &mut Vec<ScriptValue>)> {
    vec![
        ("aio", &mut world.atoms.aio),
        ("aactive", &mut world.atoms.aactive),
        ("atim", &mut world.atoms.atim),
        ("chio", &mut world.chains.chio),
        ("wa_friction", &mut world.water.wa_friction),
    ]
}

/// Boolean arrays of the atoms by snapshot name.
fn fire_bools(world: &mut World) -> Vec<(&'static str, &mut Vec<bool>)> {
    vec![
        ("ainwater", &mut world.atoms.ainwater),
        ("around", &mut world.atoms.around),
    ]
}

/// Globals of the fire block a replay leaves as they were: display objects
/// (but for the number of children of the layers a bullet clip is added
/// to), sounds, the method table `Event`, the trace's fixed limit, the
/// water damage's cause `acid`, lists no callee of a gun or sword shot
/// changes and the interpolation samples, and the `var` locals of the shot
/// correction, which are written before they are read.
const FIRE_UNCHANGED: [&str; 18] = [
    "game",
    "graphics_3d_front",
    "s_psi1",
    "s_psi2",
    "s_psi3",
    "Event",
    "thin_rectangle_limit",
    "acid",
    "mp_myspecials",
    "mp_specials",
    "temp_keep_dmg_belows",
    "step",
    "side",
    "MP_custom_events",
    "i",
    "mens",
    "voice",
    "error",
];

/// Globals of the callees of `hurt` and of the contacts that this crate emits as
/// events or has not translated, which the samples of the blocks from 36015 on
/// record: `hurt_my_player`'s screen edges and beeps, the death screen, `effect`'s
/// slots, whose clips these samples record without their properties, `inc_badge`'s
/// stats, and the atom hash of the `create_point` that `hurt_nopain` calls. A
/// replay requires them unchanged, so a sample in which the original ran one of
/// those fails on them.
const CALLEE_UNCHANGED: [&str; 37] = [
    "BEEP_ON_DEATH",
    "darkness",
    "BEEP_ON_LOW_HEALTH",
    "Blending",
    "atom_hash_cell_size",
    "atom_hash_cells",
    "badge_reached",
    "badge_stat",
    "badge_stat_max",
    "badges_enabled",
    "dist_to_face",
    "ef",
    "ef_xx",
    "ef_yy",
    "eftemp",
    "fx_volume",
    "hp_warn_max",
    "hpbeepch",
    "hpwarning",
    "hurt_i4",
    "last_badge",
    "last_channel",
    "max_channels",
    "nextef",
    "nonmute",
    "psychoblood_mode",
    "s_channel",
    "screen_effects",
    "shared_empty_atom_hash_cell",
    "show_exp_bar",
    "smod",
    "smod2",
    "spawn_text_for",
    "stage",
    "str",
    "vol",
    "vol3d",
];

/// `effect`'s table of kinds, `kept_kinds`, assigned only where it is
/// declared. The walk scene's samples record different keys of it
/// before and after a block, so a replay compares the keys both record.
const EFFECT_KINDS: &str = "@kept_kinds";

/// The keys of a constant table both snapshots record, as before.
fn common_keys(label: &str, before: &Value, after: &Value) -> ReplayResult<Value> {
    let mut produced = Map::new();
    for (key, value) in object(after)? {
        if let Some(recorded) = object(before)?.get(key) {
            assert_eq!(recorded, value, "{label} {key} changed");
        }
        produced.insert(key.clone(), value.clone());
    }
    Ok(Value::Object(produced))
}

/// A projectile field by its snapshot name.
fn projectile_slots(bullet: &mut pb2_game::atom::Projectile) -> Vec<(&'static str, Slot<'_>)> {
    vec![
        ("current_frame", Slot::Number(&mut bullet.current_frame)),
        ("lag", Slot::Number(&mut bullet.lag)),
        ("life", Slot::Number(&mut bullet.life)),
        ("maxbulletlife", Slot::Number(&mut bullet.maxbulletlife)),
        ("power", Slot::Number(&mut bullet.power)),
        ("maxpower", Slot::Number(&mut bullet.maxpower)),
        (
            "knockback_multiplier",
            Slot::Plain(&mut bullet.knockback_multiplier),
        ),
        ("inwater", Slot::Script(&mut bullet.inwater)),
        ("master", Slot::Number(&mut bullet.master)),
        ("lastinbox", Slot::Number(&mut bullet.lastinbox)),
        ("attached", Slot::Number(&mut bullet.attached)),
        ("source", Slot::Number(&mut bullet.thisis)),
        ("cclass", Slot::Number(&mut bullet.cclass)),
        ("spx", Slot::Number(&mut bullet.spx)),
        ("spy", Slot::Number(&mut bullet.spy)),
        ("rotation", Slot::Number(&mut bullet.rotation)),
        (
            "position_horizontal",
            Slot::Number(&mut bullet.position_horizontal),
        ),
        (
            "position_vertical",
            Slot::Number(&mut bullet.position_vertical),
        ),
        ("nx", Slot::Number(&mut bullet.nx)),
        ("ny", Slot::Number(&mut bullet.ny)),
        ("visible", Slot::Flag(&mut bullet.visible)),
        ("nadekind", Slot::Number(&mut bullet.nadekind)),
        ("hasexploded", Slot::Flag(&mut bullet.hasexploded)),
        ("radius", Slot::Number(&mut bullet.radius)),
        ("hea", Slot::Number(&mut bullet.hea)),
        ("heapo", Slot::Number(&mut bullet.heapo)),
        ("losthea", Slot::Number(&mut bullet.losthea)),
        ("dead", Slot::Flag(&mut bullet.dead)),
        ("@network_kind", Slot::Script(&mut bullet.network_kind)),
        ("@network_id", Slot::Script(&mut bullet.network_id)),
        ("@water_ticks", Slot::Number(&mut bullet.water_ticks)),
        (
            "@ignore_checked_horizontal",
            Slot::Number(&mut bullet.ignore_checked_horizontal),
        ),
        (
            "@ignore_checked_vertical",
            Slot::Number(&mut bullet.ignore_checked_vertical),
        ),
        ("notbliped", Slot::Flag(&mut bullet.notbliped)),
        ("lx", Slot::Script(&mut bullet.flight.lx)),
        ("ly", Slot::Script(&mut bullet.flight.ly)),
        ("childsh", Slot::Script(&mut bullet.flight.childsh)),
        ("stuckx", Slot::MaybeNumber(&mut bullet.flight.stuckx)),
        ("stucky", Slot::MaybeNumber(&mut bullet.flight.stucky)),
    ]
}

/// Projectile properties this crate keeps as display state or apart: the
/// clip's fade, frames, children, methods, glow, scale, blending,
/// graphics and display data, the server position and the ignore list,
/// whose length is compared apart.
fn is_projectile_aside(key: &str, value: &Value) -> bool {
    matches!(
        key,
        "alpha"
            | "total_frames"
            | "num_children"
            | "@server_position"
            | "@ignored"
            | "scale_x"
            | "scale_y"
            | "blending"
            | "graphics"
            | "userData"
    ) || value.is_object()
        || value == &json!(["function"])
}

/// A recorded projectile slot: `null` or a projectile with its plain
/// fields and as many ignore entries as recorded; the samples name no
/// field of an entry the block reads.
fn load_projectile(
    label: &str,
    recorded: &Value,
) -> ReplayResult<Option<pb2_game::atom::Projectile>> {
    if recorded.is_null() {
        return Ok(None);
    }
    let mut bullet = pb2_game::atom::Projectile::default();
    let mut plain = object(recorded)?.clone();
    plain.retain(|key, value| !is_projectile_aside(key, value));
    load_slots(label, &Value::Object(plain), projectile_slots(&mut bullet))?;
    if let Some(ignored) = recorded.get("@ignored") {
        for entry in ignored.as_array().ok_or("ignore list")? {
            bullet.ignored.push(ignored_target(label, entry)?);
        }
    }
    if let Some(server) = recorded.get("@server_position")
        && !server.is_null()
    {
        return Err(format!("{label}: a server position is set").into());
    }
    Ok(Some(bullet))
}

/// An entry of a projectile's ignore list: its kind, index and time
/// when the sample records them (the frame scope does), else an entry
/// that matches nothing.
fn ignored_target(label: &str, entry: &Value) -> ReplayResult<pb2_game::atom::IgnoredTarget> {
    let Some(kind) = entry.get(IGNORED_KIND) else {
        return Ok(pb2_game::atom::IgnoredTarget {
            kind: "player",
            index: f64::NAN,
            time: f64::NAN,
        });
    };
    let kind = match kind.as_str() {
        Some("player") => "player",
        Some("bullet") => "bullet",
        Some("gun") => "gun",
        Some("barrel") => "barrel",
        _ => return Err(format!("{label}: ignore kind {kind}").into()),
    };
    Ok(pb2_game::atom::IgnoredTarget {
        kind,
        index: number(field(entry, IGNORED_INDEX)?)?,
        time: number(field(entry, "tim")?)?,
    })
}

/// The kind and index of an ignore entry, `ignore_kind` and
/// `ignore_index`.
const IGNORED_KIND: &str = "@ignore_kind";
/// The index of an ignore entry.
const IGNORED_INDEX: &str = "@ignore_index";

/// A projectile slot after the block: the recorded plain fields read
/// back, the ignore list by its length and the kept-aside properties as
/// recorded, which only a projectile made in the block may change.
fn projectile_json(
    label: &str,
    expected: &Value,
    bullet: &mut Option<pb2_game::atom::Projectile>,
) -> ReplayResult<Value> {
    let Some(bullet) = bullet else {
        return Ok(Value::Null);
    };
    if expected.is_null() {
        return Err(format!("{label}: a projectile the original does not have").into());
    }
    let ignored = bullet.ignored.len();
    let mut produced = produce_slots(expected, projectile_slots(bullet))?;
    let fields = produced.as_object_mut().ok_or("projectile")?;
    for (key, value) in object(expected)? {
        if key == "@ignored" {
            assert_eq!(
                value.as_array().map(Vec::len),
                Some(ignored),
                "{label} ignore list"
            );
            for (entry, target) in value.as_array().into_iter().flatten().zip(&bullet.ignored) {
                if entry.get(IGNORED_KIND).is_some() {
                    assert_eq!(
                        entry.get(IGNORED_KIND),
                        Some(&json!(target.kind)),
                        "{label}"
                    );
                    assert_eq!(
                        entry.get(IGNORED_INDEX),
                        Some(&hex(target.index)),
                        "{label}"
                    );
                    assert_eq!(entry.get("tim"), Some(&hex(target.time)), "{label}");
                }
            }
        }
        if is_projectile_aside(key, value) {
            fields.insert(key.clone(), value.clone());
        }
    }
    Ok(produced)
}

/// Counts of a replayed block of `PlayerLogic`.
#[derive(Debug, Default)]
struct BlockReplay {
    /// Samples replayed.
    count: usize,
    /// Samples after which more projectile slots are in use.
    shots: usize,
    /// Events by kind.
    owed: BTreeMap<String, usize>,
    /// Samples by capture directory.
    scenes: BTreeMap<String, usize>,
    /// Samples not replayed, by reason.
    skipped: BTreeMap<String, usize>,
    /// Samples of `PlayerLogic` whose replay failed, with the first
    /// mismatch or error.
    failures: Vec<String>,
}

/// Locals of `PlayerLogic` that live across its blocks, which the
/// samples record by these names.
#[derive(Debug, Clone, Copy)]
struct BlockLocals {
    /// `water_friction`.
    water_friction: ScriptValue,
    /// `e`, the effects loop variable.
    effect_index: ScriptValue,
    /// `dx`, `dy` and `distance` of the antigravity field. The samples of
    /// every block record these `var` locals of `PlayerLogic` under `dx`
    /// and `dy`, never the global `dx` the line traces write, which the
    /// locals shadow.
    separation: Separation,
    /// `reflect_distance` of the level, which this crate keeps in
    /// [`pb2_game::map_load::level::Level`].
    reflect_distance: f64,
    /// `cx` and `cy`: `PlayerLogic`'s own `var cx, cy` in a sample of
    /// `PlayerLogic` or one of its blocks, which the sampler reads in that
    /// function's scope; `None` in `bullet_logic`, whose `cx` and `cy` are
    /// the globals [`State::cx`] and [`State::cy`].
    center: Option<Center>,
}

/// The antigravity field's distance, a `var` local of `PlayerLogic`
/// the names map leaves unnamed.
const SEPARATION_DISTANCE: &str = "@distance";

/// The block's function: state, world, events, player index,
/// `getTimer()` and the locals of `PlayerLogic` it reads or writes.
type BlockCall = fn(&mut State, &mut World, &mut Events, f64, f64, &mut BlockLocals) -> Option<()>;

/// Plain properties of a barrel by snapshot name.
fn barrel_slots(barrel: &mut pb2_game::atom::Barrel) -> Vec<(&'static str, Slot<'_>)> {
    vec![
        ("hea", Slot::Number(&mut barrel.hea)),
        (
            "position_horizontal",
            Slot::Number(&mut barrel.position_horizontal),
        ),
        (
            "position_vertical",
            Slot::Number(&mut barrel.position_vertical),
        ),
        ("b_left_top", Slot::Number(&mut barrel.b_left_top)),
        ("b_right_bottom", Slot::Number(&mut barrel.b_right_bottom)),
        ("b_left_bottom", Slot::Number(&mut barrel.b_left_bottom)),
        ("b_right1", Slot::Number(&mut barrel.b_right1)),
        ("b_right2", Slot::Number(&mut barrel.b_right2)),
    ]
}

/// Plain properties of a vehicle the contacts of `PlayerLogic` read, by
/// snapshot name.
fn contact_vehicle_slots(vehicle: &mut pb2_game::atom::Vehicle) -> Vec<(&'static str, Slot<'_>)> {
    vec![
        ("typ", Slot::Number(&mut vehicle.typ)),
        ("b_c", Slot::MaybeNumber(&mut vehicle.b_c)),
        ("b_c1", Slot::MaybeNumber(&mut vehicle.b_c1)),
        ("b_c2", Slot::MaybeNumber(&mut vehicle.b_c2)),
        ("b_c3", Slot::MaybeNumber(&mut vehicle.b_c3)),
        ("b_w1", Slot::MaybeNumber(&mut vehicle.b_w1)),
        ("b_w2", Slot::MaybeNumber(&mut vehicle.b_w2)),
        ("b_w1b", Slot::MaybeNumber(&mut vehicle.b_w1b)),
        ("b_w2b", Slot::MaybeNumber(&mut vehicle.b_w2b)),
        ("b_p1", Slot::MaybeNumber(&mut vehicle.b_p1)),
        ("b_p2", Slot::MaybeNumber(&mut vehicle.b_p2)),
        ("b_p3", Slot::MaybeNumber(&mut vehicle.b_p3)),
        ("hea", Slot::Number(&mut vehicle.hea)),
        ("dead", Slot::Flag(&mut vehicle.dead)),
        ("io", Slot::Flag(&mut vehicle.io)),
        ("ecosystem", Slot::Flag(&mut vehicle.ecosystem)),
        ("master", Slot::Number(&mut vehicle.master)),
    ]
}

/// Load the recorded properties `slots` names; the others are the
/// object's clip and driver, which [`produce_known`] requires unchanged.
fn load_known(
    label: &str,
    recorded: &Value,
    slots: Vec<(&'static str, Slot<'_>)>,
) -> ReplayResult<()> {
    let mut plain = object(recorded)?.clone();
    plain.retain(|key, _| slots.iter().any(|(name, _)| name == key));
    load_slots(label, &Value::Object(plain), slots)
}

/// The recorded properties after the block: those `slots` names read
/// back, and the others as they were before, which must not change.
fn produce_known(
    label: &str,
    before: &Value,
    after: &Value,
    slots: Vec<(&'static str, Slot<'_>)>,
) -> ReplayResult<Value> {
    let names: Vec<&str> = slots.iter().map(|(name, _)| *name).collect();
    let mut produced = produce_slots(after, slots)?;
    let fields = produced.as_object_mut().ok_or("object")?;
    for (key, value) in object(after)? {
        if !names.contains(&key.as_str()) && !DISPLAY_EVENT_KEYS.contains(&key.as_str()) {
            assert_eq!(before.get(key), Some(value), "{label} {key} changed");
            fields.insert(key.clone(), value.clone());
        }
    }
    Ok(produced)
}

/// Each recorded object of a list after the block, by [`produce_known`].
fn produce_list<Item>(
    label: &str,
    before: &Value,
    after: &Value,
    items: &mut [Item],
    slots: fn(&mut Item) -> Vec<(&'static str, Slot<'_>)>,
) -> ReplayResult<Value> {
    let wanted = after.as_array().ok_or("list")?;
    assert_eq!(wanted.len(), items.len(), "{label} list length");
    Ok(Value::Array(
        wanted
            .iter()
            .zip(before.as_array().ok_or("list")?)
            .zip(items.iter_mut())
            .map(|((after, recorded), item)| produce_known(label, recorded, after, slots(item)))
            .collect::<ReplayResult<_>>()?,
    ))
}

fn door_json(door: &pb2_game::spatial::Door) -> Value {
    json!({
        "position_horizontal": hex(door.position_horizontal),
        "position_vertical": hex(door.position_vertical),
        "w": hex(door.width),
        "h": hex(door.height),
        "tox": hex(door.tox),
        "toy": hex(door.toy),
    })
}

fn load_door(recorded: &Value) -> ReplayResult<pb2_game::spatial::Door> {
    let mut door = pb2_game::spatial::Door::default();
    for (key, target) in [
        ("position_horizontal", &mut door.position_horizontal),
        ("position_vertical", &mut door.position_vertical),
        ("w", &mut door.width),
        ("h", &mut door.height),
        ("tox", &mut door.tox),
        ("toy", &mut door.toy),
    ] {
        if let Some(value) = recorded.get(key) {
            *target = number(value)?;
        }
    }
    Ok(door)
}

fn box_index(value: &Value) -> ReplayResult<usize> {
    index(number(value)?)
}

/// The fire block with every callee, for each character of the
/// authored scenes in each sampled tick: guns of each class fired by
/// the local player, the defibrillator on an enemy, the psi blade's
/// swings and the idle trigger. Its draws are the tick's draws at the
/// block's sites and in its callees, in sample order.
#[test]
fn replay_update_fire() -> ReplayResult<()> {
    let replayed = replay_world_block("update_fire", |state, world, events, index, now, _| {
        pb2_game::fire::update_fire(
            state,
            world,
            &mut pb2_game::map_load::level::Level::default(),
            events,
            &|| now,
            index,
        )
    })?;
    assert!(
        replayed.count > 0 || evidence::skipped(),
        "no fire block snapshots"
    );
    assert!(
        replayed.shots > 0 || evidence::skipped(),
        "no snapshot fires"
    );
    eprintln!(
        "replay_update_fire: {} samples, {} shots, events {:?}",
        replayed.count, replayed.shots, replayed.owed
    );
    Ok(())
}

/// The map's bounds and pushers, for each character of the authored
/// scenes in each sampled tick, the pool's pusher among them. Its
/// draws are the pushers' and the pain lines of the hurt they call.
#[test]
fn replay_update_surroundings() -> ReplayResult<()> {
    let replayed = replay_world_block(
        "update_surroundings",
        |state, world, events, index, now, locals| {
            let center = locals.center.as_mut()?;
            pb2_game::surroundings::update_surroundings(
                state,
                world,
                events,
                index,
                &|| now,
                center,
            )
        },
    )?;
    assert!(
        replayed.count > 0 || evidence::skipped(),
        "no surroundings snapshots"
    );
    eprintln!(
        "replay_update_surroundings: {} samples, events {:?}",
        replayed.count, replayed.owed
    );
    Ok(())
}

/// The step and the contacts, for each living character of the finished
/// scenes in each sampled tick: the world boxes' `Collision` and the
/// vehicle loop with the walk scene's four vehicles of kind 6, which
/// none of the contacts touches. Its draws are `Collision`'s and those
/// of the hurt it calls.
#[test]
fn replay_update_motion() -> ReplayResult<()> {
    let replayed = replay_world_block("update_motion", |state, world, events, _, now, locals| {
        let center = locals.center.as_mut()?;
        pb2_game::motion::update_motion(state, world, events, &|| now, center)
    })?;
    assert!(
        replayed.count > 0 || evidence::skipped(),
        "no motion snapshots"
    );
    eprintln!(
        "replay_update_motion: {} samples from {:?}, events {:?}",
        replayed.count, replayed.scenes, replayed.owed
    );
    Ok(())
}

/// Water, facing and aim, for each living character of the finished
/// scenes in each sampled tick, with the local `water_friction` it sets.
/// Its draws are the water damage's and those of the hurt it calls.
#[test]
fn replay_update_water_and_aim() -> ReplayResult<()> {
    let replayed = replay_world_block(
        "update_water_and_aim",
        |state, world, events, index, now, locals| {
            pb2_game::water::update_water_and_aim(
                state,
                world,
                events,
                index,
                &|| now,
                &mut locals.water_friction,
            )
        },
    )?;
    assert!(
        replayed.count > 0 || evidence::skipped(),
        "no water snapshots"
    );
    eprintln!(
        "replay_update_water_and_aim: {} samples from {:?}, events {:?}",
        replayed.count, replayed.scenes, replayed.owed
    );
    Ok(())
}

/// Standing, for each living character of the finished scenes in each
/// sampled tick: the crouch, the sway, the body and head poses, the legs
/// on foot, in the air, jumping and walking with the step sounds' draws.
/// Every sample is stable and alone in its map, so the push, the fall
/// from the toe, the loss at speed and the fallen branch are pinned by
/// hand in `player_standing.rs`.
#[test]
fn replay_update_standing() -> ReplayResult<()> {
    let replayed = replay_world_block(
        "update_standing",
        |state, world, events, index, _, locals| {
            let center = locals.center.as_mut()?;
            pb2_game::standing::update_standing(state, world, events, index, center)
        },
    )?;
    assert!(
        replayed.count > 0 || evidence::skipped(),
        "no standing snapshots"
    );
    eprintln!(
        "replay_update_standing: {} samples from {:?}, events {:?}",
        replayed.count, replayed.scenes, replayed.owed
    );
    Ok(())
}

/// Health effects, for each living character of the finished scenes in
/// each sampled tick, with the effects loop's `e` and the local
/// `water_friction`: the health bar's frame, the limbs' health of the
/// local player and the wake-up of its atoms. No sample has an effect or
/// is dying, so `player_health_effects.rs` pins those by hand.
#[test]
fn replay_update_health_effects() -> ReplayResult<()> {
    let replayed = replay_world_block(
        "update_health_effects",
        |state, world, events, index, now, locals| {
            pb2_game::health_effects::update_health_effects(
                state,
                world,
                events,
                index,
                &|| now,
                locals.water_friction,
                &mut locals.effect_index,
            )
        },
    )?;
    assert!(
        replayed.count > 0 || evidence::skipped(),
        "no health effects snapshots"
    );
    eprintln!(
        "replay_update_health_effects: {} samples from {:?}, events {:?}",
        replayed.count, replayed.scenes, replayed.owed
    );
    Ok(())
}

/// Limb poses, for each living character of the finished scenes in each
/// sampled tick: the arms' strength `xx`, the psi blade's swing (`u`,
/// `v`), idle arms and the head of an unstable character. No sample pulls
/// with the kinetic key, holds a gun, is dying or swims, so
/// `player_limb_poses.rs` pins those by hand.
#[test]
fn replay_update_limb_poses() -> ReplayResult<()> {
    let replayed = replay_world_block(
        "update_limb_poses",
        |state, world, events, index, now, locals| {
            let center = locals.center.as_mut()?;
            pb2_game::limb_pose::update_limb_poses(
                state,
                world,
                events,
                index,
                locals.water_friction,
                center,
                &|| now,
            )
        },
    )?;
    assert!(
        replayed.count > 0 || evidence::skipped(),
        "no limb pose snapshots"
    );
    eprintln!(
        "replay_update_limb_poses: {} samples from {:?}, events {:?}",
        replayed.count, replayed.scenes, replayed.owed
    );
    Ok(())
}

/// Stability, for each living character of the finished scenes in each
/// sampled tick: the local player's fall key copied to `key_fall`, the
/// throw down with its roll, the boost of a standing character, a
/// fallen one getting up with its traces, and the clamps.
#[test]
fn replay_update_stability() -> ReplayResult<()> {
    let replayed = replay_world_block("update_stability", |state, world, _, index, _, _| {
        pb2_game::stability::update_stability(state, world, index)
    })?;
    assert!(
        replayed.count > 0 || evidence::skipped(),
        "no stability snapshots"
    );
    eprintln!(
        "replay_update_stability: {} samples from {:?}, events {:?}",
        replayed.count, replayed.scenes, replayed.owed
    );
    Ok(())
}

/// The end of the visible branch, for each character of the finished
/// scenes in each sampled tick, alive or dead: the wake-up of a hidden
/// one, the redraw, the health bar and skin events, the visibility, the
/// ghost and model 5 tests, the antigravity and the corpse tests. No
/// sample is a ghost, model 5, has antigravity or is a dead bot, so
/// `player_appearance.rs` pins those by hand. The samples record neither
/// `xx` nor the samples' times the redraw writes.
#[test]
fn replay_update_appearance() -> ReplayResult<()> {
    let replayed = replay_world_block(
        "update_appearance",
        |state, world, events, index, now, locals| {
            pb2_game::appearance::update_appearance(
                state,
                world,
                events,
                index,
                now,
                &mut locals.separation,
            )
        },
    )?;
    assert!(
        replayed.count > 0 || evidence::skipped(),
        "no appearance snapshots"
    );
    eprintln!(
        "replay_update_appearance: {} samples from {:?}, events {:?}",
        replayed.count, replayed.scenes, replayed.owed
    );
    Ok(())
}

/// The whole of `PlayerLogic` for each sampled tick of every player
/// capture, `target/scenes-blocks` included: every recorded global and
/// property, the argument (the frame's time stamp) and the clock are
/// loaded, with the tick's draws between the code before and after it in
/// the game loop (`player-draws.ts`) and the world its callees read and
/// its samples do not record (`replay-values.ts`): the globals and object
/// properties the tick's first block samples record at entry, else the
/// value a finished `target/scenes-blocks` capture of the same map holds
/// throughout (the box grid, settings). Every recorded global and
/// property is compared by bits. Samples without a clock, with draws the
/// trace does not attribute, without a world, or running a trigger are
/// counted, never replayed; a failing sample is listed and fails the
/// test.
#[test]
fn replay_player_logic() -> ReplayResult<()> {
    let replayed = replay_world("player_logic", WorldCall::PlayerLogic)?;
    for failure in &replayed.failures {
        eprintln!("replay_player_logic failed {failure}");
    }
    eprintln!(
        "replay_player_logic: {} passed from {:?}, {} failed, skipped {:?}, events {:?}",
        replayed.count,
        replayed.scenes,
        replayed.failures.len(),
        replayed.skipped,
        replayed.owed
    );
    assert!(replayed.failures.is_empty(), "PlayerLogic samples failed");
    assert!(
        replayed.count > 0 || evidence::skipped(),
        "no PlayerLogic snapshots"
    );
    Ok(())
}

/// `bullet_logic` in the frame scenes of `target/scenes-frame-bullet` and
/// the bullet maps of `target/scenes-frame-bullet-maps`: every recorded
/// global, with the globals of its callees, is loaded, the call runs with
/// the draws it took and every global is compared after it.
#[test]
fn replay_bullet_logic() -> ReplayResult<()> {
    let replayed = replay_world("bullet_logic", WorldCall::BulletLogic)?;
    for failure in &replayed.failures {
        eprintln!("replay_bullet_logic failed {failure}");
    }
    eprintln!(
        "replay_bullet_logic: {} passed from {:?}, {} failed, events {:?}",
        replayed.count,
        replayed.scenes,
        replayed.failures.len(),
        replayed.owed
    );
    assert!(replayed.failures.is_empty(), "bullet_logic samples failed");
    assert!(
        replayed.count > 0 || evidence::skipped(),
        "no bullet_logic samples"
    );
    Ok(())
}

/// What [`replay_world`] runs on each sample.
#[derive(Debug, Clone, Copy)]
enum WorldCall {
    /// A block of `PlayerLogic` for the character its sample names.
    Block(BlockCall),
    /// The whole of `PlayerLogic` with its argument, the frame's
    /// time stamp, for every character in slot order.
    PlayerLogic,
    /// `bullet_logic` with its argument, the frame's time stamp, sampled
    /// in the frame scope with the draws its call takes
    /// (`replay-values.ts`).
    BulletLogic,
}

/// Replay a block of `PlayerLogic` whose samples record its callees'
/// globals: every recorded global is loaded by name, the block runs, and
/// every global is compared after it.
fn replay_world_block(root: &str, call: BlockCall) -> ReplayResult<BlockReplay> {
    replay_world(root, WorldCall::Block(call))
}

/// Number globals `PlayerLogic` names that no replayed block names, by
/// snapshot name.
fn player_logic_numbers(state: &mut State) -> Vec<(&'static str, &mut f64)> {
    vec![
        ("render_min_x", &mut state.render_min_x),
        ("render_max_x", &mut state.render_max_x),
        ("render_min_y", &mut state.render_min_y),
        ("render_max_y", &mut state.render_max_y),
        ("regionstotal", &mut state.regionstotal),
        ("v2", &mut state.v2),
    ]
}

/// The fire button's global `is_fire_held` ([`State::is_fire_held`]),
/// which the names map leaves unnamed.
const FIRE_HELD: &str = "@is_fire_held";

/// Boolean globals `PlayerLogic` names that no replayed block names, by
/// snapshot name.
fn player_logic_flags(state: &mut State) -> Vec<(&'static str, &mut bool)> {
    vec![
        ("arcade_game_mode", &mut state.arcade_game_mode),
        ("key_pick", &mut state.key_pick),
        ("key_grab", &mut state.key_grab),
        (FIRE_HELD, &mut state.is_fire_held),
    ]
}

/// Number globals only `bullet_logic` and its callees name, by snapshot
/// name.
fn bullet_logic_numbers(state: &mut State) -> Vec<(&'static str, &mut f64)> {
    vec![
        ("HIT_SOUNDS", &mut state.hit_sound.hit_sounds),
        ("hit_frame_damage", &mut state.hit_sound.hit_frame_damage),
        ("a_int", &mut state.a_int),
        ("fun_damage_made", &mut state.fun_damage_made),
        ("fun_damage_taken", &mut state.fun_damage_taken),
        ("@fun_nice_bullets", &mut state.fun_nice_bullets),
        ("@fun_headshots_made", &mut state.fun_headshots_made),
        ("i6", &mut state.i6),
        ("i7", &mut state.i7),
        ("is2", &mut state.is2),
        ("n2", &mut state.n2),
        ("lampstotal", &mut state.lampstotal),
        ("nextsh_i2", &mut state.bullet_logic.nextsh_i2),
        ("owner_base_barrels", &mut state.owner_base_barrels),
        ("shakeammout", &mut state.shakeammout),
        ("shnades_next", &mut state.bullet_logic.shnades_next),
        ("shnades_total", &mut state.shnades_total),
        (
            "trigger_projectile_power",
            &mut state.trigger_projectile_power,
        ),
        ("x3", &mut state.vehicle_kinds.x3),
        ("y3", &mut state.vehicle_kinds.y3),
        ("flakes_total", &mut state.flakes_total),
        (
            "weapon_penetration_factor",
            &mut state.weapon_penetration_factor,
        ),
    ]
}

/// Boolean globals only `bullet_logic` and its callees name, by snapshot
/// name.
fn bullet_logic_flags(state: &mut State) -> Vec<(&'static str, &mut bool)> {
    vec![
        ("allow", &mut state.allow),
        ("allow_light_break", &mut state.allow_light_break),
        ("expl_hurt_full", &mut state.expl_hurt_full),
        ("naive_hit_confirmation", &mut state.naive_hit_confirmation),
    ]
}

/// Number lists by snapshot name, searched in this order.
type NumberList = for<'state> fn(&'state mut State) -> Vec<(&'static str, &'state mut f64)>;

/// Boolean lists by snapshot name, searched in this order.
type FlagList = for<'state> fn(&'state mut State) -> Vec<(&'static str, &'state mut bool)>;

/// The number global `key` of the blocks or of `PlayerLogic`.
fn number_slot<'state>(state: &'state mut State, key: &str) -> Option<&'state mut f64> {
    let lists: [NumberList; 5] = [
        fire_numbers,
        death_numbers,
        bot_numbers,
        player_logic_numbers,
        bullet_logic_numbers,
    ];
    let found = lists
        .into_iter()
        .find(|list| list(state).iter().any(|(name, _)| *name == key))?;
    found(state)
        .into_iter()
        .find(|(name, _)| *name == key)
        .map(|(_, slot)| slot)
}

/// The boolean global `key` of the blocks or of `PlayerLogic`.
fn flag_slot<'state>(state: &'state mut State, key: &str) -> Option<&'state mut bool> {
    let lists: [FlagList; 5] = [
        fire_flags,
        death_flags,
        bot_flags,
        player_logic_flags,
        bullet_logic_flags,
    ];
    let found = lists
        .into_iter()
        .find(|list| list(state).iter().any(|(name, _)| *name == key))?;
    found(state)
        .into_iter()
        .find(|(name, _)| *name == key)
        .map(|(_, slot)| slot)
}

/// Kill causes and hit classes `PlayerLogic` names, `var` and
/// assigned nowhere else: each recorded value must be the declared
/// one, which this crate keeps as a constant.
const PLAYER_LOGIC_CONSTANTS: [(&str, f64); 8] = [
    ("@bullet", 0.0),
    ("@rocket", 1.0),
    ("@rail", 2.0),
    ("@launched_grenade", 4.0),
    ("@hand_grenade", 6.0),
    ("@swords", -11.0),
    ("@no_gun", -16.0),
    ("@fell", -17.0),
];

/// Whether a sample's key is an identifier of the original: one the names
/// table renamed (`@` and its name, `tests/names/mod.rs`), or one it does
/// not know (`$` and the identifier).
fn is_original(key: &str) -> bool {
    key.starts_with('@') || key.starts_with('$')
}

/// Whether `key` is a sound source of the original, which declares one
/// per line as `var name:resource=new resource();` (or
/// `var name=new resource();`) and makes it with `DefineSoundSource`.
/// `PlayerLogic` and its callees only pass them to `play_sound` and
/// `play_sound`; this crate plays them through [`Event::PlaySound`].
/// Display only: a replay requires them unchanged.
fn is_sound_source(key: &str) -> bool {
    static SOURCES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    SOURCES
        .get_or_init(|| {
            let text = scripts::script_path("sounds")
                .and_then(|path| std::fs::read_to_string(path).map_err(|error| error.to_string()))
                .unwrap_or_default();
            text.lines()
                .filter_map(|line| line.strip_prefix("var "))
                .filter_map(|declared| declared.split([':', '=']).next())
                .filter_map(|declared| names::key_of(declared).ok())
                .collect()
        })
        .iter()
        .any(|source| source == key)
}

/// The names of a character's sight atoms, assigned only where declared;
/// this crate reads those atoms by field, so a replay requires the list
/// unchanged.
const SIGHT_ATOMS: &str = "sight_atoms";

/// Globals of callees that the world of a `PlayerLogic` sample holds and
/// no translated function reads, so they are not loaded: the projectile
/// network id counter `projectile_sync_counter` (read only by network
/// messages), `hurt_nopain`'s switch `limb_breaking_allowed`, its
/// constants `legs_task` and `arms_task` and its scratch midpoints, the
/// badge tables of `inc_badge`, the debug switch `debug_checks` (line 8),
/// and `effect`'s slot limit `maxef` and kind table `character_text` —
/// `hurt_nopain`, `inc_badge` and `effect` are emitted as events — and
/// the interpolation samples, which only the redraw reads, to stamp the
/// newest sample with the draw time and to set `xx`, neither of which
/// `PlayerLogic`'s samples record.
const WORLD_UNREAD: [&str; 15] = [
    "@projectile_sync_counter#2",
    "@limb_breaking_allowed",
    "@legs_task",
    "@arms_task",
    "@hurt_x4",
    "@hurt_y4",
    "@hurt_xx2",
    "@hurt_yy2",
    "@badge_custom_map",
    "@badge_multiplayer",
    "@badge_title",
    "@debug_checks",
    "@maxef",
    "@character_text",
    "atom_interpolation_samples",
];

/// Why a sample of `PlayerLogic` is not replayed, or `None`: no clock
/// (`Date.now()` is read by the death, fire and surroundings blocks and
/// the samples of `target/player-values` predate the sampler's clock),
/// draws whose caller the trace does not decide (`player-draws.ts`), or
/// no capture of its map records the callees' world.
fn player_logic_skip(sample: &Value) -> ReplayResult<Option<&'static str>> {
    if !flag(field(sample, "complete")?)? {
        return Ok(Some("incomplete"));
    }
    if field(sample, "clock")?.is_null() {
        return Ok(Some("no clock"));
    }
    if flag(field(sample, "ambiguous")?)? {
        return Ok(Some("ambiguous draws"));
    }
    if field(sample, "world")?.is_null() {
        return Ok(Some("no world"));
    }
    Ok(None)
}

/// Load one global of a sample by name; `false` when this file loads no
/// global of that name.
fn load_global(
    key: &str,
    value: &Value,
    state: &mut State,
    world: &mut World,
    locals: &mut BlockLocals,
    unset_flags: &mut Vec<String>,
) -> ReplayResult<bool> {
    match (key, locals.center.as_mut()) {
        ("cx", Some(center)) => {
            center.horizontal = script_value(value)?;
            return Ok(true);
        }
        ("cy", Some(center)) => {
            center.vertical = script_value(value)?;
            return Ok(true);
        }
        ("cx", None) => {
            state.cx = number(value)?;
            return Ok(true);
        }
        ("cy", None) => {
            state.cy = number(value)?;
            return Ok(true);
        }
        _ => {}
    }
    match key {
        "dx" => locals.separation.horizontal = script_value(value)?,
        "dy" => locals.separation.vertical = script_value(value)?,
        SEPARATION_DISTANCE => locals.separation.distance = script_value(value)?,
        "chtotal" => world.chains.chtotal = number(value)?,
        "effcolor" => {
            if !is_undefined(value) {
                state.effcolor = Some(number(value)?);
            }
        }
        "atom_first_position_corrections" => {
            world.atom_first_position_corrections = list(value, |entry| {
                Ok(pb2_game::atom_life::PositionCorrection {
                    atom: number(field(entry, "a")?)?,
                    position_horizontal: number(field(entry, "position_horizontal")?)?,
                    position_vertical: number(field(entry, "position_vertical")?)?,
                })
            })?;
        }
        "near_box_bsp" => {
            state.spatial.near_box_bsp =
                list(value, |column| list(column, |row| list(row, box_index)))?;
        }
        "near_box_bsp_empty" => state.spatial.near_box_bsp_empty = list(value, box_index)?,
        "tracep" => state.tracep = box_index(value)?,
        "doors" => state.doors = list(value, load_door)?,
        "water_friction" => locals.water_friction = script_value(value)?,
        "e" => locals.effect_index = script_value(value)?,
        "reflect_distance" => locals.reflect_distance = number(value)?,
        "pb2_bullet" => load_pb2_bullet(value, state)?,
        "flarestotal" => world.flares.flarestotal = number(value)?,
        "shnades" => state.shnades = list(value, load_shnade)?,
        "atom_pos_buffer" => world.atom_pos_buffer = list(value, load_atom_position)?,
        HIT_MARKER => {
            state.whitness_alpha = number(field(value, "alpha")?)?;
            if let Some(shown) = value.get("visible") {
                state.whitness_visible = flag(shown)?;
            }
        }
        "mcc" | "flare" | "flakes" | "hit_frags" | "possible_bullet_data" => {
            let is_empty = is_undefined(value) || value.as_array().is_some_and(Vec::is_empty);
            if !is_empty {
                return Err(format!("{key} is not loaded").into());
            }
        }
        _ => return load_listed_global(key, value, state, world, unset_flags),
    }
    Ok(true)
}

/// The property `hit_fraction` of `pb2_bullet`, which this crate keeps
/// as [`pb2_game::bullet_logic::globals::BulletGlobals`]'s
/// `hit_fraction`.
const HIT_FRACTION: &str = "@hit_fraction";

/// The recorded properties of `pb2_bullet` by snapshot name.
fn pb2_bullet_properties(
    sweep: &mut pb2_game::bullet_logic::globals::Pb2Bullet,
) -> [(&'static str, &mut Option<f64>); 8] {
    [
        ("@start_horizontal", &mut sweep.start_horizontal),
        ("@start_vertical", &mut sweep.start_vertical),
        ("@step_horizontal", &mut sweep.step_horizontal),
        ("@step_vertical", &mut sweep.step_vertical),
        ("csolver_maxx", &mut sweep.right_edge),
        ("csolver_minx", &mut sweep.left_edge),
        ("csolver_maxy", &mut sweep.bottom_edge),
        ("csolver_miny", &mut sweep.top_edge),
    ]
}

/// Load `pb2_bullet`: `hit_fraction` and the properties its sweep
/// wrote.
fn load_pb2_bullet(value: &Value, state: &mut State) -> ReplayResult<()> {
    state.bullet_logic.hit_fraction = number(field(value, HIT_FRACTION)?)?;
    for (name, target) in pb2_bullet_properties(&mut state.bullet_logic.pb2_bullet) {
        *target = value.get(name).map(number).transpose()?;
    }
    Ok(())
}

/// `pb2_bullet` after the call: the recorded object with
/// `hit_fraction` and the sweep's properties read back.
fn pb2_bullet_json(before: &Value, state: &State) -> ReplayResult<Value> {
    let mut produced = with_number(before, HIT_FRACTION, state.bullet_logic.hit_fraction)?;
    let fields = produced.as_object_mut().ok_or("pb2_bullet")?;
    let mut sweep = state.bullet_logic.pb2_bullet;
    for (name, value) in pb2_bullet_properties(&mut sweep) {
        if let Some(found) = *value {
            fields.insert(name.to_owned(), hex(found));
        }
    }
    Ok(produced)
}

/// The hit marker clip `hit_marker`, whose `alpha` and `visible` this
/// crate keeps as `whitness_alpha` and `whitness_visible`.
const HIT_MARKER: &str = "@whitness";

/// The index of the grenade that made a shield, `parentish`.
const SHIELD_PARENT: &str = "@parentish";

/// A recorded shield of `shnades`.
fn load_shnade(recorded: &Value) -> ReplayResult<pb2_game::contact::Shnade> {
    Ok(pb2_game::contact::Shnade {
        io: flag(field(recorded, "io")?)?,
        position_horizontal: number(field(recorded, "position_horizontal")?)?,
        position_vertical: number(field(recorded, "position_vertical")?)?,
        radius: number(field(recorded, "radius")?)?,
        parentish: number(field(recorded, SHIELD_PARENT)?)?,
    })
}

/// A shield after the call, with the recorded keys.
fn shnade_json(shield: &pb2_game::contact::Shnade) -> Value {
    json!({
        "io": shield.io,
        "position_horizontal": hex(shield.position_horizontal),
        "position_vertical": hex(shield.position_vertical),
        "radius": hex(shield.radius),
        SHIELD_PARENT: hex(shield.parentish),
    })
}

/// A recorded element of `atom_pos_buffer`, or `undefined`.
fn load_atom_position(recorded: &Value) -> ReplayResult<Option<pb2_game::atom::AtomPosition>> {
    if is_undefined(recorded) {
        return Ok(None);
    }
    Ok(Some(pb2_game::atom::AtomPosition {
        position_horizontal: number(field(recorded, "position_horizontal")?)?,
        position_vertical: number(field(recorded, "position_vertical")?)?,
        lx: number(field(recorded, "lx")?)?,
        ly: number(field(recorded, "ly")?)?,
        time: number(field(recorded, "tim")?)?,
    }))
}

/// An element of `atom_pos_buffer` after the call.
fn atom_position_json(entry: Option<&pb2_game::atom::AtomPosition>) -> Value {
    entry.map_or_else(
        || json!(["undefined"]),
        |found| {
            json!({
                "lx": hex(found.lx),
                "ly": hex(found.ly),
                "tim": hex(found.time),
                "position_horizontal": hex(found.position_horizontal),
                "position_vertical": hex(found.position_vertical),
            })
        },
    )
}

/// Load a global of the number, boolean and array lists by name; `false`
/// when none of them holds it. An `undefined` boolean is left as it is
/// and listed in `unset_flags`.
fn load_listed_global(
    key: &str,
    value: &Value,
    state: &mut State,
    world: &mut World,
    unset_flags: &mut Vec<String>,
) -> ReplayResult<bool> {
    if let Some(target) = number_slot(state, key) {
        *target = number_or_undefined(value)?;
        return Ok(true);
    }
    if let Some(target) = flag_slot(state, key) {
        if is_undefined(value) {
            unset_flags.push(key.to_owned());
        } else {
            *target = flag(value)?;
        }
        return Ok(true);
    }
    if let Some((_, target)) = fire_arrays(state, world)
        .into_iter()
        .find(|(name, _)| *name == key)
    {
        *target = list(value, number)?;
        return Ok(true);
    }
    if let Some((_, target)) = fire_values(world)
        .into_iter()
        .find(|(name, _)| *name == key)
    {
        *target = list(value, script_value)?;
        return Ok(true);
    }
    if let Some((_, target)) = fire_bools(world).into_iter().find(|(name, _)| *name == key) {
        *target = list(value, flag)?;
        return Ok(true);
    }
    Ok(false)
}

/// Load a global only `PlayerLogic`'s samples record; `false` when it is
/// none of those.
fn load_player_logic_global(
    label: &str,
    key: &str,
    value: &Value,
    state: &mut State,
) -> ReplayResult<bool> {
    if let Some((_, declared)) = PLAYER_LOGIC_CONSTANTS.iter().find(|(name, _)| *name == key) {
        assert_eq!(
            number(value)?.to_bits(),
            declared.to_bits(),
            "{label} constant {key}"
        );
        return Ok(true);
    }
    match key {
        "regions" | "triggers" | "timers" => {
            if !value.as_array().is_some_and(Vec::is_empty) {
                return Err(format!("{label}: {key} are not loaded").into());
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
        _ if is_sound_source(key) || DISPLAY_GLOBALS.contains(&key) || key == SIGHT_ATOMS => {}
        _ => return Ok(false),
    }
    Ok(true)
}

/// The slot in `mens` of the recorded `mc` before `PlayerLogic`: the
/// element it equals, or `None` for another object (the game loop leaves
/// a gun of its gun loop in `mc`). `PlayerLogic` reads `mc` only after
/// it assigns `mc=mens[i]` to a visible player.
fn recorded_character_slot(recorded: &Value, mens: Option<&Value>) -> Option<usize> {
    mens.and_then(Value::as_array)
        .and_then(|mens| mens.iter().position(|other| other == recorded))
}

/// The recorded globals with the properties of their guns, characters,
/// projectiles, barrels and vehicles that only `PlayerLogic`'s callees
/// name, from the tick's world (`replay-values.ts`), added to each
/// element; a property the sample records keeps its recorded value.
fn with_world_objects(input: &Value, objects: &Value) -> ReplayResult<Value> {
    let mut merged = object(input)?.clone();
    for (key, extras) in object(objects)? {
        let Some(elements) = merged.get_mut(key).and_then(Value::as_array_mut) else {
            continue;
        };
        for (element, extra) in elements
            .iter_mut()
            .zip(extras.as_array().ok_or("world objects")?)
        {
            let Some(fields) = element.as_object_mut() else {
                continue;
            };
            for (property, value) in object(extra)? {
                fields
                    .entry(property.clone())
                    .or_insert_with(|| value.clone());
            }
        }
    }
    Ok(Value::Object(merged))
}

/// A character before `PlayerLogic` with its arm clips as after it: the
/// redraw and `changed_gun` place, turn and scale them, and no
/// simulation code reads them but the psi blade's `visible`, which
/// [`character_json`] still compares from [`Player`].
fn with_arm_clips_after(before: &Value, after: &Value) -> ReplayResult<Value> {
    let mut shown = object(before)?.clone();
    for key in ["arm1", "arm2"] {
        if let Some(arm) = after.get(key) {
            shown.insert(key.to_owned(), arm.clone());
        }
    }
    Ok(Value::Object(shown))
}

/// Replay the samples of `line`: every recorded global is loaded by name,
/// with the world of a `PlayerLogic` sample, the call runs, and every
/// recorded global is compared after it. A `PlayerLogic` sample that
/// [`player_logic_skip`] names, or that runs a trigger, is counted in
/// [`BlockReplay::skipped`].
fn replay_world(root: &str, call: WorldCall) -> ReplayResult<BlockReplay> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut replay = BlockReplay::default();
    let mut stream = samples(root)?;
    for sample in &mut stream {
        let sample = sample?;
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        let is_whole = !matches!(call, WorldCall::Block(_));
        if matches!(call, WorldCall::PlayerLogic)
            && let Some(reason) = player_logic_skip(&sample)?
        {
            *replay.skipped.entry(reason.to_owned()).or_default() += 1;
            continue;
        }
        let sample = match call {
            WorldCall::BulletLogic => with_visible_named(&sample),
            WorldCall::Block(_) | WorldCall::PlayerLogic => sample,
        };
        let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            replay_world_sample(&sample, &label, call, &mut queues, &mut replay)
        }));
        let failure = match attempt {
            Ok(Ok(SampleOutcome::Replayed)) => {
                replay.count += 1;
                continue;
            }
            Ok(Ok(SampleOutcome::Trigger)) => {
                *replay.skipped.entry("trigger".to_owned()).or_default() += 1;
                continue;
            }
            Ok(Err(error)) if is_whole => error.to_string(),
            Ok(Err(error)) => return Err(error),
            Err(payload) if is_whole => panic_text(payload.as_ref()),
            Err(payload) => std::panic::resume_unwind(payload),
        };
        let key = (
            field(&sample, "directory")?
                .as_str()
                .ok_or("directory")?
                .to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("tick")?,
        );
        queues.remove(&key);
        replay.failures.push(format!("{label}: {failure}"));
    }
    stream.finish()?;
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    Ok(replay)
}

/// A frame-scope sample with each clip's `_visible`, the data field
/// behind the `visible` getter that the frame scope records instead of
/// the inherited getter, named `visible` as the player scope records
/// it.
fn with_visible_named(value: &Value) -> Value {
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, inner)| {
                    let name = if key == "_visible" {
                        "visible".to_owned()
                    } else {
                        key.clone()
                    };
                    (name, with_visible_named(inner))
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(with_visible_named).collect()),
        other => other.clone(),
    }
}

/// Globals the samples of `bullet_logic` record that it reads and never
/// writes, compared unchanged: the page's global object, whose overlay
/// and timers its callees name, and the hit delay
/// `maximum_hit_delay_time`, a constant of this crate, and the display
/// layer `graphics_3d`, whose children only the display counts.
const BULLET_LOGIC_UNCHANGED: [&str; 3] = ["globalThis", "maximum_hit_delay_time", "graphics_3d"];

/// `weapon_penetration_factor` as each level starts; only a trigger action
/// changes it, and the authored maps have none. The wall-hit closure reads
/// it, which the samples of `target/scenes-frame-bullet/*/fire` predate;
/// later samples record it.
const LEVEL_PENETRATION_FACTOR: f64 = 1.0;

/// `maxef`, the number of effect slots, by its snapshot name.
const EFFECT_SLOTS: &str = "@maxef";

/// The class of an effect clip by its kind.
fn effect_class(kind: f64) -> ReplayResult<pb2_game::effect::EffectClass> {
    let classes = [
        pb2_game::effect::EffectClass::Blood,
        pb2_game::effect::EffectClass::Spark,
        pb2_game::effect::EffectClass::Bubble,
        pb2_game::effect::EffectClass::Splash,
        pb2_game::effect::EffectClass::FireExplosion,
        pb2_game::effect::EffectClass::Rail,
        pb2_game::effect::EffectClass::RailTarget,
        pb2_game::effect::EffectClass::FireSpark,
        pb2_game::effect::EffectClass::Metal,
        pb2_game::effect::EffectClass::Metal,
        pb2_game::effect::EffectClass::BloodSprite,
        pb2_game::effect::EffectClass::BfgExplosion,
        pb2_game::effect::EffectClass::BfgExplosion,
        pb2_game::effect::EffectClass::Cinetic,
        pb2_game::effect::EffectClass::Teleport,
        pb2_game::effect::EffectClass::UnderwaterExplosion,
        pb2_game::effect::EffectClass::PlasmaExplosion,
        pb2_game::effect::EffectClass::Rail2,
        pb2_game::effect::EffectClass::PlasmaBarExplosion,
        pb2_game::effect::EffectClass::AltBlood,
        pb2_game::effect::EffectClass::SpawnText,
        pb2_game::effect::EffectClass::Rail3,
        pb2_game::effect::EffectClass::Rail4,
        pb2_game::effect::EffectClass::Rail5,
        pb2_game::effect::EffectClass::Rail6,
    ];
    let position = pb2_game::atom::slot(kind).ok_or("effect kind")?;
    Ok(*classes.get(position).ok_or("effect kind")?)
}

/// Properties of an effect clip that belong to its class or to the
/// display: its color transform and drawing, a spawn text's
/// text clip, its methods, its display parent, child count, frame and
/// visibility, which the frame scope records. They are kept as recorded.
const CLIP_ASIDE: [&str; 7] = [
    "transform",
    "graphics",
    "msgtext",
    "parent",
    "num_children",
    "current_frame",
    "visible",
];

/// An optional number property of a recorded clip.
fn clip_number(recorded: &Value, key: &str) -> ReplayResult<Option<f64>> {
    recorded.get(key).map(number).transpose()
}

/// A recorded effect slot: `null`, or a clip with the numbers `effect`
/// sets.
fn load_clip(recorded: &Value) -> ReplayResult<Option<pb2_game::effect::EffectClip>> {
    if recorded.is_null() {
        return Ok(None);
    }
    let kind = number(field(recorded, "@kind")?)?;
    let mut clip = pb2_game::effect::EffectClip {
        class: effect_class(kind)?,
        typ: number(field(recorded, "typ")?)?,
        float_frame: clip_number(recorded, "float_frame")?,
        rotation: number(field(recorded, "rotation")?)?,
        scale_x: number(field(recorded, "scale_x")?)?,
        scale_y: number(field(recorded, "scale_y")?)?,
        alpha: number(field(recorded, "alpha")?)?,
        blending: number(field(recorded, "blending")?)?,
        tint: None,
        start: None,
        framespeed: clip_number(recorded, "framespeed")?,
        life: clip_number(recorded, "life")?,
        position_horizontal: number(field(recorded, "position_horizontal")?)?,
        position_vertical: number(field(recorded, "position_vertical")?)?,
        kind: Some(kind),
        frame_rate: clip_number(recorded, "@frame_rate")?,
        tox: clip_number(recorded, "tox")?,
        toy: clip_number(recorded, "toy")?,
        toang: clip_number(recorded, "toang")?,
        total_frames: total_frames(recorded, effect_class(kind)?)?,
        attached: clip_number(recorded, "attached")?,
        text: None,
        text_alpha: 1.0,
        visible: true,
        current_frame: 1.0,
        has_expl: false,
    };
    for key in recorded.as_object().ok_or("clip")?.keys() {
        let known = [
            "@kind",
            "typ",
            "float_frame",
            "rotation",
            "scale_x",
            "scale_y",
            "alpha",
            "blending",
            "framespeed",
            "life",
            "position_horizontal",
            "position_vertical",
            "@frame_rate",
            "tox",
            "toy",
            "toang",
            "attached",
            "total_frames",
        ];
        if !known.contains(&key.as_str()) && !CLIP_ASIDE.contains(&key.as_str()) {
            return Err(format!("unknown clip property {key}").into());
        }
    }
    clip.tint = None;
    Ok(Some(clip))
}

/// A recorded clip's `totalFrames`, which must be the frame count its
/// class's assembly gives ([`pb2_game::effect::assembled_total_frames`])
/// except for the spawn text, which `effect` sets; a clip recorded
/// without one has the assembled count, which the comparison after the
/// call checks against the recorded clips.
fn total_frames(recorded: &Value, class: pb2_game::effect::EffectClass) -> ReplayResult<f64> {
    let assembled = pb2_game::effect::assembled_total_frames(class).ok_or("part not loaded")?;
    let Some(value) = recorded.get("total_frames") else {
        return Ok(assembled);
    };
    let found = number(value)?;
    let is_spawn_text = class == pb2_game::effect::EffectClass::SpawnText;
    if !is_spawn_text && found.to_bits() != assembled.to_bits() {
        return Err(format!("{class:?} records {found} frames, its part has {assembled}").into());
    }
    Ok(found)
}

/// An effect slot after the call: the numbers `effect` set, and the
/// class's and display's properties as recorded.
fn clip_json(expected: &Value, clip: Option<&pb2_game::effect::EffectClip>) -> ReplayResult<Value> {
    let Some(clip) = clip else {
        return Ok(Value::Null);
    };
    let optional = |value: Option<f64>| value.map_or(Value::Null, hex);
    let mut produced = json!({
        "@kind": optional(clip.kind), "typ": hex(clip.typ), "float_frame": optional(clip.float_frame),
        "rotation": hex(clip.rotation), "scale_x": hex(clip.scale_x), "scale_y": hex(clip.scale_y),
        "alpha": hex(clip.alpha), "blending": hex(clip.blending),
        "framespeed": optional(clip.framespeed), "life": optional(clip.life),
        "position_horizontal": hex(clip.position_horizontal),
        "position_vertical": hex(clip.position_vertical), "@frame_rate": optional(clip.frame_rate),
        "tox": optional(clip.tox), "toy": optional(clip.toy), "toang": optional(clip.toang),
        "attached": optional(clip.attached), "total_frames": hex(clip.total_frames),
    });
    let fields = produced.as_object_mut().ok_or("clip")?;
    fields.retain(|key, value| expected.get(key).is_some() || !value.is_null());
    for key in CLIP_ASIDE {
        if let Some(value) = expected.get(key) {
            fields.insert(key.to_owned(), value.clone());
        }
    }
    Ok(produced)
}

/// What became of a replayed sample.
#[derive(Debug, Clone, Copy)]
enum SampleOutcome {
    /// Replayed and compared.
    Replayed,
    /// `PlayerLogic` would run the trigger runner `exec_trigger`, which
    /// is not translated.
    Trigger,
}

/// The message of a caught panic.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| {
            payload
                .downcast_ref::<&str>()
                .map(|text| (*text).to_owned())
        })
        .unwrap_or_default()
}

/// Replay one sample of [`replay_world`].
fn replay_world_sample(
    sample: &Value,
    label: &str,
    call: WorldCall,
    queues: &mut BTreeMap<(String, u64), VecDeque<f64>>,
    replay: &mut BlockReplay,
) -> ReplayResult<SampleOutcome> {
    let is_whole = matches!(call, WorldCall::PlayerLogic);
    let input = field(field(sample, "input")?, "globals")?;
    let output = object(field(field(sample, "output")?, "globals")?)?;
    let key = (
        field(sample, "directory")?
            .as_str()
            .ok_or("directory")?
            .to_owned(),
        field(sample, "tick")?.as_u64().ok_or("tick")?,
    );
    let draws = field(sample, "draws")?;
    let recorded_draws: VecDeque<f64> = if draws.is_null() {
        VecDeque::new()
    } else {
        list(draws, number)?.into()
    };
    let queue = queues.entry(key.clone()).or_insert(recorded_draws);
    let mut state = State::default();
    if matches!(call, WorldCall::BulletLogic) {
        state.weapon_penetration_factor = LEVEL_PENETRATION_FACTOR;
    }
    let mut world = World::default();
    world.atom_hash.atom_hash_cell_size = ATOM_HASH_CELL_SIZE;
    let mut locals = BlockLocals {
        water_friction: ScriptValue::Undefined,
        effect_index: ScriptValue::Undefined,
        separation: Separation::default(),
        reflect_distance: f64::NAN,
        center: match call {
            WorldCall::Block(_) | WorldCall::PlayerLogic => Some(Center::default()),
            WorldCall::BulletLogic => None,
        },
    };
    let mut unset_flags = Vec::new();
    if is_whole {
        for (key, value) in object(field(sample, "world")?)? {
            let is_loaded = load_global(
                key,
                value,
                &mut state,
                &mut world,
                &mut locals,
                &mut unset_flags,
            )?;
            let is_unread = WORLD_UNREAD.contains(&key.as_str())
                || key == EFFECT_KINDS
                || is_sound_source(key)
                || FIRE_UNCHANGED.contains(&key.as_str())
                || CALLEE_UNCHANGED.contains(&key.as_str());
            if !is_loaded && !is_unread {
                return Err(format!("{label}: unknown world global {key}").into());
            }
        }
        unset_flags.clear();
    }
    state.lite_phys = flag(field(sample, "lite")?)?;
    let objects = if is_whole {
        with_world_objects(input, field(sample, "world_objects")?)?
    } else {
        input.clone()
    };
    if let Some(mens) = objects.get("mens") {
        world.mens = list(mens, |recorded| character(label, recorded))?;
    }
    if let Some(guns) = objects.get("guns") {
        world.guns = list(guns, |recorded| load_gun(label, recorded))?;
    }
    if let Some(puls) = objects.get("puls") {
        world.puls = list(puls, |recorded| load_projectile(label, recorded))?;
    }
    if let Some(barrels) = objects.get("barrels") {
        world.barrels = list(barrels, |recorded| {
            let mut barrel = pb2_game::atom::Barrel::default();
            load_known(label, recorded, barrel_slots(&mut barrel))?;
            Ok(barrel)
        })?
        .into();
    }
    if let Some(vehicles) = objects.get("vehicles") {
        world.vehicles = list(vehicles, |recorded| {
            let mut vehicle = pb2_game::atom::Vehicle::default();
            load_known(label, recorded, contact_vehicle_slots(&mut vehicle))?;
            Ok(vehicle)
        })?;
    }
    let player_index = match (call, input.get("i")) {
        (WorldCall::PlayerLogic | WorldCall::BulletLogic, _) => None,
        (WorldCall::Block(_), Some(index)) => Some(number(index)?),
        (WorldCall::Block(_), None) => Some(number(field(field(input, "mc")?, "idd")?)?),
    };
    for (key, value) in object(input)? {
        if load_global(
            key,
            value,
            &mut state,
            &mut world,
            &mut locals,
            &mut unset_flags,
        )? {
            continue;
        }
        if is_whole && load_player_logic_global(label, key, value, &mut state)? {
            continue;
        }
        match (key.as_str(), player_index) {
            ("mc", Some(index)) => {
                state.mc = ClipRef::Character(load_character(label, value, &mut world, index)?);
            }
            ("mc", None) => {
                state.mc = recorded_character_slot(value, input.get("mens"))
                    .map_or(ClipRef::Undefined, ClipRef::Character);
            }
            ("game", _) => {
                state.game_horizontal = number(field(value, "position_horizontal")?)?;
                state.game_vertical = number(field(value, "position_vertical")?)?;
            }
            (
                "guns"
                | "puls"
                | "mc2"
                | "atom_interpolation_samples"
                | "barrels"
                | "vehicles"
                | "target_frame"
                | "dot_effects",
                _,
            ) => {}
            _ if FIRE_UNCHANGED.contains(&key.as_str())
                || CALLEE_UNCHANGED.contains(&key.as_str())
                || BULLET_LOGIC_UNCHANGED.contains(&key.as_str())
                || (!is_whole && is_original(key)) => {}
            ("mp_gamestate", _) => seed_mp_gamestate(&mut state, value)?,
            _ => return Err(format!("{label}: unknown global {key}").into()),
        }
    }
    if matches!(call, WorldCall::BulletLogic) {
        state.ef = list(field(input, "ef")?, load_clip)?;
        state.maxef = number(field(input, EFFECT_SLOTS)?)?;
        state.nextef = number(field(input, "nextef")?)?;
    }
    if let Some(subject) = input.get("mc2") {
        let barrel = input
            .get("barrels")
            .and_then(Value::as_array)
            .and_then(|barrels| barrels.iter().position(|barrel| barrel == subject));
        state.mc2 = match barrel {
            Some(position) => Some(Subject::Barrel(position)),
            None => load_subject(label, subject, input.get("mens"), &mut world)?,
        };
    }
    let interpolation = world.atoms.ax.len();
    world.atom_interpolation_samples.resize(interpolation, None);
    let date_now = number(field(sample, "clock")?)?;
    let initiator = state.trigger_player_initiator;
    state.draws = std::mem::take(queue);
    let mut events = Events::default();
    let made = world.puls.iter().filter(|slot| slot.is_some()).count();
    let result = match (call, player_index) {
        (WorldCall::Block(block), Some(index)) => block(
            &mut state,
            &mut world,
            &mut events,
            index,
            date_now,
            &mut locals,
        ),
        (WorldCall::Block(_), None) => return Err(format!("{label}: no character").into()),
        (WorldCall::BulletLogic, _) => {
            let tick_time = number(
                field(field(sample, "input")?, "args")?
                    .get(0)
                    .ok_or("missing tick time")?,
            )?;
            let mut level = pb2_game::map_load::level::Level {
                reflect_distance: locals.reflect_distance,
                ..pb2_game::map_load::level::Level::default()
            };
            pb2_game::bullet_logic::bullet_logic(
                &mut state,
                &mut world,
                &mut level,
                &mut events,
                tick_time,
                &|| date_now,
            )
        }
        (WorldCall::PlayerLogic, _) => {
            let tick_time = number(
                field(field(sample, "input")?, "args")?
                    .get(0)
                    .ok_or("missing tick time")?,
            )?;
            pb2_game::player_logic::player_logic(
                &mut state,
                &mut world,
                &mut pb2_game::map_load::level::Level::default(),
                &mut events,
                &|| date_now,
                tick_time,
            )
        }
    };
    *queue = std::mem::take(&mut state.draws);
    let is_trigger = is_whole
        && result.is_none()
        && state.trigger_player_initiator.to_bits() != initiator.to_bits();
    if is_trigger {
        queue.clear();
        return Ok(SampleOutcome::Trigger);
    }
    result.ok_or_else(|| format!("{label}: the original would throw or run a trigger"))?;
    *replay.scenes.entry(key.0.clone()).or_default() += 1;
    if world.puls.iter().filter(|slot| slot.is_some()).count() > made {
        replay.shots += 1;
    }
    for event in &events.0 {
        let name = format!("{event:?}");
        let kind = name.split('(').next().unwrap_or_default().to_owned();
        *replay.owed.entry(kind).or_default() += 1;
    }
    let sound = sound_after(input, &events)?;
    let character_slot = state.mc.character();
    let game_position = (state.game_horizontal, state.game_vertical);
    for (key, expected) in output {
        let before = field(input, key)?;
        if matches!(call, WorldCall::BulletLogic) && key == "nextef" {
            compare(label, key, expected, &hex(state.nextef));
            continue;
        }
        if matches!(call, WorldCall::BulletLogic) && key == "ef" {
            let wanted = expected.as_array().ok_or("ef")?;
            let mut slots = state.ef.clone();
            slots.resize(wanted.len(), None);
            let actual = Value::Array(
                wanted
                    .iter()
                    .zip(&slots)
                    .map(|(after, clip)| clip_json(after, clip.as_ref()))
                    .collect::<ReplayResult<_>>()?,
            );
            assert_eq!(state.ef.len(), wanted.len(), "{label} ef slots");
            compare(label, key, expected, &actual);
            continue;
        }
        let found_number = number_slot(&mut state, key).map(|value| *value);
        let found_flag = flag_slot(&mut state, key).map(|value| *value);
        let found_array = fire_arrays(&mut state, &mut world)
            .into_iter()
            .find(|(name, _)| name == key)
            .map(|(_, values)| hexes(values));
        let found_values = fire_values(&mut world)
            .into_iter()
            .find(|(name, _)| name == key)
            .map(|(_, values)| Value::Array(values.iter().copied().map(script_json).collect()));
        let found_bools = fire_bools(&mut world)
            .into_iter()
            .find(|(name, _)| name == key)
            .map(|(_, values)| json!(values));
        let is_still_unset = unset_flags.contains(key) && is_undefined(expected);
        let actual = match (
            found_number,
            found_flag,
            found_array,
            found_values,
            found_bools,
        ) {
            (Some(value), _, _, _, _) => hex_or_undefined(value),
            (None, Some(_), _, _, _) if is_still_unset => expected.clone(),
            (None, Some(value), _, _, _) => json!(value),
            (None, None, Some(values), _, _)
            | (None, None, None, Some(values), _)
            | (None, None, None, None, Some(values)) => values,
            (None, None, None, None, None) => match key.as_str() {
                "mc" => match (character_slot, is_whole) {
                    (Some(slot), true) => character_json(
                        label,
                        &with_arm_clips_after(
                            field(input, "mens")?.get(slot).ok_or("mc before")?,
                            expected,
                        )?,
                        expected,
                        world.mens.get_mut(slot).ok_or("mc")?,
                    )?,
                    (Some(slot), false) => character_json(
                        label,
                        before,
                        expected,
                        world.mens.get_mut(slot).ok_or("mc")?,
                    )?,
                    (None, true) => before.clone(),
                    (None, false) => return Err(format!("{label}: no mc").into()),
                },
                "mens" => Value::Array(
                    expected
                        .as_array()
                        .ok_or("mens")?
                        .iter()
                        .zip(before.as_array().ok_or("mens")?)
                        .zip(world.mens.iter_mut())
                        .map(|((after, recorded), player)| {
                            let shown = if is_whole {
                                with_arm_clips_after(recorded, after)?
                            } else {
                                recorded.clone()
                            };
                            character_json(label, &shown, after, player)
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
                            produce_aside(label, recorded, after, &GUN_ASIDE, gun_slots(gun))
                        })
                        .collect::<ReplayResult<_>>()?,
                ),
                "puls" => {
                    let wanted = expected.as_array().ok_or("puls")?;
                    world.puls.resize(wanted.len(), None);
                    Value::Array(
                        wanted
                            .iter()
                            .zip(world.puls.iter_mut())
                            .map(|(after, bullet)| projectile_json(label, after, bullet))
                            .collect::<ReplayResult<_>>()?,
                    )
                }
                "mc2" => match state.mc2 {
                    Some(Subject::Gun(gun)) => produce_aside(
                        label,
                        world_gun_before(input, gun)?,
                        expected,
                        &GUN_ASIDE,
                        gun_slots(world.guns.get_mut(gun).ok_or("gun")?),
                    )?,
                    Some(Subject::Character(other)) => character_json(
                        label,
                        expected,
                        expected,
                        world.mens.get_mut(other).ok_or("character")?,
                    )?,
                    Some(Subject::Barrel(barrel)) => produce_known(
                        label,
                        before,
                        expected,
                        barrel_slots(world.barrels.get_mut(barrel).ok_or("barrel")?),
                    )?,
                    Some(Subject::Vehicle(_)) => {
                        return Err(format!("{label}: mc2 became a vehicle").into());
                    }
                    Some(Subject::Decor(_)) => {
                        return Err(format!("{label}: mc2 became a decoration").into());
                    }
                    None => before.clone(),
                },
                "barrels" => produce_list(
                    label,
                    before,
                    expected,
                    world.barrels.as_unshared_mut().ok_or("shared barrels")?,
                    barrel_slots,
                )?,
                "vehicles" => produce_list(
                    label,
                    before,
                    expected,
                    &mut world.vehicles,
                    contact_vehicle_slots,
                )?,
                "doors" => Value::Array(state.doors.iter().map(door_json).collect()),
                "last_channel" => sound.map_or_else(|| before.clone(), |sound| hex(sound.channel)),
                "s_channel" => sound_channels(before, expected, &events),
                "smod" => sound.map_or_else(
                    || before.clone(),
                    |sound| hex_or_undefined(sound.right_volume),
                ),
                "smod2" => sound.map_or_else(
                    || before.clone(),
                    |sound| hex_or_undefined(sound.left_volume),
                ),
                "tracep" => hex(f64::from(u32::try_from(state.tracep)?)),
                "cx" | "cy" if is_whole => expected.clone(),
                "cx" => locals
                    .center
                    .map_or_else(|| hex(state.cx), |center| script_json(center.horizontal)),
                "cy" => locals
                    .center
                    .map_or_else(|| hex(state.cy), |center| script_json(center.vertical)),
                "water_friction" => script_json(locals.water_friction),
                "e" => script_json(locals.effect_index),
                "dx" => script_json(locals.separation.horizontal),
                "dy" => script_json(locals.separation.vertical),
                SEPARATION_DISTANCE => script_json(locals.separation.distance),
                "target_frame" => gui_frame(&events).map_or_else(|| before.clone(), hex),
                "dot_effects" => gui_frame(&events).map_or_else(
                    || before.clone(),
                    |frame| json!(frame.to_bits() == DOT_FRAME.to_bits()),
                ),
                EFFECT_KINDS => common_keys(label, before, expected)?,
                "chtotal" => hex(world.chains.chtotal),
                "effcolor" => state.effcolor.map_or(json!(["undefined"]), hex),
                "pb2_bullet" => pb2_bullet_json(before, &state)?,
                "flarestotal" => hex(world.flares.flarestotal),
                "shnades" => Value::Array(state.shnades.iter().map(shnade_json).collect()),
                "atom_pos_buffer" => Value::Array(
                    world
                        .atom_pos_buffer
                        .iter()
                        .map(|entry| atom_position_json(entry.as_ref()))
                        .collect(),
                ),
                HIT_MARKER => {
                    let mut marker = with_number(before, "alpha", state.whitness_alpha)?;
                    if let Some(fields) = marker.as_object_mut()
                        && fields.contains_key("visible")
                    {
                        fields.insert("visible".to_owned(), json!(state.whitness_visible));
                    }
                    marker
                }
                "mcc" if state.mcc.is_some() => json!("mcc was set"),
                "flare" if !world.flares.flare.is_empty() => json!("flares were made"),
                "flakes" if !state.flakes.flakes.is_empty() => json!("flakes were made"),
                "hit_frags" if !state.hit_sound.hit_frags.is_empty() => {
                    json!(state.hit_sound.hit_frags)
                }
                "possible_bullet_data" if !state.possible_bullet_data.is_empty() => {
                    json!("bullets were registered")
                }
                "atom_interpolation_samples" => {
                    let mut samples = before.as_array().ok_or("samples")?.clone();
                    for slot in world.atom_interpolation_samples.iter().skip(samples.len()) {
                        if slot.is_some() {
                            return Err(format!("{label}: a new atom has samples").into());
                        }
                        samples.push(json!(["undefined"]));
                    }
                    Value::Array(samples)
                }
                "atom_first_position_corrections" => Value::Array(
                    world
                        .atom_first_position_corrections
                        .iter()
                        .map(|entry| {
                            json!({
                                "a": hex(entry.atom),
                                "position_horizontal": hex(entry.position_horizontal),
                                "position_vertical": hex(entry.position_vertical),
                            })
                        })
                        .collect(),
                ),
                "game" if is_whole => {
                    let moved = with_number(
                        &with_number(before, "position_horizontal", game_position.0)?,
                        "position_vertical",
                        game_position.1,
                    )?;
                    match expected.get("num_children") {
                        Some(children) => with_number(&moved, "num_children", number(children)?)?,
                        None => moved,
                    }
                }
                "darkness" if is_whole => {
                    let mut darkness = with_number(before, "alpha", state.darkness_alpha)?;
                    if let Some(fields) = darkness.as_object_mut()
                        && fields.contains_key("visible")
                    {
                        fields.insert("visible".to_owned(), json!(state.darkness_visible));
                    }
                    darkness
                }
                "game" | "graphics_3d_front" | "graphics_3d" => {
                    match expected.get("num_children") {
                        Some(children) => with_number(before, "num_children", number(children)?)?,
                        None => before.clone(),
                    }
                }
                _ => before.clone(),
            },
        };
        compare(label, key, expected, &actual);
    }
    Ok(SampleOutcome::Replayed)
}

/// The sound globals `play_sound` writes: the channel `last_channel`
/// and the stereo volumes `smod` and `smod2`.
#[derive(Debug, Clone, Copy)]
struct SoundGlobals {
    channel: f64,
    right_volume: f64,
    left_volume: f64,
}

/// The sound globals after the block's [`Event::PlaySound`] events: with
/// sound on (`nonmute`) and the game visible, each call sets the two
/// volumes from the sound's screen position and takes the next of
/// `max_channels` channels. Only the sound functions read them, so the
/// crate leaves them to the player of the event; `None` where the sample
/// records no channel.
fn sound_after(input: &Value, events: &Events) -> ReplayResult<Option<SoundGlobals>> {
    let Some(recorded) = input.get("last_channel") else {
        return Ok(None);
    };
    let mut sound = SoundGlobals {
        channel: number(recorded)?,
        right_volume: number_or_undefined(field(input, "smod")?)?,
        left_volume: number_or_undefined(field(input, "smod2")?)?,
    };
    let is_playing = input.get("nonmute").and_then(Value::as_bool) == Some(true)
        && input
            .get("game")
            .and_then(|game| game.get("visible"))
            .and_then(Value::as_bool)
            == Some(true);
    if !is_playing {
        return Ok(Some(sound));
    }
    let limit = number(field(input, "max_channels")?)?;
    let face = number(field(input, "dist_to_face")?)?;
    let scale = number(field(input, "game_scale")?)?;
    let game = field(input, "game")?;
    let game_horizontal = number(field(game, "position_horizontal")?)?;
    let game_vertical = number(field(game, "position_vertical")?)?;
    let distance = |horizontal: f64, vertical: f64| {
        pb2_js_number::js_sqrt(horizontal * horizontal + vertical * vertical + face * face)
    };
    for event in &events.0 {
        if let Event::PlaySound(_, horizontal, vertical) = *event {
            let screen_vertical = vertical * scale + game_vertical - 200.0;
            sound.right_volume = face
                / distance(
                    horizontal * scale + game_horizontal - 400.0 - 300.0,
                    screen_vertical,
                );
            sound.left_volume = face
                / distance(
                    horizontal * scale + game_horizontal - 400.0 + 300.0,
                    screen_vertical,
                );
            sound.channel += 1.0;
            if sound.channel >= limit {
                sound.channel = 0.0;
            }
        }
    }
    Ok(Some(sound))
}

/// The sound channels `s_channel` after the block: a channel that plays
/// a sound of the block's [`Event::PlaySound`] events gains the handlers
/// of the audio player, which only the sound functions read, so with a
/// sound played the recorded channels are taken; otherwise they keep
/// their value.
fn sound_channels(before: &Value, expected: &Value, events: &Events) -> Value {
    let is_played = events
        .0
        .iter()
        .any(|event| matches!(event, Event::PlaySound(..)));
    if is_played {
        return expected.clone();
    }
    before.clone()
}

/// Health bar frame while a damage over time effect runs.
const DOT_FRAME: f64 = 2.0;

/// The frame of the block's [`Event::GuiFrame`]: the local
/// `target_frame`, which is 2 exactly when the local `dot_effects` holds.
/// Both are read only by the lines that set the bar's frame.
fn gui_frame(events: &Events) -> Option<f64> {
    events.0.iter().rev().find_map(|event| match *event {
        Event::GuiFrame(_, frame) => Some(frame),
        _ => None,
    })
}

/// The recorded gun `mc2` becomes in the block: `guns[gun]` before it.
fn world_gun_before(input: &Value, gun: usize) -> ReplayResult<&Value> {
    field(input, "guns")?
        .as_array()
        .and_then(|guns| guns.get(gun))
        .ok_or_else(|| "mc2 names no recorded gun".into())
}

/// The global `mp_gamestate`, a getter over the match's details
/// ([`pb2_game::contact::State::mp_gamestate`]): a recorded state other
/// than 0 is the match details' `coop_state`, which the getter reads in a
/// match.
fn seed_mp_gamestate(state: &mut State, value: &Value) -> ReplayResult<()> {
    let recorded = number(value)?;
    if recorded != 0.0 {
        state
            .multiplayer
            .match_details
            .get_or_insert_with(pb2_game::multiplayer::MatchDetails::default)
            .set(
                "coop_state",
                pb2_game::map_load::first_pass::skin_properties::SkinValue::Number(recorded),
            );
    }
    Ok(())
}
