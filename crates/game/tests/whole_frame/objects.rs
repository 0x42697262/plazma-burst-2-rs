//! The lists of objects of the whole frame: characters, guns, vehicles,
//! and projectiles, each element's modeled properties by
//! recorded name, and the clips and other objects this crate keeps in its
//! state.

use crate::whole_frame::Game;
use crate::whole_frame::values::{
    ReplayResult, Slot, dump_slot, dump_slot_over, field, flag, hex, is_number, is_undefined, list,
    load_slot, number, object, script_json, script_value,
};
use pb2_game::atom::{AtomPosition, Projectile, Vehicle};
use pb2_game::atom_hash::AtomHashCell;
use pb2_game::atom_life::PositionCorrection;
use pb2_game::contact::{Events, LevelEnd, Player, State, StrValue};
use pb2_game::firing_sound::FiringSound;
use pb2_game::gun_drop::IgnoredGunPick;
use pb2_game::heal::KeptHealth;
use pb2_game::integration::{Gun, PlainObject};
use pb2_game::interpolation::InterpolationSample;
use pb2_game::level_variables::VariableValue;
use pb2_game::map_load::character::{CharacterRecord, CharacterValue};
use pb2_game::map_load::events::MapEvent;
use pb2_game::map_load::level::ClipRef;
use pb2_game::map_load::voices::{InheritedVoice, VoiceHeld};
use pb2_game::var_change_cache::{CachedValue, ClipPlacement};
use serde_json::{Map, Value, json};

/// The white flash `whitness`, recorded by its obfuscated name: the
/// sampler's names (tools/oracle/names.json) lack it.
const WHITNESS: &str = "@whitness";

/// The modeled properties of an element, by recorded name.
type Modeled<Item> = for<'target> fn(&'target mut Item, &str) -> Option<Slot<'target>>;

/// The modeled properties of a character.
#[expect(clippy::too_many_lines, reason = "One arm per property")]
fn player_slot<'target>(player: &'target mut Player, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "visible" | "_visible" => Slot::Flag(&mut player.visible),
        "dead" => Slot::Flag(&mut player.dead),
        "alpha" => Slot::Number(&mut player.alpha),
        "b_toe" => Slot::MaybeNumber(&mut player.b_toe),
        "isplayer" => Slot::Flag(&mut player.isplayer),
        "io" => Slot::Flag(&mut player.io),
        "dying" => Slot::Flag(&mut player.dying),
        "brk_head" => Slot::Flag(&mut player.brk_head),
        "brk_arms" => Slot::Flag(&mut player.brk_arms),
        "brk_legs" => Slot::Flag(&mut player.brk_legs),
        "brk_body" => Slot::Flag(&mut player.brk_body),
        "b_body" => Slot::MaybeNumber(&mut player.b_body),
        "ang" => Slot::Number(&mut player.ang),
        "side" => Slot::Number(&mut player.side),
        "stability" => Slot::Number(&mut player.stability),
        "b_leg1" => Slot::MaybeNumber(&mut player.b_leg1),
        "b_leg2" => Slot::MaybeNumber(&mut player.b_leg2),
        "ch_body" => Slot::Number(&mut player.ch_body),
        "act_movex" => Slot::Number(&mut player.act_movex),
        "deadtim" => Slot::Number(&mut player.deadtim),
        "act_movey" => Slot::Number(&mut player.act_movey),
        "b_head_end" => Slot::MaybeNumber(&mut player.b_head_end),
        "incar" => Slot::Number(&mut player.incar),
        "@holding_vehicle" => Slot::Number(&mut player.holding_vehicle),
        "b_arm2" => Slot::MaybeNumber(&mut player.b_arm2),
        "key_fall" => Slot::Flag(&mut player.key_fall),
        "b_arm1" => Slot::MaybeNumber(&mut player.b_arm1),
        "b_head_start" => Slot::MaybeNumber(&mut player.b_head_start),
        "stand" => Slot::Flag(&mut player.stand),
        "idd" => Slot::Number(&mut player.idd),
        "sit" => Slot::Number(&mut player.sit),
        "scale" => Slot::Plain(&mut player.scale),
        "hmax" => Slot::Number(&mut player.hmax),
        "can_drop_guns" => Slot::Flag(&mut player.can_drop_guns),
        "arm_nade" => Slot::Script(&mut player.arm_nade),
        "is_ghost" => Slot::Flag(&mut player.is_ghost),
        "real_hea" => Slot::Number(&mut player.real_hea),
        "antigravity" => Slot::Number(&mut player.antigravity),
        "antigravity_radius" => Slot::Number(&mut player.antigravity_radius),
        "mobility" => Slot::Number(&mut player.mobility),
        "inwater" => Slot::Flag(&mut player.inwater),
        "can_be_hit" => Slot::Flag(&mut player.can_be_hit),
        "jump_scale" => Slot::Number(&mut player.jump_scale),
        "char" => Slot::Number(&mut player.char),
        "act_fire" => Slot::Flag(&mut player.act_fire),
        "lastshotby" => Slot::Number(&mut player.lastshotby),
        "ping" => Slot::Number(&mut player.ping),
        "mp_offset_x" => Slot::Number(&mut player.mp_offset_x),
        "mp_offset_y" => Slot::Number(&mut player.mp_offset_y),
        "hp_arms" => Slot::Number(&mut player.hp_arms),
        "hp_legs" => Slot::Number(&mut player.hp_legs),
        "hp_body" => Slot::Number(&mut player.hp_body),
        "hp_head" => Slot::Number(&mut player.hp_head),
        "last_shoot_chance" => Slot::Flag(&mut player.last_shoot_chance),
        "mp_controlled" => Slot::Flag(&mut player.mp_controlled),
        "mp_time" => Slot::Script(&mut player.mp_time),
        "mp_x" => Slot::Number(&mut player.mp_x),
        "mp_y" => Slot::Number(&mut player.mp_y),
        "mp_tox" => Slot::Number(&mut player.mp_tox),
        "mp_toy" => Slot::Number(&mut player.mp_toy),
        "mp_x2" => Slot::Script(&mut player.mp_x2),
        "mp_y2" => Slot::Script(&mut player.mp_y2),
        "mp_tox2" => Slot::Script(&mut player.mp_tox2),
        "mp_toy2" => Slot::Script(&mut player.mp_toy2),
        "ondeath" => Slot::Target(&mut player.ondeath),
        "mp_must_shoot_once" => Slot::Script(&mut player.mp_must_shoot_once),
        "b_brk1" => Slot::MaybeNumber(&mut player.b_brk1),
        "b_brk2" => Slot::MaybeNumber(&mut player.b_brk2),
        "whenlastshot" => Slot::Number(&mut player.whenlastshot),
        "pressure" => Slot::Number(&mut player.pressure),
        "notspawned" => Slot::Flag(&mut player.notspawned),
        "lastshotbygun" => Slot::LastGun(&mut player.lastshotbygun),
        "regentim" => Slot::Number(&mut player.regentim),
        "last_contact" => Slot::Number(&mut player.last_contact),
        "enemy_vis_tim" => Slot::Number(&mut player.enemy_vis_tim),
        "walk_x" => Slot::Script(&mut player.walk_x),
        "walk_bug" => Slot::Script(&mut player.walk_bug),
        "fire_pending" => Slot::Flag(&mut player.fire_pending),
        "sword_spam_strength" => Slot::Number(&mut player.sword_spam_strength),
        "wep_pause" => Slot::Number(&mut player.wep_pause),
        "boost" => Slot::Number(&mut player.boost),
        "melee_ani" => Slot::Number(&mut player.melee_ani),
        "melee_tim" => Slot::Number(&mut player.melee_tim),
        "sword_life" => Slot::Number(&mut player.sword_life),
        "lastshot" => Slot::Hit(&mut player.lastshot),
        "waiting" => Slot::Number(&mut player.waiting),
        "moving_speed" => Slot::Number(&mut player.moving_speed),
        "idle_phase" => Slot::Number(&mut player.idle_phase),
        "step_sound_phase" => Slot::Number(&mut player.step_sound_phase),
        "no_psi" => Slot::Flag(&mut player.no_psi),
        "notseen" => Slot::Flag(&mut player.notseen),
        "blood_red" => Slot::Number(&mut player.blood_red),
        "blood_green" => Slot::Number(&mut player.blood_green),
        "blood_blue" => Slot::Number(&mut player.blood_blue),
        "ch_leg1_max" => Slot::Number(&mut player.ch_leg1_max),
        "ch_leg2_max" => Slot::Number(&mut player.ch_leg2_max),
        "ch_leg1_damp" => Slot::Number(&mut player.ch_leg1_damp),
        "ch_leg2_damp" => Slot::Number(&mut player.ch_leg2_damp),
        "ch_body_ang1" => Slot::Number(&mut player.ch_body_ang1),
        "ch_body_ang2" => Slot::Number(&mut player.ch_body_ang2),
        "ch_spine" => Slot::Number(&mut player.ch_spine),
        "ch_brk1" => Slot::Number(&mut player.ch_brk1),
        "ch_brk2" => Slot::Number(&mut player.ch_brk2),
        "list_only" => Slot::Flag(&mut player.list_only),
        "voice_quiet_until" => Slot::Number(&mut player.voice_quiet_until),
        "last_say_sound" => Slot::Script(&mut player.last_say_sound),
        "defih" => Slot::Number(&mut player.defih),
        "arm1_psi_visible" => Slot::Flag(&mut player.arm1_psi_visible),
        "arm2_psi_visible" => Slot::Flag(&mut player.arm2_psi_visible),
        "armored" => Slot::Number(&mut player.armored),
        "botaction" => Slot::Number(&mut player.botaction),
        "curwea" => Slot::Number(&mut player.curwea),
        "hea" => Slot::Number(&mut player.hea),
        "hunt" => Slot::Number(&mut player.hunt),
        "position_horizontal" => Slot::Number(&mut player.position_horizontal),
        "position_vertical" => Slot::Number(&mut player.position_vertical),
        "rand" => Slot::Number(&mut player.rand),
        "rand2" => Slot::Number(&mut player.rand2),
        "rand3" => Slot::Number(&mut player.rand3),
        "randtim" => Slot::Number(&mut player.randtim),
        "respawns" => Slot::Number(&mut player.respawns),
        "tarx" => Slot::Number(&mut player.tarx),
        "tary" => Slot::Number(&mut player.tary),
        "team" => Slot::Number(&mut player.team),
        "tox" => Slot::Number(&mut player.tox),
        "toy" => Slot::Number(&mut player.toy),
        "voice_enemy_down_chance" => Slot::Script(&mut player.voice_enemy_down_chance),
        _ => return None,
    })
}

