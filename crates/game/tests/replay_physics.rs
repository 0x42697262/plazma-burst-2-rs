//! Replay the constraint solver, the integration step and the HTML5 atom
//! helpers against the paired Chrome snapshots. Every global a snapshot
//! records is loaded by name and compared by name after the call; a
//! recorded global this file cannot load or produce fails the replay.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

mod evidence;
mod names;
mod sample_reader;

use pb2_game::atom::{Barrel, Projectile, Vehicle, World};
use pb2_game::atom_hash::{AtomHashCell, CellRef, NO_ATOM};
use pb2_game::atom_life::PositionCorrection;
use pb2_game::contact::{Event, Events, Hit, Player, State};
use pb2_game::effect::{EffectClass, EffectClip};
use pb2_game::hurt_feedback::{BeepChannel, BeepEnd, HurtFeedback};
use pb2_game::integration::Gun;
use pb2_game::interpolation::{
    InterpolationSample, MAX_INTERPOLATION_MORPH, MAX_INTERPOLATION_SAMPLES, Point,
};
use pb2_game::last_shot_by_gun::LastShotByGun;
use pb2_game::script_value::ScriptValue;
use pb2_game::site::Site;
use pb2_game::spatial::{Door, SpatialIndex};
use sample_reader::Samples;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    error::Error,
};

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

/// `var atom_hash_cell_size=200`, never assigned again.
const ATOM_HASH_CELL_SIZE: f64 = 200.0;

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

fn text<'data>(object: &'data Value, key: &str) -> ReplayResult<&'data str> {
    field(object, key)?
        .as_str()
        .ok_or_else(|| format!("{key} is not text").into())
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
    if is_undefined(value) {
        return Ok(false);
    }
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
        _ => return Err(format!("unexpected element {value}").into()),
    })
}

fn optional_number(value: &Value) -> ReplayResult<Option<f64>> {
    if is_undefined(value) {
        return Ok(None);
    }
    Ok(Some(number(value)?))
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

fn index(value: &Value) -> ReplayResult<usize> {
    let original = number(value)?;
    let whole = original.to_string().parse::<u32>()?;
    assert_eq!(original.to_bits(), f64::from(whole).to_bits());
    Ok(usize::try_from(whole)?)
}

fn hex(value: f64) -> Value {
    json!(format!("{:016x}", value.to_bits()))
}

fn hexes(values: &[f64]) -> Value {
    Value::Array(values.iter().copied().map(hex).collect())
}

fn script_json(value: ScriptValue) -> Value {
    match value {
        ScriptValue::Undefined => json!(["undefined"]),
        ScriptValue::Null => Value::Null,
        ScriptValue::Boolean(flag) => json!(flag),
        ScriptValue::Number(number) => hex(number),
    }
}

fn optional_json(value: Option<f64>) -> Value {
    value.map_or_else(|| json!(["undefined"]), hex)
}

fn usize_hex(value: usize) -> ReplayResult<Value> {
    Ok(hex(f64::from(u32::try_from(value)?)))
}

/// Load a number global; one still `undefined` keeps its default and is
/// compared only once written.
fn set_if(object: &Value, key: &str, target: &mut f64) -> ReplayResult<()> {
    if let Some(value) = object.get(key).filter(|value| !is_undefined(value)) {
        *target = number(value)?;
    }
    Ok(())
}

/// An atom id property, `None` for a recorded `undefined`; a missing
/// key leaves the target.
fn set_atom_id_if(object: &Value, key: &str, target: &mut Option<f64>) -> ReplayResult<()> {
    let Some(value) = object.get(key) else {
        return Ok(());
    };
    if is_undefined(value) {
        *target = None;
    } else {
        *target = Some(number(value)?);
    }
    Ok(())
}

fn set_flag_if(object: &Value, key: &str, target: &mut bool) -> ReplayResult<()> {
    if let Some(value) = object.get(key) {
        *target = flag(value)?;
    }
    Ok(())
}

fn player(value: &Value) -> ReplayResult<Player> {
    let mut player = Player::default();
    for (key, target) in [
        ("stability", &mut player.stability),
        ("hp_legs", &mut player.hp_legs),
        ("hp_body", &mut player.hp_body),
        ("hp_head", &mut player.hp_head),
        ("hp_arms", &mut player.hp_arms),
        ("armored", &mut player.armored),
        ("hea", &mut player.hea),
        ("incar", &mut player.incar),
        ("pressure", &mut player.pressure),
        ("curwea", &mut player.curwea),
        ("team", &mut player.team),
        ("position_horizontal", &mut player.position_horizontal),
        ("position_vertical", &mut player.position_vertical),
        ("tox", &mut player.tox),
        ("toy", &mut player.toy),
        ("side", &mut player.side),
        ("alpha", &mut player.alpha),
        ("last_contact", &mut player.last_contact),
        ("voice_quiet_until", &mut player.voice_quiet_until),
        ("regentim", &mut player.regentim),
        ("lastshotby", &mut player.lastshotby),
        ("char", &mut player.char),
        ("ch_leg1_max", &mut player.ch_leg1_max),
        ("ch_leg2_max", &mut player.ch_leg2_max),
        ("ch_leg1_damp", &mut player.ch_leg1_damp),
        ("ch_leg2_damp", &mut player.ch_leg2_damp),
        ("ch_body_ang1", &mut player.ch_body_ang1),
        ("ch_body_ang2", &mut player.ch_body_ang2),
        ("ch_body", &mut player.ch_body),
        ("ch_spine", &mut player.ch_spine),
        ("ch_brk1", &mut player.ch_brk1),
        ("ch_brk2", &mut player.ch_brk2),
        ("blood_red", &mut player.blood_red),
        ("blood_green", &mut player.blood_green),
        ("blood_blue", &mut player.blood_blue),
    ] {
        set_if(value, key, target)?;
    }
    let mut scale = player.scale_number(&[]);
    set_if(value, "scale", &mut scale)?;
    player.scale = pb2_game::level_variables::VariableValue::Number(scale);
    for (key, target) in [
        ("b_toe", &mut player.b_toe),
        ("b_body", &mut player.b_body),
        ("b_arm1", &mut player.b_arm1),
        ("b_arm2", &mut player.b_arm2),
        ("b_leg1", &mut player.b_leg1),
        ("b_leg2", &mut player.b_leg2),
        ("b_head_start", &mut player.b_head_start),
        ("b_head_end", &mut player.b_head_end),
        ("b_brk1", &mut player.b_brk1),
        ("b_brk2", &mut player.b_brk2),
    ] {
        set_atom_id_if(value, key, target)?;
    }
    for (key, target) in [
        ("isplayer", &mut player.isplayer),
        ("dead", &mut player.dead),
        ("dying", &mut player.dying),
        ("io", &mut player.io),
        ("notspawned", &mut player.notspawned),
        ("is_ghost", &mut player.is_ghost),
        ("inwater", &mut player.inwater),
        ("brk_legs", &mut player.brk_legs),
        ("brk_arms", &mut player.brk_arms),
        ("brk_body", &mut player.brk_body),
        ("brk_head", &mut player.brk_head),
    ] {
        set_flag_if(value, key, target)?;
    }
    for (key, target) in [
        ("mobility", &mut player.mobility),
        ("idd", &mut player.idd),
        ("whenlastshot", &mut player.whenlastshot),
        ("hmax", &mut player.hmax),
        ("hunt", &mut player.hunt),
    ] {
        set_if(value, key, target)?;
    }
    set_flag_if(value, "can_be_hit", &mut player.can_be_hit)?;
    if let Some(voice) = value.get("voice") {
        let lines = field(voice, "hurt")?
            .as_array()
            .ok_or("missing pain lines")?;
        player.voice_hurt_lines = f64::from(u32::try_from(lines.len())?);
    }
    if let Some(gun) = value.get("lastshotbygun") {
        let name = gun.as_str().ok_or("missing lastshotbygun")?;
        let last_gun = if name.len() == 16 && name.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            LastShotByGun::Number(number(gun)?)
        } else {
            LastShotByGun::Text(Box::leak(name.to_owned().into_boxed_str()))
        };
        player.lastshotbygun = last_gun;
    }
    if let Some(shot) = value.get("lastshot") {
        let name = shot.as_str().ok_or("missing hit")?;
        let lastshot = if name.len() == 16 && name.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            Hit::Number(number(shot)?)
        } else {
            Hit::Name(name.to_owned())
        };
        player.lastshot = lastshot;
    }
    Ok(player)
}

fn player_json(player: &Player) -> Value {
    let lastshot = match &player.lastshot {
        Hit::Number(number) => hex(*number),
        Hit::Name(name) => json!(name),
    };
    let last_gun = match player.lastshotbygun {
        LastShotByGun::Number(number) => hex(number),
        LastShotByGun::Text(text) => json!(text),
    };
    let mut body = json!({
        "stability": hex(player.stability), "b_leg1": hex(pb2_game::atom::id_number(player.b_leg1)),
        "b_leg2": hex(pb2_game::atom::id_number(player.b_leg2)), "hp_legs": hex(player.hp_legs),
        "b_body": hex(pb2_game::atom::id_number(player.b_body)), "b_toe": hex(pb2_game::atom::id_number(player.b_toe)),
        "hp_body": hex(player.hp_body), "b_head_end": hex(pb2_game::atom::id_number(player.b_head_end)),
        "b_head_start": hex(pb2_game::atom::id_number(player.b_head_start)), "hp_head": hex(player.hp_head),
        "b_arm1": hex(pb2_game::atom::id_number(player.b_arm1)), "b_arm2": hex(pb2_game::atom::id_number(player.b_arm2)),
        "hp_arms": hex(player.hp_arms), "lastshotbygun": last_gun,
        "armored": hex(player.armored), "hea": hex(player.hea), "incar": hex(player.incar),
        "pressure": hex(player.pressure), "curwea": hex(player.curwea),
        "team": hex(player.team), "position_horizontal": hex(player.position_horizontal),
        "position_vertical": hex(player.position_vertical), "tox": hex(player.tox),
        "toy": hex(player.toy), "isplayer": player.isplayer, "dead": player.dead,
        "dying": player.dying, "io": player.io, "lastshot": lastshot,
        "side": hex(player.side), "alpha": hex(player.alpha),
        "last_contact": hex(player.last_contact),
        "voice_quiet_until": hex(player.voice_quiet_until),
        "regentim": hex(player.regentim), "notspawned": player.notspawned,
        "is_ghost": player.is_ghost, "inwater": player.inwater,
    });
    let limbs = json!({
        "scale": hex(player.scale_number(&[])), "lastshotby": hex(player.lastshotby),
        "char": hex(player.char), "b_brk1": hex(pb2_game::atom::id_number(player.b_brk1)), "b_brk2": hex(pb2_game::atom::id_number(player.b_brk2)),
        "ch_leg1_max": hex(player.ch_leg1_max), "ch_leg2_max": hex(player.ch_leg2_max),
        "ch_leg1_damp": hex(player.ch_leg1_damp), "ch_leg2_damp": hex(player.ch_leg2_damp),
        "ch_body_ang1": hex(player.ch_body_ang1), "ch_body_ang2": hex(player.ch_body_ang2),
        "ch_body": hex(player.ch_body), "ch_spine": hex(player.ch_spine),
        "ch_brk1": hex(player.ch_brk1), "ch_brk2": hex(player.ch_brk2),
        "blood_red": hex(player.blood_red), "blood_green": hex(player.blood_green),
        "blood_blue": hex(player.blood_blue), "brk_legs": player.brk_legs,
        "brk_arms": player.brk_arms, "brk_body": player.brk_body, "brk_head": player.brk_head,
        "mobility": hex(player.mobility), "idd": hex(player.idd),
        "whenlastshot": hex(player.whenlastshot), "hmax": hex(player.hmax),
        "hunt": hex(player.hunt), "can_be_hit": player.can_be_hit,
    });
    if let (Some(fields), Value::Object(more)) = (body.as_object_mut(), limbs) {
        fields.extend(more);
    }
    body
}

