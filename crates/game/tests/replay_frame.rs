//! Replay the blocks of the game loop `onEnterFrame` and its small
//! callees against the Chrome snapshots that `tools/oracle/player-capture.sh`
//! takes with `PB2_SCOPE=frame` into `target/scenes-frame`. The sampler
//! records a block between its first statement and the first statement
//! that can follow it (`tools/oracle/physics-scope.ts`): every global and
//! `onEnterFrame` local the block names, the globals of the callees it
//! lists, and the properties it reads of the objects they hold. Every
//! recorded global is loaded by name, or named here as one the block does
//! not write and kept as recorded; after the block, the whole recording is
//! compared by bits. A recorded global this file does not know fails the
//! replay. Properties of recorded objects that this crate does not model
//! are kept as recorded, so a change the original makes to one fails too.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

mod evidence;
mod names;
mod sample_reader;

use pb2_game::atom::{AtomPosition, Barrel, BarrelClip, Vehicle, World};
use pb2_game::contact::{Event, Events, Player, State, Subject};
use pb2_game::flare::Flare;
use pb2_game::frame::{FrameInput, FrameLocals};
use pb2_game::integration::Gun;
use pb2_game::interpolation::InterpolationSample;
use pb2_game::level_variables::VariableValue;
use pb2_game::map_load::character::CharacterRecord;
use pb2_game::map_load::level::ClipRef;
use pb2_game::map_load::level::{Level, VehicleRecord};
use pb2_game::region::{Timer, UseTarget};
use pb2_game::script_value::ScriptValue;
use pb2_game::spatial::Door;
use sample_reader::Samples;
use serde_json::{Map, Value, json};
use std::error::Error;

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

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

fn hex(value: f64) -> Value {
    json!(format!("{:016x}", value.to_bits()))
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

fn script_value(value: &Value) -> ReplayResult<ScriptValue> {
    if let Some(found) = value.as_bool() {
        return Ok(ScriptValue::Boolean(found));
    }
    if is_undefined(value) {
        return Ok(ScriptValue::Undefined);
    }
    Ok(ScriptValue::Number(number(value)?))
}

fn script_json(value: ScriptValue) -> Value {
    match value {
        ScriptValue::Boolean(found) => json!(found),
        ScriptValue::Undefined => json!(["undefined"]),
        ScriptValue::Number(found) => hex(found),
        ScriptValue::Null => Value::Null,
    }
}

/// A number or boolean field of a modeled object or of the state.
enum Slot<'target> {
    Number(&'target mut f64),
    MaybeNumber(&'target mut Option<f64>),
    Flag(&'target mut bool),
    Text(&'target mut String),
    Target(&'target mut UseTarget),
    /// A clip's scale, a number here.
    Scale(&'target mut VariableValue),
    /// A number or `undefined`.
    Script(&'target mut ScriptValue),
}

fn load_slot(slot: Slot<'_>, value: &Value) -> ReplayResult<()> {
    match slot {
        Slot::Number(target) => *target = number(value)?,
        Slot::MaybeNumber(target) if is_undefined(value) => *target = None,
        Slot::MaybeNumber(target) => *target = Some(number(value)?),
        Slot::Flag(target) => *target = flag(value)?,
        Slot::Text(target) => {
            value
                .as_str()
                .ok_or_else(|| format!("expected text, got {value}"))?
                .clone_into(target);
        }
        Slot::Target(target) => *target = UseTarget::Index(number(value)?),
        Slot::Scale(target) => *target = VariableValue::Number(number(value)?),
        Slot::Script(target) => *target = script_value(value)?,
    }
    Ok(())
}

fn dump_slot(slot: Slot<'_>) -> Value {
    match slot {
        Slot::Number(target) => hex(*target),
        Slot::MaybeNumber(target) => target.map_or_else(|| json!(["undefined"]), hex),
        Slot::Flag(target) => json!(*target),
        Slot::Text(target) => json!(target.clone()),
        Slot::Target(target) => match target {
            UseTarget::Index(found) => hex(*found),
            UseTarget::Name(found) => json!(found.clone()),
        },
        Slot::Scale(target) => match target {
            VariableValue::Number(found) => hex(*found),
            VariableValue::Undefined => json!(["undefined"]),
            VariableValue::Text(found) => json!(found.clone()),
            VariableValue::Array(found) => json!(["array", found.0]),
            VariableValue::Object(found) => json!(["object", found.0]),
            VariableValue::Inherited(pb2_game::level_variables::Inherited::Method(name)) => {
                json!(["function", name])
            }
            VariableValue::Inherited(pb2_game::level_variables::Inherited::Prototype) => {
                json!(["prototype"])
            }
        },
        Slot::Script(target) => script_json(*target),
    }
}

/// The modeled properties of a character, by recorded name.
fn player_slot<'target>(player: &'target mut Player, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "position_horizontal" => Slot::Number(&mut player.position_horizontal),
        "position_vertical" => Slot::Number(&mut player.position_vertical),
        "tarx" => Slot::Number(&mut player.tarx),
        "tary" => Slot::Number(&mut player.tary),
        "tox" => Slot::Number(&mut player.tox),
        "toy" => Slot::Number(&mut player.toy),
        "b_toe" => Slot::MaybeNumber(&mut player.b_toe),
        "b_body" => Slot::MaybeNumber(&mut player.b_body),
        "b_arm1" => Slot::MaybeNumber(&mut player.b_arm1),
        "b_arm2" => Slot::MaybeNumber(&mut player.b_arm2),
        "b_leg1" => Slot::MaybeNumber(&mut player.b_leg1),
        "b_leg2" => Slot::MaybeNumber(&mut player.b_leg2),
        "b_head_start" => Slot::MaybeNumber(&mut player.b_head_start),
        "b_head_end" => Slot::MaybeNumber(&mut player.b_head_end),
        "dead" => Slot::Flag(&mut player.dead),
        "dying" => Slot::Flag(&mut player.dying),
        "isplayer" => Slot::Flag(&mut player.isplayer),
        "io" => Slot::Flag(&mut player.io),
        "team" => Slot::Number(&mut player.team),
        "hunt" => Slot::Number(&mut player.hunt),
        "curwea" => Slot::Number(&mut player.curwea),
        "brk_head" => Slot::Flag(&mut player.brk_head),
        "brk_arms" => Slot::Flag(&mut player.brk_arms),
        "brk_legs" => Slot::Flag(&mut player.brk_legs),
        "brk_body" => Slot::Flag(&mut player.brk_body),
        "incar" => Slot::Number(&mut player.incar),
        "side" => Slot::Number(&mut player.side),
        "act_movex" => Slot::Number(&mut player.act_movex),
        "act_movey" => Slot::Number(&mut player.act_movey),
        "stand" => Slot::Flag(&mut player.stand),
        "idd" => Slot::Number(&mut player.idd),
        "stability" => Slot::Number(&mut player.stability),
        "sit" => Slot::Number(&mut player.sit),
        "scale" => Slot::Scale(&mut player.scale),
        "key_fall" => Slot::Flag(&mut player.key_fall),
        "@holding_vehicle" => Slot::Number(&mut player.holding_vehicle),
        "alpha" => Slot::Number(&mut player.alpha),
        "hea" => Slot::Number(&mut player.hea),
        "ang" => Slot::Number(&mut player.ang),
        "char" => Slot::Number(&mut player.char),
        "can_drop_guns" => Slot::Flag(&mut player.can_drop_guns),
        "wep_pause" => Slot::Number(&mut player.wep_pause),
        "hmax" => Slot::Number(&mut player.hmax),
        _ => return None,
    })
}

/// The modeled properties of a vehicle, by recorded name.
fn vehicle_slot<'target>(vehicle: &'target mut Vehicle, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "position_horizontal" => Slot::Number(&mut vehicle.position_horizontal),
        "position_vertical" => Slot::Number(&mut vehicle.position_vertical),
        "io" => Slot::Flag(&mut vehicle.io),
        "dead" => Slot::Flag(&mut vehicle.dead),
        "typ" => Slot::Number(&mut vehicle.typ),
        "hea" => Slot::Number(&mut vehicle.hea),
        "hmax" => Slot::Number(&mut vehicle.hmax),
        "master" => Slot::Number(&mut vehicle.master),
        "side" => Slot::Number(&mut vehicle.side),
        "attached" => Slot::Number(&mut vehicle.attached),
        "resttim" => Slot::Number(&mut vehicle.resttim),
        "idd" => Slot::Number(&mut vehicle.idd),
        "@shown" => Slot::Flag(&mut vehicle.shown),
        _ => return None,
    })
}

/// The modeled properties of a gun, by recorded name.
fn gun_slot<'target>(gun: &'target mut Gun, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "position_horizontal" => Slot::Number(&mut gun.position_horizontal),
        "position_vertical" => Slot::Number(&mut gun.position_vertical),
        "io" => Slot::Flag(&mut gun.io),
        "forcars" => Slot::Flag(&mut gun.forcars),
        "stat_class" => Slot::Number(&mut gun.stat_class),
        "picken_by" => Slot::Number(&mut gun.picken_by),
        "ready" => Slot::Flag(&mut gun.ready),
        "speed_multiplier" => Slot::Number(&mut gun.speed_multiplier),
        "model" => Slot::Text(&mut gun.model),
        "floatframe" => Slot::Number(&mut gun.floatframe),
        "total_frames" => Slot::Number(&mut gun.total_frames),
        "current_frame" => Slot::Number(&mut gun.current_frame),
        "b_p1" => Slot::MaybeNumber(&mut gun.b_p1),
        "b_p2" => Slot::MaybeNumber(&mut gun.b_p2),
        "av" => Slot::Number(&mut gun.av),
        "wep" => Slot::Number(&mut gun.wep),
        "command" => Slot::Script(&mut gun.command),
        "rotation" => Slot::Scale(&mut gun.rotation.0),
        "onreload" => Slot::Target(&mut gun.clip.onreload),
        "stat_averange_max" => Slot::Number(&mut gun.clip.stat_averange_max),
        "stat_averange_min" => Slot::Number(&mut gun.clip.stat_averange_min),
        "stat_averange_substract" => Slot::Number(&mut gun.clip.stat_averange_substract),
        "stat_cursor" => Slot::Number(&mut gun.clip.stat_cursor),
        "scale_y" => Slot::Scale(&mut gun.clip.scale_y),
        "alpha" => Slot::Number(&mut gun.clip.alpha),
        "ch_ch1" => Slot::Number(&mut gun.clip.ch_ch1),
        "zpos" => Slot::Number(&mut gun.clip.zpos),
        "fire_tim" => Slot::Number(&mut gun.clip.fire_tim),
        "attachment" => Slot::Number(&mut gun.clip.attachment),
        "upg" => Slot::Script(&mut gun.clip.upg),
        "deadtim" => Slot::Number(&mut gun.clip.deadtim),
        "nadekind" => Slot::Number(&mut gun.clip.nadekind),
        "_visible" => Slot::Flag(&mut gun.clip.visible),
        _ => return None,
    })
}