/// The modeled properties of a gun.
fn gun_slot<'target>(gun: &'target mut Gun, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "alpha" => Slot::Number(&mut gun.clip.alpha),
        "scale_y" => Slot::Plain(&mut gun.clip.scale_y),
        "scale_x" => Slot::Plain(&mut gun.clip.scale_x),
        "@atom_horizontal" => Slot::Number(&mut gun.clip.atom_horizontal),
        "@atom_vertical" => Slot::Number(&mut gun.clip.atom_vertical),
        "@atom_rotation" => Slot::MaybeNumber(&mut gun.clip.atom_rotation),
        "stat_class" => Slot::Number(&mut gun.stat_class),
        "model" => Slot::Text(&mut gun.model),
        "io" => Slot::Flag(&mut gun.io),
        "forcars" => Slot::Flag(&mut gun.forcars),
        "picken_by" => Slot::Number(&mut gun.picken_by),
        "b_p1" => Slot::MaybeNumber(&mut gun.b_p1),
        "b_p2" => Slot::MaybeNumber(&mut gun.b_p2),
        "len1" => Slot::Number(&mut gun.len1),
        "len2" => Slot::Number(&mut gun.len2),
        "rotation" => Slot::Plain(&mut gun.rotation.0),
        "deadtim" => Slot::Number(&mut gun.clip.deadtim),
        "current_frame" => Slot::Number(&mut gun.current_frame),
        "idd" => Slot::Number(&mut gun.idd),
        "speed_multiplier" => Slot::Number(&mut gun.speed_multiplier),
        "ready" => Slot::Flag(&mut gun.ready),
        "floatframe" => Slot::Number(&mut gun.floatframe),
        "total_frames" => Slot::Number(&mut gun.total_frames),
        "onreload" => Slot::Target(&mut gun.clip.onreload),
        "av" => Slot::Number(&mut gun.av),
        "stat_averange_max" => Slot::Number(&mut gun.clip.stat_averange_max),
        "stat_averange_substract" => Slot::Number(&mut gun.clip.stat_averange_substract),
        "stat_averange_min" => Slot::Number(&mut gun.clip.stat_averange_min),
        "ch_ch1" => Slot::Number(&mut gun.clip.ch_ch1),
        "zpos" => Slot::Number(&mut gun.clip.zpos),
        "attachment" => Slot::Number(&mut gun.clip.attachment),
        "wep" => Slot::Number(&mut gun.wep),
        "nadekind" => Slot::Number(&mut gun.clip.nadekind),
        "upg" => Slot::Script(&mut gun.clip.upg),
        "command" => Slot::Script(&mut gun.command),
        "stat_cursor" => Slot::Number(&mut gun.clip.stat_cursor),
        "knockback_multiplier" => Slot::Plain(&mut gun.knockback_multiplier),
        "onshot" => Slot::Target(&mut gun.onshot),
        "stat_averange_add" => Slot::Number(&mut gun.stat_averange_add),
        "stat_count" => Slot::Number(&mut gun.stat_count),
        "stat_averange" => Slot::Number(&mut gun.stat_averange),
        "xpos1" => Slot::Number(&mut gun.xpos1),
        "xpos2" => Slot::Number(&mut gun.xpos2),
        "custom_life" => Slot::Number(&mut gun.custom_life),
        "custom_speed" => Slot::Number(&mut gun.custom_speed),
        "recoil_multiplier" => Slot::Number(&mut gun.recoil_multiplier),
        "projectile_scale" => Slot::Number(&mut gun.projectile_scale),
        "stat_bullets" => Slot::Plain(&mut gun.stat_bullets),
        "visible" | "_visible" => Slot::Flag(&mut gun.clip.visible),
        "fire_tim" => Slot::Number(&mut gun.clip.fire_tim),
        "position_horizontal" => Slot::Number(&mut gun.position_horizontal),
        "position_vertical" => Slot::Number(&mut gun.position_vertical),
        "shots_left" => Slot::Number(&mut gun.shots_left),
        "stat_power" => Slot::Number(&mut gun.stat_power),
        _ => return None,
    })
}

/// The modeled properties of a vehicle.
fn vehicle_slot<'target>(vehicle: &'target mut Vehicle, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "dead" => Slot::Flag(&mut vehicle.dead),
        "alpha" => Slot::Number(&mut vehicle.alpha),
        "io" => Slot::Flag(&mut vehicle.io),
        "master" => Slot::Number(&mut vehicle.master),
        "typ" => Slot::Number(&mut vehicle.typ),
        "b_w1" => Slot::MaybeNumber(&mut vehicle.b_w1),
        "b_w2" => Slot::MaybeNumber(&mut vehicle.b_w2),
        "wep0" => Slot::Number(&mut vehicle.wep0),
        "b_p1" => Slot::MaybeNumber(&mut vehicle.b_p1),
        "b_c" => Slot::MaybeNumber(&mut vehicle.b_c),
        "b_p2" => Slot::MaybeNumber(&mut vehicle.b_p2),
        "side" => Slot::Number(&mut vehicle.side),
        "b_c2" => Slot::MaybeNumber(&mut vehicle.b_c2),
        "b_c3" => Slot::MaybeNumber(&mut vehicle.b_c3),
        "b_w1b" => Slot::MaybeNumber(&mut vehicle.b_w1b),
        "b_w2b" => Slot::MaybeNumber(&mut vehicle.b_w2b),
        "deadtim" => Slot::Number(&mut vehicle.deadtim),
        "ch_cross2" => Slot::Number(&mut vehicle.ch_cross2),
        "b_p3" => Slot::MaybeNumber(&mut vehicle.b_p3),
        "move_state" => Slot::Number(&mut vehicle.move_state),
        "move_height" => Slot::Number(&mut vehicle.move_height),
        "corpse_h" => Slot::Number(&mut vehicle.corpse_h),
        "jump_state" => Slot::Number(&mut vehicle.jump_state),
        "jump_state2" => Slot::Number(&mut vehicle.jump_state2),
        "wep1" => Slot::Number(&mut vehicle.wep1),
        "wep2" => Slot::Number(&mut vehicle.wep2),
        "grabtim" => Slot::Number(&mut vehicle.grabtim),
        "current_frame" => Slot::Number(&mut vehicle.current_frame),
        "b_c1" => Slot::MaybeNumber(&mut vehicle.b_c1),
        "resttim" => Slot::Number(&mut vehicle.resttim),
        "attached" => Slot::Number(&mut vehicle.attached),
        "idd" => Slot::Number(&mut vehicle.idd),
        "hmax" => Slot::Number(&mut vehicle.hmax),
        "@shown" => Slot::Flag(&mut vehicle.shown),
        "ecosystem" => Slot::Flag(&mut vehicle.ecosystem),
        "lastgun" => Slot::Number(&mut vehicle.lastgun),
        "hea" => Slot::Number(&mut vehicle.hea),
        "rotation" => Slot::Number(&mut vehicle.rotation),
        "position_horizontal" => Slot::Number(&mut vehicle.position_horizontal),
        "position_vertical" => Slot::Number(&mut vehicle.position_vertical),
        "b_lt" => Slot::MaybeNumber(&mut vehicle.corners[0]),
        "b_rt" => Slot::MaybeNumber(&mut vehicle.corners[1]),
        "b_lb" => Slot::MaybeNumber(&mut vehicle.corners[2]),
        "b_rb" => Slot::MaybeNumber(&mut vehicle.corners[3]),
        "b_lt2" => Slot::MaybeNumber(&mut vehicle.corners2[0]),
        "b_rt2" => Slot::MaybeNumber(&mut vehicle.corners2[1]),
        "b_lb2" => Slot::MaybeNumber(&mut vehicle.corners2[2]),
        "b_rb2" => Slot::MaybeNumber(&mut vehicle.corners2[3]),
        "ch_t0" => Slot::Number(&mut vehicle.ch_t[0]),
        "ch_t1" => Slot::Number(&mut vehicle.ch_t[1]),
        "ch_t2" => Slot::Number(&mut vehicle.ch_t[2]),
        "ch_t3" => Slot::Number(&mut vehicle.ch_t[3]),
        "ch_t4" => Slot::Number(&mut vehicle.ch_t[4]),
        "ch_t5" => Slot::Number(&mut vehicle.ch_t[5]),
        "ch_t6" => Slot::Number(&mut vehicle.ch_t[6]),
        "ch_t7" => Slot::Number(&mut vehicle.ch_t[7]),
        "ch_cross" => Slot::Number(&mut vehicle.ch_cross),
        "ch_leg1upper" => Slot::Number(&mut vehicle.ch_legs[0]),
        "ch_leg1lower" => Slot::Number(&mut vehicle.ch_legs[1]),
        "ch_leg2upper" => Slot::Number(&mut vehicle.ch_legs[2]),
        "ch_leg2lower" => Slot::Number(&mut vehicle.ch_legs[3]),
        "b_c0" => Slot::MaybeNumber(&mut vehicle.rope_atoms[0]),
        "b_c4" => Slot::MaybeNumber(&mut vehicle.rope_atoms[1]),
        "b_c5" => Slot::MaybeNumber(&mut vehicle.rope_atoms[2]),
        "b_c6" => Slot::MaybeNumber(&mut vehicle.rope_atoms[3]),
        "b_c7" => Slot::MaybeNumber(&mut vehicle.rope_atoms[4]),
        "b_c8" => Slot::MaybeNumber(&mut vehicle.rope_atoms[5]),
        "b_c9" => Slot::MaybeNumber(&mut vehicle.rope_atoms[6]),
        "@grab_position" => Slot::Number(&mut vehicle.grab_position),
        _ => return None,
    })
}

/// The modeled properties of a projectile.
fn projectile_slot<'target>(bullet: &'target mut Projectile, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "visible" | "_visible" => Slot::Flag(&mut bullet.visible),
        "dead" => Slot::Flag(&mut bullet.dead),
        "master" => Slot::Number(&mut bullet.master),
        "rotation" => Slot::Number(&mut bullet.rotation),
        "current_frame" => Slot::Number(&mut bullet.current_frame),
        "attached" => Slot::Number(&mut bullet.attached),
        "scale" => Slot::Number(&mut bullet.scale),
        "nadekind" => Slot::Number(&mut bullet.nadekind),
        "inwater" => Slot::Script(&mut bullet.inwater),
        "power" => Slot::Number(&mut bullet.power),
        "lag" => Slot::Number(&mut bullet.lag),
        "notbliped" => Slot::Flag(&mut bullet.notbliped),
        "nx" => Slot::Number(&mut bullet.nx),
        "ny" => Slot::Number(&mut bullet.ny),
        "maxpower" => Slot::Number(&mut bullet.maxpower),
        "knockback_multiplier" => Slot::Plain(&mut bullet.knockback_multiplier),
        "lastinbox" => Slot::Number(&mut bullet.lastinbox),
        "maxbulletlife" => Slot::Number(&mut bullet.maxbulletlife),
        "hasexploded" => Slot::Flag(&mut bullet.hasexploded),
        "radius" => Slot::Number(&mut bullet.radius),
        "heapo" => Slot::Number(&mut bullet.heapo),
        "losthea" => Slot::Number(&mut bullet.losthea),
        "life" => Slot::Number(&mut bullet.life),
        "@water_ticks" => Slot::Number(&mut bullet.water_ticks),
        "@network_id" => Slot::Script(&mut bullet.network_id),
        "@network_kind" => Slot::Script(&mut bullet.network_kind),
        "cclass" => Slot::Number(&mut bullet.cclass),
        "hea" => Slot::Number(&mut bullet.hea),
        "position_horizontal" => Slot::Number(&mut bullet.position_horizontal),
        "position_vertical" => Slot::Number(&mut bullet.position_vertical),
        "source" => Slot::Number(&mut bullet.thisis),
        "spx" => Slot::Number(&mut bullet.spx),
        "spy" => Slot::Number(&mut bullet.spy),
        "lx" => Slot::Script(&mut bullet.flight.lx),
        "ly" => Slot::Script(&mut bullet.flight.ly),
        "@ignore_checked_horizontal" => Slot::Number(&mut bullet.ignore_checked_horizontal),
        "@ignore_checked_vertical" => Slot::Number(&mut bullet.ignore_checked_vertical),
        _ => return None,
    })
}

/// The `new Object()` with only `io` that a taken grenade leaves in its
/// gun's slot. The properties of a gun that the gun constructor and its
/// class's `onmade` script set and [`Gun`] does not hold
/// ([`pb2_game::map_load::gun::GunRecord`]), where the sample records
/// them: the place it started at, its atoms' radii and whether the mouse
/// reaches it. Its class, price and sound name are not recorded.
fn gun_record(recorded: &Value) -> ReplayResult<pb2_game::map_load::gun::GunRecord> {
    let mut record = pb2_game::map_load::gun::GunRecord::default();
    let numbers = [
        ("startx", &mut record.startx),
        ("starty", &mut record.starty),
        ("size1", &mut record.size1),
        ("size2", &mut record.size2),
    ];
    for (key, target) in numbers {
        if let Some(found) = recorded.get(key) {
            *target = number(found)?;
        }
    }
    if let Some(found) = recorded.get("mouse_enabled") {
        record.mouse_enabled = flag(found)?;
    }
    Ok(record)
}