fn cell(value: &Value) -> ReplayResult<AtomHashCell> {
    let mut cell = AtomHashCell::default();
    if let Some(atoms) = value.get("atoms") {
        cell.atoms = list(atoms, number)?;
    }
    set_if(value, "hash", &mut cell.hash)?;
    set_if(value, "last_touched", &mut cell.last_touched)?;
    Ok(cell)
}

fn cell_json(cell: &AtomHashCell) -> Value {
    json!({"atoms": hexes(&cell.atoms), "hash": hex(cell.hash),
        "last_touched": hex(cell.last_touched), "add": ["function"], "delete": ["function"]})
}

fn sample_json(sample: &InterpolationSample) -> Value {
    json!({"position_horizontal": hex(sample.position_horizontal),
        "position_vertical": hex(sample.position_vertical), "t": hex(sample.time)})
}

fn interpolation(value: &Value) -> ReplayResult<Option<Vec<InterpolationSample>>> {
    if is_undefined(value) {
        return Ok(None);
    }
    Ok(Some(list(value, |sample| {
        let mut loaded = InterpolationSample::default();
        set_if(
            sample,
            "position_horizontal",
            &mut loaded.position_horizontal,
        )?;
        set_if(sample, "position_vertical", &mut loaded.position_vertical)?;
        set_if(sample, "t", &mut loaded.time)?;
        Ok(loaded)
    })?))
}

fn door(value: &Value) -> ReplayResult<Door> {
    let mut door = Door::default();
    set_if(value, "position_horizontal", &mut door.position_horizontal)?;
    set_if(value, "position_vertical", &mut door.position_vertical)?;
    set_if(value, "w", &mut door.width)?;
    set_if(value, "h", &mut door.height)?;
    set_if(value, "tox", &mut door.tox)?;
    set_if(value, "toy", &mut door.toy)?;
    Ok(door)
}

fn projectile(value: &Value) -> ReplayResult<Option<Projectile>> {
    if value.is_null() {
        return Ok(None);
    }
    let mut projectile = Projectile::default();
    set_if(value, "current_frame", &mut projectile.current_frame)?;
    set_if(value, "life", &mut projectile.life)?;
    set_if(value, "maxbulletlife", &mut projectile.maxbulletlife)?;
    set_if(value, "master", &mut projectile.master)?;
    set_if(value, "attached", &mut projectile.attached)?;
    set_flag_if(value, "visible", &mut projectile.visible)?;
    Ok(Some(projectile))
}

fn gun(value: &Value) -> ReplayResult<Gun> {
    let mut gun = Gun::default();
    set_if(value, "picken_by", &mut gun.picken_by)?;
    set_flag_if(value, "io", &mut gun.io)?;
    set_flag_if(value, "forcars", &mut gun.forcars)?;
    set_if(value, "position_horizontal", &mut gun.position_horizontal)?;
    set_if(value, "position_vertical", &mut gun.position_vertical)?;
    Ok(gun)
}

/// Mutable number globals by snapshot name.
fn numbers<'state>(
    state: &'state mut State,
    world: &'state mut World,
) -> Vec<(&'static str, &'state mut f64)> {
    vec![
        ("gspeed", &mut state.gspeed),
        ("gspeed2", &mut state.gspeed2),
        ("thispulspeed", &mut state.thispulspeed),
        ("mp_myid", &mut state.mp_myid),
        ("xx", &mut state.xx),
        ("yy", &mut state.yy),
        ("i2", &mut state.i2),
        ("i", &mut state.loop_index),
        ("i3", &mut state.i3),
        ("i5", &mut state.i5),
        ("cr_i4", &mut state.cr_i4),
        ("crjoint_cycle", &mut state.crjoint_cycle),
        ("pulscur", &mut state.pulscur),
        ("pulsmax", &mut state.pulsmax),
        ("nextpuli", &mut state.nextpuli),
        ("cx", &mut state.cx),
        ("cy", &mut state.cy),
        ("horizontal_contact", &mut state.horizontal_contact),
        ("vertical_contact", &mut state.vertical_contact),
        ("atotal", &mut state.atotal),
        ("blood_effect_timer", &mut state.blood_effect_timer),
        ("lite_phys_from", &mut state.lite_phys_from),
        ("extra_low_mult", &mut state.extra_low_mult),
        ("fps_last", &mut state.fps_last),
        ("owner_base_players", &mut state.owner_base_players),
        ("owner_range", &mut state.owner_range),
        ("owner_base_projectiles", &mut state.owner_base_projectiles),
        ("owner_base_guns", &mut state.owner_base_guns),
        ("owner_base_barrels", &mut state.owner_base_barrels),
        ("owner_base_vehicles", &mut state.owner_base_vehicles),
        ("pushstotal", &mut state.pushstotal),
        ("g_maxy", &mut state.g_maxy),
        ("gravity", &mut state.gravity),
        ("render_min_x", &mut state.render_min_x),
        ("render_max_x", &mut state.render_max_x),
        ("render_min_y", &mut state.render_min_y),
        ("render_max_y", &mut state.render_max_y),
        ("watertotal", &mut state.watertotal),
        ("f_min", &mut state.f_min),
        ("doorstotal", &mut state.doorstotal),
        ("retux", &mut state.retux),
        ("retuy", &mut state.retuy),
        (
            "global_fall_sensitivity_mult",
            &mut state.global_fall_sensitivity_mult,
        ),
        ("game_mode", &mut state.game_mode),
        (
            "global_fall_damage_mult",
            &mut state.global_fall_damage_mult,
        ),
        (
            "global_fall_damage_mult_limbs",
            &mut state.global_fall_damage_mult_limbs,
        ),
        ("body_hit", &mut state.body_hit),
        ("head_hit", &mut state.head_hit),
        ("arms_hit", &mut state.arms_hit),
        ("legs_hit", &mut state.legs_hit),
        ("dying_after", &mut state.dying_after),
        ("wall_hit", &mut state.wall_hit),
        ("mp_myspecials_total", &mut state.mp_myspecials_total),
        ("chtotal", &mut world.chains.chtotal),
        ("phys_stress", &mut world.chains.phys_stress),
        (
            "atom_hash_cell_size",
            &mut world.atom_hash.atom_hash_cell_size,
        ),
    ]
}

/// Mutable boolean globals by snapshot name.
fn flags<'state>(
    state: &'state mut State,
    world: &'state mut World,
) -> Vec<(&'static str, &'state mut bool)> {
    vec![
        ("mp_mode", &mut state.mp_mode),
        ("ok", &mut state.ok),
        ("debug_mode", &mut state.debug_mode),
        ("lite_phys_tim", &mut state.lite_phys_tim),
        ("lite_phys", &mut state.lite_phys),
        (
            "UNLIMITED_SCREEN_REFRESH_RATE",
            &mut state.unlimited_screen_refresh_rate,
        ),
        ("system_non_stop", &mut state.system_non_stop),
        ("ragdoll_collide", &mut state.ragdoll_collide),
        ("violence", &mut state.violence),
        ("f_ok", &mut state.f_ok),
        ("pres_ok", &mut state.pres_ok),
        ("pres_left", &mut state.pres_left),
        ("pres_right", &mut state.pres_right),
        ("pres_top", &mut state.pres_top),
        ("pres_bottom", &mut state.pres_bottom),
        ("mp_spectator", &mut state.mp_spectator),
        ("apply_remote_impulses", &mut state.apply_remote_impulses),
        ("pro_bots", &mut state.pro_bots),
        ("nextpulf", &mut state.nextpulf),
        ("phys_got_stress", &mut world.chains.phys_got_stress),
        ("limb_breaking_allowed", &mut state.limb_breaking_allowed),
        ("casual_mode", &mut state.casual_mode),
        ("mp_app", &mut state.mp_app),
        ("strict_mode", &mut state.strict_mode),
        ("hints", &mut state.hints),
    ]
}

/// Mutable number arrays by snapshot name.
fn arrays<'state>(
    state: &'state mut State,
    world: &'state mut World,
) -> Vec<(&'static str, &'state mut Vec<f64>)> {
    let atoms = &mut world.atoms;
    vec![
        ("ch_p", &mut world.chains.ch_p),
        ("ch_c", &mut world.chains.ch_c),
        ("chdef", &mut world.chains.chdef),
        ("chdamp", &mut world.chains.chdamp),
        ("chtypa", &mut world.chains.chtypa),
        ("ax", &mut atoms.ax),
        ("ay", &mut atoms.ay),
        ("lax", &mut atoms.lax),
        ("lay", &mut atoms.lay),
        ("atox", &mut atoms.atox),
        ("atoy", &mut atoms.atoy),
        ("aof", &mut atoms.aof),
        ("arad", &mut atoms.arad),
        ("amat", &mut atoms.amat),
        ("ainwater_shape", &mut atoms.ainwater_shape),
        ("ablood", &mut atoms.ablood),
        ("atom_hash_keys", &mut world.atom_hash.atom_hash_keys),
        ("pushx", &mut world.pushers.pushx),
        ("pushy", &mut world.pushers.pushy),
        ("pushw", &mut world.pushers.pushw),
        ("pushh", &mut world.pushers.pushh),
        ("pushtox", &mut world.pushers.pushtox),
        ("pushtoy", &mut world.pushers.pushtoy),
        ("wax", &mut world.water.wax),
        ("way", &mut world.water.way),
        ("waw", &mut world.water.waw),
        ("wah", &mut world.water.wah),
        ("boxx", &mut state.spatial.boxx),
        ("boxy", &mut state.spatial.boxy),
        ("boxw", &mut state.spatial.boxw),
        ("boxh", &mut state.spatial.boxh),
    ]
}

/// Mutable mixed arrays by snapshot name.
fn mixed(world: &mut World) -> Vec<(&'static str, &mut Vec<ScriptValue>)> {
    vec![
        ("chio", &mut world.chains.chio),
        ("aio", &mut world.atoms.aio),
        ("aactive", &mut world.atoms.aactive),
        ("atim", &mut world.atoms.atim),
        ("wa_friction", &mut world.water.wa_friction),
    ]
}