/// The modeled properties of a door, by recorded name.
fn door_slot<'target>(door: &'target mut Door, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "position_horizontal" => Slot::Number(&mut door.position_horizontal),
        "position_vertical" => Slot::Number(&mut door.position_vertical),
        "w" => Slot::Number(&mut door.width),
        "h" => Slot::Number(&mut door.height),
        "tox" => Slot::Number(&mut door.tox),
        "toy" => Slot::Number(&mut door.toy),
        "moving" => Slot::Flag(&mut door.moving),
        _ => return None,
    })
}

type Modeled<Item> = for<'target> fn(&'target mut Item, &str) -> Option<Slot<'target>>;

fn load_objects<Item: Default>(value: &Value, modeled: Modeled<Item>) -> ReplayResult<Vec<Item>> {
    let mut loaded = Vec::new();
    for element in value.as_array().ok_or("expected a list")? {
        let mut item = Item::default();
        for (key, recorded) in object(element)? {
            if let Some(slot) = modeled(&mut item, key) {
                load_slot(slot, recorded)?;
            }
        }
        loaded.push(item);
    }
    Ok(loaded)
}

fn dump_objects<Item>(
    recorded: &Value,
    items: &mut [Item],
    modeled: Modeled<Item>,
) -> ReplayResult<Value> {
    let mut dumped = Vec::new();
    for (element, item) in recorded
        .as_array()
        .ok_or("expected a list")?
        .iter()
        .zip(items.iter_mut())
    {
        let mut fields = object(element)?.clone();
        for (key, value) in &mut fields {
            if let Some(slot) = modeled(item, key) {
                *value = dump_slot(slot);
            }
        }
        dumped.push(Value::Object(fields));
    }
    Ok(Value::Array(dumped))
}

/// Names of a flare's ghosts `f2` to `f6`.
const FLARE_GHOSTS: [&str; pb2_game::flare::GHOSTS] = ["f2", "f3", "f4", "f5", "f6"];

/// A recorded flare: its position, opacity and its ghosts' positions.
/// The sampler does not record `visible`; a flare starts visible, and
/// one off screen hides in its first tick.
fn flare(recorded: &Value) -> ReplayResult<Flare> {
    let mut found = Flare {
        position_horizontal: number(field(recorded, "position_horizontal")?)?,
        position_vertical: number(field(recorded, "position_vertical")?)?,
        alpha: number(field(recorded, "alpha")?)?,
        ..Flare::default()
    };
    if let Some(visible) = recorded.get("visible") {
        found.visible = flag(visible)?;
    }
    for (ghost, name) in found.ghosts.iter_mut().zip(FLARE_GHOSTS) {
        let fields = field(recorded, name)?;
        ghost.position_horizontal = number(field(fields, "position_horizontal")?)?;
        ghost.position_vertical = number(field(fields, "position_vertical")?)?;
        if let Some(visible) = fields.get("visible") {
            ghost.visible = flag(visible)?;
        }
    }
    Ok(found)
}

/// The recorded fields of a flare with the modeled ones replaced.
fn flare_json(found: &Flare, before: &Value) -> ReplayResult<Value> {
    let mut fields = object(before)?.clone();
    fields.insert(
        "position_horizontal".to_owned(),
        hex(found.position_horizontal),
    );
    fields.insert("position_vertical".to_owned(), hex(found.position_vertical));
    fields.insert("alpha".to_owned(), hex(found.alpha));
    if fields.contains_key("visible") {
        fields.insert("visible".to_owned(), json!(found.visible));
    }
    for (ghost, name) in found.ghosts.iter().zip(FLARE_GHOSTS) {
        let mut ghost_fields = object(field(before, name)?)?.clone();
        ghost_fields.insert(
            "position_horizontal".to_owned(),
            hex(ghost.position_horizontal),
        );
        ghost_fields.insert("position_vertical".to_owned(), hex(ghost.position_vertical));
        if ghost_fields.contains_key("visible") {
            ghost_fields.insert("visible".to_owned(), json!(ghost.visible));
        }
        fields.insert(name.to_owned(), Value::Object(ghost_fields));
    }
    Ok(Value::Object(fields))
}

/// The modeled globals of the state, by recorded name.
fn state_slot<'target>(state: &'target mut State, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "@fire_press_pending" => Slot::Flag(&mut state.fire_press_pending),
        "@is_fire_held" => Slot::Flag(&mut state.is_fire_held),
        "@key_up_pending" => Slot::Flag(&mut state.key_up_pending),
        "key_up" => Slot::Flag(&mut state.key_up),
        "key_down" => Slot::Flag(&mut state.key_down),
        "key_left" => Slot::Flag(&mut state.key_left),
        "key_right" => Slot::Flag(&mut state.key_right),
        "key_fall" => Slot::Flag(&mut state.key_fall),
        "key_pick" => Slot::Flag(&mut state.key_pick),
        "@key_shift" => Slot::Flag(&mut state.key_shift),
        "allow_unlag_fps" => Slot::Flag(&mut state.allow_unlag_fps),
        "inlag" => Slot::Flag(&mut state.frame_rate.inlag),
        "mp_get_done_hap" => Slot::Flag(&mut state.mp_get_done_hap),
        "mp_mode" => Slot::Flag(&mut state.mp_mode),
        "mp_spectator" => Slot::Flag(&mut state.mp_spectator),
        "mp_force_disconnect" => Slot::Flag(&mut state.mp_force_disconnect),
        "@reconnect_on_lost_connection" => Slot::Flag(&mut state.reconnect_on_lost_connection),
        "mp_ping1" => Slot::Number(&mut state.mp_ping1),
        "mouse_x" => Slot::Number(&mut state.mouse_x),
        "mouse_y" => Slot::Number(&mut state.mouse_y),
        "c_sim_rt" => Slot::Number(&mut state.c_sim_rt),
        "c_sim_rt2" => Slot::Number(&mut state.c_sim_rt2),
        "@firstframe" => Slot::Flag(&mut state.firstframe),
        "system_non_stop" => Slot::Flag(&mut state.system_non_stop),
        "@screen_min_x" => Slot::Number(&mut state.screen_min_x),
        "@screen_min_y" => Slot::Number(&mut state.screen_min_y),
        "@screen_max_x" => Slot::Number(&mut state.screen_max_x),
        "@screen_max_y" => Slot::Number(&mut state.screen_max_y),
        "game_scale" => Slot::Number(&mut state.game_scale),
        "lgame_scale" => Slot::Number(&mut state.lgame_scale),
        "screen_x" => Slot::Number(&mut state.screen_x),
        "screen_y" => Slot::Number(&mut state.screen_y),
        "hscreen_x" => Slot::Number(&mut state.hscreen_x),
        "hscreen_y" => Slot::Number(&mut state.hscreen_y),
        "@freeze_offscreen_entities" => Slot::Flag(&mut state.freeze_offscreen_entities),
        "render_min_x" => Slot::Number(&mut state.render_min_x),
        "render_min_y" => Slot::Number(&mut state.render_min_y),
        "render_max_x" => Slot::Number(&mut state.render_max_x),
        "render_max_y" => Slot::Number(&mut state.render_max_y),
        "fun_time_spend" => Slot::Number(&mut state.fun_time_spend),
        "wspeed" => Slot::Number(&mut state.wspeed),
        "plazma_game" => Slot::Flag(&mut state.plazma_game),
        "allow_timeshift" => Slot::Flag(&mut state.allow_timeshift),
        "energy" => Slot::Number(&mut state.energy),
        "energy_max" => Slot::Number(&mut state.energy_max),
        "timeshift" => Slot::Number(&mut state.timeshift),
        "mp_myid" => Slot::Number(&mut state.mp_myid),
        "hq" => Slot::Flag(&mut state.hq),
        "screen_effects" => Slot::Flag(&mut state.screen_effects),
        "gspeed" => Slot::Number(&mut state.gspeed),
        "gspeed2" => Slot::Number(&mut state.gspeed2),
        "lock_camera_intensity" => Slot::Number(&mut state.lock_camera_intensity),
        "xx" => Slot::Number(&mut state.xx),
        "yy" => Slot::Number(&mut state.yy),
        "xx2" => Slot::Number(&mut state.xx2),
        "yy2" => Slot::Number(&mut state.yy2),
        "shakeammout" => Slot::Number(&mut state.shakeammout),
        "@death_cam" => Slot::Number(&mut state.death_cam),
        "playerstotal" => Slot::Number(&mut state.playerstotal),
        "@SOFT_SCREEN" => Slot::Flag(&mut state.soft_screen),
        "ok" => Slot::Flag(&mut state.ok),
        "i3" => Slot::Number(&mut state.i3),
        "gunstotal" => Slot::Number(&mut state.gunstotal),
        "UNLIMITED_SCREEN_REFRESH_RATE" => Slot::Flag(&mut state.unlimited_screen_refresh_rate),
        "vehiclestotal" => Slot::Number(&mut state.vehiclestotal),
        "owner_base_vehicles" => Slot::Number(&mut state.owner_base_vehicles),
        "lite_phys" => Slot::Flag(&mut state.lite_phys),
        "sitmax" => Slot::Number(&mut state.sitmax),
        "horizontal_contact" => Slot::Number(&mut state.horizontal_contact),
        "vertical_contact" => Slot::Number(&mut state.vertical_contact),
        "mp_last_linked" => Slot::Number(&mut state.mp_last_linked),
        "atotal" => Slot::Number(&mut state.atotal),
        "owner_base_guns" => Slot::Number(&mut state.owner_base_guns),
        "mp_app" => Slot::Flag(&mut state.mp_app),
        "game_mode" => Slot::Number(&mut state.game_mode),
        "casual_mode" => Slot::Flag(&mut state.casual_mode),
        "strict_mode" => Slot::Flag(&mut state.strict_mode),
        "meat_mode" => Slot::Flag(&mut state.meat_mode),
        "super_computer" => Slot::Flag(&mut state.super_computer),
        "c_sim_stress" => Slot::Flag(&mut state.c_sim_stress),
        "easy_mode" => Slot::Flag(&mut state.easy_mode),
        "key_grab" => Slot::Flag(&mut state.key_grab),
        "grenades_total" => Slot::Number(&mut state.grenades_total),
        "mini_scenario_cur" => Slot::Number(&mut state.held_grenade.mini_scenario_cur),
        "mini_scenario_phase" => Slot::Number(&mut state.held_grenade.mini_scenario_phase),
        "pressed_grenade_kind" => Slot::Number(&mut state.held_grenade.pressed_grenade_kind),
        "grenades_port_total" => Slot::Number(&mut state.grenades_port_total),
        "grenades_sh_total" => Slot::Number(&mut state.grenades_sh_total),
        "fps_now" => Slot::Number(&mut state.fps_now),
        "fps_last" => Slot::Number(&mut state.fps_last),
        "fps_delta" => Slot::Number(&mut state.frame_rate.fps_delta),
        "mp_fps" => Slot::Number(&mut state.frame_rate.mp_fps),
        "CAMPAIGN_ABILITY" => Slot::Number(&mut state.frame_rate.campaign_ability),
        "sp_unlimit_framerate" => Slot::Flag(&mut state.frame_rate.sp_unlimit_framerate),
        "psychoblood_mode" => Slot::Number(&mut state.hurt_feedback.psychoblood_mode),
        "i4" => Slot::Number(&mut state.i4),
        "global_regen_speed" => Slot::Number(&mut state.global_regen_speed),
        "global_regen_delay" => Slot::Number(&mut state.global_regen_delay),
        "spawn" => Slot::Flag(&mut state.spawn),
        "timerstotal" => Slot::Number(&mut state.timerstotal),
        "debug_mode" => Slot::Flag(&mut state.debug_mode),
        "player_width" => Slot::Number(&mut state.player_width),
        "boxestotal" => Slot::Number(&mut state.boxestotal),
        "trigger_player_initiator" => Slot::Number(&mut state.trigger_player_initiator),
        "ok2" => Slot::Flag(&mut state.ok2),
        "retux" => Slot::Number(&mut state.retux),
        "retuy" => Slot::Number(&mut state.retuy),
        "APRIL_2025" => Slot::Flag(&mut state.april_2025),
        "dying_weapon_drop" => Slot::Flag(&mut state.dying_weapon_drop),
        "unstable_weapon_drop" => Slot::Flag(&mut state.unstable_weapon_drop),
        "auto_pick_new_weps" => Slot::Flag(&mut state.auto_pick_new_weps),
        "barrelstotal" => Slot::Number(&mut state.barrelstotal),
        "owner_base_barrels" => Slot::Number(&mut state.owner_base_barrels),
        "expl_hurt_full" => Slot::Flag(&mut state.expl_hurt_full),
        "TOOLTIPS" => Slot::Flag(&mut state.tooltips),
        "anonymous_mode" => Slot::Flag(&mut state.anonymous_mode),
        "lastcurx" => Slot::Number(&mut state.tooltip.lastcurx),
        "lastcury" => Slot::Number(&mut state.tooltip.lastcury),
        "@rest_time" => Slot::Number(&mut state.tooltip.rest_time),
        "tooltip_updated" => Slot::Flag(&mut state.tooltip.tooltip_updated),
        "watertotal" => Slot::Number(&mut state.watertotal),
        "chat_i" => Slot::Number(&mut state.chat.chat_i),
        "display_chat" => Slot::Number(&mut state.chat.display_chat),
        _ => return None,
    })
}