/// A gun's record over its recorded element, for the properties the
/// element holds.
fn dump_gun_record(record: &pb2_game::map_load::gun::GunRecord, element: &mut Value) {
    let Some(fields) = element.as_object_mut() else {
        return;
    };
    for (key, value) in [
        ("startx", record.startx),
        ("starty", record.starty),
        ("size1", record.size1),
        ("size2", record.size2),
    ] {
        if fields.contains_key(key) {
            fields.insert(key.to_owned(), crate::whole_frame::values::hex(value));
        }
    }
    for key in ["mouse_enabled", "mouseChildren"] {
        if fields.contains_key(key) {
            fields.insert(key.to_owned(), Value::Bool(record.mouse_enabled));
        }
    }
}

/// The plain object a thrown grenade leaves, where a recorded gun is one:
/// it has `io` and no property besides those [`PLAIN_OBJECT_KEYS`] lists.
fn plain_object(recorded: &Value) -> ReplayResult<Option<PlainObject>> {
    let Some(fields) = recorded.as_object() else {
        return Ok(None);
    };
    let is_plain = fields.contains_key("io")
        && fields
            .keys()
            .all(|key| PLAIN_OBJECT_KEYS.contains(&key.as_str()));
    if !is_plain {
        return Ok(None);
    }
    let read = |key: &str| fields.get(key).map(number).transpose();
    Ok(Some(PlainObject {
        len2: read("len2")?,
        stat_cursor: read("stat_cursor")?,
        upg: read("upg")?,
        picken_by: read("picken_by")?,
        rotation: fields
            .get("rotation")
            .map(crate::whole_frame::values::plain)
            .transpose()?
            .map(pb2_game::integration::GunRotation),
    }))
}

/// The properties the plain object a thrown grenade leaves can have:
/// `io`; `len2`, `stat_cursor` and `upg`, which cases 306, 355 and 377
/// add; `picken_by`, which a rebuild by case 287 or 296 adds; and
/// `rotation`, which case 469 adds.
const PLAIN_OBJECT_KEYS: [&str; 6] = ["io", "len2", "stat_cursor", "upg", "picken_by", "rotation"];

/// The plain object as the sampler records it.
fn plain_json(io: bool, plain: &PlainObject) -> Value {
    let mut fields = Map::new();
    fields.insert("io".to_owned(), json!(io));
    for (key, value) in [
        ("len2", plain.len2),
        ("stat_cursor", plain.stat_cursor),
        ("upg", plain.upg),
        ("picken_by", plain.picken_by),
    ] {
        if let Some(found) = value {
            fields.insert(key.to_owned(), hex(found));
        }
    }
    if let Some(rotation) = &plain.rotation {
        fields.insert(
            "rotation".to_owned(),
            crate::whole_frame::values::plain_json(&rotation.0),
        );
    }
    Value::Object(fields)
}

/// The vehicles' `nick`, which the map loader keeps in the level's
/// vehicle records and the cursor's tooltip names: a record per
/// recorded vehicle while each holds a text, else none, as before the
/// loader ran.
fn vehicle_names(value: &Value) -> ReplayResult<Vec<pb2_game::map_load::level::VehicleRecord>> {
    let mut records = Vec::new();
    for recorded in value.as_array().ok_or("vehicles")? {
        let Some(nickname) = recorded.get("nickname").and_then(Value::as_str) else {
            return Ok(Vec::new());
        };
        records.push(pb2_game::map_load::level::VehicleRecord {
            nickname: nickname.to_owned(),
            chat_name: recorded_plain(recorded, CHAT_NAME)?,
            destroyed_trigger: recorded_plain(recorded, DESTROYED_TRIGGER)?,
            ..pb2_game::map_load::level::VehicleRecord::default()
        });
    }
    Ok(records)
}

/// `chat_name`, which trigger actions give a character or a vehicle.
const CHAT_NAME: &str = "@chat_name";

/// `destroyed_trigger`, which a trigger action gives a vehicle.
const DESTROYED_TRIGGER: &str = "@destroyed_trigger";

/// `trigger_flag`, which trigger actions give a character.
const TRIGGER_FLAG: &str = "@trigger_flag";

/// A property a trigger action writes with a level variable's value as
/// it is; `None` where the object does not have it.
fn recorded_plain(recorded: &Value, key: &str) -> ReplayResult<Option<VariableValue>> {
    let Some(found) = recorded.get(key) else {
        return Ok(None);
    };
    let mut value = VariableValue::Undefined;
    load_slot(Slot::Plain(&mut value), found)?;
    Ok(Some(value))
}

/// The recorded form of a property [`recorded_plain`] reads.
fn variable_json(value: &VariableValue) -> Value {
    let mut copy = value.clone();
    dump_slot(Slot::Plain(&mut copy))
}

/// The vehicles after the frame with the properties trigger actions gave
/// their records.
/// The rotation of each vehicle's parts `carbody` and `cap_t` as
/// recorded (case 437 reads them); a vehicle without the part keeps 0.
fn load_part_rotations(world: &mut pb2_game::atom::World, value: &Value) -> ReplayResult<()> {
    for (vehicle, recorded) in world
        .vehicles
        .iter_mut()
        .zip(value.as_array().ok_or("vehicles")?)
    {
        let rotation_of = |part: &str| -> ReplayResult<Option<f64>> {
            recorded
                .get(part)
                .and_then(|clip| clip.get("rotation"))
                .map(number)
                .transpose()
        };
        if let Some(rotation) = rotation_of("carbody")? {
            vehicle.carbody_rotation = rotation;
        }
        if let Some(rotation) = rotation_of("cap_t")? {
            vehicle.cap_t_rotation = rotation;
        }
    }
    Ok(())
}

fn with_vehicle_records(
    mut dumped: Value,
    records: &[pb2_game::map_load::level::VehicleRecord],
) -> Value {
    if let Some(vehicles) = dumped.as_array_mut() {
        for (vehicle, record) in vehicles.iter_mut().zip(records) {
            let Some(fields) = vehicle.as_object_mut() else {
                continue;
            };
            for (key, value) in [
                (CHAT_NAME, &record.chat_name),
                (DESTROYED_TRIGGER, &record.destroyed_trigger),
            ] {
                if let Some(value) = value {
                    fields.insert(key.to_owned(), variable_json(value));
                }
            }
        }
    }
    dumped
}

/// An element's modeled properties loaded from its recorded object.
pub(crate) fn load_element<Item: Default>(
    recorded: &Value,
    modeled: Modeled<Item>,
) -> ReplayResult<Item> {
    let mut item = Item::default();
    for (key, value) in object(recorded)? {
        if let Some(slot) = modeled(&mut item, key) {
            load_slot(slot, value).map_err(|error| format!("property {key}: {error}"))?;
        }
    }
    Ok(item)
}

/// An element after the frame: each property of the expected object read
/// back from the element where modeled, else as it was before the frame;
/// an element the frame made takes its unmodeled properties from the
/// expected object.
pub(crate) fn dump_element<Item>(
    item: &mut Item,
    before: Option<&Value>,
    after: &Value,
    modeled: Modeled<Item>,
) -> Value {
    let Some(after_fields) = after.as_object() else {
        return before.cloned().unwrap_or_else(|| after.clone());
    };
    let before_fields = before.and_then(Value::as_object);
    let mut fields = Map::new();
    let keys = after_fields
        .keys()
        .chain(before_fields.into_iter().flat_map(Map::keys))
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    for key in keys {
        let produced = match modeled(item, &key) {
            Some(slot) => Some(dump_slot_over(
                slot,
                before_fields.and_then(|found| found.get(&key)),
                after_fields.get(&key),
            )),
            None => match before_fields {
                Some(found) => found.get(&key).cloned(),
                None => after_fields.get(&key).cloned(),
            },
        };
        if let Some(produced) = produced {
            fields.insert(key, produced);
        }
    }
    Value::Object(fields)
}