/// Load every global of `globals` this file knows into the state.
fn load(globals: &Value, state: &mut State, world: &mut World) -> ReplayResult<()> {
    for (key, target) in numbers(state, world) {
        set_if(globals, key, target)?;
    }
    for (key, target) in flags(state, world) {
        set_flag_if(globals, key, target)?;
    }
    for (key, target) in arrays(state, world) {
        if let Some(value) = globals.get(key) {
            *target = list(value, number)?;
        }
    }
    for (key, target) in mixed(world) {
        if let Some(value) = globals.get(key) {
            *target = list(value, script_value)?;
        }
    }
    let atoms = &mut world.atoms;
    if let Some(value) = globals.get("around") {
        atoms.around = list(value, flag)?;
    }
    if let Some(value) = globals.get("ainwater") {
        atoms.ainwater = list(value, flag)?;
    }
    if let Some(value) = globals.get("acollided") {
        atoms.acollided = list(value, optional_number)?;
    }
    if let Some(value) = globals.get("effcolor") {
        state.effcolor = optional_number(value)?;
    }
    if let Some(value) = globals.get("offset_balance") {
        state.offset_balance = optional_number(value)?;
    }
    if let Some(value) = globals.get("temp_coef") {
        state.temp_coef = optional_number(value)?;
    }
    if let Some(value) = globals.get("atom_near_boxes") {
        let boxes = if is_undefined(value) {
            None
        } else {
            Some(list(value, index)?)
        };
        state.atom_near_boxes = boxes;
    }
    if let Some(value) = globals.get("doors") {
        state.doors = list(value, door)?;
    }
    if let Some(value) = globals.get("mens") {
        world.mens = list(value, player)?;
    }
    if let Some(value) = globals.get("puls") {
        world.puls = list(value, projectile)?;
    }
    if let Some(value) = globals.get("guns") {
        world.guns = list(value, gun)?;
    }
    if let Some(value) = globals.get("barrels") {
        world.barrels = list(value, |barrel| {
            Ok(Barrel {
                hea: number(field(barrel, "hea")?)?,
                ..Barrel::default()
            })
        })?
        .into();
    }
    if let Some(value) = globals.get("vehicles") {
        world.vehicles = list(value, |vehicle| {
            Ok(Vehicle {
                hea: number(field(vehicle, "hea")?)?,
                ..Vehicle::default()
            })
        })?;
    }
    if let Some(value) = globals.get("atom_interpolation_samples") {
        world.atom_interpolation_samples = list(value, interpolation)?;
    }
    if let Some(value) = globals.get("atom_first_position_corrections") {
        world.atom_first_position_corrections = list(value, |correction| {
            Ok(PositionCorrection {
                atom: number(field(correction, "a")?)?,
                position_horizontal: number(field(correction, "position_horizontal")?)?,
                position_vertical: number(field(correction, "position_vertical")?)?,
            })
        })?;
    }
    if let Some(value) = globals.get("atom_hash_cells") {
        let hash = &mut world.atom_hash;
        hash.cells.clear();
        hash.atom_hash_cells.clear();
        for entry in field(value, "entries")?
            .as_array()
            .ok_or("missing entries")?
        {
            let key = number(entry.get(0).ok_or("missing key")?)?;
            hash.atom_hash_cells.push((key, hash.cells.len()));
            hash.cells.push(cell(entry.get(1).ok_or("missing cell")?)?);
        }
    }
    if let Some(value) = globals.get("emptied_atom_hash_cells") {
        let hash = &mut world.atom_hash;
        hash.emptied_atom_hash_cells.clear();
        for emptied in value.as_array().ok_or("missing emptied cells")? {
            let wanted = cell(emptied)?;
            let found = hash
                .atom_hash_cells
                .iter()
                .map(|(_, cell)| *cell)
                .find(|cell| {
                    hash.cells
                        .get(*cell)
                        .is_some_and(|candidate| candidate == &wanted)
                });
            let cell = if let Some(cell) = found {
                cell
            } else {
                hash.cells.push(wanted);
                hash.cells.len() - 1
            };
            hash.emptied_atom_hash_cells.push(cell);
        }
    }
    Ok(())
}

/// Every global this file knows, under its snapshot name.
fn produce(state: &mut State, world: &mut World) -> ReplayResult<Map<String, Value>> {
    let mut globals = Map::new();
    for (key, value) in numbers(state, world) {
        globals.insert(key.to_owned(), hex(*value));
    }
    for (key, value) in flags(state, world) {
        globals.insert(key.to_owned(), json!(*value));
    }
    for (key, value) in arrays(state, world) {
        globals.insert(key.to_owned(), hexes(value));
    }
    for (key, value) in mixed(world) {
        globals.insert(
            key.to_owned(),
            Value::Array(value.iter().copied().map(script_json).collect()),
        );
    }
    let atoms = &world.atoms;
    globals.insert("mp_gamestate".to_owned(), hex(state.mp_gamestate()));
    globals.insert("around".to_owned(), json!(atoms.around));
    globals.insert("ainwater".to_owned(), json!(atoms.ainwater));
    globals.insert(
        "acollided".to_owned(),
        Value::Array(atoms.acollided.iter().copied().map(optional_json).collect()),
    );
    globals.insert("effcolor".to_owned(), optional_json(state.effcolor));
    globals.insert(
        "offset_balance".to_owned(),
        optional_json(state.offset_balance),
    );
    globals.insert("temp_coef".to_owned(), optional_json(state.temp_coef));
    let near = match &state.atom_near_boxes {
        None => json!(["undefined"]),
        Some(boxes) => Value::Array(
            boxes
                .iter()
                .map(|entry| usize_hex(*entry))
                .collect::<ReplayResult<_>>()?,
        ),
    };
    globals.insert("atom_near_boxes".to_owned(), near);
    globals.insert(
        "doors".to_owned(),
        Value::Array(
            state
                .doors
                .iter()
                .map(|door| {
                    json!({"position_horizontal": hex(door.position_horizontal),
                    "position_vertical": hex(door.position_vertical), "w": hex(door.width),
                    "h": hex(door.height), "tox": hex(door.tox), "toy": hex(door.toy)})
                })
                .collect(),
        ),
    );
    globals.insert(
        "mens".to_owned(),
        Value::Array(world.mens.iter().map(player_json).collect()),
    );
    globals.insert(
        "puls".to_owned(),
        Value::Array(
            world
                .puls
                .iter()
                .map(|slot| match slot {
                    None => Value::Null,
                    Some(projectile) => json!({"current_frame": hex(projectile.current_frame),
                        "life": hex(projectile.life), "maxbulletlife": hex(projectile.maxbulletlife),
                        "master": hex(projectile.master), "attached": hex(projectile.attached),
                        "visible": projectile.visible}),
                })
                .collect(),
        ),
    );
    globals.insert(
        "guns".to_owned(),
        Value::Array(
            world
                .guns
                .iter()
                .map(|gun| {
                    json!({"picken_by": hex(gun.picken_by), "io": gun.io, "forcars": gun.forcars,
                    "position_horizontal": hex(gun.position_horizontal),
                    "position_vertical": hex(gun.position_vertical)})
                })
                .collect(),
        ),
    );
    globals.insert(
        "barrels".to_owned(),
        Value::Array(
            world
                .barrels
                .iter()
                .flatten()
                .map(|barrel| json!({"hea": hex(barrel.hea)}))
                .collect(),
        ),
    );
    globals.insert(
        "vehicles".to_owned(),
        Value::Array(
            world
                .vehicles
                .iter()
                .map(|vehicle| json!({"hea": hex(vehicle.hea)}))
                .collect(),
        ),
    );
    globals.insert(
        "atom_interpolation_samples".to_owned(),
        Value::Array(
            world
                .atom_interpolation_samples
                .iter()
                .map(|slot| match slot {
                    None => json!(["undefined"]),
                    Some(samples) => Value::Array(samples.iter().map(sample_json).collect()),
                })
                .collect(),
        ),
    );
    globals.insert(
        "atom_first_position_corrections".to_owned(),
        Value::Array(
            world
                .atom_first_position_corrections
                .iter()
                .map(|correction| {
                    json!({"a": hex(correction.atom),
                    "position_horizontal": hex(correction.position_horizontal),
                    "position_vertical": hex(correction.position_vertical)})
                })
                .collect(),
        ),
    );
    let hash = &world.atom_hash;
    let cell_at = |index: usize| -> ReplayResult<Value> {
        Ok(cell_json(hash.cells.get(index).ok_or("missing cell")?))
    };
    globals.insert(
        "atom_hash_cells".to_owned(),
        json!({"entries": hash
            .atom_hash_cells
            .iter()
            .map(|(key, index)| Ok(json!([hex(*key), cell_at(*index)?])))
            .collect::<ReplayResult<Vec<_>>>()?}),
    );
    globals.insert(
        "emptied_atom_hash_cells".to_owned(),
        Value::Array(
            hash.emptied_atom_hash_cells
                .iter()
                .map(|index| cell_at(*index))
                .collect::<ReplayResult<_>>()?,
        ),
    );
    globals.insert(
        "shared_empty_atom_hash_cell".to_owned(),
        json!({"atoms": hexes(&hash.shared_empty_atom_hash_cell), "delete": ["function"]}),
    );
    globals.insert(
        "MAX_INTERPOLATION_SAMPLES".to_owned(),
        usize_hex(MAX_INTERPOLATION_SAMPLES)?,
    );
    globals.insert(
        "MAX_INTERPOLATION_MORPH".to_owned(),
        hex(MAX_INTERPOLATION_MORPH),
    );
    Ok(globals)
}

/// A clip's display parent, which `dispose_projectile` removes the clip
/// from: display only.
const DISPLAY_PARENT: &str = "parent";

/// Compare a recorded value with a produced one, reporting the path, the
/// expected and the actual value; numbers print as binary64 bits. A
/// clip's display parent and its methods are left out.
fn compare(label: &str, path: &str, expected: &Value, actual: &Value) -> ReplayResult<()> {
    match (expected, actual) {
        (Value::Array(wanted), Value::Array(produced)) => {
            assert_eq!(
                wanted.len(),
                produced.len(),
                "{label} {path} length expected {}, actual {}",
                wanted.len(),
                produced.len()
            );
            for (position, (wanted, produced)) in wanted.iter().zip(produced).enumerate() {
                compare(label, &format!("{path}[{position}]"), wanted, produced)?;
            }
        }
        (Value::Object(wanted), Value::Object(produced)) => {
            for (key, wanted) in wanted {
                if key == DISPLAY_PARENT || wanted == &json!(["function"]) {
                    continue;
                }
                let produced = produced
                    .get(key)
                    .ok_or_else(|| format!("{label} {path}.{key} is not modelled"))?;
                compare(label, &format!("{path}.{key}"), wanted, produced)?;
            }
        }
        _ => assert_eq!(
            expected, actual,
            "{label} {path} expected {expected}, actual {actual}"
        ),
    }
    Ok(())
}

/// Compare every recorded global. Globals recorded as `undefined` before
/// the call that the call never wrote stay `undefined`.
fn compare_globals(
    label: &str,
    input: &Value,
    expected: &Value,
    produced: &Map<String, Value>,
    skipped: &BTreeSet<&str>,
) -> ReplayResult<()> {
    for (key, wanted) in expected.as_object().ok_or("missing globals")? {
        if skipped.contains(key.as_str()) {
            continue;
        }
        let actual = produced
            .get(key)
            .ok_or_else(|| format!("{label} global {key} is not modelled"))?;
        let was_undefined = input.get(key).is_some_and(is_undefined);
        if was_undefined && is_undefined(wanted) {
            continue;
        }
        compare(label, key, wanted, actual)?;
    }
    Ok(())
}

fn label(sample: &Value) -> ReplayResult<String> {
    Ok(text(sample, "label")?.to_owned())
}

/// Grid, boxes and doors shared by every reader in a capture directory.
fn load_world(sample: &Value, state: &mut State) -> ReplayResult<()> {
    let world = field(sample, "world")?;
    if world.is_null() {
        return Ok(());
    }
    state.spatial = SpatialIndex {
        boxx: list(field(world, "boxx")?, number)?,
        boxy: list(field(world, "boxy")?, number)?,
        boxw: list(field(world, "boxw")?, number)?,
        boxh: list(field(world, "boxh")?, number)?,
        near_box_bsp_left: number(field(world, "near_box_bsp_left")?)?,
        near_box_bsp_top: number(field(world, "near_box_bsp_top")?)?,
        near_box_bsp_stepsize: number(field(world, "near_box_bsp_stepsize")?)?,
        near_box_bsp_width: number(field(world, "near_box_bsp_width")?)?,
        near_box_bsp_height: number(field(world, "near_box_bsp_height")?)?,
        near_box_bsp: list(field(world, "near_box_bsp")?, |column| {
            list(column, |row| list(row, index))
        })?,
        near_box_bsp_empty: list(field(world, "near_box_bsp_empty")?, index)?,
    };
    state.doors = list(field(world, "doors")?, door)?;
    state.doorstotal = number(field(world, "doorstotal")?)?;
    Ok(())
}

fn load_lite(sample: &Value, state: &mut State) -> ReplayResult<()> {
    let lite = field(sample, "lite")?;
    if lite.is_null() {
        return Err(format!("{} has no recorded lite_phys", label(sample)?).into());
    }
    state.lite_phys = flag(field(lite, "lite_phys")?)?;
    Ok(())
}

fn globals<'data>(sample: &'data Value, side: &str) -> ReplayResult<&'data Value> {
    field(field(sample, side)?, "globals")
}

fn arguments<'data>(sample: &'data Value, side: &str) -> ReplayResult<&'data Value> {
    field(field(sample, side)?, "args")
}