/// The modeled locals of `onEnterFrame`, by recorded name.
fn local_slot<'target>(
    locals: &'target mut FrameLocals,
    key: &str,
) -> Option<&'target mut Option<f64>> {
    Some(match key {
        "i" => &mut locals.loop_index,
        "i2" => &mut locals.second_loop_index,
        "@look_horizontal" => &mut locals.look_horizontal,
        "@look_vertical" => &mut locals.look_vertical,
        "old_x" => &mut locals.old_horizontal,
        "old_y" => &mut locals.old_vertical,
        "@discretion_horizontal" => &mut locals.discretion_horizontal,
        "@discretion_vertical" => &mut locals.discretion_vertical,
        "@door_speed_horizontal" => &mut locals.door_speed_horizontal,
        "@door_speed_vertical" => &mut locals.door_speed_vertical,
        "dx" => &mut locals.ledge_move_horizontal,
        "dy" => &mut locals.ledge_move_vertical,
        "@distance" => &mut locals.ledge_speed,
        "@chat_target_alpha" => &mut locals.chat_target_alpha,
        _ => return None,
    })
}

/// One sample's state, world and locals.
#[derive(Default)]
struct Replayed {
    draws: Vec<f64>,
    state: State,
    world: World,
    level: Level,
    locals: FrameLocals,
    events: Events,
}

/// Recorded atom arrays of numbers, by name.
fn atom_numbers<'target>(world: &'target mut World, key: &str) -> Option<&'target mut Vec<f64>> {
    let atoms = &mut world.atoms;
    Some(match key {
        "ax" => &mut atoms.ax,
        "ay" => &mut atoms.ay,
        "atox" => &mut atoms.atox,
        "atoy" => &mut atoms.atoy,
        "lax" => &mut atoms.lax,
        "lay" => &mut atoms.lay,
        "aof" => &mut atoms.aof,
        "arad" => &mut atoms.arad,
        _ => return None,
    })
}

/// The slot in `mens` of a recorded character object.
fn character_slot(recorded: &Value, mens: &Value) -> ReplayResult<usize> {
    mens.as_array()
        .and_then(|list| list.iter().position(|other| other == recorded))
        .ok_or_else(|| "a rider that is not in mens".into())
}