/// A gun's `sou` after the frame: `null` where it has no sound; where it
/// has one and the frame began with none, the `DefineSoundSource` object
/// a trigger gave it, as the sampler records it: its `play` method, its
/// `custom_volume` 1, and its `resource_name` where the capture records
/// it; where it changed to another source, its recorded `resource_name`
/// updated; else as recorded before.
fn dump_gun_sound(sound: &FiringSound, element: &mut Value, after: Option<&Value>) {
    let Some(fields) = element.as_object_mut() else {
        return;
    };
    let was_sounding = fields
        .get("sou")
        .is_some_and(|existing| !existing.is_null() && !is_undefined(existing));
    if let Some(name) = sound.resource_name() {
        if was_sounding {
            if let Some(existing) = fields.get_mut("sou").and_then(Value::as_object_mut)
                && existing.contains_key("resource_name")
            {
                existing.insert(String::from("resource_name"), json!(name));
            }
            return;
        }
        let mut created = Map::new();
        created.insert(String::from("play"), json!(["function"]));
        created.insert(
            String::from("custom_volume"),
            crate::whole_frame::values::hex(1.0),
        );
        let records_name = after
            .and_then(|entry| entry.get("sou"))
            .and_then(Value::as_object)
            .is_some_and(|entry| entry.contains_key("resource_name"));
        if records_name {
            created.insert(String::from("resource_name"), json!(name));
        }
        fields.insert(String::from("sou"), Value::Object(created));
    } else {
        if !was_sounding {
            return;
        }
        fields.insert(String::from("sou"), Value::Null);
    }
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

/// The guns whose clip the frame made anew (`make_gun_by_class`,
/// [`MapEvent::ClipMade`]): a trigger's rebuild puts a new clip in an
/// element that held another.
fn rebuilt_guns(events: &Events) -> Vec<usize> {
    events
        .0
        .iter()
        .filter_map(|event| match event {
            pb2_game::contact::Event::LoadMap(made) => Some(made),
            _ => None,
        })
        .flatten()
        .filter_map(|event| match event {
            MapEvent::ClipMade(ClipRef::Gun(at)) => Some(*at),
            _ => None,
        })
        .collect()
}

/// The guns after the frame, element by element; a gun in `rebuilt` is
/// a new clip, whose unmodeled properties come from its recorded copy
/// after the frame.
fn dump_guns(
    guns: &mut [Gun],
    before: &Value,
    after: &Value,
    rebuilt: &[usize],
) -> ReplayResult<Value> {
    let before = before.as_array().ok_or("expected a list")?;
    let after = after.as_array().ok_or("expected a list")?;
    let mut dumped = Vec::new();
    for (position, gun) in guns.iter_mut().enumerate() {
        let wanted = after.get(position).unwrap_or(&Value::Null);
        let base = if rebuilt.contains(&position) {
            None
        } else {
            before.get(position)
        };
        dumped.push(dump_element(gun, base, wanted, gun_slot));
    }
    Ok(Value::Array(dumped))
}

/// A gun after the frame over its recorded copies, as an element of
/// `guns` is dumped.
pub(crate) fn dump_gun(gun: &mut Gun, before: Option<&Value>, after: &Value) -> Value {
    dump_element(gun, before, after, gun_slot)
}

/// A list of objects loaded element by element.
pub(crate) fn load_elements<Item: Default>(
    value: &Value,
    modeled: Modeled<Item>,
) -> ReplayResult<Vec<Item>> {
    list(value, |element| load_element(element, modeled))
}

/// A list after the frame, element by element.
pub(crate) fn dump_elements<Item>(
    items: &mut [Item],
    before: &Value,
    after: &Value,
    modeled: Modeled<Item>,
) -> ReplayResult<Value> {
    let before = before.as_array().ok_or("expected a list")?;
    let after = after.as_array().ok_or("expected a list")?;
    let mut dumped = Vec::new();
    for (position, item) in items.iter_mut().enumerate() {
        let wanted = after.get(position).unwrap_or(&Value::Null);
        dumped.push(dump_element(item, before.get(position), wanted, modeled));
    }
    Ok(Value::Array(dumped))
}

/// A list of optional objects: `null` or `undefined` is `None`.
fn load_optional_elements<Item: Default>(
    value: &Value,
    modeled: Modeled<Item>,
) -> ReplayResult<Vec<Option<Item>>> {
    list(value, |element| {
        if element.is_null() || is_undefined(element) {
            return Ok(None);
        }
        load_element(element, modeled).map(Some)
    })
}

/// A list of optional objects after the frame; `None` reads back as it
/// was recorded before the frame, or as `null`.
fn dump_optional_elements<Item>(
    items: &mut [Option<Item>],
    before: &Value,
    after: &Value,
    modeled: Modeled<Item>,
) -> ReplayResult<Value> {
    let before = before.as_array().ok_or("expected a list")?;
    let after = after.as_array().ok_or("expected a list")?;
    let mut dumped = Vec::new();
    for (position, item) in items.iter_mut().enumerate() {
        let wanted = after.get(position).unwrap_or(&Value::Null);
        let recorded = before.get(position);
        dumped.push(match item {
            None => match recorded {
                Some(found) if found.is_null() || is_undefined(found) => found.clone(),
                _ => Value::Null,
            },
            Some(found) => dump_element(
                found,
                recorded.filter(|value| value.is_object()),
                wanted,
                modeled,
            ),
        });
    }
    Ok(Value::Array(dumped))
}

fn cached_value(value: &Value) -> ReplayResult<CachedValue> {
    match value {
        Value::String(text) if !crate::whole_frame::values::is_number(value) => {
            Ok(CachedValue::Text(text.clone()))
        }
        _ => Ok(CachedValue::Number(number(value)?)),
    }
}

/// A number that may be `undefined`.
fn maybe_number(value: &Value) -> ReplayResult<Option<f64>> {
    if is_undefined(value) {
        return Ok(None);
    }
    Ok(Some(number(value)?))
}

/// An array index recorded as a number.
fn index(value: &Value) -> ReplayResult<usize> {
    let recorded = number(value)?;
    let whole = recorded.to_string().parse::<u32>()?;
    if f64::from(whole).to_bits() != recorded.to_bits() {
        return Err(format!("{recorded} is no index").into());
    }
    Ok(usize::try_from(whole)?)
}

/// An array index as a recorded number.
fn index_json(value: usize) -> ReplayResult<Value> {
    Ok(hex(f64::from(u32::try_from(value)?)))
}

/// Array indices as recorded numbers.
fn indices_json(values: &[usize]) -> ReplayResult<Value> {
    Ok(Value::Array(
        values
            .iter()
            .map(|found| index_json(*found))
            .collect::<ReplayResult<_>>()?,
    ))
}

/// An element of `atom_interpolation_samples`: `undefined` or its
/// samples `{x, y, t}`.
fn interpolation_samples(value: &Value) -> ReplayResult<Option<Vec<InterpolationSample>>> {
    if is_undefined(value) {
        return Ok(None);
    }
    list(value, |sample| {
        Ok(InterpolationSample {
            position_horizontal: number(field(sample, "position_horizontal")?)?,
            position_vertical: number(field(sample, "position_vertical")?)?,
            time: number(field(sample, "t")?)?,
        })
    })
    .map(Some)
}

/// An element of `atom_pos_buffer`: `undefined` or `{x, y, lx, ly, tim}`.
fn atom_position(entry: &Value) -> ReplayResult<Option<AtomPosition>> {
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
}

/// A cell of the atom hash: its atoms, key and last lookup.
fn cell(value: &Value) -> ReplayResult<AtomHashCell> {
    let mut found = AtomHashCell::default();
    if let Some(atoms) = value.get("atoms") {
        found.atoms = list(atoms, number)?;
    }
    if let Some(hash) = value.get("hash").filter(|hash| !is_undefined(hash)) {
        found.hash = number(hash)?;
    }
    if let Some(touched) = value
        .get("last_touched")
        .filter(|touched| !is_undefined(touched))
    {
        found.last_touched = number(touched)?;
    }
    Ok(found)
}

/// A cell of the atom hash as recorded, with its methods.
fn cell_json(found: &AtomHashCell) -> Value {
    json!({
        "atoms": Value::Array(found.atoms.iter().copied().map(hex).collect()),
        "hash": hex(found.hash),
        "last_touched": hex(found.last_touched),
        "add": ["function"],
        "delete": ["function"],
    })
}

/// The cursor `myCursor`: its frame `cursor_frame`, its clip
/// `_sprite`, the lines `ch2` to `ch4` and its text's `_htmlText`.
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
    let [_, second, third, fourth] = &mut crosshair.lines;
    let recorded = field(value, "ch2")?;
    second.visible = recorded
        .get("visible")
        .map(optional_flag)
        .transpose()?
        .flatten();
    second.alpha = recorded
        .get("alpha")
        .map(optional_number)
        .transpose()?
        .flatten();
    second.scale_x = recorded
        .get("scale_x")
        .map(optional_number)
        .transpose()?
        .flatten();
    for (line, name) in [(third, "ch3"), (fourth, "ch4")] {
        line.scale_y = field(value, name)?
            .get("scale_y")
            .map(optional_number)
            .transpose()?
            .flatten();
    }
    let text = field(field(value, "txt")?, "_htmlText")?;
    state.tooltip.text = text.as_str().map(str::to_owned);
    Ok(())
}

/// The cursor as recorded, with the fields [`load_cursor`] reads after
/// the frame.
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
    let [_, second, third, fourth] = &crosshair.lines;
    let mut part = object(field(recorded, "ch2")?)?.clone();
    put_line_field(
        &mut part,
        "visible",
        second.visible.map(|shown| json!(shown)),
    );
    put_line_field(&mut part, "alpha", second.alpha.map(hex));
    put_line_field(&mut part, "scale_x", second.scale_x.map(hex));
    fields.insert("ch2".to_owned(), Value::Object(part));
    for (line, name) in [(third, "ch3"), (fourth, "ch4")] {
        let mut part = object(field(recorded, name)?)?.clone();
        put_line_field(&mut part, "scale_y", line.scale_y.map(hex));
        fields.insert(name.to_owned(), Value::Object(part));
    }
    let mut text = object(field(recorded, "txt")?)?.clone();
    let (offset_horizontal, offset_vertical) = cursor_text_offset();
    let (cursor_horizontal, cursor_vertical) = state.cursor_position;
    for (key, value) in [
        ("position_horizontal", cursor_horizontal + offset_horizontal),
        ("position_vertical", cursor_vertical + offset_vertical),
    ] {
        if text.contains_key(key) {
            text.insert(key.to_owned(), hex(value));
        }
    }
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
/// `undefined` (`None`) what the sample records of one: `["undefined"]`
/// where the line holds the key, nothing where it does not.
fn put_line_field(part: &mut Map<String, Value>, key: &str, value: Option<Value>) {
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

/// A recorded boolean that may be `undefined` (`None`).
fn optional_flag(value: &Value) -> ReplayResult<Option<bool>> {
    if is_undefined(value) {
        return Ok(None);
    }
    Ok(Some(flag(value)?))
}

/// A recorded number that may be `undefined` (`None`).
fn optional_number(value: &Value) -> ReplayResult<Option<f64>> {
    if is_undefined(value) {
        return Ok(None);
    }
    Ok(Some(number(value)?))
}

/// The cursor's lines as `cursor.lines` records them
/// (tools/oracle/function-samples.ts): per line its own data `visible`,
/// `alpha`, `scaleX` and `scaleY`, `["absent"]` where it has none and
/// `["accessor"]` where the property is an accessor.
pub(crate) const CURSOR_LINES: &str = "cursor.lines";

/// The data of one recorded line field: `None` for `["absent"]`,
/// `["accessor"]` or `["undefined"]`.
fn line_datum(value: &Value) -> Option<&Value> {
    let is_marker = value
        .as_array()
        .and_then(|marker| marker.first())
        .and_then(Value::as_str)
        .is_some();
    if is_marker {
        return None;
    }
    Some(value)
}

/// The recorded lines' parsed text.
fn cursor_lines(value: &Value) -> ReplayResult<Vec<Value>> {
    let text = value.as_str().ok_or("cursor.lines is not a text")?;
    let parsed: Value = serde_json::from_str(text)?;
    Ok(parsed.as_array().ok_or("cursor.lines lines")?.clone())
}

/// A network-style number `{bits}`.
fn line_bits(value: &Value) -> ReplayResult<f64> {
    let text = value
        .get("bits")
        .and_then(Value::as_str)
        .ok_or("a line's number")?;
    Ok(f64::from_bits(u64::from_str_radix(text, 16)?))
}

/// `cursor.lines` into the lines the game writes: `ch2`'s `visible`,
/// `alpha` and `scaleX`, and the `scaleY` of `ch3` and `ch4`.
pub(crate) fn load_cursor_lines(state: &mut State, value: &Value) -> ReplayResult<()> {
    let lines = cursor_lines(value)?;
    let line = |index: usize, key: &str| {
        lines
            .get(index)
            .and_then(|found| found.get(key))
            .and_then(line_datum)
    };
    let crosshair = &mut state.crosshair;
    crosshair.lines[1].visible = line(1, "visible").map(flag).transpose()?;
    crosshair.lines[1].alpha = line(1, "alpha").map(line_bits).transpose()?;
    crosshair.lines[1].scale_x = line(1, "scale_x").map(line_bits).transpose()?;
    crosshair.lines[2].scale_y = line(2, "scale_y").map(line_bits).transpose()?;
    crosshair.lines[3].scale_y = line(3, "scale_y").map(line_bits).transpose()?;
    Ok(())
}

/// [`load_cursor_lines`] written back over the recorded lines: a field the
/// game writes as its value, `["absent"]` where it is `undefined` and the
/// line held no such key.
pub(crate) fn dump_cursor_lines(state: &State, before: &Value) -> ReplayResult<Value> {
    let mut lines = cursor_lines(before)?;
    let crosshair = &state.crosshair;
    let bits_of = |number: Option<f64>| {
        number.map(|found| json!({"bits": format!("{:016x}", found.to_bits())}))
    };
    let written = [
        (
            1,
            "visible",
            crosshair.lines[1].visible.map(|shown| json!(shown)),
        ),
        (1, "alpha", bits_of(crosshair.lines[1].alpha)),
        (1, "scale_x", bits_of(crosshair.lines[1].scale_x)),
        (2, "scale_y", bits_of(crosshair.lines[2].scale_y)),
        (3, "scale_y", bits_of(crosshair.lines[3].scale_y)),
    ];
    for (index, key, value) in written {
        let Some(line) = lines.get_mut(index).and_then(Value::as_object_mut) else {
            continue;
        };
        let held = line.get(key).cloned().unwrap_or_else(|| json!(["absent"]));
        let datum = match value {
            Some(found) => found,
            None if line_datum(&held).is_some() => json!(["undefined"]),
            None => held,
        };
        line.insert(key.to_owned(), datum);
    }
    Ok(Value::String(Value::Array(lines).to_string()))
}

/// The place of the cursor's text field `txt` from the cursor's: the
/// cursor's `x` and `y` setters move it with the clip, by the
/// offsets its `init` gives it.
#[expect(
    clippy::manual_midpoint,
    reason = "The original's arithmetic, in its order"
)]
fn cursor_text_offset() -> (f64, f64) {
    let (left, width) = CURSOR_TEXT_HORIZONTAL;
    let (top, height) = CURSOR_TEXT_VERTICAL;
    ((left + width / 2.0) / 2.0, (top + height) / 2.0)
}

/// The numbers of the text field's horizontal offset,
/// `(-93.95+347.95/2)/2`.
const CURSOR_TEXT_HORIZONTAL: (f64, f64) = (-93.95, 347.95);

/// The numbers of its vertical offset, `(26.75+9)/2`.
const CURSOR_TEXT_VERTICAL: (f64, f64) = (26.75, 9.0);

/// A recorded object with one field replaced.
fn with_field(recorded: &Value, key: &str, value: Value) -> ReplayResult<Value> {
    let mut fields = object(recorded)?.clone();
    fields.insert(key.to_owned(), value);
    Ok(Value::Object(fields))
}