fn argument(sample: &Value, side: &str, position: usize) -> ReplayResult<f64> {
    number(
        arguments(sample, side)?
            .get(position)
            .ok_or_else(|| format!("missing argument {position}"))?,
    )
}

#[test]
fn replay_physics2() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut stream = samples("physics2")?;
    for sample in &mut stream {
        let sample = sample?;
        let label = label(&sample)?;
        let mut state = State::default();
        let mut world = World::default();
        load_world(&sample, &mut state)?;
        load_lite(&sample, &mut state)?;
        let input = globals(&sample, "input")?;
        load(input, &mut state, &mut world)?;
        pb2_game::constraint::physics2(&mut state, &mut world)
            .ok_or_else(|| format!("{label} missing atom or constraint"))?;
        assert!(is_undefined(field(&sample, "returned")?), "{label} return");
        let produced = produce(&mut state, &mut world)?;
        compare_globals(
            &label,
            input,
            globals(&sample, "output")?,
            &produced,
            &BTreeSet::new(),
        )?;
        count += 1;
    }
    stream.finish()?;
    assert!(count > 0 || evidence::skipped(), "no physics2 snapshots");
    Ok(())
}

/// Load the entry globals of a sample and give the state, the world and
/// the produced globals after `call`, compared with the exit globals.
fn replay(
    root: &str,
    mut call: impl FnMut(&Value, &str, &mut State, &mut World) -> ReplayResult<()>,
) -> ReplayResult<usize> {
    let mut count = 0_usize;
    let mut stream = samples(root)?;
    for sample in &mut stream {
        let sample = sample?;
        let label = label(&sample)?;
        let mut state = State::default();
        let mut world = World::default();
        let input = globals(&sample, "input")?;
        load(input, &mut state, &mut world)?;
        call(&sample, &label, &mut state, &mut world)?;
        let produced = produce(&mut state, &mut world)?;
        compare_globals(
            &label,
            input,
            globals(&sample, "output")?,
            &produced,
            &BTreeSet::new(),
        )?;
        count += 1;
    }
    stream.finish()?;
    Ok(count)
}

#[test]
fn replay_atom_hash_key() -> ReplayResult<()> {
    let count = replay("atom_hash_key", |sample, label, _, world| {
        let returned = world
            .atom_hash
            .atom_hash_key(argument(sample, "input", 0)?, argument(sample, "input", 1)?);
        compare(label, "return", field(sample, "returned")?, &hex(returned))
    })?;
    assert!(
        count > 0 || evidence::skipped(),
        "no atom_hash_key snapshots"
    );
    Ok(())
}

#[test]
fn replay_atom_hash_cell() -> ReplayResult<()> {
    let count = replay("atom_hash_cell", |sample, label, state, world| {
        let atom = match arguments(sample, "input")?.get(1) {
            Some(value) => number(value)?,
            None => NO_ATOM,
        };
        let cell = world
            .atom_hash
            .atom_hash_cell(argument(sample, "input", 0)?, atom, state.fps_last)
            .ok_or_else(|| format!("{label} add on the shared cell"))?;
        let returned = match cell {
            CellRef::SharedEmpty => json!({"atoms": [], "delete": ["function"]}),
            CellRef::Cell(index) => {
                cell_json(world.atom_hash.cells.get(index).ok_or("missing cell")?)
            }
        };
        compare(label, "return", field(sample, "returned")?, &returned)
    })?;
    assert!(
        count > 0 || evidence::skipped(),
        "no atom_hash_cell snapshots"
    );
    Ok(())
}

#[test]
fn replay_get_atom_original_position() -> ReplayResult<()> {
    let count = replay("get_atom_original_position", |sample, label, _, world| {
        let returned =
            pb2_game::atom_life::get_atom_original_position(world, argument(sample, "input", 0)?);
        let returned = match returned {
            None => Value::Null,
            Some(correction) => json!({"a": hex(correction.atom),
                "position_horizontal": hex(correction.position_horizontal),
                "position_vertical": hex(correction.position_vertical)}),
        };
        compare(label, "return", field(sample, "returned")?, &returned)
    })?;
    assert!(
        count > 0 || evidence::skipped(),
        "no get_atom_original_position snapshots"
    );
    Ok(())
}

#[test]
fn replay_interpolated_atom_position() -> ReplayResult<()> {
    let count = replay(
        "interpolated_atom_position",
        |sample, label, state, world| {
            let target = arguments(sample, "input")?.get(2).ok_or("missing point")?;
            let mut point = Point {
                position_horizontal: number(field(target, "position_horizontal")?)?,
                position_vertical: number(field(target, "position_vertical")?)?,
            };
            pb2_game::interpolation::interpolated_atom_position(
                state,
                world,
                argument(sample, "input", 0)?,
                argument(sample, "input", 1)?,
                &mut point,
            )
            .ok_or_else(|| format!("{label} missing position"))?;
            let produced = json!({"position_horizontal": hex(point.position_horizontal),
            "position_vertical": hex(point.position_vertical)});
            let exit = arguments(sample, "output")?
                .get(2)
                .ok_or("missing exit point")?;
            compare(label, "argument 2", exit, &produced)?;
            compare(label, "return", field(sample, "returned")?, &produced)?;
            for position in 0..2 {
                compare(
                    label,
                    &format!("argument {position}"),
                    &hex(argument(sample, "output", position)?),
                    &hex(argument(sample, "input", position)?),
                )?;
            }
            Ok(())
        },
    )?;
    assert!(
        count > 0 || evidence::skipped(),
        "no interpolated_atom_position snapshots"
    );
    Ok(())
}

#[test]
fn replay_push_atom_interpolation_sample() -> ReplayResult<()> {
    let count = replay(
        "push_atom_interpolation_sample",
        |sample, label, _, world| {
            pb2_game::interpolation::push_atom_interpolation_sample(
                world,
                argument(sample, "input", 0)?,
                argument(sample, "input", 1)?,
            )
            .ok_or_else(|| format!("{label} missing position"))?;
            compare(
                label,
                "return",
                field(sample, "returned")?,
                &json!(["undefined"]),
            )
        },
    )?;
    assert!(
        count > 0 || evidence::skipped(),
        "no push_atom_interpolation_sample snapshots"
    );
    Ok(())
}

/// The caller records only its own globals; the samples it changes come
/// from the first and last push of the tick. Positions come from the first
/// push; the samples are compared only when every push of the tick was
/// recorded.
#[test]
fn replay_record_atom_interpolation() -> ReplayResult<()> {
    let count = replay(
        "record_atom_interpolation",
        |sample, label, state, world| {
            load_lite(sample, state)?;
            let calls = field(sample, "calls")?;
            let pushes = number_of(calls, "count")?;
            let is_complete = flag(field(calls, "complete")?)?;
            if pushes > 0 {
                let first = field(field(calls, "first")?, "globals")?;
                load(first, state, world)?;
            }
            pb2_game::interpolation::record_atom_interpolation(
                state,
                world,
                argument(sample, "input", 0)?,
            )
            .ok_or_else(|| format!("{label} missing position"))?;
            compare(
                label,
                "return",
                field(sample, "returned")?,
                &json!(["undefined"]),
            )?;
            if pushes > 0 && is_complete {
                let last = field(field(calls, "last")?, "globals")?;
                let produced = produce(state, world)?;
                compare(
                    label,
                    "atom_interpolation_samples",
                    field(last, "atom_interpolation_samples")?,
                    produced
                        .get("atom_interpolation_samples")
                        .ok_or("missing samples")?,
                )?;
            }
            Ok(())
        },
    )?;
    assert!(
        count > 0 || evidence::skipped(),
        "no record_atom_interpolation snapshots"
    );
    Ok(())
}

fn number_of(object: &Value, key: &str) -> ReplayResult<u64> {
    field(object, key)?
        .as_u64()
        .ok_or_else(|| format!("{key} is not a count").into())
}

/// Copy the globals a callee records and its caller does not.
fn load_missing(
    caller: &Value,
    recorded: &Value,
    state: &mut State,
    world: &mut World,
) -> ReplayResult<()> {
    let mut missing = Map::new();
    for (key, value) in recorded.as_object().ok_or("missing callee globals")? {
        if caller.get(key).is_none() {
            missing.insert(key.clone(), value.clone());
        }
    }
    load(&Value::Object(missing), state, world)
}

/// Fill the character and projectile fields physics does not record from
/// the first `phys_hit` call of the tick.
fn merge_objects(caller: &Value, recorded: &Value, key: &str) -> ReplayResult<Option<Value>> {
    let (Some(mine), Some(theirs)) = (caller.get(key), recorded.get(key)) else {
        return Ok(None);
    };
    let mine = mine.as_array().ok_or("expected array")?;
    let theirs = theirs.as_array().ok_or("expected array")?;
    assert_eq!(
        mine.len(),
        theirs.len(),
        "{key} length differs between callers"
    );
    let merged = mine
        .iter()
        .zip(theirs)
        .map(|(mine, theirs)| match (mine, theirs) {
            (Value::Object(mine), Value::Object(theirs)) => {
                let mut object = theirs.clone();
                object.extend(mine.clone());
                Value::Object(object)
            }
            _ => mine.clone(),
        })
        .collect();
    Ok(Some(Value::Array(merged)))
}

/// Lines of `effect` and `flow_at` that call `Math.random`: the bullets,
/// which run after physics in the same tick, draw there too, so physics
/// may leave such draws in the queue.
const LATER_EFFECT_SITES: [Site; 33] = [
    Site::LaterEffectDraw1,
    Site::LaterEffectDraw2,
    Site::LaterEffectDraw3,
    Site::LaterEffectDraw4,
    Site::LaterEffectDraw5,
    Site::LaterEffectDraw6,
    Site::LaterEffectDraw7,
    Site::LaterEffectDraw8,
    Site::LaterEffectDraw9,
    Site::LaterEffectDraw10,
    Site::LaterEffectDraw11,
    Site::LaterEffectDraw12,
    Site::LaterEffectDraw13,
    Site::LaterEffectDraw14,
    Site::LaterEffectDraw15,
    Site::LaterEffectDraw16,
    Site::LaterEffectDraw17,
    Site::LaterEffectDraw18,
    Site::LaterEffectDraw19,
    Site::LaterEffectDraw20,
    Site::LaterEffectDraw21,
    Site::LaterEffectDraw22,
    Site::LaterEffectDraw23,
    Site::LaterEffectDraw24,
    Site::LaterEffectDraw25,
    Site::LaterEffectDraw26,
    Site::LaterEffectDraw27,
    Site::LaterEffectDraw28,
    Site::LaterEffectDraw29,
    Site::LaterEffectDraw30,
    Site::LaterEffectDraw31,
    Site::LaterEffectDraw32,
    Site::LaterEffectDraw33,
];