fn load(
    replayed: &mut Replayed,
    key: &str,
    value: &Value,
    globals: &Map<String, Value>,
) -> ReplayResult<bool> {
    if key == MP_GAMESTATE {
        let recorded = number(value)?;
        if recorded != 0.0 {
            replayed
                .state
                .multiplayer
                .match_details
                .get_or_insert_with(pb2_game::multiplayer::MatchDetails::default)
                .set(
                    "coop_state",
                    pb2_game::map_load::first_pass::skin_properties::SkinValue::Number(recorded),
                );
        }
        return Ok(true);
    }
    if let Some(slot) = state_slot(&mut replayed.state, key) {
        load_slot(slot, value)?;
        return Ok(true);
    }
    if let Some(slot) = local_slot(&mut replayed.locals, key) {
        *slot = optional(value)?;
        return Ok(true);
    }
    if key == "@whitness" {
        let alpha = number(field(value, "alpha")?)?;
        replayed.state.whitness_alpha = alpha;
        replayed.state.whitness_visible = alpha != 0.0;
        return Ok(true);
    }
    if key == "@allow_reload" {
        replayed.locals.allow_reload = match value.as_bool() {
            Some(found) => Some(found),
            None if is_undefined(value) => None,
            None => return Err(format!("allow_reload {value}").into()),
        };
        return Ok(true);
    }
    if let Some(list) = atom_numbers(&mut replayed.world, key) {
        *list = numbers(value)?;
        return Ok(true);
    }
    match key {
        "amat" => replayed.world.atoms.amat = numbers(value)?,
        "atim" => {
            replayed.world.atoms.atim = value
                .as_array()
                .ok_or("atim")?
                .iter()
                .map(script_value)
                .collect::<ReplayResult<_>>()?;
        }
        "aio" => {
            replayed.world.atoms.aio = value
                .as_array()
                .ok_or("aio")?
                .iter()
                .map(script_value)
                .collect::<ReplayResult<_>>()?;
        }
        "chdef" => replayed.world.chains.chdef = numbers(value)?,
        "timers" => {
            replayed.world.timers = value
                .as_array()
                .ok_or("timers")?
                .iter()
                .map(timer)
                .collect::<ReplayResult<_>>()?;
        }
        "atom_interpolation_samples" => {
            replayed.world.atom_interpolation_samples = value
                .as_array()
                .ok_or("atom_interpolation_samples")?
                .iter()
                .map(interpolation_samples)
                .collect::<ReplayResult<_>>()?;
        }
        "aactive" => {
            replayed.world.atoms.aactive = value
                .as_array()
                .ok_or("aactive")?
                .iter()
                .map(script_value)
                .collect::<ReplayResult<_>>()?;
        }
        "mens" => {
            replayed.world.mens = load_objects(value, player_slot)?;
            replayed.level.characters = recorded_nicknames(value)?
                .into_iter()
                .map(|nickname| CharacterRecord {
                    nickname,
                    ..CharacterRecord::default()
                })
                .collect();
        }
        "myCursor" if value.get("@cursor_frame").is_some() => {
            load_cursor(&mut replayed.state, value)?;
        }
        "mc2" => replayed.state.mc2 = recorded_subject(value, globals),
        "@chat_clip" => load_chat(&mut replayed.state, value)?,
        "str" => {
            replayed.state.str_value = match value {
                found if is_undefined(found) => None,
                found if found.is_string() => Some(pb2_game::contact::StrValue::Text(format!(
                    "{UNWRITTEN_TEXT}{found}"
                ))),
                found => return Err(format!("str {found}").into()),
            };
        }
        "wa_friction" => {
            replayed.world.water.wa_friction = value
                .as_array()
                .ok_or("wa_friction")?
                .iter()
                .map(script_value)
                .collect::<ReplayResult<_>>()?;
        }
        "wax" => replayed.world.water.wax = numbers(value)?.into(),
        "way" => replayed.world.water.way = numbers(value)?.into(),
        "waw" => replayed.world.water.waw = numbers(value)?,
        "wah" => replayed.world.water.wah = numbers(value)?,
        "wadamage" => replayed.world.water.wadamage = numbers(value)?.into(),
        "barrels" => {
            replayed.world.barrels = value
                .as_array()
                .ok_or("barrels")?
                .iter()
                .map(barrel)
                .collect::<ReplayResult<_>>()?;
        }
        "n2" => replayed.state.n2 = optional(value)?.unwrap_or(f64::NAN),
        "flarestotal" => replayed.world.flares.flarestotal = number(value)?,
        "flare_power" => replayed.world.flares.flare_power = numbers(value)?,
        "flare" => {
            replayed.world.flares.flare = value
                .as_array()
                .ok_or("flare")?
                .iter()
                .map(flare)
                .collect::<ReplayResult<_>>()?;
        }
        "guns" => replayed.world.guns = load_objects(value, gun_slot)?,
        "doors" => replayed.state.doors = load_objects(value, door_slot)?,
        "vehicles" => {
            replayed.world.vehicles = load_objects(value, vehicle_slot)?;
            replayed.level.vehicles = recorded_nicknames(value)?
                .into_iter()
                .map(|nickname| VehicleRecord {
                    nickname,
                    ..VehicleRecord::default()
                })
                .collect();
            let mens = globals.get("mens").unwrap_or(&Value::Null);
            for (vehicle, recorded) in replayed
                .world
                .vehicles
                .iter_mut()
                .zip(value.as_array().ok_or("vehicles")?)
            {
                if let Some(riders) = recorded.get("@riders") {
                    for rider in riders.as_array().ok_or("riders")? {
                        vehicle.riders.push(character_slot(rider, mens)?);
                    }
                }
            }
        }
        "game" => {
            replayed.state.game_horizontal = number(field(value, "position_horizontal")?)?;
            replayed.state.game_vertical = number(field(value, "position_vertical")?)?;
            if let (Some(horizontal), Some(vertical)) = (value.get("scale_x"), value.get("scale_y"))
            {
                replayed.state.game_clip_scale = (number(horizontal)?, number(vertical)?);
            }
        }
        "darkness" => replayed.state.darkness_alpha = number(field(value, "alpha")?)?,
        "lock_camera_region" => {
            replayed.state.lock_camera_region = match (value.is_null(), is_undefined(value)) {
                (true, _) => pb2_game::contact::CameraLock::Null,
                (false, true) => pb2_game::contact::CameraLock::Undefined,
                (false, false) => {
                    replayed.world.regions.push(pb2_game::region::Region {
                        position_horizontal: number(field(value, "position_horizontal")?)?,
                        position_vertical: number(field(value, "position_vertical")?)?,
                        ..pb2_game::region::Region::default()
                    });
                    pb2_game::contact::CameraLock::Region(replayed.world.regions.len() - 1)
                }
            };
        }
        "@spectator_speed_x" => replayed.state.spectator_speed.0 = number(value)?,
        "@spectator_speed_y" => replayed.state.spectator_speed.1 = number(value)?,
        "surf_lnk_to" => replayed.state.surf_lnk_to = numbers(value)?,
        "atom_pos_buffer" => {
            replayed.world.atom_pos_buffer = value
                .as_array()
                .ok_or("atom_pos_buffer")?
                .iter()
                .map(|entry| {
                    if is_undefined(entry) {
                        return Ok(None);
                    }
                    Ok(Some(AtomPosition {
                        position_horizontal: number(field(entry, "position_horizontal")?)?,
                        position_vertical: number(field(entry, "position_vertical")?)?,
                        lx: number(field(entry, "lx")?)?,
                        ly: number(field(entry, "ly")?)?,
                        time: number(field(entry, "tim")?)?,
                    }))
                })
                .collect::<ReplayResult<_>>()?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// The global `mp_gamestate`, a getter over the match's details
/// ([`pb2_game::contact::State::mp_gamestate`]): a recorded state other
/// than 0 is the details' `coop_state`, which the getter reads in a match.
const MP_GAMESTATE: &str = "mp_gamestate";

fn dump(replayed: &mut Replayed, key: &str, recorded: &Value) -> ReplayResult<Option<Value>> {
    if key == MP_GAMESTATE {
        return Ok(Some(hex(replayed.state.mp_gamestate())));
    }
    if let Some(slot) = state_slot(&mut replayed.state, key) {
        return Ok(Some(dump_slot(slot)));
    }
    if let Some(slot) = local_slot(&mut replayed.locals, key) {
        return Ok(Some(optional_json(*slot)));
    }
    if key == "@whitness" {
        let mut fields = object(recorded)?.clone();
        fields.insert("alpha".to_owned(), hex(replayed.state.whitness_alpha));
        return Ok(Some(Value::Object(fields)));
    }
    if key == "@allow_reload" {
        return Ok(Some(
            replayed
                .locals
                .allow_reload
                .map_or_else(|| json!(["undefined"]), |found| json!(found)),
        ));
    }
    if let Some(list) = atom_numbers(&mut replayed.world, key) {
        return Ok(Some(hexes(list)));
    }
    Ok(Some(match key {
        "amat" => hexes(&replayed.world.atoms.amat),
        "atim" => Value::Array(
            replayed
                .world
                .atoms
                .atim
                .iter()
                .copied()
                .map(script_json)
                .collect(),
        ),
        "chdef" => hexes(&replayed.world.chains.chdef),
        "timers" => Value::Array(
            replayed
                .world
                .timers
                .iter()
                .zip(recorded.as_array().ok_or("timers")?)
                .map(|(entry, before)| timer_json(entry.as_ref(), before))
                .collect::<ReplayResult<_>>()?,
        ),
        "atom_interpolation_samples" => Value::Array(
            replayed
                .world
                .atom_interpolation_samples
                .iter()
                .map(|entry| match entry {
                    None => json!(["undefined"]),
                    Some(samples) => Value::Array(
                        samples
                            .iter()
                            .map(|sample| {
                                json!({
                                    "position_horizontal": hex(sample.position_horizontal),
                                    "position_vertical": hex(sample.position_vertical),
                                    "t": hex(sample.time),
                                })
                            })
                            .collect(),
                    ),
                })
                .collect(),
        ),
        "aio" => Value::Array(
            replayed
                .world
                .atoms
                .aio
                .iter()
                .copied()
                .map(script_json)
                .collect(),
        ),
        "aactive" => Value::Array(
            replayed
                .world
                .atoms
                .aactive
                .iter()
                .copied()
                .map(script_json)
                .collect(),
        ),
        "mens" => dump_objects(recorded, &mut replayed.world.mens, player_slot)?,
        "myCursor" if recorded.get("@cursor_frame").is_some() => {
            cursor_json(&replayed.state, recorded)?
        }
        "@chat_clip" => chat_json(&replayed.state, recorded)?,
        "str" => match &replayed.state.str_value {
            None => json!(["undefined"]),
            Some(pb2_game::contact::StrValue::Text(text)) if text.starts_with(UNWRITTEN_TEXT) => {
                recorded.clone()
            }
            Some(_) => return Ok(Some(Value::Null)),
        },
        "wa_friction" => Value::Array(
            replayed
                .world
                .water
                .wa_friction
                .iter()
                .copied()
                .map(script_json)
                .collect(),
        ),
        "wax" => hexes(&replayed.world.water.wax),
        "way" => hexes(&replayed.world.water.way),
        "waw" => hexes(&replayed.world.water.waw),
        "wah" => hexes(&replayed.world.water.wah),
        "wadamage" => hexes(&replayed.world.water.wadamage),
        "barrels" => Value::Array(
            replayed
                .world
                .barrels
                .iter()
                .flatten()
                .zip(recorded.as_array().ok_or("barrels")?)
                .map(|(found, before)| barrel_json(found, before))
                .collect::<ReplayResult<_>>()?,
        ),
        "n2" => optional_json(Some(replayed.state.n2).filter(|found| !found.is_nan())),
        "flarestotal" => hex(replayed.world.flares.flarestotal),
        "flare_power" => hexes(&replayed.world.flares.flare_power),
        "flare" => Value::Array(
            replayed
                .world
                .flares
                .flare
                .iter()
                .zip(recorded.as_array().ok_or("flare")?)
                .map(|(found, before)| flare_json(found, before))
                .collect::<ReplayResult<_>>()?,
        ),
        "guns" => dump_objects(recorded, &mut replayed.world.guns, gun_slot)?,
        "doors" => dump_objects(recorded, &mut replayed.state.doors, door_slot)?,
        "vehicles" => {
            let mut dumped = dump_objects(recorded, &mut replayed.world.vehicles, vehicle_slot)?;
            for (fields, vehicle) in dumped
                .as_array_mut()
                .ok_or("vehicles")?
                .iter_mut()
                .zip(&replayed.world.vehicles)
            {
                if fields.get("@riders").is_some() {
                    let riders = vehicle
                        .riders
                        .iter()
                        .map(|rider| recorded_rider(replayed, *rider))
                        .collect::<ReplayResult<Vec<_>>>()?;
                    fields["@riders"] = Value::Array(riders);
                }
            }
            dumped
        }
        "game" => {
            let mut fields = object(recorded)?.clone();
            fields.insert(
                "position_horizontal".to_owned(),
                hex(replayed.state.game_horizontal),
            );
            fields.insert(
                "position_vertical".to_owned(),
                hex(replayed.state.game_vertical),
            );
            if fields.contains_key("scale_x") {
                fields.insert("scale_x".to_owned(), hex(replayed.state.game_clip_scale.0));
                fields.insert("scale_y".to_owned(), hex(replayed.state.game_clip_scale.1));
            }
            Value::Object(fields)
        }
        "darkness" => {
            let mut fields = object(recorded)?.clone();
            fields.insert("alpha".to_owned(), hex(replayed.state.darkness_alpha));
            Value::Object(fields)
        }
        "lock_camera_region" => recorded.clone(),
        "@spectator_speed_x" => hex(replayed.state.spectator_speed.0),
        "@spectator_speed_y" => hex(replayed.state.spectator_speed.1),
        "surf_lnk_to" => hexes(&replayed.state.surf_lnk_to),
        "atom_pos_buffer" => Value::Array(
            replayed
                .world
                .atom_pos_buffer
                .iter()
                .map(|entry| match entry {
                    None => json!(["undefined"]),
                    Some(found) => json!({
                        "position_horizontal": hex(found.position_horizontal),
                        "position_vertical": hex(found.position_vertical),
                        "lx": hex(found.lx),
                        "ly": hex(found.ly),
                        "tim": hex(found.time),
                    }),
                })
                .collect(),
        ),
        _ => return Ok(None),
    }))
}

/// The modeled numbers of a barrel, by recorded name.
fn barrel_numbers(found: &mut Barrel) -> Vec<(&'static str, &mut f64)> {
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

/// A recorded barrel clip `b1`, `b2` or a debris piece. `visible` is an
/// accessor the sampler does not read: a clip starts shown, as every
/// display object does.
fn barrel_clip(value: &Value) -> ReplayResult<BarrelClip> {
    Ok(BarrelClip {
        position_horizontal: number(field(value, "position_horizontal")?)?,
        position_vertical: number(field(value, "position_vertical")?)?,
        rotation: number(field(value, "rotation")?)?,
        alpha: number(field(value, "alpha")?)?,
        visible: true,
    })
}

/// A recorded barrel with its modeled fields.
fn barrel(value: &Value) -> ReplayResult<Barrel> {
    let mut found = Barrel {
        b_left1: f64::NAN,
        b_left2: f64::NAN,
        b_right1: f64::NAN,
        b_right2: f64::NAN,
        broken_chains: [f64::NAN; 6],
        ..Barrel::default()
    };
    for (key, slot) in barrel_numbers(&mut found) {
        if let Some(recorded) = value.get(key) {
            *slot = number(recorded)?;
        }
    }
    if let Some(model) = value.get("mdl").and_then(Value::as_str) {
        model.clone_into(&mut found.mdl);
    }
    found.b1 = barrel_clip(field(value, "b1")?)?;
    found.b2 = barrel_clip(field(value, "b2")?)?;
    for (piece, (clip, atom)) in found
        .debris
        .iter_mut()
        .zip(found.debris_atoms.iter_mut())
        .enumerate()
    {
        if let Some(recorded) = value.get(format!("g{piece}")) {
            *clip = barrel_clip(recorded)?;
            if let Some(shown) = recorded.get("visible") {
                clip.visible = flag(shown)?;
            }
        }
        if let Some(recorded) = value.get(format!("b_g{piece}")) {
            *atom = optional(recorded)?;
        }
    }
    if let Some(recorded) = value.get("visible") {
        found.visible = flag(recorded)?;
    }
    Ok(found)
}

/// A barrel as recorded, with its modeled fields after the block.
fn barrel_json(found: &Barrel, recorded: &Value) -> ReplayResult<Value> {
    let mut copy = found.clone();
    let mut fields = object(recorded)?.clone();
    for (key, slot) in barrel_numbers(&mut copy) {
        if fields.contains_key(key) || !slot.is_nan() {
            fields.insert(key.to_owned(), hex(*slot));
        }
    }
    for (key, clip) in [("b1", found.b1), ("b2", found.b2)] {
        let mut part = object(field(recorded, key)?)?.clone();
        part.insert(
            "position_horizontal".to_owned(),
            hex(clip.position_horizontal),
        );
        part.insert("position_vertical".to_owned(), hex(clip.position_vertical));
        part.insert("rotation".to_owned(), hex(clip.rotation));
        part.insert("alpha".to_owned(), hex(clip.alpha));
        fields.insert(key.to_owned(), Value::Object(part));
    }
    for (piece, (clip, atom)) in found.debris.iter().zip(&found.debris_atoms).enumerate() {
        let name = format!("g{piece}");
        if let Some(recorded) = fields.get(&name) {
            let mut part = object(recorded)?.clone();
            part.insert(
                "position_horizontal".to_owned(),
                hex(clip.position_horizontal),
            );
            part.insert("position_vertical".to_owned(), hex(clip.position_vertical));
            part.insert("rotation".to_owned(), hex(clip.rotation));
            part.insert("alpha".to_owned(), hex(clip.alpha));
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
    if fields.contains_key("visible") {
        fields.insert("visible".to_owned(), json!(found.visible));
    }
    Ok(Value::Object(fields))
}

/// An element of `timers`: `undefined` or its modeled fields.
fn timer(value: &Value) -> ReplayResult<Option<Timer>> {
    if is_undefined(value) {
        return Ok(None);
    }
    Ok(Some(Timer {
        enabledd: flag(field(value, "enabledd")?)?,
        maxcalls: number(field(value, "maxcalls")?)?,
        ticknew: number(field(value, "ticknew")?)?,
        ddelay: number(field(value, "ddelay")?)?,
        actions_target: UseTarget::Index(number(field(value, "actions_target")?)?),
    }))
}

/// A timer as recorded, with its modeled fields after the block.
fn timer_json(entry: Option<&Timer>, recorded: &Value) -> ReplayResult<Value> {
    let Some(found) = entry else {
        return Ok(recorded.clone());
    };
    let mut fields = object(recorded)?.clone();
    fields.insert("enabledd".to_owned(), json!(found.enabledd));
    fields.insert("maxcalls".to_owned(), hex(found.maxcalls));
    fields.insert("ticknew".to_owned(), hex(found.ticknew));
    Ok(Value::Object(fields))
}

/// An element of `atom_interpolation_samples`: `undefined` or its
/// samples `{x, y, t}`.
fn interpolation_samples(value: &Value) -> ReplayResult<Option<Vec<InterpolationSample>>> {
    if is_undefined(value) {
        return Ok(None);
    }
    value
        .as_array()
        .ok_or("interpolation samples")?
        .iter()
        .map(|sample| {
            Ok(InterpolationSample {
                position_horizontal: number(field(sample, "position_horizontal")?)?,
                position_vertical: number(field(sample, "position_vertical")?)?,
                time: number(field(sample, "t")?)?,
            })
        })
        .collect::<ReplayResult<_>>()
        .map(Some)
}

/// A rider as the recording shows it: the character object of its slot,
/// as the input recorded it, with its modeled fields after the block.
fn recorded_rider(replayed: &Replayed, rider: usize) -> ReplayResult<Value> {
    Err(format!(
        "rider {rider} of {} characters is not compared",
        replayed.world.mens.len()
    )
    .into())
}

/// Globals a block names that this crate keeps as display, network or
/// builtins; each must keep its recorded value, except the display clips
/// whose changes the block's events reproduce ([`checked_display`]).
const KEPT: [&str; 22] = [
    "globalThis",
    "stage",
    "@lag_panel",
    "mp_ping_last",
    "mp_ping_rl",
    "mp_app",
    "timeshiftch",
    "@slow_up",
    "vol",
    "@whitness",
    "myCursor",
    "new_active",
    "@heal_hint",
    "surf_lnk",
    "Math",
    "getTimer",
    "mouseX",
    "mouseY",
    "@PlayerLogic",
    "mc",
    "graphics_3d",
    "graphics_3d_front",
];

/// Display clips whose recorded changes the events of the block are
/// checked against instead.
fn checked_display(key: &str) -> bool {
    matches!(key, "graphics_3d" | "graphics_3d_front")
}

/// Replay `line` with `run`, which gets the clock and the stage mouse of
/// the sample. Returns the number of samples replayed.
fn replay(
    root: &str,
    kept: &[&str],
    run: impl Fn(&mut Replayed, &mut dyn FnMut() -> f64, FrameInput) -> Option<()>,
) -> ReplayResult<usize> {
    let mut count = 0;
    let mut stream = samples(root)?;
    for sample in &mut stream {
        let sample = sample?;
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        if !flag(field(&sample, "complete")?)? {
            continue;
        }
        let input = object(field(field(&sample, "input")?, "globals")?)?;
        let expected = object(field(field(&sample, "output")?, "globals")?)?;
        let mut replayed = Replayed::default();
        replayed.state.lite_phys = flag(field(&sample, "lite")?)?;
        if let Some(draws) = sample.get("draws").and_then(Value::as_array) {
            replayed.draws = draws.iter().map(number).collect::<ReplayResult<_>>()?;
        }
        for (key, value) in input {
            if kept.contains(&key.as_str()) {
                continue;
            }
            if !load(&mut replayed, key, value, input)? && !KEPT.contains(&key.as_str()) {
                return Err(format!("{label}: unknown global {key}").into());
            }
        }
        let clock_value = number(field(&sample, "clock")?)?;
        let mut clock = || clock_value;
        let stage_mouse = (
            input.get("mouseX").map(number).transpose()?.unwrap_or(0.0),
            input.get("mouseY").map(number).transpose()?.unwrap_or(0.0),
        );
        run(&mut replayed, &mut clock, FrameInput { stage_mouse })
            .ok_or_else(|| format!("{label}: the block returned None"))?;
        let mut actual = Map::new();
        for (key, value) in input {
            if key == "str" && !expected.contains_key(key) {
                let is_written = replayed
                    .state
                    .str_value
                    .as_ref()
                    .is_some_and(|value| {
                        !matches!(value, pb2_game::contact::StrValue::Text(text) if text.starts_with(UNWRITTEN_TEXT))
                    });
                if !is_written {
                    return Err(format!("{label}: str is a string after the block").into());
                }
                continue;
            }
            let after = expected
                .get(key)
                .ok_or_else(|| format!("{label}: no output {key}"))?;
            if checked_display(key) && !kept.contains(&key.as_str()) {
                check_layers(&replayed, key, after)?;
                actual.insert(key.clone(), after.clone());
                continue;
            }
            if kept.contains(&key.as_str()) {
                actual.insert(key.clone(), value.clone());
                continue;
            }
            let dumped = dump(&mut replayed, key, value)?;
            actual.insert(key.clone(), dumped.unwrap_or_else(|| value.clone()));
        }
        if let (Some(game), Some(after)) = (actual.get("game").cloned(), expected.get("game")) {
            let mut fields = object(&game)?.clone();
            if let Some(recorded) = after.get("interpolation_data") {
                fields.insert("interpolation_data".to_owned(), recorded.clone());
            }
            actual.insert("game".to_owned(), Value::Object(fields));
        }
        if actual.contains_key("mc") {
            let element = |list: &str, position: usize| {
                actual
                    .get(list)
                    .and_then(|found| found.get(position))
                    .cloned()
            };
            let named = match replayed.state.mc {
                ClipRef::Character(character) => element("mens", character),
                ClipRef::Vehicle(vehicle) => element("vehicles", vehicle),
                ClipRef::Gun(gun) => element("guns", gun),
                ClipRef::Barrel(found) => element("barrels", found),
                ClipRef::Flare(found) => element("flare", found),
                ClipRef::Undefined
                | ClipRef::Null
                | ClipRef::Door(_)
                | ClipRef::Switch(_)
                | ClipRef::BackgroundSprite(_)
                | ClipRef::Region(_)
                | ClipRef::WaterClip(_)
                | ClipRef::Decor(_)
                | ClipRef::FormerGun
                | ClipRef::UnlistedGun => input.get("mc").cloned(),
            };
            actual.insert(
                "mc".to_owned(),
                named.ok_or("mc names an unrecorded object")?,
            );
        }
        if actual.contains_key("mc2") {
            let named = match replayed.state.mc2 {
                Some(Subject::Character(character)) => actual
                    .get("mens")
                    .and_then(|list| list.get(character))
                    .cloned(),
                Some(Subject::Gun(gun)) => {
                    actual.get("guns").and_then(|list| list.get(gun)).cloned()
                }
                Some(Subject::Vehicle(vehicle)) => actual
                    .get("vehicles")
                    .and_then(|list| list.get(vehicle))
                    .cloned(),
                Some(Subject::Barrel(_) | Subject::Decor(_)) | None => input.get("mc2").cloned(),
            };
            actual.insert(
                "mc2".to_owned(),
                named.ok_or("mc2 names an unrecorded object")?,
            );
        }
        assert_eq!(&actual, expected, "{label}");
        count += 1;
    }
    stream.finish()?;
    Ok(count)
}

/// The layers follow `game`: their recorded position after the block is
/// the one [`Event::PlaceLayers`] gives.
fn check_layers(replayed: &Replayed, key: &str, after: &Value) -> ReplayResult<()> {
    let placed = replayed.events.0.iter().find_map(|event| match event {
        Event::PlaceLayers(horizontal, vertical, _) => Some((*horizontal, *vertical)),
        _ => None,
    });
    let (horizontal, vertical) = placed.ok_or("no PlaceLayers event")?;
    assert_eq!(
        field(after, "position_horizontal")?,
        &hex(horizontal),
        "{key}"
    );
    assert_eq!(field(after, "position_vertical")?, &hex(vertical), "{key}");
    Ok(())
}

/// The held buttons of every sampled tick.
#[test]
fn replay_frame_buttons() -> ReplayResult<()> {
    let count = replay("take_pressed_buttons", &[], |replayed, _, _| {
        pb2_game::frame::take_pressed_buttons(&mut replayed.state);
        Some(())
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_frame_buttons: {count} samples");
    Ok(())
}

/// The frame start with the recorded clock and stage mouse.
#[test]
fn replay_frame_start() -> ReplayResult<()> {
    let count = replay("start_frame", &[], |replayed, clock, input| {
        pb2_game::frame::start_frame(
            &mut replayed.state,
            &replayed.world,
            &replayed.level,
            &mut replayed.events,
            input,
            &mut || clock(),
        )?
        .map(|_| ())
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_frame_start: {count} samples");
    Ok(())
}

/// The render bounds, time shift and overlay.
#[test]
fn replay_prepare_world_step() -> ReplayResult<()> {
    let count = replay("prepare_world_step", &[], |replayed, _, _| {
        pb2_game::frame::prepare_world_step(
            &mut replayed.state,
            &replayed.world,
            &mut replayed.events,
        )
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_prepare_world_step: {count} samples");
    Ok(())
}

/// The camera with the recorded clock.
#[test]
fn replay_camera() -> ReplayResult<()> {
    let count = replay("update_camera", &[], |replayed, clock, _| {
        let mut call = || clock();
        pb2_game::camera::update_camera(
            &mut replayed.state,
            &mut replayed.world,
            &mut replayed.events,
            &mut replayed.locals,
            &mut call,
        )
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_camera: {count} samples");
    Ok(())
}

/// The view: the shake, the heal hint and the layers, whose recorded
/// positions follow `game`.
#[test]
fn replay_view() -> ReplayResult<()> {
    let count = replay("update_view", &[], |replayed, clock, _| {
        let time = clock();
        pb2_game::camera::update_view(
            &mut replayed.state,
            &replayed.world,
            &mut replayed.events,
            &mut replayed.locals,
            time,
        )
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_view: {count} samples");
    Ok(())
}

/// `UpdateAtomPathCache` with the recorded clock.
#[test]
fn replay_update_atom_path_cache() -> ReplayResult<()> {
    let count = replay("update_atom_path_cache", &[], |replayed, clock, _| {
        pb2_game::frame::update_atom_path_cache(&replayed.state, &mut replayed.world, clock())
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_update_atom_path_cache: {count} samples");
    Ok(())
}

/// Globals of the vehicle loop's callees (`tools/oracle/physics-scope.ts`,
/// `vehicleCallees`) that the ledges, the only kind the scenes hold, do not
/// name: each must keep its recorded value.
const VEHICLE_CALLEE_GLOBALS: [&str; 74] = [
    "gunstotal",
    "mc2",
    "@steel_hard",
    "arad",
    "amat",
    "around",
    "chdef",
    "acollided",
    "aio",
    "atim",
    "chio",
    "x3",
    "y3",
    "x4",
    "n2",
    "@walker_die",
    "@walker_phase1",
    "@walker_phase2",
    "@box_die",
    "@drone_die",
    "@corvett_die",
    "@walking_zoom",
    "vehhp",
    "i6",
    "watertotal",
    "wax",
    "waw",
    "way",
    "wah",
    "wa_friction",
    "super_computer",
    "c_sim_stress",
    "@explode1",
    "@explode2",
    "@explode_underwater",
    "cr_i4",
    "i5",
    "chtotal",
    "ch_p",
    "ch_c",
    "aof",
    "atom_hash_keys",
    "atom_interpolation_samples",
    "ablood",
    "ainwater",
    "ainwater_shape",
    "crjoint_cycle",
    "mp_myspecials_total",
    "mp_myspecials",
    "mp_specials",
    "disposing_atom",
    "easy_mode",
    "no_psi",
    "tracer_i4",
    "boxestotal",
    "doorstotal",
    "boxx",
    "a_rectangle_min_x",
    "boxy",
    "a_rectangle_min_y",
    "boxw",
    "a_rectangle_max_x",
    "boxh",
    "a_rectangle_max_y",
    "min_x",
    "max_x",
    "min_y",
    "max_y",
    "a",
    "b",
    "tmp2",
    "owner_range",
    "ragdoll_collide",
    "tracep",
];

/// The vehicle loop: every scene holds four ledges (kind 6),
/// without a door or a rider.
#[test]
fn replay_vehicles() -> ReplayResult<()> {
    let count = replay(
        "update_vehicles",
        &VEHICLE_CALLEE_GLOBALS,
        |replayed, clock, _| {
            let time = clock();
            pb2_game::vehicle::update_vehicles(
                &mut replayed.state,
                &mut replayed.world,
                &mut replayed.events,
                &mut replayed.locals,
                time,
                &mut || clock(),
            )
        },
    )?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_vehicles: {count} samples");
    Ok(())
}

/// `min_max`: the returned value of every sample.
#[test]
fn replay_min_max() -> ReplayResult<()> {
    let mut count = 0;
    let mut stream = samples("min_max")?;
    for sample in &mut stream {
        let sample = sample?;
        let args = field(field(&sample, "input")?, "args")?
            .as_array()
            .ok_or("args")?;
        let [lower, value, upper] = [0, 1, 2].map(|index| args.get(index).map(number));
        let returned = pb2_game::physics::min_max(
            lower.ok_or("lower")??,
            value.ok_or("value")??,
            upper.ok_or("upper")??,
        );
        assert_eq!(field(&sample, "returned")?, &hex(returned), "{sample}");
        count += 1;
    }
    stream.finish()?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_min_max: {count} samples");
    Ok(())
}

/// `snap_bone`, the gun loop's bone snap: every atom array after the
/// call.
#[test]
fn replay_snap_bone() -> ReplayResult<()> {
    let mut count = 0;
    let mut stream = samples("snap_bone")?;
    for sample in &mut stream {
        let sample = sample?;
        let input = field(&sample, "input")?;
        let args = numbers(field(input, "args")?)?;
        let [atom, horizontal, vertical, anchor] =
            <[f64; 4]>::try_from(args).map_err(|_| "four arguments")?;
        let mut replayed = Replayed::default();
        for (key, value) in object(field(input, "globals")?)? {
            if !load(&mut replayed, key, value, object(field(input, "globals")?)?)? {
                return Err(format!("unknown global {key}").into());
            }
        }
        pb2_game::bone::snap_bone(&mut replayed.world, atom, (horizontal, vertical), anchor)
            .ok_or("snap_bone failed")?;
        for (key, value) in object(field(field(&sample, "output")?, "globals")?)? {
            let dumped = dump(&mut replayed, key, value)?.ok_or("undumped")?;
            assert_eq!(&dumped, value, "{key}");
        }
        count += 1;
    }
    stream.finish()?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_snap_bone: {count} samples");
    Ok(())
}

/// Globals of the gun loop and its callees (`tools/oracle/physics-scope.ts`,
/// `gunCallees`) that the captured guns do not write: each must keep its
/// recorded value.
const GUN_CALLEE_GLOBALS: [&str; 27] = [
    "mc2",
    "MAX_INTERPOLATION_MORPH",
    "@weapon_bar",
    "@wea_pickup",
    "@network_report",
    "a",
    "b",
    "tmp2",
    "min_x",
    "max_x",
    "min_y",
    "max_y",
    "a_rectangle_min_x",
    "a_rectangle_min_y",
    "a_rectangle_max_x",
    "a_rectangle_max_y",
    "tracer_i4",
    "doorstotal",
    "boxx",
    "boxy",
    "boxw",
    "boxh",
    "arad",
    "aof",
    "owner_range",
    "no_psi",
    "doors",
];

/// The gun loop with the recorded clock as the frame's time stamp:
/// pistols held, reloading, picked up and lying.
#[test]
fn replay_guns() -> ReplayResult<()> {
    let count = replay("update_guns", &GUN_CALLEE_GLOBALS, |replayed, clock, _| {
        let time = clock();
        replayed.state.draws = replayed.draws.iter().copied().collect();
        pb2_game::gun_loop::update_guns(
            &mut replayed.state,
            &mut replayed.world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut replayed.events,
            &mut replayed.locals,
            time,
            &mut || clock(),
        )
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_guns: {count} samples");
    Ok(())
}

/// The timer loop: no captured map has a timer.
#[test]
fn replay_timers() -> ReplayResult<()> {
    let count = replay("update_timers", &[], |replayed, _, _| {
        pb2_game::timer_loop::update_timers(
            &mut replayed.state,
            &mut replayed.world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut replayed.events,
            &|| 0.0,
            &mut replayed.locals,
        )
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_timers: {count} samples");
    Ok(())
}

/// Globals of the barrel loop's callees (`tools/oracle/physics-scope.ts`,
/// `barrelCallees`, recorded since target/scenes-frame-barrel) that the
/// loop leaves alone: no barrel breaks inside the loop in the samples.
const BARREL_CALLEE_GLOBALS: [&str; 188] = [
    "atom_interpolation_samples",
    "watertotal",
    "wax",
    "waw",
    "way",
    "wah",
    "wa_friction",
    "@glass1",
    "@glass2",
    "mp_myspecials_total",
    "mp_myspecials",
    "mp_specials",
    "disposing_atom",
    "atom_hash_keys",
    "alert_i5",
    "playerstotal",
    "alert_tes",
    "atotal",
    "cr_i4",
    "i5",
    "chtotal",
    "ch_p",
    "ch_c",
    "chio",
    "lax",
    "lay",
    "amat",
    "arad",
    "around",
    "ablood",
    "atim",
    "ainwater",
    "ainwater_shape",
    "crjoint_cycle",
    "chdef",
    "chdamp",
    "chtypa",
    "dist_to_face",
    "shakeammout",
    "flakes_total",
    "flakes",
    "mp_favor_the_shooter",
    "allow",
    "is2",
    "shnades_total",
    "shnades",
    "mp_spectator",
    "@network_report",
    "vehicles",
    "owner_base_vehicles",
    "lampstotal",
    "lamps_power2",
    "lamps_x",
    "lamps_y",
    "i6",
    "maximum_hit_delay_time",
    "@retry_delay",
    "apply_remote_impulses",
    "effcolor",
    "screen_effects",
    "@whitness",
    "mp_allow_client_side_kills",
    "naive_hit_confirmation",
    "@swords",
    "@no_model",
    "gunstotal",
    "guns",
    "mp_ping2",
    "mc2",
    "possible_bullet_data",
    "allow_light_break",
    "tracer_i4",
    "boxestotal",
    "doorstotal",
    "boxx",
    "a_rectangle_min_x",
    "boxy",
    "a_rectangle_min_y",
    "boxw",
    "a_rectangle_max_x",
    "boxh",
    "a_rectangle_max_y",
    "doors",
    "min_x",
    "max_x",
    "min_y",
    "max_y",
    "dx",
    "a",
    "b",
    "tmp2",
    "owner_range",
    "@barrel",
    "@barrel2",
    "@explode_underwater",
    "nonmute",
    "s_channel",
    "last_channel",
    "smod",
    "smod2",
    "vol3d",
    "vol",
    "Event",
    "max_channels",
    "HIT_SOUNDS",
    "hit_frame_damage",
    "mp_app",
    "game_mode",
    "@sticker_count",
    "hit_frags",
    "psychoblood_mode",
    "stage",
    "hurt_i4",
    "hpwarning",
    "hpbeepch",
    "BEEP_ON_DEATH",
    "@hp_dead",
    "BEEP_ON_LOW_HEALTH",
    "hp_warn_max",
    "global_regen_speed",
    "global_regen_delay",
    "@hp_warn",
    "temp_keep_dmg_belows",
    "head_hit",
    "body_hit",
    "arms_hit",
    "legs_hit",
    "dying_after",
    "pro_bots",
    "limb_breaking_allowed",
    "violence",
    "casual_mode",
    "@metal_gib",
    "@blood_leg_arm",
    "@legs_task",
    "@arms_task",
    "@blood_body",
    "@blood_body2",
    "hurt_x4",
    "hurt_y4",
    "hurt_xx2",
    "hurt_yy2",
    "owner_base_players",
    "@blood_head",
    "@blood_head2",
    "strict_mode",
    "darkness",
    "hints",
    "fx_volume",
    "show_exp_bar",
    "anonymous_mode",
    "plazma_game",
    "i3",
    "easy_mode",
    "no_psi",
    "atom_hash_cell_size",
    "atom_hash_cells",
    "fps_last",
    "shared_empty_atom_hash_cell",
    "badges_enabled",
    "badge_reached",
    "@badge_custom_map",
    "force_custom_map",
    "@badge_multiplayer",
    "badge_stat",
    "badge_stat_max",
    "@badge_earned",
    "@badge_title",
    "last_badge",
    "ok2",
    "@debug_checks",
    "ef",
    "nextef",
    "@kept_kinds",
    "@maxef",
    "graphics_3d_front",
    "@fail_shot",
    "@water_splash1",
    "@water_splash2",
    "@water_splash3",
    "Blending",
    "@teleport_spawn",
    "@character_text",
    "str",
    "spawn_text_for",
    "eftemp",
    "ef_xx",
    "ef_yy",
];

/// The flare loop in target/scenes-frame-flare (maps/test/flare.xml):
/// one flare on screen and one off it, with the recorded clock as the
/// frame's time stamp.
#[test]
fn replay_flares() -> ReplayResult<()> {
    let count = replay("update_flares", &[], |replayed, clock, _| {
        let time = clock();
        pb2_game::flare::update_flares(
            &mut replayed.state,
            &mut replayed.world,
            &mut replayed.events,
            &mut replayed.locals,
            time,
        )
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_flares: {count} samples");
    Ok(())
}

/// The barrel loop with the recorded clock as the frame's time stamp.
#[test]
fn replay_barrels() -> ReplayResult<()> {
    let count = replay(
        "update_barrels",
        &BARREL_CALLEE_GLOBALS,
        |replayed, clock, _| {
            let time = clock();
            replayed.state.draws = replayed.draws.iter().copied().collect();
            pb2_game::barrel_loop::update_barrels(
                &mut replayed.state,
                &mut replayed.world,
                &mut replayed.events,
                &mut replayed.locals,
                time,
                &|| time,
            )
        },
    )?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_barrels: {count} samples");
    Ok(())
}

/// The clock `update_held_grenade` reads only to send a multiplayer
/// projectile's removal, which no single-player sample does.
const HELD_GRENADE_CLOCK: f64 = f64::NAN;

/// Globals of the thrown grenade block kept as recorded: the throw's
/// sound `nade_throw`.
const HELD_GRENADE_KEPT: [&str; 28] = [
    "@nade_throw",
    "a",
    "a_rectangle_max_x",
    "a_rectangle_max_y",
    "a_rectangle_min_x",
    "a_rectangle_min_y",
    "ainwater",
    "ainwater_shape",
    "b",
    "boxh",
    "boxw",
    "boxx",
    "boxy",
    "doorstotal",
    "max_x",
    "max_y",
    "min_x",
    "min_y",
    "mp_assigning_special",
    "mp_myspecials",
    "owner_base_projectiles",
    "pressed_grenade_kind",
    "puls",
    "pulscur",
    "thin_rectangle_limit",
    "tmp2",
    "tracer_i4",
    "wa_friction",
];

/// The thrown grenade block in the frame scenes: no throw runs in them,
/// so the block leaves everything as it was.
#[test]
fn replay_held_grenade() -> ReplayResult<()> {
    let count = replay(
        "update_held_grenade",
        &HELD_GRENADE_KEPT,
        |replayed, _, _| {
            pb2_game::held_grenade::update_held_grenade(
                &mut replayed.state,
                &mut replayed.world,
                &mut replayed.events,
                &|| HELD_GRENADE_CLOCK,
            )
        },
    )?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_held_grenade: {count} samples");
    Ok(())
}

/// `get_fps` with the recorded clock: `getTimer()` reads the virtual
/// time, which stands still while a tick runs.
#[test]
fn replay_get_fps() -> ReplayResult<()> {
    let count = replay("get_fps", &[], |replayed, clock, _| {
        pb2_game::fps::get_fps(&mut replayed.state, &mut || clock())
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_get_fps: {count} samples");
    Ok(())
}

/// The end of the world step with `get_fps`. The sampler cannot read the
/// edge clips `stage["pb"+n]`: every sampled tick keeps them as
/// `load_map` leaves them, hidden, and the recorded `i4` and speeds are
/// compared.
#[test]
fn replay_end_world_step() -> ReplayResult<()> {
    let count = replay("end_world_step", &[], |replayed, clock, _| {
        pb2_game::frame_end::end_world_step(&mut replayed.state, &mut replayed.world, &mut || {
            clock()
        })
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_end_world_step: {count} samples");
    Ok(())
}

/// The local player of multiplayer; the captures are single player, so
/// the block only reads `mp_mode`.
#[test]
fn replay_show_my_player() -> ReplayResult<()> {
    let count = replay("show_my_player", &[], |replayed, _, _| {
        pb2_game::frame_tail::show_my_player(&replayed.state, &mut replayed.world)
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_show_my_player: {count} samples");
    Ok(())
}

/// The simulation timer and the white flash. The sampler records the
/// flash's `alpha` but not its `visible` accessor: every write that
/// makes the opacity other than 0 shows it and only the fade hides it,
/// with the opacity 0, so a flash is taken as shown where its opacity is
/// not 0; a shown flash at 0 ends the block at 0 as a hidden one does.
#[test]
fn replay_measure_simulation() -> ReplayResult<()> {
    let count = replay("measure_simulation", &[], |replayed, clock, _| {
        pb2_game::frame_tail::measure_simulation(&mut replayed.state, &mut || clock());
        Some(())
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_measure_simulation: {count} samples");
    Ok(())
}

/// The `nick` (`nickname`) of each recorded character or vehicle; one
/// the recording lacks reads as empty.
fn recorded_nicknames(value: &Value) -> ReplayResult<Vec<String>> {
    value
        .as_array()
        .ok_or("expected a list")?
        .iter()
        .map(|element| {
            Ok(element
                .get("nickname")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned())
        })
        .collect()
}

/// A number this crate's `str` cannot hold (a string or `undefined`)
/// loads as this marker before its recorded bits: a block that leaves
/// `str` alone keeps it, and it dumps as recorded.
const UNWRITTEN_TEXT: &str = "\u{0}unwritten number ";

/// The cursor `myCursor`: its frame `cursor_frame`, its clip
/// `_sprite`, the data of the lines `ch2` to `ch4` and its text's
/// `_htmlText`.
fn load_cursor(state: &mut State, value: &Value) -> ReplayResult<()> {
    let crosshair = &mut state.crosshair;
    crosshair.current_frame = number(field(value, "@cursor_frame")?)?;
    let sprite = field(value, "_sprite")?;
    state.cursor_position = (
        number(field(sprite, "position_horizontal")?)?,
        number(field(sprite, "position_vertical")?)?,
    );
    crosshair.sprite.current_frame = number(field(sprite, "current_frame")?)?;
    crosshair.sprite.alpha = number(field(sprite, "alpha")?)?;
    crosshair.sprite.scale_x = number(field(sprite, "scale_x")?)?;
    crosshair.sprite.scale_y = number(field(sprite, "scale_y")?)?;
    let second = field(value, "ch2")?;
    let maybe_number = |found: &Value| -> ReplayResult<Option<f64>> {
        if found
            .as_array()
            .is_some_and(|marker| marker.first() == Some(&json!("undefined")))
        {
            return Ok(None);
        }
        Ok(Some(number(found)?))
    };
    crosshair.lines[1].visible = second
        .get("visible")
        .filter(|found| found.is_boolean())
        .map(flag)
        .transpose()?;
    crosshair.lines[1].alpha = second.get("alpha").map(maybe_number).transpose()?.flatten();
    crosshair.lines[1].scale_x = second
        .get("scale_x")
        .map(maybe_number)
        .transpose()?
        .flatten();
    let [_, _, third, fourth] = &mut crosshair.lines;
    for (line, name) in [(third, "ch3"), (fourth, "ch4")] {
        line.scale_y = field(value, name)?
            .get("scale_y")
            .map(maybe_number)
            .transpose()?
            .flatten();
    }
    let text = field(field(value, "txt")?, "_htmlText")?;
    state.tooltip.text = text.as_str().map(str::to_owned);
    Ok(())
}

/// The cursor as recorded, with the fields [`load_cursor`] reads after
/// the block.
fn cursor_json(state: &State, recorded: &Value) -> ReplayResult<Value> {
    let crosshair = &state.crosshair;
    let mut fields = object(recorded)?.clone();
    fields.insert("@cursor_frame".to_owned(), hex(crosshair.current_frame));
    let mut sprite = object(field(recorded, "_sprite")?)?.clone();
    sprite.insert(
        "position_horizontal".to_owned(),
        hex(state.cursor_position.0),
    );
    sprite.insert("position_vertical".to_owned(), hex(state.cursor_position.1));
    sprite.insert(
        "current_frame".to_owned(),
        hex(crosshair.sprite.current_frame),
    );
    sprite.insert("alpha".to_owned(), hex(crosshair.sprite.alpha));
    sprite.insert("scale_x".to_owned(), hex(crosshair.sprite.scale_x));
    sprite.insert("scale_y".to_owned(), hex(crosshair.sprite.scale_y));
    fields.insert("_sprite".to_owned(), Value::Object(sprite));
    let mut second = object(field(recorded, "ch2")?)?.clone();
    put_line(
        &mut second,
        "visible",
        crosshair.lines[1].visible.map(|shown| json!(shown)),
    );
    put_line(&mut second, "alpha", crosshair.lines[1].alpha.map(hex));
    put_line(&mut second, "scale_x", crosshair.lines[1].scale_x.map(hex));
    fields.insert("ch2".to_owned(), Value::Object(second));
    let [_, _, third, fourth] = &crosshair.lines;
    for (line, name) in [(third, "ch3"), (fourth, "ch4")] {
        let mut part = object(field(recorded, name)?)?.clone();
        put_line(&mut part, "scale_y", line.scale_y.map(hex));
        fields.insert(name.to_owned(), Value::Object(part));
    }
    let mut text = object(field(recorded, "txt")?)?.clone();
    text.insert(
        "_htmlText".to_owned(),
        state
            .tooltip
            .text
            .as_ref()
            .map_or(Value::Null, |found| json!(found)),
    );
    fields.insert("txt".to_owned(), Value::Object(text));
    Ok(Value::Object(fields))
}

/// A cursor line's data property after the frame: its value, or for
/// `undefined` (`None`) `["undefined"]` where the line holds the key and
/// nothing where it does not.
fn put_line(part: &mut serde_json::Map<String, Value>, key: &str, value: Option<Value>) {
    match value {
        Some(found) => {
            part.insert(key.to_owned(), found);
        }
        None => {
            if part.contains_key(key) {
                part.insert(key.to_owned(), json!(["undefined"]));
            }
        }
    }
}

/// The chat clip's lines `item0` to `item10`.
fn load_chat(state: &mut State, value: &Value) -> ReplayResult<()> {
    for (index, line) in state.chat.lines.iter_mut().enumerate() {
        let recorded = field(value, &format!("item{index}"))?;
        line.visible = flag(field(recorded, "_visible")?)?;
        line.position_vertical = number(field(recorded, "position_vertical")?)?;
        line.timer = number(field(recorded, "timer")?)?;
        line.alpha = number(field(recorded, "alpha")?)?;
    }
    Ok(())
}

/// The chat clip as recorded, with its lines after the block.
fn chat_json(state: &State, recorded: &Value) -> ReplayResult<Value> {
    let mut fields = object(recorded)?.clone();
    for (index, line) in state.chat.lines.iter().enumerate() {
        let name = format!("item{index}");
        let mut part = object(field(recorded, &name)?)?.clone();
        part.insert("_visible".to_owned(), json!(line.visible));
        part.insert("position_vertical".to_owned(), hex(line.position_vertical));
        part.insert("timer".to_owned(), hex(line.timer));
        part.insert("alpha".to_owned(), hex(line.alpha));
        fields.insert(name, Value::Object(part));
    }
    Ok(Value::Object(fields))
}

/// The crosshair and the tooltips, with the cursor's frame, clip and
/// text the sampler reads since target/scenes-frame-tail. `str` holds a
/// string after a built tooltip, which the recording drops: there it is
/// checked to be a string.
#[test]
fn replay_cursor_and_tooltips() -> ReplayResult<()> {
    let count = replay("update_crosshair", &[], |replayed, _, _| {
        let shown = pb2_game::crosshair::update_crosshair(&mut replayed.state, &replayed.world)?;
        if shown {
            pb2_game::tooltip::update_tooltip(
                &mut replayed.state,
                &replayed.world,
                &replayed.level,
                &mut replayed.locals,
            )?;
        }
        Some(())
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_cursor_and_tooltips: {count} samples");
    Ok(())
}

/// The chat lines, with the lines `item0` to `item10` the sampler
/// reads since target/scenes-frame-tail.
#[test]
fn replay_chat() -> ReplayResult<()> {
    let count = replay("update_chat", &[], |replayed, _, _| {
        pb2_game::chat::update_chat(&mut replayed.state, &mut replayed.locals)
    })?;
    assert!(count > 0 || evidence::skipped(), "no samples");
    eprintln!("replay_chat: {count} samples");
    Ok(())
}

/// The object `mc2` names, found among the recorded guns, characters and
/// vehicles by its recorded fields.
fn recorded_subject(value: &Value, globals: &Map<String, Value>) -> Option<Subject> {
    let position = |list: &str| {
        globals
            .get(list)
            .and_then(Value::as_array)
            .and_then(|found| found.iter().position(|other| other == value))
    };
    if let Some(found) = position("guns") {
        return Some(Subject::Gun(found));
    }
    if let Some(found) = position("mens") {
        return Some(Subject::Character(found));
    }
    position("vehicles").map(Subject::Vehicle)
}