/// The recorded key of a character's `sync_owner`, which the sample
/// reader names from the names table.
const SYNC_OWNER: &str = "@sync_owner";

/// The properties of a character that [`CharacterRecord`] holds: its
/// login `login_name` and name `nick`, recorded as `login` and
/// `nickname`, and where the map put it, `startx` and `starty`.
fn character_record(element: &Value) -> ReplayResult<CharacterRecord> {
    let recorded_text = |key: &str| -> ReplayResult<String> {
        Ok(field(element, key)?
            .as_str()
            .ok_or_else(|| format!("{key} is not a text"))?
            .to_owned())
    };
    let palette = match element.get("palette") {
        Some(recorded) => list(recorded, |entry| {
            Ok(entry
                .as_str()
                .ok_or_else(|| format!("palette entry {entry} is not a text"))?
                .to_owned())
        })?,
        None => Vec::new(),
    };
    let trigger_flag = element.get(TRIGGER_FLAG).map(flag).transpose()?;
    let sync_owner = match element.get(SYNC_OWNER) {
        Some(recorded) => number(recorded)?,
        None => CharacterRecord::default().sync_owner,
    };
    let mut record = CharacterRecord {
        sync_owner,
        login_name: recorded_text("login")?,
        nickname: recorded_text("nickname")?,
        trigger_flag,
        chat_name: recorded_plain(element, CHAT_NAME)?,
        palette,
        ..CharacterRecord::default()
    };
    for (key, kept) in record_constraints(&mut record) {
        if let Some(recorded) = element.get(key) {
            *kept = number(recorded)?;
        }
    }
    if let Some(name) = element
        .get("voice")
        .and_then(|voice| voice.get("_name"))
        .and_then(Value::as_str)
    {
        record.voice = pb2_game::map_load::voices::VOICES
            .iter()
            .find(|voice| voice.name == name)
            .map_or("", |voice| voice.name);
    }
    for (key, kept) in [
        ("startx", &mut record.startx),
        ("starty", &mut record.starty),
        ("kills", &mut record.kills),
        ("deaths", &mut record.deaths),
        ("exp_potential", &mut record.exp_potential),
        ("mp_aliveping", &mut record.mp_aliveping),
    ] {
        if let Some(recorded) = element.get(key) {
            *kept = number(recorded)?;
        }
    }
    for (key, kept) in [
        ("skill", &mut record.skill),
        ("reputation", &mut record.reputation),
    ] {
        *kept = element.get(key).map(number).transpose()?;
    }
    if let Some(recorded) = element.get("auth_id") {
        record.auth_id = number(recorded)?;
    }
    record.spawn_memory = spawn_memory(element)?;
    Ok(record)
}

/// What a multiplayer bot keeps of its element for its next spawn, where
/// the sample records the four properties (`team#2`, `side`, `char` and
/// `botaction#2` of the readable names).
fn spawn_memory(
    element: &Value,
) -> ReplayResult<Option<pb2_game::map_load::character::SpawnMemory>> {
    let [team, side, character, botaction] = SPAWN_MEMORY_KEYS.map(|key| element.get(key));
    let (Some(team), Some(side), Some(character), Some(botaction)) =
        (team, side, character, botaction)
    else {
        return Ok(None);
    };
    if is_undefined(team) {
        return Ok(None);
    }
    Ok(Some(pb2_game::map_load::character::SpawnMemory {
        team: number(team)?,
        side: number(side)?,
        botaction: number(botaction)?,
        char: CharacterValue::number(number(character)?),
    }))
}

/// The recorded keys of a bot's spawn memory: team, side, character and
/// bot action.
const SPAWN_MEMORY_KEYS: [&str; 4] = ["@team#2", "@side", "@char", "@botaction#2"];

/// The constraint ids a [`CharacterRecord`] holds, by the names the
/// samples give them (recorded since target/custom-trigger17).
fn record_constraints(record: &mut CharacterRecord) -> [(&'static str, &mut f64); 12] {
    [
        ("ch_leg1_min", &mut record.ch_leg1_min),
        ("ch_leg2_min", &mut record.ch_leg2_min),
        ("ch_arm1_max", &mut record.ch_arm1_max),
        ("ch_arm2_max", &mut record.ch_arm2_max),
        ("ch_arm1_min", &mut record.ch_arm1_min),
        ("ch_arm2_min", &mut record.ch_arm2_min),
        ("ch_shoulder", &mut record.ch_shoulder),
        ("ch_head", &mut record.ch_head),
        ("ch_body_ang3", &mut record.ch_body_ang3),
        ("ch_body_ang4", &mut record.ch_body_ang4),
        ("ch_body_ang4b", &mut record.ch_body_ang4b),
        ("ch_body_ang5", &mut record.ch_body_ang5),
    ]
}

/// The dumped characters with the login and name of their records.
fn with_records(dumped: Value, records: &[CharacterRecord]) -> ReplayResult<Value> {
    let Value::Array(mut characters) = dumped else {
        return Err("mens is not a list".into());
    };
    for (character, record) in characters.iter_mut().zip(records) {
        if let Some(fields) = character.as_object_mut() {
            fields.insert("login".to_owned(), json!(record.login_name));
            fields.insert("nickname".to_owned(), json!(record.nickname));
            if let Some(flag) = record.trigger_flag {
                fields.insert(TRIGGER_FLAG.to_owned(), json!(flag));
            }
            if let Some(value) = &record.chat_name {
                fields.insert(CHAT_NAME.to_owned(), variable_json(value));
            }
            if fields.contains_key("palette") {
                fields.insert("palette".to_owned(), json!(record.palette));
            }
            for (key, value) in [
                ("kills", record.kills),
                ("deaths", record.deaths),
                ("exp_potential", record.exp_potential),
                ("mp_aliveping", record.mp_aliveping),
                (SYNC_OWNER, record.sync_owner),
            ] {
                if fields.contains_key(key) {
                    fields.insert(key.to_owned(), hex(value));
                }
            }
            let voice = fields.get_mut("voice").and_then(Value::as_object_mut);
            if let Some(voice) = voice
                && voice.contains_key("_name")
            {
                voice.insert("_name".to_owned(), json!(record.voice));
            }
            if fields.contains_key("auth_id") {
                fields.insert("auth_id".to_owned(), hex(record.auth_id));
            }
            for (key, value) in [("skill", record.skill), ("reputation", record.reputation)] {
                match value {
                    Some(found) => {
                        fields.insert(key.to_owned(), hex(found));
                    }
                    None => {
                        fields.remove(key);
                    }
                }
            }
        }
    }
    Ok(Value::Array(characters))
}

/// The lists of a voice with the [`Player`] count of lines of each.
fn voice_lists(character: &Player) -> [(&'static str, f64); 5] {
    [
        ("death", character.voice_death_lines),
        ("enemy_down", character.voice_enemy_down_lines),
        ("enemy_spotted", character.voice_enemy_spotted_lines),
        ("hurt", character.voice_hurt_lines),
        ("dying", character.voice_dying_lines),
    ]
}

/// The dumped characters with their voice, where recorded: what the
/// simulation reads of it, the number of lines of each list and
/// `enemy_down_sp_chance`. A list with the expected number of lines is
/// the expected list, whose sounds and volumes only the display reads;
/// another has that many sounds with no volume, which differs.
fn with_voices(mut dumped: Value, characters: &[Player], expected: &Value) -> ReplayResult<Value> {
    let Some(elements) = dumped.as_array_mut() else {
        return Ok(dumped);
    };
    for (position, (element, character)) in elements.iter_mut().zip(characters).enumerate() {
        let wanted_voice = expected.get(position).and_then(|found| found.get("voice"));
        if let Some(held) = held_voice_json(character.voice_held, wanted_voice) {
            if let Some(fields) = element.as_object_mut() {
                fields.insert("voice".to_owned(), held);
            }
            continue;
        }
        let had_no_lists = element
            .get("voice")
            .is_some_and(|found| !found.is_object() || found.get("hurt").is_none());
        if had_no_lists && let Some(fields) = element.as_object_mut() {
            fields.insert("voice".to_owned(), json!({}));
        }
        let Some(voice) = element.get_mut("voice").and_then(Value::as_object_mut) else {
            continue;
        };
        let wanted = wanted_voice.and_then(Value::as_object);
        for (key, lines) in voice_lists(character) {
            let wanted_list = wanted
                .and_then(|found| found.get(key))
                .and_then(Value::as_array);
            let count = pb2_game::atom::slot(lines).ok_or("voice lines")?;
            let list = match wanted_list {
                Some(found) if found.len() == count => Value::Array(found.clone()),
                Some(_) | None => Value::Array(vec![json!({"play": ["function"]}); count]),
            };
            voice.insert(key.to_owned(), list);
        }
        match character.voice_enemy_down_chance {
            pb2_game::script_value::ScriptValue::Undefined => {
                voice.remove("enemy_down_sp_chance");
            }
            found => {
                voice.insert("enemy_down_sp_chance".to_owned(), script_json(found));
            }
        }
    }
    Ok(dumped)
}

/// A part model as recorded: a number as its bits, a text, another value.
fn character_value_json(value: &CharacterValue) -> Value {
    match value {
        CharacterValue::Text(text) => json!(text),
        CharacterValue::Script(found) => script_json(*found),
    }
}

/// The dumped characters with their part models `mdl_leg1_upper` to
/// `mdl_head`, where recorded.
fn with_models(mut dumped: Value, characters: &[Player]) -> Value {
    let Some(elements) = dumped.as_array_mut() else {
        return dumped;
    };
    for (element, character) in elements.iter_mut().zip(characters) {
        let Some(fields) = element.as_object_mut() else {
            continue;
        };
        let models = &character.models;
        for (key, model) in [
            ("mdl_leg1_upper", &models.leg1_upper),
            ("mdl_leg1_middle", &models.leg1_middle),
            ("mdl_leg1_lower", &models.leg1_lower),
            ("mdl_leg2_upper", &models.leg2_upper),
            ("mdl_leg2_middle", &models.leg2_middle),
            ("mdl_leg2_lower", &models.leg2_lower),
            ("mdl_arm1_upper", &models.arm1_upper),
            ("mdl_arm1_lower", &models.arm1_lower),
            ("mdl_arm2_upper", &models.arm2_upper),
            ("mdl_arm2_lower", &models.arm2_lower),
            ("mdl_toe", &models.toe),
            ("mdl_body", &models.body),
            ("mdl_head", &models.head),
        ] {
            if fields.contains_key(key) {
                fields.insert(key.to_owned(), character_value_json(model));
            }
        }
    }
    dumped
}

/// The psi blade clips of a character's arms, `arm1.lower.psi` and
/// `arm2.lower.psi`, whose `visible` [`Player::arm1_psi_visible`] and
/// [`Player::arm2_psi_visible`] hold.
const PSI_PATHS: [[&str; 3]; 2] = [["arm1", "lower", "psi"], ["arm2", "lower", "psi"]];

/// The recorded psi blade clip of a character at `path`, if recorded.
fn psi_clip<'data>(recorded: &'data Value, path: &[&str; 3]) -> Option<&'data Value> {
    path.iter().try_fold(recorded, |found, key| found.get(*key))
}

/// A recorded part model: a number, a text or another value.
fn character_value(recorded: &Value) -> ReplayResult<CharacterValue> {
    if is_number(recorded) {
        return Ok(CharacterValue::number(number(recorded)?));
    }
    if let Some(text) = recorded.as_str() {
        return Ok(CharacterValue::Text(text.to_owned()));
    }
    Ok(CharacterValue::Script(script_value(recorded)?))
}