/// Physics draws first in a tick: its queue holds the draws at `phys_hit`'s
/// sites and the pain line, and those at the sites of `effect` and
/// `flow_at` before `player_logic`'s first. The bullets run between them
/// and call `effect` too: a sample may leave those of its draws, at
/// [`LATER_EFFECT_SITES`] only.
#[test]
fn replay_physics() -> ReplayResult<()> {
    let mut later_flows = 0_usize;
    let mut breaks = 0_usize;
    let mut count = 0_usize;
    let mut owed = BTreeMap::<String, usize>::new();
    let mut stream = samples("physics")?;
    for sample in &mut stream {
        let sample = sample?;
        let label = label(&sample)?;
        let mut state = State::default();
        let mut world = World::default();
        load_world(&sample, &mut state)?;
        load_lite(&sample, &mut state)?;
        let input = globals(&sample, "input")?;
        let calls = field(&sample, "calls")?;
        assert!(
            flag(field(calls, "once")?)?,
            "{label} calls physics twice in a tick"
        );
        let solver = field(calls, "physics2")?;
        if solver.is_null() {
            return Err(format!("{label} has no physics2 snapshot").into());
        }
        let collision = field(calls, "phys_hit")?;
        let pain = field(calls, "hurt")?;
        let mut entry = input.clone();
        for (callee, keys) in [(collision, ["mens", "puls"]), (pain, ["mens", "puls"])] {
            if callee.is_null() {
                continue;
            }
            let recorded = globals(callee, "input")?;
            for key in keys {
                let current = entry.clone();
                if let Some(merged) = merge_objects(&current, recorded, key)? {
                    entry
                        .as_object_mut()
                        .ok_or("missing globals")?
                        .insert(key.to_owned(), merged);
                }
            }
        }
        load(&entry, &mut state, &mut world)?;
        load_missing(input, globals(solver, "input")?, &mut state, &mut world)?;
        if !collision.is_null() {
            load_missing(input, globals(collision, "input")?, &mut state, &mut world)?;
        }
        if !pain.is_null() {
            let mut known = input.clone();
            if !collision.is_null() {
                for (key, value) in globals(collision, "input")?
                    .as_object()
                    .ok_or("missing globals")?
                {
                    known
                        .as_object_mut()
                        .ok_or("missing globals")?
                        .entry(key.clone())
                        .or_insert_with(|| value.clone());
                }
            }
            load_missing(&known, globals(pain, "input")?, &mut state, &mut world)?;
        }
        let date_now = number(field(&sample, "clock")?)?;
        let shown = field(calls, "effect")?;
        if !shown.is_null() {
            load_view(globals(shown, "input")?, &mut state)?;
        }
        let corrections = field(calls, "original_position")?;
        if !corrections.is_null() {
            load_missing(
                input,
                globals(corrections, "input")?,
                &mut state,
                &mut world,
            )?;
        }
        assert!(
            !(state.mp_mode && state.lite_phys),
            "{label} traces lines against boxestotal, which is not recorded"
        );
        let draws = field(&sample, "draws")?;
        if !draws.is_null() {
            state.draws = list(draws, number)?.into();
        }
        if limb_broke(input, globals(&sample, "output")?) {
            breaks += 1;
            continue;
        }
        let mut events = Events::default();
        pb2_game::integration::physics(
            &mut state,
            &mut world,
            &mut events,
            argument(&sample, "input", 0)?,
            &|| date_now,
        )
        .ok_or_else(|| format!("{label} missing object, geometry or random draw"))?;
        let sites = match sample.get("draw_sites") {
            Some(recorded) => list(recorded, |site| {
                site.as_u64()
                    .ok_or_else(|| "draw site is not a line".into())
            })?,
            None => Vec::new(),
        };
        let left = sites
            .get(sites.len().saturating_sub(state.draws.len())..)
            .ok_or("fewer sites than draws")?;
        assert!(
            left.iter().all(|site| {
                LATER_EFFECT_SITES
                    .iter()
                    .any(|known| u64::from(known.line()) == *site)
            }),
            "{label} left draws {:?} at {left:?}",
            state.draws
        );
        if !state.draws.is_empty() {
            later_flows += 1;
        }
        for event in &events.0 {
            let name = format!("{event:?}");
            let kind = name.split('(').next().unwrap_or_default().to_owned();
            if matches!(event, Event::Say(..)) {
                *owed.entry(kind).or_default() += 1;
            }
        }
        assert!(is_undefined(field(&sample, "returned")?), "{label} return");
        let mut produced = produce(&mut state, &mut world)?;
        let mut skipped = BTreeSet::new();
        if let Some(player) = state.mc.character() {
            produced.insert(
                "mc".to_owned(),
                player_json(world.mens.get(player).ok_or("missing mc")?),
            );
        } else {
            let output = globals(&sample, "output")?;
            if let (Some(before), Some(after)) = (input.get("mc"), output.get("mc")) {
                compare(&label, "mc", after, before)?;
            }
            skipped.insert("mc");
        }
        let output = globals(&sample, "output")?;
        compare_globals(&label, input, output, &produced, &skipped)?;
        let mut solver_only = Map::new();
        for (key, value) in globals(solver, "output")?
            .as_object()
            .ok_or("missing globals")?
        {
            if output.get(key).is_none() {
                solver_only.insert(key.clone(), value.clone());
            }
        }
        compare_globals(
            &label,
            globals(solver, "input")?,
            &Value::Object(solver_only),
            &produced,
            &BTreeSet::new(),
        )?;
        count += 1;
    }
    stream.finish()?;
    assert!(count > 0 || evidence::skipped(), "no physics snapshots");
    eprintln!(
        "replay_physics: {count} samples, {breaks} limb breaks skipped, \
         {later_flows} with effect draws of the bullets left, owed events {owed:?}"
    );
    Ok(())
}

#[test]
fn replay_vector_dist2_d() -> ReplayResult<()> {
    let count = replay("vector_dist2_d", |sample, label, _, _| {
        let returned = pb2_game::physics::vector_dist2_d(
            argument(sample, "input", 0)?,
            argument(sample, "input", 1)?,
        );
        compare(label, "return", field(sample, "returned")?, &hex(returned))
    })?;
    assert!(
        count > 0 || evidence::skipped(),
        "no vector_dist2_d snapshots"
    );
    Ok(())
}

/// `create_point` during play: the bodies, gibs and grenades the authored
/// bot and death scenes make. The atom hash cells it fills are not
/// recorded, so only their keys are compared. The cell size is read by the
/// key function, not by `create_point`: it is the value of its only
/// assignment, `var atom_hash_cell_size=200`.
#[test]
fn replay_create_point() -> ReplayResult<()> {
    let count = replay("create_point", |sample, label, state, world| {
        world.atom_hash.atom_hash_cell_size = ATOM_HASH_CELL_SIZE;
        let round = arguments(sample, "input")?.get(5).ok_or("missing round")?;
        let shape = pb2_game::projectile::PointShape {
            speed_horizontal: argument(sample, "input", 2)?,
            speed_vertical: argument(sample, "input", 3)?,
            radius: argument(sample, "input", 4)?,
            round: flag(round)?,
            material: argument(sample, "input", 6)?,
            owner: argument(sample, "input", 7)?,
        };
        let returned = pb2_game::projectile::create_point(
            state,
            world,
            argument(sample, "input", 0)?,
            argument(sample, "input", 1)?,
            shape,
        )
        .ok_or_else(|| format!("{label} negative owner"))?;
        compare(label, "return", field(sample, "returned")?, &hex(returned))
    })?;
    assert!(
        count > 0 || evidence::skipped(),
        "no create_point snapshots"
    );
    eprintln!("replay_create_point: {count} samples");
    Ok(())
}

/// `nextpul` when a gun fires in the authored bot scene: the next free
/// projectile slot.
#[test]
fn replay_nextpul() -> ReplayResult<()> {
    let count = replay("nextpul", |_, label, state, world| {
        let mut events = Events::default();
        pb2_game::projectile::nextpul(state, world, &mut events, &|| SEND_CLOCK)
            .ok_or_else(|| format!("{label}: the original would throw"))?;
        Ok(())
    })?;
    assert!(count > 0 || evidence::skipped(), "no nextpul snapshots");
    eprintln!("replay_nextpul: {count} samples");
    Ok(())
}

/// The clock a projectile's disposal reads only to send a multiplayer
/// removal, which no single-player sample does.
const SEND_CLOCK: f64 = f64::NAN;

/// `dispose_projectile` of the slot a firing gun takes over.
#[test]
fn replay_dispose_projectile() -> ReplayResult<()> {
    let count = replay("dispose_projectile", |sample, label, state, world| {
        let mut events = Events::default();
        pb2_game::projectile::dispose_projectile(
            state,
            world,
            &mut events,
            argument(sample, "input", 0)?,
            &|| SEND_CLOCK,
        )
        .ok_or_else(|| format!("{label}: the original would throw"))?;
        Ok(())
    })?;
    assert!(
        count > 0 || evidence::skipped(),
        "no dispose_projectile snapshots"
    );
    eprintln!("replay_dispose_projectile: {count} samples");
    Ok(())
}

/// `wake_up_atom` of the atoms a death, a pickup or a drop wakes in the
/// authored scenes. Its second argument defaults to `true`.
#[test]
fn replay_wake_up_atom() -> ReplayResult<()> {
    let count = replay("wake_up_atom", |sample, label, _, world| {
        let timer = match arguments(sample, "input")?.get(1) {
            Some(Value::Bool(false)) => pb2_game::atom_life::SleepTimer::Keep,
            _ => pb2_game::atom_life::SleepTimer::Reset,
        };
        pb2_game::atom_life::wake_up_atom(world, argument(sample, "input", 0)?, timer)
            .ok_or_else(|| format!("{label}: missing atom"))?;
        Ok(())
    })?;
    assert!(
        count > 0 || evidence::skipped(),
        "no wake_up_atom snapshots"
    );
    eprintln!("replay_wake_up_atom: {count} samples");
    Ok(())
}

/// `force_atom_sleep` in the authored scenes.
#[test]
fn replay_force_atom_sleep() -> ReplayResult<()> {
    let count = replay("force_atom_sleep", |sample, label, _, world| {
        pb2_game::atom_life::force_atom_sleep(world, argument(sample, "input", 0)?)
            .ok_or_else(|| format!("{label}: missing atom"))?;
        Ok(())
    })?;
    assert!(
        count > 0 || evidence::skipped(),
        "no force_atom_sleep snapshots"
    );
    eprintln!("replay_force_atom_sleep: {count} samples");
    Ok(())
}

/// A character's limb, head or body health went from above zero to zero
/// or below during the call, or the atom arrays grew. `hurt_nopain`,
/// which hurt calls at 16947, then breaks it: it scales the limb's atom
/// radius, changes its chains and makes atoms, which the sample records.
/// The physics samples record none of its globals
/// (`limb_breaking_allowed` first), so the replay runs it with limb
/// breaking off and skips such a sample; `replay_hurt_nopain` replays the
/// breaks.
fn limb_broke(input: &Value, output: &Value) -> bool {
    let length = |globals: &Value| globals.get("ax").and_then(Value::as_array).map(Vec::len);
    if length(input) != length(output) {
        return true;
    }
    let mens = |globals: &Value| globals.get("mens").and_then(Value::as_array).cloned();
    let (Some(before), Some(after)) = (mens(input), mens(output)) else {
        return false;
    };
    before.iter().zip(&after).any(|(earlier, later)| {
        ["hp_legs", "hp_arms", "hp_head", "hp_body"]
            .iter()
            .any(|key| {
                let health = |character: &Value| {
                    character
                        .get(*key)
                        .and_then(|value| number(value).ok())
                        .unwrap_or(f64::NAN)
                };
                health(earlier) > 0.0 && health(later) <= 0.0
            })
    })
}

/// Drop the read-only `voice` of every character, which this crate keeps
/// only as the number of pain lines.
fn without_voice(globals: &Value) -> Value {
    let mut globals = globals.clone();
    if let Some(mens) = globals.get_mut("mens").and_then(Value::as_array_mut) {
        for player in mens {
            if let Some(player) = player.as_object_mut() {
                player.remove("voice");
            }
        }
    }
    globals
}

/// Hurt draws the index of its pain line from the tick's queue, so every
/// call of a tick must be sampled. `say` is an event. Hurt makes no atom
/// itself (no `create_point` call); a call after which the atom arrays
/// are longer reached `hurt_nopain` (16273, called at 16947), which
/// splits a body. Hurt's samples record none of its globals
/// (`limb_breaking_allowed` first), so the replay runs it with limb
/// breaking off: such a call is counted and not compared, and
/// `replay_hurt_nopain` replays the breaks.
#[test]
fn replay_hurt() -> ReplayResult<()> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut count = 0_usize;
    let mut owed = BTreeMap::<String, usize>::new();
    let mut breaks = 0_usize;
    let mut stream = samples("hurt")?;
    for sample in &mut stream {
        let sample = sample?;
        let label = label(&sample)?;
        assert!(
            flag(field(&sample, "complete")?)?,
            "{label} belongs to a partly sampled run; its draws cannot be placed"
        );
        let key = (
            text(&sample, "directory")?.to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("missing tick")?,
        );
        let draws = field(&sample, "draws")?;
        let recorded_draws = if draws.is_null() {
            VecDeque::new()
        } else {
            list(draws, number)?.into()
        };
        let queue = queues.entry(key).or_insert(recorded_draws);
        let mut state = State::default();
        let mut world = World::default();
        let input = globals(&sample, "input")?;
        load(input, &mut state, &mut world)?;
        let date_now = number(field(&sample, "clock")?)?;
        state.draws = std::mem::take(queue);
        let player_index = argument(&sample, "input", 0)?;
        let power = if arguments(&sample, "input")?.get(1).is_none_or(is_undefined) {
            pb2_game::hurt::DEFAULT_HURT_POWER
        } else {
            argument(&sample, "input", 1)?
        };
        let mut events = Events::default();
        let result = pb2_game::hurt::hurt(
            &mut state,
            &mut world,
            &mut events,
            player_index,
            power,
            &|| date_now,
        );
        *queue = std::mem::take(&mut state.draws);
        result.ok_or_else(|| format!("{label} missing character, atom or random draw"))?;
        for event in &events.0 {
            let name = format!("{event:?}");
            let kind = name.split('(').next().unwrap_or_default().to_owned();
            *owed.entry(kind).or_default() += 1;
        }
        assert!(is_undefined(field(&sample, "returned")?), "{label} return");
        let output = globals(&sample, "output")?;
        let length = |globals: &Value| globals.get("ax").and_then(Value::as_array).map(Vec::len);
        let broken = length(input) != length(output);
        if broken {
            breaks += 1;
            continue;
        }
        let voices = |globals: &Value| -> Vec<Value> {
            globals
                .get("mens")
                .and_then(Value::as_array)
                .map(|mens| {
                    mens.iter()
                        .map(|player| player.get("voice").cloned().unwrap_or(Value::Null))
                        .collect()
                })
                .unwrap_or_default()
        };
        assert_eq!(voices(input), voices(output), "{label} voice changed");
        let produced = produce(&mut state, &mut world)?;
        compare_globals(
            &label,
            input,
            &without_voice(output),
            &produced,
            &BTreeSet::new(),
        )?;
        count += 1;
    }
    stream.finish()?;
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    assert!(count > 0 || evidence::skipped(), "no hurt snapshots");
    eprintln!("replay_hurt: {count} samples, {breaks} limb breaks skipped, events {owed:?}");
    Ok(())
}

/// Globals of the `hurt_nopain` samples kept as recorded: the sounds it
/// plays (`metal_gib`, `blood_leg_arm`, `blood_body`, `blood_body2`,
/// `blood_head`, `blood_head2`), the two experience tasks and the
/// darkness clip, whose `visible` the samples do not record.
const NOPAIN_ASIDE: [&str; 9] = [
    "@metal_gib",
    "@blood_leg_arm",
    "@blood_body",
    "@blood_body2",
    "@blood_head",
    "@blood_head2",
    "@legs_task",
    "@arms_task",
    "darkness",
];

/// Properties of a character the `hurt_nopain` samples record that are
/// clips (its legs, arms, body, head, toe and color transform) or its
/// nick, which only the display and `exp_task`'s unused argument read.
const NOPAIN_CLIPS: [&str; 9] = [
    "leg1",
    "leg2",
    "arm1",
    "arm2",
    "body",
    "head",
    "toe",
    "transform",
    "nickname",
];

/// The middle points of a broken body, which start `undefined`.
fn hurt_points(state: &mut State) -> [(&'static str, &mut f64); 4] {
    [
        ("hurt_x4", &mut state.hurt_x4),
        ("hurt_y4", &mut state.hurt_y4),
        ("hurt_xx2", &mut state.hurt_xx2),
        ("hurt_yy2", &mut state.hurt_yy2),
    ]
}

/// `hurt_nopain` in the authored bot and death scenes and the movement
/// scenes: bodies split into halves joined by two new atoms and two
/// constraints. Its draws are the tick's draws at its sites and at
/// `make_dying`'s, in sample order. The samples do not record `chtotal`
/// or `atotal`, which `connect` and `create_point` read: `connect` adds
/// every constraint at the end, so `chtotal` is the length of `chdef`
/// (the `connect` samples agree), and `atotal` is the length of `ax`.
#[test]
fn replay_hurt_nopain() -> ReplayResult<()> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut count = 0_usize;
    let mut splits = 0_usize;
    let mut events_seen = BTreeMap::<String, usize>::new();
    let mut stream = samples("hurt_nopain")?;
    for sample in &mut stream {
        let sample = sample?;
        let label = label(&sample)?;
        assert!(
            flag(field(&sample, "complete")?)?,
            "{label} belongs to a partly sampled run; its draws cannot be placed"
        );
        let key = (
            text(&sample, "directory")?.to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("missing tick")?,
        );
        let draws = field(&sample, "draws")?;
        let recorded_draws = if draws.is_null() {
            VecDeque::new()
        } else {
            list(draws, number)?.into()
        };
        let queue = queues.entry(key).or_insert(recorded_draws);
        let mut state = State::default();
        let mut world = World::default();
        world.atom_hash.atom_hash_cell_size = ATOM_HASH_CELL_SIZE;
        let input = globals(&sample, "input")?;
        load(input, &mut state, &mut world)?;
        for (name, target) in hurt_points(&mut state) {
            if let Some(value) = input.get(name)
                && !is_undefined(value)
            {
                *target = number(value)?;
            }
        }
        world.chains.chtotal = f64::from(u32::try_from(world.chains.chdef.len())?);
        state.atotal = f64::from(u32::try_from(world.atoms.ax.len())?);
        let atoms_before = world.atoms.ax.len();
        state.draws = std::mem::take(queue);
        let mut events = Events::default();
        let clock = number(field(&sample, "clock")?)?;
        let result = pb2_game::limb_break::hurt_nopain(
            &mut state,
            &mut world,
            &mut events,
            argument(&sample, "input", 0)?,
            &|| clock,
        );
        *queue = std::mem::take(&mut state.draws);
        result.ok_or_else(|| format!("{label} missing character, atom or random draw"))?;
        if world.atoms.ax.len() > atoms_before {
            splits += 1;
        }
        for event in &events.0 {
            let name = format!("{event:?}");
            let kind = name.split('(').next().unwrap_or_default().to_owned();
            *events_seen.entry(kind).or_default() += 1;
        }
        let output = globals(&sample, "output")?;
        let mut produced = produce(&mut state, &mut world)?;
        for (name, value) in hurt_points(&mut state) {
            produced.insert(name.to_owned(), hex(*value));
        }
        for name in NOPAIN_ASIDE {
            if let Some(value) = output.get(name) {
                assert_eq!(input.get(name), Some(value), "{label} {name} changed");
                produced.insert(name.to_owned(), value.clone());
            }
        }
        let mens = produced
            .get_mut("mens")
            .and_then(Value::as_array_mut)
            .ok_or("missing mens")?;
        let recorded = field(input, "mens")?.as_array().ok_or("missing mens")?;
        for (player, before) in mens.iter_mut().zip(recorded) {
            let fields = player.as_object_mut().ok_or("missing character")?;
            for name in NOPAIN_CLIPS {
                if let Some(value) = before.get(name) {
                    fields.insert(name.to_owned(), value.clone());
                }
            }
        }
        compare_globals(&label, input, output, &produced, &BTreeSet::new())?;
        count += 1;
    }
    stream.finish()?;
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    assert!(count > 0 || evidence::skipped(), "no hurt_nopain snapshots");
    eprintln!("replay_hurt_nopain: {count} samples, {splits} split bodies, events {events_seen:?}");
    Ok(())
}

/// `connect` of the halves of the bodies `hurt_nopain` splits in the
/// authored scenes.
#[test]
fn replay_connect() -> ReplayResult<()> {
    let count = replay("connect", |sample, label, state, world| {
        let link = pb2_game::constraint::Link {
            kind: argument(sample, "input", 2)?,
            length: argument(sample, "input", 3)?,
            stiffness: argument(sample, "input", 4)?,
        };
        let returned = pb2_game::constraint::connect(
            state,
            world,
            argument(sample, "input", 0)?,
            argument(sample, "input", 1)?,
            link,
        )
        .ok_or_else(|| format!("{label} missing atom or constraint"))?;
        compare(label, "return", field(sample, "returned")?, &hex(returned))
    })?;
    assert!(count > 0 || evidence::skipped(), "no connect snapshots");
    eprintln!("replay_connect: {count} samples");
    Ok(())
}

/// The view `effect` tests its point against and its slot count: the
/// position of `game`, `game_scale`, `screen_x`, `screen_y` and
/// `maxef`. They do not change while a tick runs, so physics, which
/// does not record them, takes them from the first `effect` call of the
/// tick.
fn load_view(globals: &Value, state: &mut State) -> ReplayResult<()> {
    let view = field(globals, "game")?;
    state.game_horizontal = number(field(view, "position_horizontal")?)?;
    state.game_vertical = number(field(view, "position_vertical")?)?;
    state.game_scale = number(field(globals, "game_scale")?)?;
    state.screen_x = number(field(globals, "screen_x")?)?;
    state.screen_y = number(field(globals, "screen_y")?)?;
    state.maxef = number(field(globals, EFFECT_SLOTS)?)?;
    Ok(())
}

/// `maxef`, the number of effect slots, by its snapshot name.
const EFFECT_SLOTS: &str = "@maxef";

/// `effect`'s table of kept kinds, `kept_kinds`, assigned only where it
/// is declared. A sample records the keys read before and after the
/// call, so the replay compares the keys both hold.
const KEPT_KINDS_TABLE: &str = "@kept_kinds";

/// The pending spawn text `character_text` by its snapshot
/// name.
const SPAWN_TEXT: &str = "@character_text";

/// The class of an effect clip by its kind.
fn effect_class(kind: f64) -> ReplayResult<EffectClass> {
    let classes = [
        EffectClass::Blood,
        EffectClass::Spark,
        EffectClass::Bubble,
        EffectClass::Splash,
        EffectClass::FireExplosion,
        EffectClass::Rail,
        EffectClass::RailTarget,
        EffectClass::FireSpark,
        EffectClass::Metal,
        EffectClass::Metal,
        EffectClass::BloodSprite,
        EffectClass::BfgExplosion,
        EffectClass::BfgExplosion,
        EffectClass::Cinetic,
        EffectClass::Teleport,
        EffectClass::UnderwaterExplosion,
        EffectClass::PlasmaExplosion,
        EffectClass::Rail2,
        EffectClass::PlasmaBarExplosion,
        EffectClass::AltBlood,
        EffectClass::SpawnText,
        EffectClass::Rail3,
        EffectClass::Rail4,
        EffectClass::Rail5,
        EffectClass::Rail6,
    ];
    let position = pb2_game::atom::slot(kind).ok_or("effect kind")?;
    Ok(*classes.get(position).ok_or("effect kind")?)
}

/// Properties of an effect clip that belong to its class or to the
/// display: its color transform and drawing, a spawn text's text clip
/// and its methods. They are kept as recorded.
const CLIP_ASIDE: [&str; 3] = ["transform", "graphics", "msgtext"];

/// An optional number property of a recorded clip.
fn clip_number(recorded: &Value, key: &str) -> ReplayResult<Option<f64>> {
    recorded.get(key).map(number).transpose()
}