/// The part models `mdl_leg1_upper` to `mdl_head` of a character, where
/// recorded.
fn load_models(character: &mut Player, recorded: &Value) -> ReplayResult<()> {
    let models = &mut character.models;
    let parts = [
        ("mdl_leg1_upper", &mut models.leg1_upper),
        ("mdl_leg1_middle", &mut models.leg1_middle),
        ("mdl_leg1_lower", &mut models.leg1_lower),
        ("mdl_leg2_upper", &mut models.leg2_upper),
        ("mdl_leg2_middle", &mut models.leg2_middle),
        ("mdl_leg2_lower", &mut models.leg2_lower),
        ("mdl_arm1_upper", &mut models.arm1_upper),
        ("mdl_arm1_lower", &mut models.arm1_lower),
        ("mdl_arm2_upper", &mut models.arm2_upper),
        ("mdl_arm2_lower", &mut models.arm2_lower),
        ("mdl_toe", &mut models.toe),
        ("mdl_body", &mut models.body),
        ("mdl_head", &mut models.head),
    ];
    for (key, model) in parts {
        if let Some(found) = recorded.get(key) {
            *model = character_value(found)?;
        }
    }
    Ok(())
}

/// A character's `voice` that is no voice of the table, as recorded:
/// `undefined`, a function, or `Object.prototype`, whose recorded
/// properties are its methods (the expected value, which nothing of the
/// game changes, as `wanted`). `None` for a voice of the table.
fn held_voice_json(held: VoiceHeld, wanted: Option<&Value>) -> Option<Value> {
    match held {
        VoiceHeld::Table(_) => None,
        VoiceHeld::Undefined => Some(json!(["undefined"])),
        VoiceHeld::Inherited(InheritedVoice::Method) => Some(json!(["function"])),
        VoiceHeld::Inherited(InheritedVoice::Prototype) => Some(
            wanted
                .filter(|found| found.is_object() && found.get("hurt").is_none())
                .cloned()
                .unwrap_or(Value::Null),
        ),
    }
}

/// What a recorded `voice` holds: `undefined`, a function, an object
/// without lists (`Object.prototype`), or a voice of the table.
fn recorded_voice_held(voice: &Value) -> VoiceHeld {
    if is_undefined(voice) {
        return VoiceHeld::Undefined;
    }
    if voice == &json!(["function"]) {
        return VoiceHeld::Inherited(InheritedVoice::Method);
    }
    if voice.is_object() && voice.get("hurt").is_none() {
        return VoiceHeld::Inherited(InheritedVoice::Prototype);
    }
    let name = voice.get("_name").and_then(Value::as_str);
    VoiceHeld::Table(name.and_then(|found| {
        pb2_game::map_load::voices::VOICES
            .iter()
            .find(|entry| entry.name == found)
            .map(|entry| entry.name)
    }))
}

/// The number of lines of each list of a character's voice
/// `voice`, and its `enemy_down_sp_chance`; or what it holds where it is
/// no voice of the table.
fn load_voice(character: &mut Player, recorded: &Value) -> ReplayResult<()> {
    let Some(voice) = recorded.get("voice") else {
        return Ok(());
    };
    character.voice_held = recorded_voice_held(voice);
    if !character.voice_held.has_lists() {
        return Ok(());
    }
    let lines = |key: &str| -> ReplayResult<f64> {
        let count = field(voice, key)?.as_array().ok_or(key.to_owned())?.len();
        Ok(f64::from(u32::try_from(count)?))
    };
    character.voice_hurt_lines = lines("hurt")?;
    character.voice_death_lines = lines("death")?;
    character.voice_dying_lines = lines("dying")?;
    character.voice_enemy_spotted_lines = lines("enemy_spotted")?;
    character.voice_enemy_down_lines = lines("enemy_down")?;
    character.voice_enemy_down_chance = voice
        .get("enemy_down_sp_chance")
        .map(script_value)
        .transpose()?
        .unwrap_or(pb2_game::script_value::ScriptValue::Undefined);
    Ok(())
}

/// The recorded name of a character's `nick_color`.
const NICK_COLOR: &str = "nick_color";

/// A character's name color `nick_color`: one of the three color texts,
/// or `undefined` (or not recorded) where nothing set it.
fn load_name_color(character: &mut Player, recorded: &Value) -> ReplayResult<()> {
    character.nick_color = match recorded.get(NICK_COLOR) {
        Some(Value::String(text)) => Some(
            pb2_game::spawn::NameColor::from_text(text)
                .ok_or_else(|| format!("unknown name color {text}"))?,
        ),
        Some(found) if !is_undefined(found) => return Err(format!("name color {found}").into()),
        Some(_) | None => None,
    };
    Ok(())
}

/// The dumped characters with their name color, where recorded.
fn with_name_colors(mut dumped: Value, characters: &[Player]) -> Value {
    let Some(elements) = dumped.as_array_mut() else {
        return dumped;
    };
    for (element, character) in elements.iter_mut().zip(characters) {
        let Some(fields) = element.as_object_mut() else {
            continue;
        };
        if fields.contains_key(NICK_COLOR) {
            let color = character
                .nick_color
                .map_or(json!(["undefined"]), |color| json!(color.text()));
            fields.insert(NICK_COLOR.to_owned(), color);
        }
    }
    dumped
}

/// Load the psi blades' visibility of a character.
fn load_psi(character: &mut Player, recorded: &Value) -> ReplayResult<()> {
    let [first, second] = PSI_PATHS;
    if let Some(clip) = psi_clip(recorded, &first) {
        character.arm1_psi_visible = flag(field(clip, "visible")?)?;
    }
    if let Some(clip) = psi_clip(recorded, &second) {
        character.arm2_psi_visible = flag(field(clip, "visible")?)?;
    }
    Ok(())
}

/// `multiplayer.nobody`, no gun in a weapon slot and no owner
/// slot.
const NO_GUN: f64 = -1.0;

/// The property of weapon slot `position` of a character, `_slot0` to
/// `_slot9`.
fn weapon_slot_key(position: usize) -> String {
    format!("_slot{position}")
}

/// The weapon slots a character owns guns in, where the sample records
/// them (the trigger runner's samples since target/custom-trigger8):
/// `-1` is no gun.
fn load_weapon_slots(character: &mut Player, recorded: &Value) -> ReplayResult<()> {
    for (position, kept) in character.weapon_slots.iter_mut().enumerate() {
        let Some(value) = recorded.get(weapon_slot_key(position)) else {
            continue;
        };
        *kept = slot_gun(number(value)?);
    }
    Ok(())
}

/// The status effects `effects` of a character, where the sample records
/// them: each `{type, power, duration}`, of type `DOT`.
fn load_effects(character: &mut Player, recorded: &Value) -> ReplayResult<()> {
    let Some(effects) = recorded.get(EFFECTS) else {
        return Ok(());
    };
    character.effects = list(effects, |effect| {
        let kind = field(effect, "type")?.as_str().ok_or("effect type")?;
        if kind != DOT {
            return Err(format!("an effect of type {kind}").into());
        }
        Ok(pb2_game::contact::StatusEffect {
            kind: pb2_game::contact::EffectKind::Dot,
            power: crate::whole_frame::values::plain(field(effect, "power")?)?,
            duration: crate::whole_frame::values::plain(field(effect, "duration")?)?,
        })
    })?;
    Ok(())
}

/// The dumped characters with their status effects, where recorded.
fn with_effects(mut dumped: Value, characters: &[Player]) -> Value {
    let Some(elements) = dumped.as_array_mut() else {
        return dumped;
    };
    for (element, character) in elements.iter_mut().zip(characters) {
        let Some(fields) = element.as_object_mut() else {
            continue;
        };
        if !fields.contains_key(EFFECTS) {
            continue;
        }
        let effects: Vec<Value> = character
            .effects
            .iter()
            .map(|effect| {
                serde_json::json!({
                    "duration": crate::whole_frame::values::plain_json(&effect.duration),
                    "power": crate::whole_frame::values::plain_json(&effect.power),
                    "type": DOT,
                })
            })
            .collect();
        fields.insert(EFFECTS.to_owned(), Value::Array(effects));
    }
    dumped
}

/// A character's status effects.
const EFFECTS: &str = "effects";

/// The type of every status effect the game makes.
const DOT: &str = "DOT";

/// The gun a weapon slot holds: `None` for `-1`.
fn slot_gun(idd: f64) -> Option<f64> {
    if idd == NO_GUN {
        None
    } else {
        Some(idd)
    }
}

/// The dumped characters with their weapon slots, where recorded.
fn with_weapon_slots(mut dumped: Value, characters: &[Player]) -> Value {
    let Some(elements) = dumped.as_array_mut() else {
        return dumped;
    };
    for (element, character) in elements.iter_mut().zip(characters) {
        let Some(fields) = element.as_object_mut() else {
            continue;
        };
        for (position, kept) in character.weapon_slots.iter().enumerate() {
            let key = weapon_slot_key(position);
            if fields.contains_key(&key) {
                let idd = kept.unwrap_or(NO_GUN);
                fields.insert(key, hex(idd));
            }
        }
    }
    dumped
}

/// The owner and owner slot of each gun's `picken_by` setter, locals of
/// its closure that no sample records: the character whose weapon slot
/// holds the gun's `idd`, as the setter alone writes a gun's `idd`
/// there and clears it when the owner is cleared. Samples without the
/// weapon slots keep no owner.
pub(crate) fn settle_gun_owners(world: &mut pb2_game::atom::World) {
    for gun in &mut world.guns {
        let found = world
            .mens
            .iter()
            .enumerate()
            .find_map(|(character, player)| {
                player
                    .weapon_slots
                    .iter()
                    .position(|kept| *kept == Some(gun.idd))
                    .map(|position| (character, position))
            });
        if let Some((character, position)) = found {
            gun.clip.owner = Some(character);
            gun.clip.owner_slot = f64::from(u32::try_from(position).unwrap_or_default());
        } else {
            gun.clip.owner = None;
            gun.clip.owner_slot = NO_GUN;
        }
    }
}

/// The dumped characters with their psi blades' visibility.
fn with_psi(mut dumped: Value, characters: &[Player]) -> Value {
    let Some(elements) = dumped.as_array_mut() else {
        return dumped;
    };
    for (element, character) in elements.iter_mut().zip(characters) {
        let [first, second] = PSI_PATHS;
        for (path, shown) in [
            (first, character.arm1_psi_visible),
            (second, character.arm2_psi_visible),
        ] {
            let clip = path
                .iter()
                .try_fold(&mut *element, |found, key| found.get_mut(*key))
                .and_then(Value::as_object_mut);
            show_clip(clip, shown);
        }
        let [first_part, second_part] = PART_PSI_POSITIONS;
        for ((lower, blade), shown) in [
            (first_part, character.arm1_psi_visible),
            (second_part, character.arm2_psi_visible),
        ] {
            let parts = element.get_mut(SKIN_PARTS).and_then(Value::as_array_mut);
            let Some(parts) = parts else {
                continue;
            };
            let child = parts
                .get_mut(lower)
                .and_then(|part| part.get_mut("psi"))
                .and_then(Value::as_object_mut);
            show_clip(child, shown);
            show_clip(parts.get_mut(blade).and_then(Value::as_object_mut), shown);
        }
    }
    dumped
}

/// A recorded clip's `visible`, and `_visible` behind it where recorded.
fn show_clip(clip: Option<&mut Map<String, Value>>, shown: bool) {
    if let Some(clip) = clip {
        clip.insert("visible".to_owned(), json!(shown));
        if clip.contains_key("_visible") {
            clip.insert("_visible".to_owned(), json!(shown));
        }
    }
}

/// The list of a character's skin parts, `animated_parts`.
const SKIN_PARTS: &str = "@animated_parts";

/// The psi blades of [`PSI_PATHS`] as the skin parts list records them
/// again, in the order the character's clip pushes its parts: the
/// position of the arm's `lower` clip, whose child `psi` is the blade,
/// and of the blade; arm2's parts come first (1 and 2), arm1's last (14
/// and 15).
const PART_PSI_POSITIONS: [(usize, usize); 2] = [(14, 15), (1, 2)];

/// Load a global that is a list of objects or a clip this crate keeps;
/// `false` for any other.
/// The sample's identity of the barrels' objects (tools/oracle/replay-values.ts
/// `sharedBarrels`).
const BARREL_OBJECTS: &str = "barrel_objects";