/// A recorded effect slot: `null`, or a clip with the numbers `effect`
/// sets.
fn load_clip(recorded: &Value) -> ReplayResult<Option<EffectClip>> {
    if recorded.is_null() {
        return Ok(None);
    }
    let kind = number(field(recorded, "@kind")?)?;
    let mut clip = EffectClip {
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
fn clip_json(expected: &Value, clip: Option<&EffectClip>) -> ReplayResult<Value> {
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

/// A number global that may be `undefined`.
fn load_optional(globals: &Value, key: &str, target: &mut f64) -> ReplayResult<()> {
    if let Some(value) = globals.get(key)
        && !is_undefined(value)
    {
        *target = number(value)?;
    }
    Ok(())
}

/// `effect` during play: the blood of `flow_at` and the splashes of
/// atoms entering and leaving water in the authored scenes. Every slot of
/// `ef` is loaded with the numbers its clip holds and compared after the
/// call; the class's and display's properties are kept as recorded. Its
/// draws are the tick's draws at its sites, in sample order.
#[test]
fn replay_effect() -> ReplayResult<()> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut count = 0_usize;
    let mut shown = 0_usize;
    let mut kinds = BTreeMap::<String, usize>::new();
    let mut stream = samples("effect")?;
    for sample in &mut stream {
        let sample = sample?;
        let label = label(&sample)?;
        assert!(
            flag(field(&sample, "complete")?)?,
            "{label} belongs to a partly sampled run; its draws cannot be placed"
        );
        let key = (
            text(&sample, "directory")?.to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("missing tick")?,
        );
        let draws = field(&sample, "draws")?;
        let recorded_draws = if draws.is_null() {
            VecDeque::new()
        } else {
            list(draws, number)?.into()
        };
        let queue = queues.entry(key).or_insert(recorded_draws);
        let input = globals(&sample, "input")?;
        let mut state = State::default();
        let mut world = World::default();
        load_view(input, &mut state)?;
        state.ok2 = flag(field(input, "ok2")?)?;
        state.nextef = number(field(input, "nextef")?)?;
        state.plazma_game = flag(field(input, "plazma_game")?)?;
        state.effcolor = optional_number(field(input, "effcolor")?)?;
        load_optional(input, "spawn_text_for", &mut state.spawn_text_for)?;
        load_optional(input, "eftemp", &mut state.eftemp)?;
        load_optional(input, "ef_xx", &mut state.ef_xx)?;
        load_optional(input, "ef_yy", &mut state.ef_yy)?;
        let pending = field(input, SPAWN_TEXT)?.as_array().ok_or("spawn text")?;
        let pending_target = pending.get(1).ok_or("spawn text target")?;
        state.spawn_text_target = number(pending_target)?;
        let pending_text = pending.first().ok_or("spawn text")?;
        if pending_text != &hex(-1.0) {
            return Err(format!("{label}: a spawn text is pending").into());
        }
        state.ef = list(field(input, "ef")?, load_clip)?;
        world.mens = list(field(input, "mens")?, player)?;
        state.draws = std::mem::take(queue);
        let arguments = (
            argument(&sample, "input", 0)?,
            argument(&sample, "input", 1)?,
            argument(&sample, "input", 2)?,
            argument(&sample, "input", 3)?,
            argument(&sample, "input", 4)?,
        );
        let mut events = Events::default();
        let result = pb2_game::effect::effect(
            &mut state,
            &mut world,
            &mut events,
            arguments.0,
            arguments.1,
            arguments.2,
            arguments.3,
            arguments.4,
        );
        *queue = std::mem::take(&mut state.draws);
        result.ok_or_else(|| format!("{label} the original would throw or a draw is missing"))?;
        if events
            .0
            .iter()
            .any(|event| matches!(event, Event::Effect(..)))
        {
            shown += 1;
        }
        *kinds.entry(format!("{}", arguments.2)).or_default() += 1;
        let output = globals(&sample, "output")?;
        let mut produced = Map::new();
        produced.insert("ok2".to_owned(), json!(state.ok2));
        produced.insert("nextef".to_owned(), hex(state.nextef));
        for (name, value) in [
            ("spawn_text_for", state.spawn_text_for),
            ("eftemp", state.eftemp),
            ("ef_xx", state.ef_xx),
            ("ef_yy", state.ef_yy),
        ] {
            produced.insert(name.to_owned(), hex(value));
        }
        produced.insert(
            SPAWN_TEXT.to_owned(),
            json!([hex(-1.0), hex(state.spawn_text_target)]),
        );
        let wanted = field(output, "ef")?.as_array().ok_or("ef")?;
        assert_eq!(wanted.len(), state.ef.len(), "{label} ef length");
        produced.insert(
            "ef".to_owned(),
            Value::Array(
                wanted
                    .iter()
                    .zip(&state.ef)
                    .map(|(expected, clip)| clip_json(expected, clip.as_ref()))
                    .collect::<ReplayResult<_>>()?,
            ),
        );
        for (name, value) in output.as_object().ok_or("globals")? {
            if name == KEPT_KINDS_TABLE {
                for (kind, recorded) in value.as_object().ok_or("kinds")? {
                    if let Some(before) = field(input, name)?.get(kind) {
                        assert_eq!(before, recorded, "{label} {name}[{kind}] changed");
                    }
                }
                produced.insert(name.clone(), value.clone());
                continue;
            }
            if !produced.contains_key(name) {
                assert_eq!(input.get(name), Some(value), "{label} {name} changed");
                produced.insert(name.clone(), value.clone());
            }
        }
        compare_globals(&label, input, output, &produced, &BTreeSet::new())?;
        count += 1;
    }
    stream.finish()?;
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    assert!(count > 0 || evidence::skipped(), "no effect snapshots");
    eprintln!("replay_effect: {count} samples, {shown} shown, by kind {kinds:?}");
    Ok(())
}

/// Globals the `hurt_barrel` samples record that only the audio and the
/// display write and read: `play_sound`'s channel and pitch. The low
/// health beep's channel `hpbeepch` and `hurt_i4`, the loop variable of
/// the screen edges' fade in `hurt_my_player`, are compared as
/// [`HurtFeedback`], not by value.
const BARREL_AUDIO: [&str; 5] = ["last_channel", "smod", "smod2", "hpbeepch", "hurt_i4"];

/// Display properties of an effect clip made during the call that the
/// `hurt_barrel` samples record and `effect` does not set: the frame, the
/// color transform, the frame count, the drawing and the display parent.
const NEW_CLIP_DISPLAY: [&str; 5] = [
    "current_frame",
    "transform",
    "total_frames",
    "graphics",
    "parent",
];

/// Lists of objects whose fields [`produce`] models only in part: their
/// modeled fields are compared, the others kept as recorded.
const MERGED_LISTS: [&str; 5] = ["mens", "guns", "vehicles", "puls", "doors"];

/// The recorded objects of a list with the fields `modeled` holds put
/// over them.
fn merge_list(recorded: &Value, modeled: &Value) -> ReplayResult<Value> {
    let empty = Vec::new();
    let made = modeled.as_array().unwrap_or(&empty);
    let mut merged = Vec::new();
    for (position, expected) in recorded.as_array().ok_or("list")?.iter().enumerate() {
        let (Some(fields), Some(found)) = (
            expected.as_object(),
            made.get(position).and_then(Value::as_object),
        ) else {
            merged.push(expected.clone());
            continue;
        };
        let mut fields = fields.clone();
        for (key, number) in found {
            if fields.contains_key(key) {
                fields.insert(key.clone(), number.clone());
            }
        }
        merged.push(Value::Object(fields));
    }
    Ok(Value::Array(merged))
}

/// Globals compared after `hurt_barrel` besides those [`produce`] makes.
const BARREL_CHECKED: [&str; 16] = [
    "barrels",
    "n2",
    "i6",
    "expl_hurt_full",
    "shakeammout",
    "ok2",
    "nextef",
    "ef",
    "eftemp",
    "ef_xx",
    "ef_yy",
    "tracer_i4",
    "hurt_x4",
    "hurt_y4",
    "hurt_xx2",
    "hurt_yy2",
];

/// A recorded barrel with the fields this crate models.
fn full_barrel(value: &Value) -> ReplayResult<Barrel> {
    let mut found = Barrel {
        b_left1: f64::NAN,
        b_left2: f64::NAN,
        b_right1: f64::NAN,
        b_right2: f64::NAN,
        broken_chains: [f64::NAN; 6],
        ..Barrel::default()
    };
    for (key, target) in barrel_fields(&mut found) {
        if let Some(recorded) = value.get(key) {
            *target = number(recorded)?;
        }
    }
    if let Some(model) = value.get("mdl").and_then(Value::as_str) {
        model.clone_into(&mut found.mdl);
    }
    load_debris(value, &mut found)?;
    Ok(found)
}

/// The debris clips `g0` to `g9` and atoms `b_g0` to `b_g9` where the
/// sample records them (since target/scenes-frame-barrel2).
fn load_debris(value: &Value, found: &mut Barrel) -> ReplayResult<()> {
    for (piece, (clip, atom)) in found
        .debris
        .iter_mut()
        .zip(found.debris_atoms.iter_mut())
        .enumerate()
    {
        if let Some(recorded) = value.get(format!("g{piece}")) {
            set_if(
                recorded,
                "position_horizontal",
                &mut clip.position_horizontal,
            )?;
            set_if(recorded, "position_vertical", &mut clip.position_vertical)?;
            set_if(recorded, "rotation", &mut clip.rotation)?;
            set_if(recorded, "alpha", &mut clip.alpha)?;
            set_flag_if(recorded, "visible", &mut clip.visible)?;
        }
        if let Some(recorded) = value.get(format!("b_g{piece}")) {
            *atom = optional_number(recorded)?;
        }
    }
    Ok(())
}

/// The debris of a barrel after the call over its recording.
fn debris_json(found: &Barrel, fields: &mut Map<String, Value>) -> ReplayResult<()> {
    for (piece, (clip, atom)) in found.debris.iter().zip(&found.debris_atoms).enumerate() {
        let name = format!("g{piece}");
        if let Some(recorded) = fields.get(&name) {
            let mut part = recorded.as_object().ok_or("debris clip")?.clone();
            for (key, number) in [
                ("position_horizontal", clip.position_horizontal),
                ("position_vertical", clip.position_vertical),
                ("rotation", clip.rotation),
                ("alpha", clip.alpha),
            ] {
                if part.contains_key(key) {
                    part.insert(key.to_owned(), hex(number));
                }
            }
            if part.contains_key("visible") {
                part.insert("visible".to_owned(), json!(clip.visible));
            }
            fields.insert(name, Value::Object(part));
        }
        let name = format!("b_g{piece}");
        if fields.contains_key(&name) {
            fields.insert(name, optional_json(*atom));
        }
    }
    Ok(())
}

/// The number fields of a barrel by recorded name.
fn barrel_fields(found: &mut Barrel) -> Vec<(&'static str, &mut f64)> {
    let [left2, right2, cross3, cross4, mid1, mid2] = &mut found.broken_chains;
    vec![
        ("b_left_top", &mut found.b_left_top),
        ("b_left_bottom", &mut found.b_left_bottom),
        ("b_right_bottom", &mut found.b_right_bottom),
        ("b_right_top", &mut found.b_right_top),
        ("b_left1", &mut found.b_left1),
        ("b_left2", &mut found.b_left2),
        ("b_right1", &mut found.b_right1),
        ("b_right2", &mut found.b_right2),
        ("rotation", &mut found.rotation),
        ("master", &mut found.master),
        ("ch_left", &mut found.ch_left),
        ("ch_right", &mut found.ch_right),
        ("ch_cross1", &mut found.ch_cross1),
        ("ch_cross2", &mut found.ch_cross2),
        ("dist", &mut found.dist),
        ("position_horizontal", &mut found.position_horizontal),
        ("position_vertical", &mut found.position_vertical),
        ("hea", &mut found.hea),
        ("@ch_left2", left2),
        ("@ch_right2", right2),
        ("@ch_cross3", cross3),
        ("@ch_cross4", cross4),
        ("@ch_mid1", mid1),
        ("@ch_mid2", mid2),
    ]
}

/// A barrel after the call: its modeled numbers over the recording.
fn full_barrel_json(found: &Barrel, recorded: &Value) -> ReplayResult<Value> {
    let mut copy = found.clone();
    let mut fields = recorded.as_object().ok_or("barrel")?.clone();
    for (key, value) in barrel_fields(&mut copy) {
        if fields.contains_key(key) || !value.is_nan() {
            fields.insert(key.to_owned(), hex(*value));
        }
    }
    debris_json(found, &mut fields)?;
    Ok(Value::Object(fields))
}

/// `hurt_barrel` in the authored `barrel_break` scene: a rocket breaks a
/// barrel and its explosion breaks the eleven above it, pushes and hurts
/// the player. Only the first call of a tick is replayed: the others are
/// nested in its explosion. Its draws are the tick's from its first draw
/// on (`drawsFromSite`, tools/oracle/replay-values.ts). The barrels,
/// atoms, constraints, characters' modeled fields, effect slots and the
/// globals of [`BARREL_CHECKED`] are compared; every other recorded
/// global must keep its value, except the audio of [`BARREL_AUDIO`].
#[test]
fn replay_hurt_barrel() -> ReplayResult<()> {
    let mut seen = BTreeSet::new();
    let mut count = 0_usize;
    let mut nested = 0_usize;
    let mut stream = samples("hurt_barrel")?;
    for sample in &mut stream {
        let sample = sample?;
        let label = label(&sample)?;
        let key = (
            text(&sample, "directory")?.to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("missing tick")?,
        );
        if !seen.insert(key) {
            nested += 1;
            continue;
        }
        let input = globals(&sample, "input")?;
        let mut state = State::default();
        let mut world = World::default();
        load(input, &mut state, &mut world)?;
        load_view(input, &mut state)?;
        state.hurt_feedback = hurt_feedback(input, BeepEnd::Disposes)?;
        state.global_regen_speed = number(field(input, "global_regen_speed")?)?;
        state.global_regen_delay = number(field(input, "global_regen_delay")?)?;
        world.barrels = list(field(input, "barrels")?, full_barrel)?.into();
        for (name, target) in hurt_points(&mut state) {
            load_optional(input, name, target)?;
        }
        state.ok2 = flag(field(input, "ok2")?)?;
        state.nextef = number(field(input, "nextef")?)?;
        state.plazma_game = flag(field(input, "plazma_game")?)?;
        load_optional(input, "eftemp", &mut state.eftemp)?;
        load_optional(input, "ef_xx", &mut state.ef_xx)?;
        load_optional(input, "ef_yy", &mut state.ef_yy)?;
        load_optional(input, "n2", &mut state.n2)?;
        load_optional(input, "i6", &mut state.i6)?;
        load_optional(input, "tracer_i4", &mut state.tracer_i4)?;
        state.ef = list(field(input, "ef")?, load_clip)?;
        state.hq = flag(field(input, "hq")?)?;
        state.super_computer = flag(field(input, "super_computer")?)?;
        state.expl_hurt_full = flag(field(input, "expl_hurt_full")?)?;
        state.dist_to_face = number(field(input, "dist_to_face")?)?;
        state.shakeammout = number(field(input, "shakeammout")?)?;
        state.flakes_total = number(field(input, "flakes_total")?)?;
        state.shnades_total = number(field(input, "shnades_total")?)?;
        state.lampstotal = number(field(input, "lampstotal")?)?;
        state.playerstotal = number(field(input, "playerstotal")?)?;
        state.mp_favor_the_shooter = flag(field(input, "mp_favor_the_shooter")?)?;
        state.screen_effects = flag(field(input, "screen_effects")?)?;
        state.boxestotal = number(field(input, "boxestotal")?)?;
        if let Some(draws) = sample.get("draws").and_then(Value::as_array) {
            state.draws = draws.iter().map(number).collect::<ReplayResult<_>>()?;
        }
        let args = arguments(&sample, "input")?;
        let barrel = argument(&sample, "input", 0)?;
        let sync = match args.get(1).and_then(Value::as_bool) {
            Some(true) => pb2_game::barrel::BarrelSync::Send,
            _ => pb2_game::barrel::BarrelSync::Quiet,
        };
        let blow = match args.get(2).and_then(Value::as_bool) {
            Some(true) => pb2_game::barrel::BarrelBlow::Explosion,
            _ => pb2_game::barrel::BarrelBlow::Other,
        };
        let date_now = number(field(&sample, "clock")?)?;
        let mut events = Events::default();
        pb2_game::barrel::hurt_barrel(
            &mut state,
            &mut world,
            &mut events,
            barrel,
            sync,
            blow,
            &|| date_now,
        )
        .ok_or_else(|| format!("{label}: hurt_barrel returned None"))?;
        let output = globals(&sample, "output")?;
        assert_eq!(
            state.hurt_feedback,
            hurt_feedback(output, playing_end(&state.hurt_feedback))?,
            "{label} hurt_my_player's globals"
        );
        let mut produced = produce(&mut state, &mut world)?;
        produced.insert(
            "barrels".to_owned(),
            Value::Array(
                world
                    .barrels
                    .iter()
                    .flatten()
                    .zip(field(output, "barrels")?.as_array().ok_or("barrels")?)
                    .map(|(found, recorded)| full_barrel_json(found, recorded))
                    .collect::<ReplayResult<_>>()?,
            ),
        );
        for (name, value) in [
            ("n2", state.n2),
            ("i6", state.i6),
            ("shakeammout", state.shakeammout),
            ("nextef", state.nextef),
            ("eftemp", state.eftemp),
            ("ef_xx", state.ef_xx),
            ("ef_yy", state.ef_yy),
            ("tracer_i4", state.tracer_i4),
        ] {
            produced.insert(name.to_owned(), hex(value));
        }
        for (name, target) in hurt_points(&mut state) {
            produced.insert(name.to_owned(), hex(*target));
        }
        produced.insert("ok2".to_owned(), json!(state.ok2));
        produced.insert("expl_hurt_full".to_owned(), json!(state.expl_hurt_full));
        let wanted = field(output, "ef")?.as_array().ok_or("ef")?;
        produced.insert(
            "ef".to_owned(),
            Value::Array(
                wanted
                    .iter()
                    .zip(&state.ef)
                    .map(|(expected, clip)| {
                        let mut made = clip_json(expected, clip.as_ref())?;
                        if let (Some(fields), Some(recorded)) =
                            (made.as_object_mut(), expected.as_object())
                        {
                            for key in NEW_CLIP_DISPLAY {
                                if let Some(value) = recorded.get(key) {
                                    fields.insert(key.to_owned(), value.clone());
                                }
                            }
                        }
                        Ok(made)
                    })
                    .collect::<ReplayResult<_>>()?,
            ),
        );
        for (name, value) in output.as_object().ok_or("globals")? {
            let is_checked = BARREL_CHECKED.contains(&name.as_str()) || produced.contains_key(name);
            if BARREL_AUDIO.contains(&name.as_str()) || name == KEPT_KINDS_TABLE || name == "mc2" {
                produced.insert(name.clone(), value.clone());
            } else if MERGED_LISTS.contains(&name.as_str()) {
                let modeled = match name.as_str() {
                    "mens" => Value::Array(world.mens.iter().map(player_json).collect()),
                    _ => produced.get(name).cloned().unwrap_or(Value::Null),
                };
                produced.insert(name.clone(), merge_list(value, &modeled)?);
            } else if !is_checked {
                assert_eq!(input.get(name), Some(value), "{label} {name} changed");
                produced.insert(name.clone(), value.clone());
            }
        }
        compare_globals(&label, input, output, &produced, &BTreeSet::new())?;
        count += 1;
    }
    stream.finish()?;
    assert!(count > 0 || evidence::skipped(), "no hurt_barrel snapshots");
    eprintln!("replay_hurt_barrel: {count} samples, {nested} nested calls replayed inside them");
    Ok(())
}

/// The channel `hpbeepch` a sample records: `null`, the `new
/// SoundChannel()` it is declared with (not playing, no sound transform),
/// a playing beep, whose end the sample does not tell (`end`), or a beep
/// whose sound ended (not playing, with its sound transform). A capture
/// that records neither `isPlaying` nor the transform shows a played
/// channel by its own `stop` (the class's is not read), and reads it as
/// playing.
fn beep_channel(value: &Value, end: BeepEnd) -> ReplayResult<BeepChannel> {
    if value.is_null() {
        return Ok(BeepChannel::Null);
    }
    let Some(playing) = value.get("isPlaying") else {
        if value.get("stop").is_some() {
            return Ok(BeepChannel::Playing(end));
        }
        return Ok(BeepChannel::Silent);
    };
    if flag(playing)? {
        return Ok(BeepChannel::Playing(end));
    }
    if value.get("sound_transform").is_none() {
        return Ok(BeepChannel::Silent);
    }
    Ok(BeepChannel::Ended)
}

/// What the end of the beep `feedback` plays does, which a sample does
/// not record: the translation's own where it plays one.
fn playing_end(feedback: &HurtFeedback) -> BeepEnd {
    match feedback.beep_channel {
        BeepChannel::Playing(end) => end,
        BeepChannel::Null | BeepChannel::Silent | BeepChannel::Ended => BeepEnd::Disposes,
    }
}

/// The globals of `hurt_my_player` a sample records; `hpbeepch` is an
/// object or `null`, a playing one taken to end as `end` does.
fn hurt_feedback(globals: &Value, end: BeepEnd) -> ReplayResult<HurtFeedback> {
    Ok(HurtFeedback {
        psychoblood_mode: number(field(globals, "psychoblood_mode")?)?,
        beep_on_death: flag(field(globals, "BEEP_ON_DEATH")?)?,
        beep_on_low_health: flag(field(globals, "BEEP_ON_LOW_HEALTH")?)?,
        hp_warn_max: number(field(globals, "hp_warn_max")?)?,
        hurt_i4: script_value(field(globals, "hurt_i4")?)?,
        hpwarning: flag(field(globals, "hpwarning")?)?,
        beep_channel: beep_channel(field(globals, "hpbeepch")?, end)?,
    })
}

/// `hurt_my_player` in the movement, bot and death scenes: the hard
/// landings and hits of the local player. The screen edges and the beeps
/// are display and audio events; `hurt_i4`, `hpwarning` and whether
/// `hpbeepch` is set are compared.
#[test]
fn replay_hurt_my_player() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut beeps = BTreeMap::<String, usize>::new();
    let mut stream = samples("hurt_my_player")?;
    for sample in &mut stream {
        let sample = sample?;
        let label = label(&sample)?;
        let input = globals(&sample, "input")?;
        let mut state = State {
            mp_myid: number(field(input, "mp_myid")?)?,
            mp_spectator: flag(field(input, "mp_spectator")?)?,
            screen_effects: flag(field(input, "screen_effects")?)?,
            global_regen_speed: number(field(input, "global_regen_speed")?)?,
            global_regen_delay: number(field(input, "global_regen_delay")?)?,
            hurt_feedback: hurt_feedback(input, BeepEnd::Disposes)?,
            ..State::default()
        };
        let world = World {
            mens: list(field(input, "mens")?, player)?,
            ..World::default()
        };
        let mut events = Events::default();
        let direction = (
            argument(&sample, "input", 0)?,
            argument(&sample, "input", 1)?,
        );
        pb2_game::hurt_feedback::hurt_my_player(
            &mut state,
            &world,
            &mut events,
            direction,
            argument(&sample, "input", 2)?,
        )
        .ok_or_else(|| format!("{label}: the original would throw"))?;
        assert_eq!(
            state.hurt_feedback,
            hurt_feedback(
                globals(&sample, "output")?,
                playing_end(&state.hurt_feedback)
            )?,
            "{label}"
        );
        for event in &events.0 {
            if let Event::HpBeep(beep) = event {
                *beeps.entry(format!("{beep:?}")).or_default() += 1;
            }
        }
        count += 1;
    }
    stream.finish()?;
    assert!(
        count > 0 || evidence::skipped(),
        "no hurt_my_player snapshots"
    );
    eprintln!("replay_hurt_my_player: {count} samples, beeps {beeps:?}");
    Ok(())
}