pub(crate) fn load_object_global(
    game: &mut Game,
    key: &str,
    value: &Value,
    input: &Map<String, Value>,
) -> ReplayResult<bool> {
    let world = &mut game.world;
    match key {
        "mens" => {
            world.mens = load_elements(value, player_slot)?;
            for (character, recorded) in world.mens.iter_mut().zip(value.as_array().ok_or("mens")?)
            {
                load_weapon_slots(character, recorded)?;
                load_psi(character, recorded)?;
                load_voice(character, recorded)?;
                load_models(character, recorded)?;
                load_name_color(character, recorded)?;
                load_effects(character, recorded)?;
            }
            game.level.characters = list(value, character_record)?;
        }
        "guns" => {
            world.guns = load_elements(value, gun_slot)?;
            for (gun, recorded) in world.guns.iter_mut().zip(value.as_array().ok_or("guns")?) {
                gun.sou = recorded_firing_sound(&gun.model, recorded.get("sou"))?;
                gun.plain_object = plain_object(recorded)?;
            }
            game.level.guns = list(value, gun_record)?;
        }
        "vehicles" => {
            world.vehicles = load_elements(value, vehicle_slot)?;
            load_part_rotations(world, value)?;
            crate::whole_frame::riders::load_riders(world, value)?;
            crate::whole_frame::box_debris::load_box_debris(world, value)?;
            game.level.vehicles = vehicle_names(value)?;
        }
        "puls" => {
            world.puls = load_optional_elements(value, projectile_slot)?;
            crate::whole_frame::ignored::load_ignored(&mut world.puls, value)?;
            crate::whole_frame::server_positions::load_server_positions(&mut world.puls, value)?;
        }
        "barrels" => {
            crate::whole_frame::barrels::load_barrels(game, value, input.get(BARREL_OBJECTS))?;
        }
        "doors" => crate::whole_frame::doors::load_doors(game, value)?,
        "regions" => crate::whole_frame::doors::load_regions(game, value)?,
        "triggers" => crate::whole_frame::triggers::load_triggers(game, value)?,
        "flare" => crate::whole_frame::flares::load_flares(game, value)?,
        "decors" => crate::whole_frame::decors::load_decors(game, value)?,
        "bgx" | "bgy" | "bgw" | "bgh" => {
            crate::whole_frame::backgrounds::load_column(game, key, value)?;
        }
        "timers" => crate::whole_frame::triggers::load_timers(game, value)?,
        "flakes" => crate::whole_frame::flakes::load_flakes(game, value)?,
        crate::whole_frame::songs::CUSTOM_SONGS => {
            crate::whole_frame::songs::load_songs(&mut game.level, value)?;
        }
        crate::whole_frame::songs::CURRENT_SONG => {
            crate::whole_frame::songs::load_current_song(&mut game.state, value, input)?;
        }
        crate::whole_frame::songs::CURRENT_SONG_SLOT | BARREL_OBJECTS => {}
        "vc_cache" => game.state.vc_cache = list(value, cached_value)?,
        "weapon_slot_order" => game.state.weapon_slot_order = list(value, number)?,
        "level_variables" => {
            let added = core::mem::take(&mut game.state.level_variables.object_prototype);
            game.state.level_variables = crate::whole_frame::variables::load(
                value,
                input.get(crate::whole_frame::variables::ALIASES),
            )?;
            game.state.level_variables.object_prototype = added;
        }
        name if name.starts_with(crate::whole_frame::variables::OBJECT_PROTOTYPE) => {
            crate::whole_frame::variables::load_object_prototype(game, name, value)?;
        }
        crate::whole_frame::variables::ALIASES | crate::whole_frame::variables::CARRIED_ALIASES => {
        }
        "carried_values" => {
            game.state.carried_values = crate::whole_frame::variables::load(
                value,
                input.get(crate::whole_frame::variables::CARRIED_ALIASES),
            )?;
        }
        "carried_value_maps" => {
            game.state.carried_value_maps = crate::whole_frame::variables::load(value, None)?;
        }
        "game.parent" => {
            game.state.game_parent = ClipPlacement {
                scale_x: number(field(value, "scale_x")?)?,
                scale_y: number(field(value, "scale_y")?)?,
                position_horizontal: number(field(value, "position_horizontal")?)?,
                position_vertical: number(field(value, "position_vertical")?)?,
            };
        }
        "acollided" => world.atoms.acollided = list(value, maybe_number)?,
        "near_box_bsp" => {
            game.state.spatial.near_box_bsp =
                list(value, |column| list(column, |row| list(row, index)))?;
        }
        "near_box_bsp_empty" => game.state.spatial.near_box_bsp_empty = list(value, index)?,
        "tracep" => game.state.tracep = index(value)?,
        "atom_near_boxes" if is_undefined(value) => game.state.atom_near_boxes = None,
        "atom_near_boxes" => game.state.atom_near_boxes = Some(list(value, index)?),
        "atom_interpolation_samples" => {
            world.atom_interpolation_samples = list(value, interpolation_samples)?;
        }
        "atom_first_position_corrections" => {
            world.atom_first_position_corrections = list(value, |entry| {
                Ok(PositionCorrection {
                    atom: number(field(entry, "a")?)?,
                    position_horizontal: number(field(entry, "position_horizontal")?)?,
                    position_vertical: number(field(entry, "position_vertical")?)?,
                })
            })?;
        }
        "atom_pos_buffer" => world.atom_pos_buffer = list(value, atom_position)?,
        "atom_hash_cells" => {
            let hash = &mut world.atom_hash;
            hash.cells.clear();
            hash.atom_hash_cells.clear();
            for entry in list(field(value, "entries")?, |entry| Ok(entry.clone()))? {
                let key = number(entry.get(0).ok_or("missing key")?)?;
                hash.atom_hash_cells.push((key, hash.cells.len()));
                hash.cells.push(cell(entry.get(1).ok_or("missing cell")?)?);
            }
        }
        "emptied_atom_hash_cells" => {
            let hash = &mut world.atom_hash;
            hash.emptied_atom_hash_cells.clear();
            for emptied in list(value, cell)? {
                let found = hash
                    .atom_hash_cells
                    .iter()
                    .map(|(_, found)| *found)
                    .find(|found| {
                        hash.cells
                            .get(*found)
                            .is_some_and(|candidate| candidate == &emptied)
                    });
                let position = if let Some(position) = found {
                    position
                } else {
                    hash.cells.push(emptied);
                    hash.cells.len() - 1
                };
                hash.emptied_atom_hash_cells.push(position);
            }
        }
        "shared_empty_atom_hash_cell" => {
            world.atom_hash.shared_empty_atom_hash_cell = list(field(value, "atoms")?, number)?;
        }
        "game" => {
            if let Some(shown) = value.get("visible") {
                game.state.main_timeline.game_visible = flag(shown)?;
            }
            game.state.game_horizontal = number(field(value, "position_horizontal")?)?;
            game.state.game_vertical = number(field(value, "position_vertical")?)?;
            game.state.game_clip_scale = (
                number(field(value, "scale_x")?)?,
                number(field(value, "scale_y")?)?,
            );
            if let (Some(rotation), Some(alpha)) = (value.get("rotation"), value.get("alpha")) {
                game.state.game_clip_look = pb2_game::contact::ClipLook {
                    rotation: number(rotation)?,
                    alpha: number(alpha)?,
                };
            }
        }
        "darkness" => {
            game.state.darkness_alpha = number(field(value, "alpha")?)?;
            game.state.darkness_visible = flag(field(value, "visible")?)?;
        }
        WHITNESS => {
            game.state.whitness_alpha = number(field(value, "alpha")?)?;
            game.state.whitness_visible = flag(field(value, "visible")?)?;
        }
        "level_end_force" => {
            game.state.level_end_force = match value.as_str().ok_or("level_end_force")? {
                "" => LevelEnd::Continue,
                "exit" => LevelEnd::Exit,
                "complete" => LevelEnd::Complete,
                "failed" => LevelEnd::Failed,
                "restart" => LevelEnd::Restart,
                "credits" => LevelEnd::Credits,
                other => return Err(format!("level_end_force {other}").into()),
            };
        }
        "temp_keep_dmg_belows" => {
            game.state.temp_keep_dmg_belows = list(value, |entry| {
                let character =
                    crate::whole_frame::subjects::position_in(input, "mens", field(entry, "mc")?)
                        .ok_or("temp_keep_dmg_belows: mc is no element of mens")?;
                Ok(KeptHealth {
                    character: f64::from(u32::try_from(character)?),
                    timer: number(field(entry, "timer")?)?,
                    hea: number(field(entry, "hea")?)?,
                    min_hp: number(field(entry, "min_hp")?)?,
                    dying: flag(field(entry, "dying")?)?,
                })
            })?;
        }
        "temp_ignore_gun_pick" => {
            game.state.temp_ignore_gun_pick = list(value, |entry| {
                let gun =
                    crate::whole_frame::subjects::position_in(input, "guns", field(entry, "mc")?)
                        .ok_or("temp_ignore_gun_pick: mc is no element of guns")?;
                Ok(IgnoredGunPick {
                    gun,
                    timer: number(field(entry, "timer")?)?,
                })
            })?;
        }
        "ef" => game.state.ef = list(value, crate::whole_frame::effects::load_clip)?,
        "@network_report" => game.state.network_report = crate::whole_frame::report::load(value)?,
        "mc" => {
            return Ok(crate::whole_frame::subjects::load_mc(
                &mut game.state,
                input,
                value,
            ));
        }
        "mc3" => crate::whole_frame::subjects::load_mc3(&mut game.state, input, value),
        "mcc" => {
            return Ok(crate::whole_frame::subjects::load_mcc(
                &mut game.state,
                input,
                value,
            ));
        }
        "mc2" => {
            return Ok(crate::whole_frame::subjects::load_mc2(
                &mut game.state,
                input,
                value,
            ));
        }
        "myCursor" => load_cursor(&mut game.state, value)?,
        crate::whole_frame::chat::CHAT_CLIP => {
            crate::whole_frame::chat::load_chat(&mut game.state, value)?;
        }
        "str" if is_undefined(value) => game.state.str_value = None,
        "str" if crate::whole_frame::values::is_number(value) => {
            game.state.str_value = Some(StrValue::Number(number(value)?));
        }
        "str" => {
            game.state.str_value = Some(StrValue::Text(value.as_str().ok_or("str")?.to_owned()));
        }
        "@shown_hint" => {
            value
                .as_str()
                .ok_or("shown hint")?
                .clone_into(&mut game.state.hint.shown_hint);
        }
        "@hint_bar" => {
            let hint = &mut game.state.hint;
            hint.visible = flag(field(value, "visible")?)?;
            hint.alpha = script_value(field(value, "alpha")?)?;
            let text = field(value, "txt")?;
            hint.text_alpha = number(field(text, "alpha")?)?;
            hint.text = text
                .get("_htmlText")
                .and_then(Value::as_str)
                .map(str::to_owned);
        }
        "@menu_panel" => game.state.frame_close.menu_shown = flag(field(value, "visible")?)?,
        "@log_panel" => {
            game.state.main_timeline.mp_logs_shown = Some(flag(field(value, "visible")?)?);
        }
        "@pause_panel" => game.state.esc_menu.pause_panel_shown = flag(field(value, "visible")?)?,
        "@hud_root" => game.state.esc_menu.hud_root_shown = flag(field(value, "visible")?)?,
        "@second_panel" => game.state.frame_close.panel_shown = flag(field(value, "visible")?)?,
        "HUD" => game.state.respawn.settings_shown = flag(field(value, "@settings_open")?)?,
        "@fade_clip" => {
            game.state.respawn.fade_visible = flag(field(value, "visible")?)?;
            game.state.respawn.fade_alpha = number(field(value, "alpha")?)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// A list or clip global after the frame; `None` for any other.
pub(crate) fn dump_object_global(
    game: &mut Game,
    key: &str,
    before: &Value,
    after: &Value,
    events: &Events,
) -> ReplayResult<Option<Value>> {
    let world = &mut game.world;
    Ok(Some(match key {
        "mens" => with_effects(
            with_name_colors(
                with_weapon_slots(
                    with_voices(
                        with_models(
                            with_psi(
                                with_records(
                                    dump_elements(&mut world.mens, before, after, player_slot)?,
                                    &game.level.characters,
                                )?,
                                &world.mens,
                            ),
                            &world.mens,
                        ),
                        &world.mens,
                        after,
                    )?,
                    &world.mens,
                ),
                &world.mens,
            ),
            &world.mens,
        ),
        "guns" => {
            let rebuilt = rebuilt_guns(events);
            let mut dumped = dump_guns(&mut world.guns, before, after, &rebuilt)?;
            if let Some(elements) = dumped.as_array_mut() {
                for (position, (gun, element)) in
                    world.guns.iter().zip(elements.iter_mut()).enumerate()
                {
                    if let Some(plain) = gun.plain_object.as_ref() {
                        *element = plain_json(gun.io, plain);
                    } else {
                        let expected_gun = after.as_array().and_then(|list| list.get(position));
                        dump_gun_sound(&gun.sou, element, expected_gun);
                        if let Some(record) = game.level.guns.get(position) {
                            dump_gun_record(record, element);
                        }
                    }
                }
            }
            dumped
        }
        "vehicles" => {
            let mut dumped = dump_elements(&mut world.vehicles, before, after, vehicle_slot)?;
            crate::whole_frame::box_debris::dump_box_debris(world, &mut dumped, after)?;
            with_vehicle_records(dumped, &game.level.vehicles)
        }
        "puls" => {
            let mut dumped =
                dump_optional_elements(&mut world.puls, before, after, projectile_slot)?;
            crate::whole_frame::ignored::dump_ignored(&world.puls, &mut dumped, after);
            crate::whole_frame::server_positions::dump_server_positions(&world.puls, &mut dumped);
            dumped
        }
        "barrels" => crate::whole_frame::barrels::dump_barrels(game, before, after)?,
        "doors" => crate::whole_frame::doors::dump_doors(game, before, after)?,
        "regions" => crate::whole_frame::doors::dump_regions(game, before, after, events)?,
        "triggers" => crate::whole_frame::triggers::dump_triggers(game, before, after)?,
        "flare" => crate::whole_frame::flares::dump_flares(game, before, after)?,
        "decors" => crate::whole_frame::decors::dump_decors(game, before, after)?,
        "bgx" | "bgy" | "bgw" | "bgh" => {
            crate::whole_frame::backgrounds::dump_column(game, key).ok_or("a background column")?
        }
        "timers" => crate::whole_frame::triggers::dump_timers(game, before, after)?,
        "flakes" => crate::whole_frame::flakes::dump_flakes(game, before, after)?,
        "weapon_slot_order" => Value::Array(
            game.state
                .weapon_slot_order
                .iter()
                .map(|slot| hex(*slot))
                .collect(),
        ),
        "vc_cache" => Value::Array(
            game.state
                .vc_cache
                .iter()
                .map(|entry| match entry {
                    CachedValue::Number(found) => hex(*found),
                    CachedValue::Text(found) => json!(found),
                })
                .collect(),
        ),
        "game.parent" => {
            let placement = game.state.game_parent;
            let staged = crate::whole_frame::screens::with_current_frame(&game.state, before);
            let mut fields = object(&staged)?.clone();
            fields.insert("scale_x".to_owned(), hex(placement.scale_x));
            fields.insert("scale_y".to_owned(), hex(placement.scale_y));
            fields.insert(
                "position_horizontal".to_owned(),
                hex(placement.position_horizontal),
            );
            fields.insert(
                "position_vertical".to_owned(),
                hex(placement.position_vertical),
            );
            Value::Object(fields)
        }
        "level_variables" => crate::whole_frame::variables::dump(&game.state.level_variables),
        name if name.starts_with(crate::whole_frame::variables::OBJECT_PROTOTYPE) => {
            crate::whole_frame::variables::dump_object_prototype(game, name)
        }
        "carried_values" => crate::whole_frame::variables::dump_in(
            &game.state.carried_values,
            &game.state.level_variables,
        ),
        "carried_value_maps" => crate::whole_frame::variables::dump(&game.state.carried_value_maps),
        crate::whole_frame::variables::ALIASES => {
            crate::whole_frame::variables::dump_aliases(&game.state.level_variables)
        }
        crate::whole_frame::songs::CUSTOM_SONGS => {
            crate::whole_frame::songs::dump_songs(&game.level, before, after)?
        }
        crate::whole_frame::songs::CURRENT_SONG => {
            crate::whole_frame::songs::dump_current_song(&game.state, &game.level, before, after)?
        }
        BARREL_OBJECTS => Value::Array(
            (0..world.barrels.len())
                .map(|position| {
                    world
                        .barrels
                        .first_holder(position)
                        .map_or(Value::Null, |first| serde_json::json!(first))
                })
                .collect(),
        ),
        crate::whole_frame::songs::CURRENT_SONG_SLOT => {
            crate::whole_frame::songs::dump_current_slot(&game.state)
        }
        "near_box_bsp" => Value::Array(
            game.state
                .spatial
                .near_box_bsp
                .iter()
                .map(|column| {
                    Ok(Value::Array(
                        column
                            .iter()
                            .map(|row| indices_json(row))
                            .collect::<ReplayResult<_>>()?,
                    ))
                })
                .collect::<ReplayResult<_>>()?,
        ),
        "near_box_bsp_empty" => indices_json(&game.state.spatial.near_box_bsp_empty)?,
        "tracep" => index_json(game.state.tracep)?,
        "acollided" => Value::Array(
            world
                .atoms
                .acollided
                .iter()
                .map(|found| found.map_or_else(|| json!(["undefined"]), hex))
                .collect(),
        ),
        "atom_near_boxes" => match &game.state.atom_near_boxes {
            None => json!(["undefined"]),
            Some(boxes) => Value::Array(
                boxes
                    .iter()
                    .map(|found| index_json(*found))
                    .collect::<ReplayResult<_>>()?,
            ),
        },
        "atom_interpolation_samples" => Value::Array(
            world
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
        "atom_pos_buffer" => Value::Array(
            world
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
        "atom_hash_cells" => {
            let hash = &world.atom_hash;
            json!({"entries": hash
                .atom_hash_cells
                .iter()
                .map(|(key, position)| Ok(json!([hex(*key), cell_json(hash.cells.get(*position).ok_or("cell")?)])))
                .collect::<ReplayResult<Vec<_>>>()?})
        }
        "emptied_atom_hash_cells" => {
            let hash = &world.atom_hash;
            Value::Array(
                hash.emptied_atom_hash_cells
                    .iter()
                    .map(|position| Ok(cell_json(hash.cells.get(*position).ok_or("cell")?)))
                    .collect::<ReplayResult<_>>()?,
            )
        }
        "shared_empty_atom_hash_cell" => {
            let mut fields = object(before)?.clone();
            fields.insert(
                "atoms".to_owned(),
                Value::Array(
                    world
                        .atom_hash
                        .shared_empty_atom_hash_cell
                        .iter()
                        .copied()
                        .map(hex)
                        .collect(),
                ),
            );
            Value::Object(fields)
        }
        "game" => {
            let mut fields = object(before)?.clone();
            fields.insert(
                "position_horizontal".to_owned(),
                hex(game.state.game_horizontal),
            );
            fields.insert(
                "position_vertical".to_owned(),
                hex(game.state.game_vertical),
            );
            fields.insert("scale_x".to_owned(), hex(game.state.game_clip_scale.0));
            fields.insert("scale_y".to_owned(), hex(game.state.game_clip_scale.1));
            if fields.contains_key("rotation") && fields.contains_key("alpha") {
                let look = game.state.game_clip_look;
                fields.insert("rotation".to_owned(), hex(look.rotation));
                fields.insert("alpha".to_owned(), hex(look.alpha));
            }
            Value::Object(fields)
        }
        "@network_report" => crate::whole_frame::report::json(&game.state.network_report),
        "level_end_force" => json!(match game.state.level_end_force {
            LevelEnd::Continue => "",
            LevelEnd::Exit => "exit",
            LevelEnd::Complete => "complete",
            LevelEnd::Failed => "failed",
            LevelEnd::Restart => "restart",
            LevelEnd::Credits => "credits",
        }),
        "temp_keep_dmg_belows" => Value::Array(
            game.state
                .temp_keep_dmg_belows
                .iter()
                .map(|entry| {
                    json!({
                        "mc": Value::Null,
                        "timer": hex(entry.timer),
                        "hea": hex(entry.hea),
                        "min_hp": hex(entry.min_hp),
                        "dying": entry.dying,
                    })
                })
                .collect(),
        ),
        "temp_ignore_gun_pick" => Value::Array(
            game.state
                .temp_ignore_gun_pick
                .iter()
                .map(|entry| json!({"mc": Value::Null, "timer": hex(entry.timer)}))
                .collect(),
        ),
        "ef" => crate::whole_frame::effects::dump_clips(&game.state.ef, before, after, events)?,
        "myCursor" => cursor_json(&game.state, before)?,
        crate::whole_frame::chat::CHAT_CLIP => {
            crate::whole_frame::chat::dump_chat(&game.state, before)?
        }
        "globalThis" => crate::whole_frame::chat::dump_global_this(&game.state, before)?,
        "str" => match &game.state.str_value {
            None => json!(["undefined"]),
            Some(StrValue::Text(found)) => json!(found),
            Some(StrValue::Number(found)) => hex(*found),
        },
        "@shown_hint" => json!(game.state.hint.shown_hint),
        "@hint_bar" => {
            let hint = &game.state.hint;
            let mut text = object(field(before, "txt")?)?.clone();
            text.insert("alpha".to_owned(), hex(hint.text_alpha));
            if let Some(shown) = &hint.text {
                text.insert("_htmlText".to_owned(), json!(shown));
            }
            let mut bar = with_field(before, "visible", json!(hint.visible))?;
            if before.get("_visible").is_some() {
                bar = with_field(&bar, "_visible", json!(hint.visible))?;
            }
            let bar = with_field(&bar, "alpha", script_json(hint.alpha))?;
            with_field(&bar, "txt", Value::Object(text))?
        }
        "@menu_panel" => with_field(before, "visible", json!(game.state.frame_close.menu_shown))?,
        "@log_panel" => with_field(
            before,
            "visible",
            json!(game.state.main_timeline.mp_logs_shown.ok_or("log panel")?),
        )?,
        "@pause_panel" => with_field(
            before,
            "visible",
            json!(game.state.esc_menu.pause_panel_shown),
        )?,
        "@hud_root" => with_field(before, "visible", json!(game.state.esc_menu.hud_root_shown))?,
        "@second_panel" => {
            with_field(before, "visible", json!(game.state.frame_close.panel_shown))?
        }
        "HUD" => with_field(
            before,
            "@settings_open",
            json!(game.state.respawn.settings_shown),
        )?,
        "@fade_clip" => with_field(
            &with_field(before, "visible", json!(game.state.respawn.fade_visible))?,
            "alpha",
            hex(game.state.respawn.fade_alpha),
        )?,
        "darkness" => {
            let mut fields = object(before)?.clone();
            fields.insert("alpha".to_owned(), hex(game.state.darkness_alpha));
            fields.insert("visible".to_owned(), json!(game.state.darkness_visible));
            if fields.contains_key("_visible") {
                fields.insert("_visible".to_owned(), json!(game.state.darkness_visible));
            }
            Value::Object(fields)
        }
        WHITNESS => {
            let mut fields = object(before)?.clone();
            fields.insert("alpha".to_owned(), hex(game.state.whitness_alpha));
            fields.insert("visible".to_owned(), json!(game.state.whitness_visible));
            if fields.contains_key("_visible") {
                fields.insert("_visible".to_owned(), json!(game.state.whitness_visible));
            }
            Value::Object(fields)
        }
        _ => return Ok(None),
    }))
}
