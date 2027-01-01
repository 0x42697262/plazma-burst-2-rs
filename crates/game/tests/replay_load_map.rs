//! Replay the map loader against the Chrome samples that
//! `tools/oracle/load-map-capture.sh` writes to `target/load-map/`, and
//! the committed ones in `tests/fixtures/load-map/`, read through
//! `tools/oracle/load-map-values.ts`. Each map's own file is loaded
//! from `maps/`, unpacked and read in Rust; the unpacked text and every
//! element must equal what the original reader made of the same map.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

#[expect(
    dead_code,
    reason = "The loader's captures are never missing: a replay with no evidence is not skipped here"
)]
mod evidence;
mod names;
#[expect(
    dead_code,
    reason = "The replays of replay-values.ts build their reader's command there"
)]
mod sample_reader;

use pb2_game::map_xml::unpack::{PACKED_PREFIX, unpack};
use pb2_game::map_xml::{XmlValue, read_xml};
use sample_reader::Samples;
use serde_json::Value;
use std::{error::Error, path::Path, path::PathBuf, process::Command};

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The committed captures (floor, pool, c24a and the maps with one gun
/// of every class at each upgrade, `maps/test/guns_upg0.xml` to
/// `guns_upg3.xml`, sampled at 12664 only with
/// `PB2_LOAD_MAP_CHECKPOINTS=12664`; written by
/// `tools/oracle/load-map-fixture.ts`), then the local ones, the
/// campaign levels with vehicles (c0a, c6a, c17a, c40a), and the
/// captures that also record the stop address `stop_address`, and the
/// lamps map loaded with light physics on (`PB2_LOAD_MAP_MODE=lite`),
/// whose light map update gives up.
const ROOTS: [&str; 5] = [
    "crates/game/tests/fixtures/load-map",
    "target/load-map",
    "target/load-map-vehicles",
    "target/load-map-stop",
    "target/load-map-lite",
];

/// The heap of `load-map-values.ts`, which holds one capture at a time:
/// the largest leaves 0.7 GB live.
const CAPTURES_HEAP: &str = "--max-old-space-size=1024";

/// One JSON line per capture, read while the captures are replayed.
fn captures(options: &[&str]) -> ReplayResult<Samples> {
    let mut command = Command::new("node");
    command
        .current_dir(root())
        .arg(CAPTURES_HEAP)
        .arg("tools/oracle/load-map-values.ts")
        .args(options)
        .args(ROOTS);
    Ok(Samples::spawn(command, names::readable)?)
}

/// The map text the observer served: a test map or a campaign level.
fn map_file(name: &str) -> ReplayResult<String> {
    let campaign = root().join("maps/campaign").join(format!("{name}.map"));
    let path = if campaign.exists() {
        campaign
    } else {
        root().join("maps/test").join(format!("{name}.xml"))
    };
    Ok(std::fs::read_to_string(path)?)
}

fn field<'data>(object: &'data Value, key: &str) -> ReplayResult<&'data Value> {
    object
        .get(key)
        .ok_or_else(|| format!("missing {key}").into())
}

fn text(value: &Value) -> ReplayResult<&str> {
    value
        .as_str()
        .ok_or_else(|| format!("expected text, got {value}").into())
}

/// The original reader's elements of the text the loader parsed equal the
/// Rust reader's, key by key in `for-in` order; the unpacked text equals
/// `root.packed_text` after `LoadMap`.
#[test]
fn replay_map_xml() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut stream = captures(&["--xml"])?;
    for capture in &mut stream {
        let capture = capture?;
        let name = text(field(&capture, "map")?)?;
        let served = map_file(name)?;
        let unpacked = if served.starts_with(PACKED_PREFIX) {
            unpack(&served)
        } else {
            served
        };
        assert_eq!(
            unpacked,
            text(field(&capture, "text")?)?,
            "{name}: unpacked text"
        );
        let elements =
            read_xml(&format!("<r>{unpacked}</r>")).map_err(|error| format!("{error:?}"))?;
        let expected = field(&capture, "elements")?
            .as_array()
            .ok_or("expected elements")?;
        assert_eq!(elements.len(), expected.len(), "{name}: element count");
        for (index, (element, recorded)) in elements.iter().zip(expected).enumerate() {
            let pairs = element.attributes().map_err(|error| format!("{error:?}"))?;
            let recorded = recorded.as_array().ok_or("expected pairs")?;
            assert_eq!(pairs.len(), recorded.len(), "{name}: element {index}");
            for ((key, value), pair) in pairs.iter().zip(recorded) {
                assert_eq!(
                    *key,
                    text(pair.get(0).ok_or("no key")?)?,
                    "{name}: element {index}"
                );
                match value {
                    XmlValue::Text(content) => {
                        assert_eq!(
                            content,
                            text(pair.get(1).ok_or("no value")?)?,
                            "{name}: element {index} {key}"
                        );
                    }
                    XmlValue::NameMethod | XmlValue::AttributesMethod => {
                        assert_eq!(
                            pair.get(1),
                            Some(&serde_json::json!(["function"])),
                            "{name}: {key}"
                        );
                    }
                }
            }
            count += 1;
        }
    }
    stream.finish()?;
    eprintln!("replay_map_xml: {count} elements");
    Ok(())
}

use pb2_game::atom::{Barrel, Vehicle, World};
use pb2_game::contact::{Hit, State};
use pb2_game::firing_sound::FiringSound;
use pb2_game::last_shot_by_gun::LastShotByGun;
use pb2_game::map_load::character::{CharacterValue, character_value};
use pb2_game::map_load::decor::DecorRecord;
use pb2_game::map_load::info::InventoryItem;
use pb2_game::map_load::level::{
    ActionTarget, Attachment, AttachmentChild, ClipRef, Level, MapText, VehicleRecord,
};
use pb2_game::map_load::song::CustomSong;
use pb2_game::map_load::voices::{VOICES, voice};
use pb2_game::map_load::{Checkpoint, LoadError, LoadInput, load_map_to};
use pb2_game::region::UseTarget;
use pb2_game::script_value::ScriptValue;
use pb2_game::site::Site;
use serde_json::{Map, json};
use std::collections::BTreeMap;

/// The checkpoints the replay compares, with the line the observer
/// samples at each.
const CHECKPOINTS: [(Checkpoint, Site); 11] = [
    (Checkpoint::SecondPass, Site::LoadMapCheckpointSecondPass),
    (
        Checkpoint::AfterSecondPass,
        Site::LoadMapCheckpointAfterSecondPass,
    ),
    (Checkpoint::ThirdPass, Site::LoadMapCheckpointThirdPass),
    (Checkpoint::Vehicles, Site::LoadMapCheckpointVehicles),
    (Checkpoint::Decorations, Site::LoadMapCheckpointDecorations),
    (Checkpoint::Lamps, Site::LoadMapCheckpointLamps),
    (Checkpoint::BoxEdges, Site::LoadMapCheckpointBoxEdges),
    (
        Checkpoint::AfterBoxEdges,
        Site::LoadMapCheckpointAfterBoxEdges,
    ),
    (Checkpoint::Light, Site::LoadMapCheckpointLight),
    (Checkpoint::AfterLight, Site::LoadMapCheckpointAfterLight),
    (Checkpoint::Return, Site::LoadMapCheckpointReturn),
];

fn hex(value: f64) -> Value {
    json!(format!("{:016x}", value.to_bits()))
}

fn hexes(values: &[f64]) -> Value {
    Value::Array(values.iter().copied().map(hex).collect())
}

fn number(value: &Value) -> ReplayResult<f64> {
    Ok(f64::from_bits(u64::from_str_radix(
        value
            .as_str()
            .ok_or_else(|| format!("expected binary64, got {value}"))?,
        16,
    )?))
}

/// A number global of the entry sample; `undefined` reads as NaN.
fn entry_number(entry: &Value, name: &str) -> ReplayResult<f64> {
    let value = field(entry, name)?;
    if *value == json!(["undefined"]) {
        return Ok(f64::NAN);
    }
    number(value)
}

/// `Boolean(value)` of a recorded value: a number is its bits, other
/// text is a string.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::String(text) if text.len() == 16 => {
            number(value).is_ok_and(|bits| bits != 0.0 && !bits.is_nan())
        }
        Value::String(text) => !text.is_empty(),
        _ => false,
    }
}

fn script(value: ScriptValue, missing: &Value) -> Value {
    match value {
        ScriptValue::Undefined => missing.clone(),
        ScriptValue::Null => Value::Null,
        ScriptValue::Boolean(flag) => json!(flag),
        ScriptValue::Number(number) => hex(number),
    }
}

fn scripts(values: &[ScriptValue], missing: &Value) -> Value {
    Value::Array(values.iter().map(|value| script(*value, missing)).collect())
}

fn encode_text(value: &MapText) -> Value {
    match value {
        MapText::Undefined => json!(["undefined"]),
        MapText::Text(text) => json!(text),
        MapText::Method => json!(["function"]),
    }
}

fn encode_action_target(value: &ActionTarget) -> Value {
    match value {
        ActionTarget::Text(text) => encode_text(text),
        ActionTarget::Decoded(target) => use_target(target),
    }
}

fn holes(length: usize) -> Value {
    Value::Array(vec![json!(["hole"]); length])
}

/// Keys of display objects that only the screen reads; a character's
/// part clips (`leg1` to `head` and the list `animated_parts`) among
/// them.
const DISPLAY_KEYS: [&str; 27] = [
    "leg1",
    "leg2",
    "arm1",
    "arm2",
    "toe",
    "body",
    "head",
    "@animated_parts",
    "gui",
    "origin",
    "scale_x",
    "scale_y",
    "mouseChildren",
    "mouse_enabled",
    "alpha",
    "children",
    "context2d_prerender_callback",
    "current_frame",
    "filters",
    "graphics",
    "label_to_frame",
    "num_children",
    "onOcclusionTest",
    "parent",
    "rotation",
    "visible",
    "goto_and_play",
];

/// Globals that only the screen reads, or locals of `LoadMap` the frame
/// shows: `i` is its `var i`.
const DISPLAY_GLOBALS: [&str; 21] = [
    "temp",
    "graphics_3d_front",
    "@overlay_sprite_made",
    "m_shape",
    "game",
    "graphics_3d",
    "graphics_3d_front",
    "stage",
    "sky",
    "@vehhp",
    "@weapon_bar",
    "new_active",
    "i",
    "root",
    "@lightmap_cache_key",
    "@light_bitmap",
    "@light_base",
    "@lightmap_cache",
    "shadowbmp",
    "lamps_sprites",
    "flakes",
];

/// Compare a recorded object with the modeled keys: every recorded key
/// is modeled or a display key, and every modeled key is recorded with
/// the same value.
fn compare_object(label: &str, recorded: &Value, modeled: &Map<String, Value>) -> ReplayResult<()> {
    let recorded = recorded
        .as_object()
        .ok_or_else(|| format!("{label}: expected object, got {recorded}"))?;
    for key in recorded.keys() {
        assert!(
            modeled.contains_key(key) || DISPLAY_KEYS.contains(&key.as_str()),
            "{label}: unmodeled key {key}"
        );
    }
    for (key, value) in modeled {
        let found = recorded
            .get(key)
            .ok_or_else(|| format!("{label}: missing key {key}"))?;
        compare(&format!("{label}.{key}"), found, value)?;
    }
    Ok(())
}

/// Compare a recorded value with a modeled one; an object in the model is
/// compared by [`compare_object`]. A number global the original has not
/// assigned yet is `undefined`, which [`State`] holds as NaN.
fn compare(label: &str, recorded: &Value, modeled: &Value) -> ReplayResult<()> {
    match (recorded, modeled) {
        (Value::Array(left), Value::Array(right)) => {
            assert_eq!(left.len(), right.len(), "{label}: length");
            for (index, (first, second)) in left.iter().zip(right).enumerate() {
                compare(&format!("{label}.{index}"), first, second)?;
            }
            Ok(())
        }
        (_, Value::Object(modeled)) => compare_object(label, recorded, modeled),
        _ => {
            let is_unassigned = *recorded == json!(["undefined"]) && *modeled == hex(f64::NAN);
            if !is_unassigned {
                assert_eq!(recorded, modeled, "{label}");
            }
            Ok(())
        }
    }
}

fn clip_path(clip: ClipRef) -> Value {
    match clip {
        ClipRef::Undefined => json!(["undefined"]),
        ClipRef::Door(index) => json!(["same", format!("doors.{index}")]),
        ClipRef::Character(index) => json!(["same", format!("mens.{index}")]),
        ClipRef::Switch(index) => json!(["same", format!("regions.{index}.mc")]),
        ClipRef::Barrel(index) => json!(["same", format!("barrels.{index}")]),
        ClipRef::BackgroundSprite(index) => json!(["sprite", index]),
        ClipRef::Region(index) => json!(["same", format!("regions.{index}")]),
        ClipRef::WaterClip(index) => json!(["water", index]),
        ClipRef::Vehicle(index) => json!(["same", format!("vehicles.{index}")]),
        ClipRef::Gun(index) => json!(["same", format!("guns.{index}")]),
        ClipRef::Decor(index) => json!(["same", format!("decors.{index}")]),
        ClipRef::Flare(index) => json!(["same", format!("flare.{index}")]),
        ClipRef::Null => Value::Null,
        ClipRef::FormerGun => json!(["former gun"]),
        ClipRef::UnlistedGun => json!(["unlisted gun"]),
    }
}

fn attachment(item: &Attachment) -> Value {
    let child = match &item.child {
        AttachmentChild::Clip(clip) => clip_path(*clip),
        AttachmentChild::Pusher(index) => hex(*index),
    };
    let mut object = Map::new();
    object.insert(String::from("parent"), encode_text(&item.parent));
    object.insert(String::from("child"), child);
    object.insert(String::from("type"), hex(item.kind));
    if let Some(id) = item.id {
        object.insert(String::from("id"), hex(id));
    }
    if let Some(foreground) = item.foreground {
        object.insert(String::from("foreground"), json!(foreground));
    }
    let resolved = &item.resolved;
    if let Some(parent) = resolved.parent {
        object.insert(String::from("parent"), clip_path(parent));
    }
    for (key, value) in [
        ("dx", resolved.dx),
        ("dy", resolved.dy),
        ("@right_offset", resolved.width_offset),
        ("@bottom_offset", resolved.height_offset),
    ] {
        if let Some(number) = value {
            object.insert(String::from(key), hex(number));
        }
    }
    Value::Object(object)
}

/// A grid cell: its box indices.
fn grid_cell(cell: &[usize]) -> Value {
    Value::Array(
        cell.iter()
            .map(|index| hex(f64::from(u32::try_from(*index).unwrap_or(u32::MAX))))
            .collect(),
    )
}

/// The barrel clip's children in `addChild` order: the debris clips `g0`
/// to `g9`, then the halves `b1` and `b2`.
fn barrel_children(barrel: &Barrel) -> Value {
    Value::Array(
        barrel
            .debris
            .iter()
            .chain([&barrel.b1, &barrel.b2])
            .map(|clip| {
                build_object(vec![
                    ("x", hex(clip.position_horizontal)),
                    ("y", hex(clip.position_vertical)),
                    ("rotation", hex(clip.rotation)),
                    ("alpha", hex(clip.alpha)),
                ])
            })
            .collect(),
    )
}

/// Part clips of a vehicle the sampler records: the ones `create_vehicle`
/// names (`leg1`, `leg2` and `origin` are display keys).
const RECORDED_PARTS: [&str; 5] = ["carbody", "w1", "w2", "leg1b", "leg2b"];

/// Part clips the sample's encoder reaches first through the clip's
/// `children`, so it writes them as a path to that child.
const PARTS_REACHED_THROUGH_CHILDREN: [&str; 1] = ["w1"];

/// A vehicle's part clips as the sample holds them: `x` and `y`, or the
/// path to the child, `gui` being child 0.
fn vehicle_parts(vehicle: &Vehicle, record: &VehicleRecord, pairs: &mut Vec<(&str, Value)>) {
    for (position, part) in record.parts.iter().enumerate() {
        if !RECORDED_PARTS.contains(&part.name) {
            continue;
        }
        let value = if PARTS_REACHED_THROUGH_CHILDREN.contains(&part.name) {
            json!([
                "same",
                format!("vehicles.{}.children.{}", vehicle.idd, position + 1)
            ])
        } else {
            build_object(vec![
                ("x", hex(part.position_horizontal)),
                ("y", hex(part.position_vertical)),
            ])
        };
        pairs.push((part.name, value));
    }
}

/// The atoms, constraints and state of a vehicle's kind that are set:
/// the others are `undefined`, NaN in the model, and absent from the
/// sample. A rope's `b_c0` and `b_c4` to `b_c9` are named only by a
/// computed key (`"b_c"+i`), which the sampler does not read.
fn vehicle_kind_fields(vehicle: &Vehicle, pairs: &mut Vec<(&str, Value)>) {
    let [left_top, right_top, left_bottom, right_bottom] =
        vehicle.corners.map(|corner| corner.unwrap_or(f64::NAN));
    let [left_top2, right_top2, left_bottom2, right_bottom2] = vehicle.corners2;
    let [leg1_upper, leg1_lower, leg2_upper, leg2_lower] = vehicle.ch_legs;
    let [ch_t0, ch_t1, ch_t2, ch_t3, ch_t4, ch_t5, ch_t6, ch_t7] = vehicle.ch_t;
    for (key, value) in [
        ("attached", vehicle.attached),
        ("resttim", vehicle.resttim),
        ("b_c", pb2_game::atom::id_number(vehicle.b_c)),
        ("b_c1", pb2_game::atom::id_number(vehicle.b_c1)),
        ("b_c2", pb2_game::atom::id_number(vehicle.b_c2)),
        ("b_c3", pb2_game::atom::id_number(vehicle.b_c3)),
        ("b_w1", pb2_game::atom::id_number(vehicle.b_w1)),
        ("b_w2", pb2_game::atom::id_number(vehicle.b_w2)),
        ("b_w1b", pb2_game::atom::id_number(vehicle.b_w1b)),
        ("b_w2b", pb2_game::atom::id_number(vehicle.b_w2b)),
        ("b_p1", pb2_game::atom::id_number(vehicle.b_p1)),
        ("b_p2", pb2_game::atom::id_number(vehicle.b_p2)),
        ("b_p3", pb2_game::atom::id_number(vehicle.b_p3)),
        ("b_lt", left_top),
        ("b_rt", right_top),
        ("b_lb", left_bottom),
        ("b_rb", right_bottom),
        ("b_lt2", pb2_game::atom::id_number(left_top2)),
        ("b_rt2", pb2_game::atom::id_number(right_top2)),
        ("b_lb2", pb2_game::atom::id_number(left_bottom2)),
        ("b_rb2", pb2_game::atom::id_number(right_bottom2)),
        ("ch_cross", vehicle.ch_cross),
        ("ch_cross2", vehicle.ch_cross2),
        ("ch_leg1upper", leg1_upper),
        ("ch_leg1lower", leg1_lower),
        ("ch_leg2upper", leg2_upper),
        ("ch_leg2lower", leg2_lower),
        ("ch_t0", ch_t0),
        ("ch_t1", ch_t1),
        ("ch_t2", ch_t2),
        ("ch_t3", ch_t3),
        ("ch_t4", ch_t4),
        ("ch_t5", ch_t5),
        ("ch_t6", ch_t6),
        ("ch_t7", ch_t7),
        ("move_state", vehicle.move_state),
        ("move_height", vehicle.move_height),
        ("jump_state", vehicle.jump_state),
        ("jump_state2", vehicle.jump_state2),
        ("corpse_h", vehicle.corpse_h),
        ("deadtim", vehicle.deadtim),
        ("grabtim", vehicle.grabtim),
        ("lastgun", vehicle.lastgun),
    ] {
        if !value.is_nan() {
            pairs.push((key, hex(value)));
        }
    }
}

fn vehicle_object(vehicle: &Vehicle, record: &VehicleRecord) -> Value {
    let mut pairs = vec![
        ("idd", hex(vehicle.idd)),
        ("current_frame", hex(vehicle.current_frame)),
        ("typ", hex(vehicle.typ)),
        ("dead", json!(vehicle.dead)),
        ("master", hex(vehicle.master)),
        ("wep0", hex(vehicle.wep0)),
        ("wep1", hex(vehicle.wep1)),
        ("wep2", hex(vehicle.wep2)),
        ("side", hex(vehicle.side)),
        ("ecosystem", json!(vehicle.ecosystem)),
        ("io", json!(vehicle.io)),
        ("nickname", json!(record.nickname)),
        ("voice_channel", Value::Null),
        ("@shown", json!(vehicle.shown)),
        ("x", hex(vehicle.position_horizontal)),
        ("y", hex(vehicle.position_vertical)),
        ("hea", hex(vehicle.hea)),
        ("hmax", hex(vehicle.hmax)),
    ];
    if let Some(tox) = record.tox {
        pairs.push(("tox", hex(tox)));
    }
    if let Some(toy) = record.toy {
        pairs.push(("toy", hex(toy)));
    }
    vehicle_kind_fields(vehicle, &mut pairs);
    vehicle_parts(vehicle, record, &mut pairs);
    if record.holder_methods {
        let riders: Vec<f64> = vehicle
            .riders
            .iter()
            .map(|rider| f64::from(u32::try_from(*rider).unwrap_or(u32::MAX)))
            .collect();
        pairs.push(("@riders", hexes(&riders)));
        pairs.push(("@hold_player", json!(["function"])));
        pairs.push(("@release_player", json!(["function"])));
        pairs.push(("@release_all", json!(["function"])));
    }
    build_object(pairs)
}

/// A text global that is `undefined` until set.
fn optional_text(value: Option<&str>) -> Value {
    value.map_or(json!(["undefined"]), |text| json!(text))
}

fn build_object(pairs: Vec<(&str, Value)>) -> Value {
    Value::Object(
        pairs
            .into_iter()
            .map(|(key, value)| (String::from(key), value))
            .collect(),
    )
}

/// Every global the translated part of the loader writes, in the
/// sample's encoding.
#[expect(clippy::too_many_lines, reason = "One entry per global")]
fn modeled(state: &State, world: &World, level: &Level) -> BTreeMap<&'static str, Value> {
    let undefined = json!(["undefined"]);
    let hole = json!(["hole"]);
    let atoms = &world.atoms;
    let chains = &world.chains;
    let spatial = &state.spatial;
    let mut globals = BTreeMap::new();
    let mut put = |name: &'static str, value: Value| {
        globals.insert(name, value);
    };
    put("boxestotal", hex(state.boxestotal));
    put("doorstotal", hex(state.doorstotal));
    put("regionstotal", hex(state.regionstotal));
    put("gunstotal", hex(state.gunstotal));
    put("pushstotal", hex(state.pushstotal));
    put("watertotal", hex(state.watertotal));
    put("barrelstotal", hex(state.barrelstotal));
    put("lampstotal", hex(state.lampstotal));
    put("triggerstotal", hex(level.triggerstotal));
    put("timerstotal", hex(state.timerstotal));
    put("@backgrounds_total", hex(level.backgrounds_total));
    put("atotal", hex(state.atotal));
    put("chtotal", hex(chains.chtotal));
    put("cr_i4", hex(state.cr_i4));
    put("i5", hex(state.i5));
    put("i2", hex(state.i2));
    put("crjoint_cycle", hex(state.crjoint_cycle));
    put("kinetic_range", hex(state.kinetic_range));
    put("kinetic_through_walls", json!(state.kinetic_through_walls));
    put("fall_impact_height", hex(state.fall_impact_height));
    put("global_collision", json!(state.global_collision));
    put("limb_breaking_allowed", json!(state.limb_breaking_allowed));
    put("reflect_distance", hex(level.reflect_distance));
    put("boxx", hexes(&spatial.boxx));
    put("boxy", hexes(&spatial.boxy));
    put("boxw", hexes(&spatial.boxw));
    put("boxh", hexes(&spatial.boxh));
    put("boxmat", hexes(&level.boxmat));
    put("near_box_bsp_left", hex(spatial.near_box_bsp_left));
    put("near_box_bsp_top", hex(spatial.near_box_bsp_top));
    put("near_box_bsp_right", hex(level.near_box_bsp_right));
    put("near_box_bsp_bottom", hex(level.near_box_bsp_bottom));
    put("near_box_bsp_stepsize", hex(spatial.near_box_bsp_stepsize));
    put("near_box_bsp_width", hex(spatial.near_box_bsp_width));
    put("near_box_bsp_height", hex(spatial.near_box_bsp_height));
    put(
        "near_box_bsp",
        Value::Array(
            spatial
                .near_box_bsp
                .iter()
                .map(|column| Value::Array(column.iter().map(|cell| grid_cell(cell)).collect()))
                .collect(),
        ),
    );
    put("vehiclestotal", hex(state.vehiclestotal));
    put("tracer_i4", hex(state.tracer_i4));
    put("a_rectangle_min_x", hex(state.a_rectangle_min_x));
    put("a_rectangle_max_x", hex(state.a_rectangle_max_x));
    put("a_rectangle_min_y", hex(state.a_rectangle_min_y));
    put("a_rectangle_max_y", hex(state.a_rectangle_max_y));
    put("min_x", hex(state.min_x));
    put("max_x", hex(state.max_x));
    put("min_y", hex(state.min_y));
    put("max_y", hex(state.max_y));
    put("dx", hex(state.dx));
    put("tmp2", hex(state.tmp2));
    put("@door_order", hexes(&level.door_order));
    put(
        "vehicles",
        Value::Array(
            world
                .vehicles
                .iter()
                .zip(&level.vehicles)
                .map(|(vehicle, record)| vehicle_object(vehicle, record))
                .collect(),
        ),
    );
    put("ax", hexes(&atoms.ax));
    put("ay", hexes(&atoms.ay));
    put("lax", hexes(&atoms.lax));
    put("lay", hexes(&atoms.lay));
    put("atox", hexes(&atoms.atox));
    put("atoy", hexes(&atoms.atoy));
    put("arad", hexes(&atoms.arad));
    put(
        "around",
        Value::Array(atoms.around.iter().map(|flag| json!(flag)).collect()),
    );
    put("amat", hexes(&atoms.amat));
    put("aof", hexes(&atoms.aof));
    put("aio", scripts(&atoms.aio, &hole));
    put("aactive", scripts(&atoms.aactive, &hole));
    put("atim", scripts(&atoms.atim, &hole));
    put(
        "ainwater",
        Value::Array(atoms.ainwater.iter().map(|flag| json!(flag)).collect()),
    );
    put("ainwater_shape", hexes(&atoms.ainwater_shape));
    put("ablood", hexes(&atoms.ablood));
    put("ch_p", hexes(&chains.ch_p));
    put("ch_c", hexes(&chains.ch_c));
    put("chdef", hexes(&chains.chdef));
    put("chdamp", hexes(&chains.chdamp));
    put("chtypa", hexes(&chains.chtypa));
    put("chio", scripts(&chains.chio, &hole));
    put("atom_hash_keys", hexes(&world.atom_hash.atom_hash_keys));
    put(
        "atom_hash_cells",
        build_object(vec![(
            "entries",
            Value::Array(
                world
                    .atom_hash
                    .atom_hash_cells
                    .iter()
                    .map(|(key, cell)| {
                        let found = world.atom_hash.cells.get(*cell);
                        json!([
                            hex(*key),
                            found.map_or(Value::Null, |cell| build_object(vec![
                                ("atoms", hexes(&cell.atoms)),
                                ("hash", hex(cell.hash)),
                                ("last_touched", hex(cell.last_touched)),
                                ("add", json!(["function"])),
                                ("delete", json!(["function"])),
                            ]))
                        ])
                    })
                    .collect(),
            ),
        )]),
    );
    put(
        "atom_interpolation_samples",
        Value::Array(
            world
                .atom_interpolation_samples
                .iter()
                .map(|samples| match samples {
                    None => undefined.clone(),
                    Some(list) => Value::Array(
                        list.iter()
                            .map(|sample| {
                                build_object(vec![
                                    ("x", hex(sample.position_horizontal)),
                                    ("y", hex(sample.position_vertical)),
                                    ("t", hex(sample.time)),
                                ])
                            })
                            .collect(),
                    ),
                })
                .collect(),
        ),
    );
    let pushers = &world.pushers;
    put("pushx", hexes(&pushers.pushx));
    put("pushy", hexes(&pushers.pushy));
    put("pushw", hexes(&pushers.pushw));
    put("pushh", hexes(&pushers.pushh));
    put("pushtox", hexes(&pushers.pushtox));
    put("pushtoy", hexes(&pushers.pushtoy));
    put("pushstab", hexes(&pushers.pushstab));
    put("pushdamage", hexes(&pushers.pushdamage));
    let water = &world.water;
    put("wax", hexes(&water.wax));
    put("way", hexes(&water.way));
    put("waw", hexes(&water.waw));
    put("wah", hexes(&water.wah));
    put("wadamage", hexes(&water.wadamage));
    put("wa_friction", scripts(&water.wa_friction, &hole));
    put(
        "water_clips",
        Value::Array(
            level
                .water_clips
                .iter()
                .map(|clip| match clip.look.as_ref() {
                    None => build_object(vec![
                        ("x", hex(clip.position_horizontal)),
                        ("y", hex(clip.position_vertical)),
                    ]),
                    Some(look) => build_object(vec![
                        ("x", hex(clip.position_horizontal)),
                        ("y", hex(clip.position_vertical)),
                        ("scale_x", hex(look.scale_x)),
                        ("scale_y", hex(look.scale_y)),
                        ("mouseChildren", json!(false)),
                        ("mouse_enabled", json!(false)),
                        ("current_frame", hex(look.frame)),
                    ]),
                })
                .collect(),
        ),
    );
    put(
        "bgx",
        hexes(
            &level
                .backgrounds
                .iter()
                .map(|item| item.horizontal)
                .collect::<Vec<_>>(),
        ),
    );
    put(
        "bgy",
        hexes(
            &level
                .backgrounds
                .iter()
                .map(|item| item.vertical)
                .collect::<Vec<_>>(),
        ),
    );
    put(
        "bgw",
        hexes(
            &level
                .backgrounds
                .iter()
                .map(|item| item.width)
                .collect::<Vec<_>>(),
        ),
    );
    put(
        "bgh",
        hexes(
            &level
                .backgrounds
                .iter()
                .map(|item| item.height)
                .collect::<Vec<_>>(),
        ),
    );
    put(
        "bg_cast",
        Value::Array(
            level
                .backgrounds
                .iter()
                .map(|item| json!(item.cast))
                .collect(),
        ),
    );
    put(
        "synonym_uid",
        Value::Array(level.synonym_uid.iter().map(|text| json!(text)).collect()),
    );
    put("synonym_id", hexes(&level.synonym_id));
    put(
        "attachments",
        Value::Array(level.attachments.iter().map(attachment).collect()),
    );
    put(
        "doors",
        Value::Array(
            level
                .doors
                .iter()
                .zip(&state.doors)
                .map(|(door, moved)| {
                    build_object(vec![
                        ("mouseChildren", json!(door.mouse_enabled)),
                        ("mouse_enabled", json!(door.mouse_enabled)),
                        ("vis", json!(door.vis)),
                        ("x", hex(moved.position_horizontal)),
                        ("y", hex(moved.position_vertical)),
                        ("@door_start_horizontal", hex(door.start_horizontal)),
                        ("@door_start_vertical", hex(door.start_vertical)),
                        ("scale_x", hex(door.scale_x)),
                        ("scale_y", hex(door.scale_y)),
                        ("w", hex(moved.width)),
                        ("h", hex(moved.height)),
                        ("tox", hex(moved.tox)),
                        ("toy", hex(moved.toy)),
                        ("moving", json!(moved.moving)),
                        ("@start_moving", json!(door.start_moving)),
                        ("tarx", hex(door.tarx)),
                        ("tary", hex(door.tary)),
                        ("@start_tarx", hex(door.start_tarx)),
                        ("@start_tary", hex(door.start_tary)),
                        ("use_target", hex(door.use_target)),
                        ("use_on", hex(door.use_on)),
                        ("maxspeed", hex(door.maxspeed)),
                        ("@start_maxspeed", hex(door.start_maxspeed)),
                        ("onshot", hex(door.onshot)),
                        ("playsounds", json!(door.playsounds)),
                    ])
                })
                .collect(),
        ),
    );
    put(
        "regions",
        Value::Array(
            world
                .regions
                .iter()
                .zip(&level.regions)
                .map(|(region, record)| {
                    let mut pairs = vec![
                        ("x", hex(region.position_horizontal)),
                        ("y", hex(region.position_vertical)),
                        ("w", hex(region.width)),
                        ("h", hex(region.height)),
                        ("uses_timer", json!(region.uses_timer)),
                        (
                            "use_target",
                            match &record.use_target {
                                UseTarget::Index(index) => hex(*index),
                                UseTarget::Name(name) => json!(name),
                            },
                        ),
                        ("use_on", hex(region.use_on)),
                        ("play_sound", json!(region.play_sound)),
                    ];
                    if let Some(switch) = &record.switch {
                        pairs.push((
                            "mc",
                            build_object(vec![
                                ("mouseChildren", json!(false)),
                                ("mouse_enabled", json!(false)),
                                ("x", hex(switch.position_horizontal)),
                                ("y", hex(switch.position_vertical)),
                                ("scale_x", hex(1.0)),
                                ("scale_y", hex(1.0)),
                                ("float_frame", hex(switch.float_frame)),
                                ("@switch_state", hex(switch.switch_state)),
                                ("current_frame", hex(switch.frame)),
                            ]),
                        ));
                    }
                    build_object(pairs)
                })
                .collect(),
        ),
    );
    put(
        "triggers",
        Value::Array(
            level
                .triggers
                .iter()
                .zip(&world.triggers)
                .map(|(trigger, switches)| {
                    let switches = switches.clone().unwrap_or_default();
                    build_object(vec![
                        ("enabledd", json!(switches.enabledd)),
                        ("@execute", json!(trigger.execute)),
                        ("s_enabledd", json!(trigger.s_enabledd)),
                        ("maxcalls", hex(switches.maxcalls)),
                        ("@start_maxcalls", hex(trigger.start_maxcalls)),
                        ("actions_total", hex(trigger.actions_total)),
                        (
                            "actions_target_a",
                            Value::Array(
                                trigger
                                    .actions_target_a
                                    .iter()
                                    .map(encode_action_target)
                                    .collect(),
                            ),
                        ),
                        (
                            "actions_target_b",
                            Value::Array(
                                trigger
                                    .actions_target_b
                                    .iter()
                                    .map(encode_action_target)
                                    .collect(),
                            ),
                        ),
                        ("@action_types", hexes(&trigger.actions_type)),
                        ("uid", encode_text(&trigger.uid)),
                    ])
                })
                .collect(),
        ),
    );
    put(
        "timers",
        Value::Array(
            level
                .timers
                .iter()
                .zip(&world.timers)
                .map(|pair| match pair {
                    (Some(record), Some(timer)) => build_object(vec![
                        ("enabledd", json!(timer.enabledd)),
                        ("s_enabledd", json!(record.s_enabledd)),
                        ("maxcalls", hex(timer.maxcalls)),
                        ("@start_maxcalls", hex(record.start_maxcalls)),
                        (
                            "actions_target",
                            match &timer.actions_target {
                                UseTarget::Name(name) => json!(name),
                                UseTarget::Index(index) => hex(*index),
                            },
                        ),
                        ("ddelay", hex(timer.ddelay)),
                        ("@start_delay", hex(record.start_delay)),
                        ("ticknew", hex(timer.ticknew)),
                    ]),
                    (None, _) | (Some(_), None) => hole.clone(),
                })
                .collect(),
        ),
    );
    put(
        "barrels",
        Value::Array(
            world
                .barrels
                .iter()
                .flatten()
                .zip(level.barrels.iter().flatten())
                .map(|(barrel, record)| {
                    build_object(vec![
                        ("mouseChildren", json!(false)),
                        ("mouse_enabled", json!(false)),
                        ("scale_x", hex(1.0)),
                        ("scale_y", hex(1.0)),
                        ("mdl", json!(barrel.mdl)),
                        ("current_frame", hex(record.frame)),
                        ("x", hex(barrel.position_horizontal)),
                        ("y", hex(barrel.position_vertical)),
                        ("tox", hex(record.tox)),
                        ("toy", hex(record.toy)),
                        ("master", hex(barrel.master)),
                        ("hea", hex(barrel.hea)),
                        ("dist", hex(barrel.dist)),
                        ("b_left_top", hex(barrel.b_left_top)),
                        ("b_right_top", hex(barrel.b_right_top)),
                        ("b_right_bottom", hex(barrel.b_right_bottom)),
                        ("b_left_bottom", hex(barrel.b_left_bottom)),
                        ("@ch_top", hex(record.ch_top)),
                        ("ch_left", hex(barrel.ch_left)),
                        ("ch_right", hex(barrel.ch_right)),
                        ("@ch_bottom", hex(record.ch_bottom)),
                        ("ch_cross1", hex(barrel.ch_cross1)),
                        ("ch_cross2", hex(barrel.ch_cross2)),
                        ("rotation", hex(barrel.rotation)),
                        ("children", barrel_children(barrel)),
                    ])
                })
                .collect(),
        ),
    );
    put("level_variables", build_object(Vec::new()));
    put("@trigger_sprites", build_object(Vec::new()));
    put(
        "dm_slots_on_spawn",
        Value::Array(level.dm_slots_on_spawn.iter().map(scale_json).collect()),
    );
    put("dm_max_guns_on_spawn", hex(level.dm_max_guns_on_spawn));
    put("user_says_trigger", hex(level.user_says_trigger));
    put(
        "on_user_connected_trigger",
        scale_json(&level.on_user_connected_trigger),
    );
    put(
        "multiplayer_repsawn_timer_speed",
        hex(level.multiplayer_repsawn_timer_speed),
    );
    put(
        "enable_level_logic_errors",
        json!(level.enable_level_logic_errors),
    );
    put("optimalupd", json!(state.optimalupd));
    put("cur_music_volume", hex(level.cur_music_volume));
    put("music_colddown", hex(level.music_colddown));
    put("show_frag_messages", json!(level.show_frag_messages));
    put("tnds", hex(level.tnds));
    put("mxnds1", hex(level.mxnds1));
    put("mxnds2", hex(level.mxnds2));
    put("mxnds3", hex(level.mxnds3));
    put("@load_count", hex(level.load_count));
    put("@trigger_flag", json!(level.trigger_flag));
    put("@character_text", hexes(&level.trigger_pair));
    put("@frame_guard", json!(level.frame_guard));
    put("@timed_entries", holes(level.timed_entries.len()));
    put("@error_log", holes(level.error_log.len()));
    put("@firstframe", json!(state.firstframe));
    put("i4", hex(state.i4));
    put("mp_startbarrels", Value::Array(Vec::new()));
    put(
        "mens",
        characters(state, world, level).unwrap_or_else(|error| json!(error.to_string())),
    );
    put("playerstotal", hex(state.playerstotal));
    put(
        "game",
        build_object(vec![
            ("x", hex(state.game_horizontal)),
            ("y", hex(state.game_vertical)),
        ]),
    );
    put("voices", voices_object(level));
    put("i3", hex(state.i3));
    put("guns", guns(world, level));
    second_pass_globals(state, world, level, &mut put);
    globals
}

/// The globals of the blocks to the end of the loader. `bg_cast` is
/// written again: the light block sets it to `null`.
fn lighting_globals(state: &State, level: &Level, put: &mut impl FnMut(&'static str, Value)) {
    let lighting = &level.lighting;
    put("flakes_letitsnow", json!(lighting.flakes_letitsnow));
    put("vtr_i2", hex(state.flakes.vtr_i2));
    put(
        "lightmap_ma",
        lighting.lightmap_ma.map_or(json!(["undefined"]), |matrix| {
            build_object(vec![("a", hex(matrix.scale_x)), ("d", hex(matrix.scale_y))])
        }),
    );
    if lighting.bg_cast_released {
        put("bg_cast", Value::Null);
    } else {
        put(
            "bg_cast",
            Value::Array(
                level
                    .backgrounds
                    .iter()
                    .map(|item| json!(item.cast))
                    .collect(),
            ),
        );
    }
    put("xx2", hex(state.xx2));
    put("yy2", hex(state.yy2));
    put("v", hex(state.vertical_contact));
    put("retux", hex(state.retux));
    put("retuy", hex(state.retuy));
    put(
        "@lightmap_cache_key",
        state
            .light_map
            .lightmap_cache_key
            .as_ref()
            .map_or(Value::Null, |key| json!(key)),
    );
    put("@start_atotal", hex(lighting.start_atotal));
    put("@start_chtotal", hex(lighting.start_chtotal));
    put("@mp_start_guns_total", hex(lighting.mp_start_guns_total));
    put("grenades_total", hex(state.grenades_total));
    put("grenades_port_total", hex(state.grenades_port_total));
    put("grenades_sh_total", hex(state.grenades_sh_total));
    put("upd_weps_i", hex(state.upd_weps_i));
    put("upd_weps_i2", hex(state.upd_weps_i2));
    put(
        "@grenade_refill_calls",
        hex(state.respawn.grenade_refill_calls),
    );
    put("flakes_total", hex(state.flakes_total));
    put(
        "global_fall_sensitivity_mult",
        hex(state.global_fall_sensitivity_mult),
    );
    put(
        "mp_level_started",
        json!(state.main_timeline.mp_level_started),
    );
    put("fps_now", hex(state.fps_now));
    put("fps_last", hex(state.fps_last));
    put("APRIL_2025", json!(state.april_2025));
}

/// The entry values of the globals the blocks to the end of the loader
/// read or write.
fn lighting_entry(entry: &Value, state: &mut State, level: &mut Level) -> ReplayResult<()> {
    state.hq = truthy(field(entry, "hq")?);
    state.lite_phys = truthy(field(entry, "lite_phys")?);
    state.xx2 = entry_number(entry, "xx2")?;
    state.yy2 = entry_number(entry, "yy2")?;
    state.vertical_contact = entry_number(entry, "v")?;
    state.retux = entry_number(entry, "retux")?;
    state.retuy = entry_number(entry, "retuy")?;
    state.grenades_total = entry_number(entry, "grenades_total")?;
    state.grenades_port_total = entry_number(entry, "grenades_port_total")?;
    state.grenades_sh_total = entry_number(entry, "grenades_sh_total")?;
    state.upd_weps_i = entry_number(entry, "upd_weps_i")?;
    state.upd_weps_i2 = entry_number(entry, "upd_weps_i2")?;
    state.flakes_total = entry_number(entry, "flakes_total")?;
    state.flakes.vtr_i2 = entry_number(entry, "vtr_i2")?;
    state.respawn.grenade_refill_calls = entry_number(entry, "@grenade_refill_calls")?;
    state.global_fall_sensitivity_mult = entry_number(entry, "global_fall_sensitivity_mult")?;
    state.fps_now = entry_number(entry, "fps_now")?;
    state.april_2025 = truthy(field(entry, "APRIL_2025")?);
    state.main_timeline.mp_level_started = truthy(field(entry, "mp_level_started")?);
    let lighting = &mut level.lighting;
    lighting.flakes_letitsnow = truthy(field(entry, "flakes_letitsnow")?);
    lighting.start_atotal = entry_number(entry, "@start_atotal")?;
    lighting.start_chtotal = entry_number(entry, "@start_chtotal")?;
    lighting.mp_start_guns_total = entry_number(entry, "@mp_start_guns_total")?;
    state.light_map.lightmap_cache_key = match field(entry, "@lightmap_cache_key")? {
        Value::String(key) => Some(key.clone()),
        _ => None,
    };
    state.lightmap_cache = !field(entry, "@lightmap_cache")?.is_null();
    for undefined in ["lightmap_ma", "@light_bitmap", "@light_base", "shadowbmp"] {
        assert_eq!(
            field(entry, undefined)?,
            &json!(["undefined"]),
            "{undefined} at the entry"
        );
    }
    assert_eq!(field(entry, "lamps_sprites")?, &json!([]), "lamps_sprites");
    Ok(())
}

/// The globals of the second pass's `decor`, `song`, `inf` and `lamp`
/// elements.
fn second_pass_globals(
    state: &State,
    world: &World,
    level: &Level,
    put: &mut impl FnMut(&'static str, Value),
) {
    let flares = &world.flares;
    put("flarestotal", hex(flares.flarestotal));
    put("flare_power", hexes(&flares.flare_power));
    put(
        "flare",
        Value::Array(
            flares
                .flare
                .iter()
                .map(|flare| {
                    build_object(vec![
                        ("x", hex(flare.position_horizontal)),
                        ("y", hex(flare.position_vertical)),
                        ("alpha", hex(flare.alpha)),
                    ])
                })
                .collect(),
        ),
    );
    put("gravity", hex(state.gravity));
    put("game_scale", hex(state.game_scale));
    put("casual_mode", json!(state.casual_mode));
    put("strict_mode", json!(state.strict_mode));
    put("auto_revive", json!(state.auto_revive));
    put("meat_mode", json!(state.meat_mode));
    put("no_psi", json!(state.no_psi));
    put("plazma_game", json!(state.plazma_game));
    put("allow_light_break", json!(state.allow_light_break));
    put("dying_weapon_drop", json!(state.dying_weapon_drop));
    put("unstable_weapon_drop", json!(state.unstable_weapon_drop));
    put("lamps_x", hexes(&state.lamps_x));
    put("lamps_y", hexes(&state.lamps_y));
    put("lamps_power", hexes(&level.lamps_power));
    put("lamps_power2", hexes(&state.lamps_power2));
    put(
        "@water_name",
        optional_text(state.tooltip.water_name.as_deref()),
    );
    put(
        "acid_name",
        optional_text(state.tooltip.acid_name.as_deref()),
    );
    put("step_size", hex(level.step_size));
    put("@no_wind", json!(state.sound_mix.no_wind));
    put("@quick_save", json!(level.quick_save));
    put(
        "mp_start_grenades_count",
        hex(state.respawn.mp_start_grenades_count),
    );
    put(
        "mp_start_grenades_port_count",
        hex(state.respawn.mp_start_grenades_port_count),
    );
    put(
        "mp_start_grenades_sh_count",
        hex(state.respawn.mp_start_grenades_sh_count),
    );
    put("force_snow", json!(level.force_snow));
    put("allow_var_sync", json!(level.allow_var_sync));
    put(
        "naive_hit_confirmation",
        json!(state.naive_hit_confirmation),
    );
    put("@inventory_gun", clip_path(level.inventory_gun));
    put("mp_myid", hex(state.mp_myid));
    put("key_pick", json!(state.key_pick));
    put("g_minx", hex(state.g_minx));
    put("g_maxx", hex(state.g_maxx));
    put("g_miny", hex(state.g_miny));
    put("g_maxy", hex(state.g_maxy));
    put("cx", hex(state.cx));
    put(
        "tracep",
        hex(f64::from(u32::try_from(state.tracep).unwrap_or(u32::MAX))),
    );
    put("cy", hex(state.cy));
    put("i7", hex(state.i7));
    put("surf_lnk_to", hexes(&state.surf_lnk_to));
    put(
        "surf_lnk",
        Value::Array(
            level
                .surf_lnk
                .iter()
                .map(|clip| {
                    build_object(vec![
                        ("x", hex(clip.position_horizontal)),
                        ("y", hex(clip.position_vertical)),
                        ("scale_x", hex(clip.scale_x)),
                        ("scale_y", hex(clip.scale_y)),
                    ])
                })
                .collect(),
        ),
    );
    put("decorstotal", hex(level.decorstotal));
    put(
        "decors",
        Value::Array(level.decors.iter().map(decor_object).collect()),
    );
    put(
        "custom_songs",
        Value::Array(level.custom_songs.iter().map(song_object).collect()),
    );
    lighting_globals(state, level, put);
}

/// A decoration clip with the properties the loader writes.
fn decor_object(record: &DecorRecord) -> Value {
    let mut pairs = vec![
        ("mouseChildren", json!(record.mouse_enabled)),
        ("mouse_enabled", json!(record.mouse_enabled)),
        ("x", hex(record.position_horizontal)),
        ("y", hex(record.position_vertical)),
        ("rotation", scale_json(&record.rotation)),
        ("scale_x", scale_json(&record.scale_x)),
        ("scale_y", scale_json(&record.scale_y)),
        (
            "custom_bitmap",
            build_object(vec![
                ("x", hex(record.bitmap_horizontal)),
                ("y", hex(record.bitmap_vertical)),
                ("bitmap_data", decor_bitmap_data()),
            ]),
        ),
    ];
    if let Some(text) = &record.text {
        pairs.push(("txt", build_object(vec![("text", json!(text))])));
    }
    decor_on_move(record, &mut pairs);
    build_object(pairs)
}

/// `custom_bitmap.bitmap_data`, beside its `x` and `y` (its `visible` is an
/// accessor the sampler does not read): a `BitmapData` object, the default one
/// `new Bitmap()` makes or the custom image's, none of whose properties the
/// sampler records.
fn decor_bitmap_data() -> Value {
    json!({})
}

/// A decoration's `on_move`, a function or `null`, and the position the
/// one of frame 76 copies.
fn decor_on_move(record: &DecorRecord, pairs: &mut Vec<(&str, Value)>) {
    let on_move = if record.on_move {
        json!(["function"])
    } else {
        Value::Null
    };
    pairs.push(("on_move", on_move));
    if let Some((horizontal, vertical)) = record.moved_position {
        pairs.push(("@moved_from_x", hex(horizontal)));
        pairs.push(("@moved_from_y", hex(vertical)));
    }
}

/// A registered song with the properties the register writes.
fn song_object(song: &CustomSong) -> Value {
    build_object(vec![
        ("url", json!(song.url)),
        ("volume", hex(song.volume)),
        ("@target_volume", hex(song.target_volume)),
        ("callback", use_target(&song.callback)),
        ("@loading_since", hex(song.registered)),
        ("loop", json!(song.looping)),
    ])
}

/// Every gun with the properties `make_gun_by_class` and the `onmade`
/// script of its class wrote that the sampler records: those named's
/// loader and its callees.
fn guns(world: &World, level: &Level) -> Value {
    let function = json!(["function"]);
    let mut sounds: BTreeMap<&str, usize> = BTreeMap::new();
    Value::Array(
        world
            .guns
            .iter()
            .zip(&level.guns)
            .enumerate()
            .map(|(index, (gun, record))| {
                let mut object = build_object(vec![
                    ("finish_reload", function.clone()),
                    ("place_from_atoms", function.clone()),
                    ("onmade", function.clone()),
                    ("custom_life", hex(gun.custom_life)),
                    ("custom_speed", hex(gun.custom_speed)),
                    ("onshot", use_target(&gun.onshot)),
                    ("onreload", use_target(&gun.clip.onreload)),
                    ("speed_multiplier", hex(gun.speed_multiplier)),
                    ("recoil_multiplier", hex(gun.recoil_multiplier)),
                    (
                        "knockback_multiplier",
                        scale_json(&gun.knockback_multiplier),
                    ),
                    ("projectile_scale", hex(gun.projectile_scale)),
                    ("model", json!(gun.model)),
                    ("x", hex(gun.position_horizontal)),
                    ("y", hex(gun.position_vertical)),
                    ("@atom_horizontal", hex(gun.clip.atom_horizontal)),
                    ("@atom_vertical", hex(gun.clip.atom_vertical)),
                    ("startx", hex(record.startx)),
                    ("starty", hex(record.starty)),
                    ("upg", script_hex(gun.clip.upg)),
                    ("command", script_hex(gun.command)),
                    ("wep", hex(gun.wep)),
                    ("stat_power", hex(gun.stat_power)),
                    ("stat_averange_min", hex(gun.clip.stat_averange_min)),
                    ("stat_class", hex(gun.stat_class)),
                    ("len1", hex(gun.len1)),
                    ("len2", hex(gun.len2)),
                    ("size1", hex(record.size1)),
                    ("size2", hex(record.size2)),
                    ("forcars", json!(gun.forcars)),
                    ("picken_by", hex(gun.picken_by)),
                    ("floatframe", hex(gun.floatframe)),
                    ("io", json!(gun.io)),
                    ("deadtim", hex(gun.clip.deadtim)),
                    ("av", hex(gun.av)),
                    ("idd", hex(gun.idd)),
                    ("b_p1", hex(pb2_game::atom::id_number(gun.b_p1))),
                    ("b_p2", hex(pb2_game::atom::id_number(gun.b_p2))),
                    ("ch_ch1", hex(gun.clip.ch_ch1)),
                    ("mouseChildren", json!(record.mouse_enabled)),
                    ("mouse_enabled", json!(record.mouse_enabled)),
                    ("current_frame", hex(gun.current_frame)),
                    ("alpha", hex(gun.clip.alpha)),
                    ("scale_y", scale_json(&gun.clip.scale_y)),
                    ("rotation", scale_json(&gun.rotation.0)),
                ]);
                if let Value::Object(fields) = &mut object {
                    fields.extend(onmade_fields(index, gun, record));
                    if let FiringSound::Library(name) = gun.sou {
                        let first = *sounds.entry(name).or_insert(index);
                        if first != index {
                            fields.insert(
                                String::from("sou"),
                                json!(["same", format!("guns.{first}.sou")]),
                            );
                        }
                    }
                }
                object
            })
            .collect(),
    )
}

/// The keys of a gun clip that the `onmade` script of every class writes
/// (read by `tools/oracle/gun-scripts.ts`); a capture made before the
/// sampler read them holds none of them.
const ONMADE_KEYS: [&str; 12] = [
    "stat_count",
    "stat_averange",
    "stat_averange_max",
    "stat_averange_add",
    "stat_averange_substract",
    "stat_bullets",
    "xpos1",
    "xpos2",
    "ready",
    "zpos",
    "attachment",
    "stat_cursor",
];

/// The keys only some classes' `onmade` scripts write: `cost` and
/// `costupg` (left out by vehicle guns and miniguns), `shots_left` and
/// `fire_tim` (rocket launchers), `nadekind` (grenades), and `curbullets`
/// and `maxbullets` of `gun_glock` and `gun_m4a1`. The model holds a
/// number for each; where the original never wrote one, the model's must
/// be the default.
const SOME_CLASSES_KEYS: [&str; 7] = [
    "cost",
    "costupg",
    "shots_left",
    "fire_tim",
    "nadekind",
    "@curbullets",
    "@maxbullets",
];

/// What the `onmade` script of the gun's class wrote, with `sou` (a sound
/// object with a `play` method; [`guns`] makes a later gun with the same
/// sound name refer to the first) where the class has a firing sound, and
/// the `riflestatus` and `ray` child clips, which are the clip's first
/// children in that order (`addChild`), at their positions.
fn onmade_fields(
    index: usize,
    gun: &pb2_game::integration::Gun,
    record: &pb2_game::map_load::gun::GunRecord,
) -> Map<String, Value> {
    let mut fields = Map::new();
    let mut put = |key: &str, value: Value| {
        fields.insert(String::from(key), value);
    };
    put("stat_count", hex(gun.stat_count));
    put("stat_averange", hex(gun.stat_averange));
    put("stat_averange_max", hex(gun.clip.stat_averange_max));
    put("stat_averange_add", hex(gun.stat_averange_add));
    put(
        "stat_averange_substract",
        hex(gun.clip.stat_averange_substract),
    );
    put("stat_bullets", scale_json(&gun.stat_bullets));
    put("xpos1", hex(gun.xpos1));
    put("xpos2", hex(gun.xpos2));
    put("ready", json!(gun.ready));
    put("zpos", hex(gun.clip.zpos));
    put("attachment", hex(gun.clip.attachment));
    put("stat_cursor", hex(gun.clip.stat_cursor));
    put("cost", hex(record.cost));
    put("costupg", hex(record.costupg));
    put("shots_left", hex(gun.shots_left));
    put("fire_tim", hex(gun.clip.fire_tim));
    put("nadekind", hex(gun.clip.nadekind));
    put("@curbullets", hex(gun.clip.curbullets));
    put("@maxbullets", hex(gun.clip.maxbullets));
    match gun.sou {
        FiringSound::Library(_) | FiringSound::Defined(_, _) => {
            put("sou", json!({"play": ["function"]}));
        }
        FiringSound::Null => put("sou", Value::Null),
        FiringSound::Undefined => {}
    }
    let mut children = Vec::new();
    if gun.clip.has_rifle_status {
        let path = format!("guns.{index}.children.{}", children.len());
        put("riflestatus", json!(["same", path]));
        let mut child = vec![
            ("x", hex(record.rifle_status_horizontal)),
            ("y", hex(record.rifle_status_vertical)),
        ];
        if let Some(frame) = record.rifle_status_frame {
            child.push(("current_frame", hex(frame)));
        }
        children.push(build_object(child));
    }
    if gun.clip.has_ray {
        let path = format!("guns.{index}.children.{}", children.len());
        put("ray", json!(["same", path]));
        children.push(build_object(vec![
            ("x", hex(record.ray_horizontal)),
            ("y", hex(record.ray_vertical)),
        ]));
    }
    put("children", Value::Array(children));
    fields
}

/// Keys of the `onmade` scripts the capture did not record: all of them
/// in a capture made before the sampler read them; else the keys of
/// [`SOME_CLASSES_KEYS`] a gun's class never wrote, whose model value
/// must then be the default.
fn drop_unwritten_gun_keys(
    written: &Map<String, Value>,
    entry: &Value,
    model: &mut BTreeMap<&'static str, Value>,
) {
    let recorded = written
        .get("guns")
        .or_else(|| entry.get("guns"))
        .and_then(Value::as_array);
    let is_read = recorded
        .and_then(|guns| guns.first())
        .is_none_or(|gun| gun.get("stat_averange").is_some());
    let default = onmade_fields(
        0,
        &pb2_game::integration::Gun::default(),
        &pb2_game::map_load::gun::GunRecord::default(),
    );
    let Some(Value::Array(guns)) = model.get_mut("guns") else {
        return;
    };
    for (index, gun) in guns.iter_mut().enumerate() {
        let Value::Object(fields) = gun else {
            continue;
        };
        let recorded_gun = recorded.and_then(|list| list.get(index));
        if !is_read {
            for key in ONMADE_KEYS.iter().chain(&SOME_CLASSES_KEYS) {
                fields.remove(*key);
            }
            for key in ["sou", "riflestatus", "ray"] {
                fields.remove(key);
            }
            continue;
        }
        for key in SOME_CLASSES_KEYS {
            if recorded_gun.is_some_and(|value| value.get(key).is_none()) {
                assert_eq!(
                    fields.get(key),
                    default.get(key),
                    "guns.{index}.{key}: written by the model only"
                );
                fields.remove(key);
            }
        }
    }
}

/// The entry sample's globals the loader reads, and the clock.
fn prepared(entry: &Value, name: &str) -> ReplayResult<(State, World, Level, LoadInput)> {
    let mut state = State::default();
    let mut world = World::default();
    let mut level = Level::default();
    state.mp_mode = truthy(field(entry, "mp_mode")?);
    state.mp_app = truthy(field(entry, "mp_app")?);
    state.mp_spectator = truthy(field(entry, "mp_spectator")?);
    state.force_custom_map = truthy(field(entry, "force_custom_map")?);
    state.low_hps = truthy(field(entry, "low_hps")?);
    state.owner_base_barrels = entry_number(entry, "owner_base_barrels")?;
    state.owner_base_vehicles = entry_number(entry, "owner_base_vehicles")?;
    state.arcade_game_mode = truthy(field(entry, "arcade_game_mode")?);
    state.fps_last = entry_number(entry, "fps_last")?;
    state.i4 = entry_number(entry, "i4")?;
    state.i2 = entry_number(entry, "i2")?;
    state.i5 = entry_number(entry, "i5")?;
    state.cr_i4 = entry_number(entry, "cr_i4")?;
    state.crjoint_cycle = entry_number(entry, "crjoint_cycle")?;
    state.watertotal = entry_number(entry, "watertotal")?;
    state.barrelstotal = entry_number(entry, "barrelstotal")?;
    state.atotal = entry_number(entry, "atotal")?;
    state.spatial.near_box_bsp_left = entry_number(entry, "near_box_bsp_left")?;
    state.vehiclestotal = entry_number(entry, "vehiclestotal")?;
    state.doorstotal = entry_number(entry, "doorstotal")?;
    state.tracer_i4 = entry_number(entry, "tracer_i4")?;
    state.a_rectangle_min_x = entry_number(entry, "a_rectangle_min_x")?;
    state.a_rectangle_max_x = entry_number(entry, "a_rectangle_max_x")?;
    state.a_rectangle_min_y = entry_number(entry, "a_rectangle_min_y")?;
    state.a_rectangle_max_y = entry_number(entry, "a_rectangle_max_y")?;
    state.min_x = entry_number(entry, "min_x")?;
    state.max_x = entry_number(entry, "max_x")?;
    state.min_y = entry_number(entry, "min_y")?;
    state.max_y = entry_number(entry, "max_y")?;
    state.dx = entry_number(entry, "dx")?;
    state.tmp2 = entry_number(entry, "tmp2")?;
    state.hints = truthy(field(entry, "hints")?);
    state.spatial.near_box_bsp_top = entry_number(entry, "near_box_bsp_top")?;
    world.atom_hash.atom_hash_cell_size = entry_number(entry, "atom_hash_cell_size")?;
    level.near_box_bsp_right = entry_number(entry, "near_box_bsp_right")?;
    level.near_box_bsp_bottom = entry_number(entry, "near_box_bsp_bottom")?;
    level.triggerstotal = entry_number(entry, "triggerstotal")?;
    state.timerstotal = entry_number(entry, "timerstotal")?;
    level.load_count = entry_number(entry, "@load_count")?;
    state.pro_bots = truthy(field(entry, "pro_bots")?);
    state.mp_favor_the_shooter = truthy(field(entry, "mp_favor_the_shooter")?);
    state.normal_spine_length = entry_number(entry, "normal_spine_length")?;
    state.normal_shoulder_length = entry_number(entry, "normal_shoulder_length")?;
    state.owner_base_players = entry_number(entry, "owner_base_players")?;
    state.playerstotal = entry_number(entry, "playerstotal")?;
    state.game_mode = entry_number(entry, "game_mode")?;
    state.mp_myid = entry_number(entry, "mp_myid")?;
    state.hscreen_x = entry_number(entry, "hscreen_x")?;
    state.hscreen_y = entry_number(entry, "hscreen_y")?;
    state.anonymous_mode = truthy(field(entry, "anonymous_mode")?);
    state.i3 = entry_number(entry, "i3")?;
    state.owner_base_guns = entry_number(entry, "owner_base_guns")?;
    state.hurt_feedback.psychoblood_mode = entry_number(entry, "psychoblood_mode")?;
    second_pass_entry(entry, &mut state, &mut level)?;
    let game = field(entry, "game")?;
    state.game_horizontal = number(field(game, "x")?)?;
    state.game_vertical = number(field(game, "y")?)?;
    let skin_model = field(entry, "skin_model")?
        .as_array()
        .ok_or("expected skin_model")?
        .iter()
        .map(recorded_character)
        .collect::<ReplayResult<Vec<_>>>()?;
    let input = LoadInput {
        map_text: map_file(name)?,
        nickname: text(field(entry, "@nickname")?)?.to_owned(),
        has_blood_overlays: true,
        background_check: truthy(field(entry, "@background_check")?),
        nan_tracking: truthy(field(entry, "@debug_checks")?),
        skin_model,
        armor_a: entry_number(entry, "armorA")?,
        armor_b: entry_number(entry, "armorB")?,
        cur_loading: text(field(entry, "cur_loading")?)?.to_owned(),
        match_settings: text(field(entry, "@GAMEPLAY_MODIFICATIONS")?)?.to_owned(),
        inventory_a: inventory(field(entry, "inventory_a")?)?,
        inventory_b: inventory(field(entry, "inventory_b")?)?,
        im_a_cheater: truthy(field(entry, "im_a_cheater")?),
        login_name: text(field(entry, "@MP_login_name")?)?.to_owned(),
        queued_messages: 0,
        has_connection: false,
        force_player_health: None,
        map_load_tries: 0.0,
    };
    Ok((state, world, level, input))
}

/// A character value as the sample encodes it.
fn character_json(value: &CharacterValue) -> Value {
    match value {
        CharacterValue::Text(text) => json!(text),
        CharacterValue::Script(script_value) => script(*script_value, &json!(["undefined"])),
    }
}

/// A recorded `skin_model` element: a number's bits, `undefined`, or text.
fn recorded_character(value: &Value) -> ReplayResult<CharacterValue> {
    if *value == json!(["undefined"]) {
        return Ok(CharacterValue::default());
    }
    match value {
        Value::String(text) if text.len() == 16 => Ok(CharacterValue::number(number(value)?)),
        Value::String(text) => Ok(CharacterValue::Text(text.clone())),
        _ => Err(format!("unexpected skin_model element {value}").into()),
    }
}

/// A recorded list of numbers.
fn numbers(value: &Value) -> ReplayResult<Vec<f64>> {
    value
        .as_array()
        .ok_or("expected a list")?
        .iter()
        .map(number)
        .collect()
}

/// A hero's inventory as the save holds it.
/// A number as its bits, `undefined` as the samples record it.
fn script_hex(value: ScriptValue) -> Value {
    match value {
        ScriptValue::Number(found) => hex(found),
        ScriptValue::Undefined | ScriptValue::Null | ScriptValue::Boolean(_) => {
            json!(["undefined"])
        }
    }
}

fn inventory(value: &Value) -> ReplayResult<Vec<InventoryItem>> {
    value
        .as_array()
        .ok_or("expected an inventory")?
        .iter()
        .map(|item| {
            let mdl = match item.get("mdl") {
                Some(Value::String(model)) => MapText::Text(model.clone()),
                _ => MapText::Undefined,
            };
            let upg = match item.get("upg") {
                Some(value) => ScriptValue::Number(number(value)?),
                None => ScriptValue::Undefined,
            };
            Ok(InventoryItem { mdl, upg })
        })
        .collect()
}

/// The entry values of the globals the second pass's `inf` and `lamp`
/// elements write.
fn second_pass_entry(entry: &Value, state: &mut State, level: &mut Level) -> ReplayResult<()> {
    state.gravity = entry_number(entry, "gravity")?;
    state.game_scale = entry_number(entry, "game_scale")?;
    state.casual_mode = truthy(field(entry, "casual_mode")?);
    state.strict_mode = truthy(field(entry, "strict_mode")?);
    state.auto_revive = truthy(field(entry, "auto_revive")?);
    state.meat_mode = truthy(field(entry, "meat_mode")?);
    state.no_psi = truthy(field(entry, "no_psi")?);
    state.plazma_game = truthy(field(entry, "plazma_game")?);
    state.allow_light_break = truthy(field(entry, "allow_light_break")?);
    state.dying_weapon_drop = truthy(field(entry, "dying_weapon_drop")?);
    state.unstable_weapon_drop = truthy(field(entry, "unstable_weapon_drop")?);
    state.lamps_x = numbers(field(entry, "lamps_x")?)?;
    state.lamps_y = numbers(field(entry, "lamps_y")?)?;
    state.lamps_power2 = numbers(field(entry, "lamps_power2")?)?.into();
    level.lamps_power = numbers(field(entry, "lamps_power")?)?;
    state.tooltip.water_name = Some(text(field(entry, "@water_name")?)?.to_owned());
    state.tooltip.acid_name = Some(text(field(entry, "acid_name")?)?.to_owned());
    level.step_size = entry_number(entry, "step_size")?;
    state.sound_mix.no_wind = truthy(field(entry, "@no_wind")?);
    level.quick_save = truthy(field(entry, "@quick_save")?);
    state.respawn.mp_start_grenades_count = entry_number(entry, "mp_start_grenades_count")?;
    state.respawn.mp_start_grenades_port_count =
        entry_number(entry, "mp_start_grenades_port_count")?;
    state.respawn.mp_start_grenades_sh_count = entry_number(entry, "mp_start_grenades_sh_count")?;
    level.force_snow = truthy(field(entry, "force_snow")?);
    level.allow_var_sync = truthy(field(entry, "allow_var_sync")?);
    state.naive_hit_confirmation = truthy(field(entry, "naive_hit_confirmation")?);
    level.decorstotal = entry_number(entry, "decorstotal")?;
    state.super_computer = truthy(field(entry, "super_computer")?);
    state.open_top = truthy(field(entry, "open_top")?);
    state.key_pick = truthy(field(entry, "key_pick")?);
    state.i7 = entry_number(entry, "i7")?;
    level.sky_frame = number(field(field(entry, "sky")?, "current_frame")?)?;
    let tracep = entry_number(entry, "tracep")?;
    if !tracep.is_nan() {
        state.tracep = usize::try_from(tracep.to_bits())
            .map_or(0, |_| format!("{tracep}").parse().unwrap_or(0));
    }
    for name in ["g_minx", "g_maxx", "g_miny", "g_maxy", "cx", "cy"] {
        let value = entry_number(entry, name)?;
        match name {
            "g_minx" => state.g_minx = value,
            "g_maxx" => state.g_maxx = value,
            "g_miny" => state.g_miny = value,
            "g_maxy" => state.g_maxy = value,
            "cx" => state.cx = value,
            _ => state.cy = value,
        }
    }
    for empty in [
        "decors",
        "custom_songs",
        "custom_images",
        "surf_lnk",
        "surf_lnk_to",
        "flare",
        "flare_power",
    ] {
        assert_eq!(field(entry, empty)?, &json!([]), "{empty} at the entry");
    }
    lighting_entry(entry, state, level)?;
    Ok(())
}

/// Load each captured map in Rust up to each checkpoint and compare every
/// global the original has written by then, and every global the
/// translation writes, with the sample at that line. A map whose loading
/// reaches untranslated code before the checkpoint is counted and left
/// out.
#[test]
fn replay_load_map() -> ReplayResult<()> {
    let mut tallies: Vec<(usize, Vec<String>)> =
        CHECKPOINTS.iter().map(|_| (0_usize, Vec::new())).collect();
    let mut stream = captures(&["--entry"])?;
    for capture in &mut stream {
        let capture = capture?;
        let name = text(field(&capture, "map")?)?;
        for ((checkpoint, line), (count, untranslated)) in CHECKPOINTS.iter().zip(&mut tallies) {
            match replay_capture(&capture, *checkpoint, *line)? {
                Ok(()) => *count += 1,
                Err(stop) => untranslated.push(format!("{name} ({stop})")),
            }
        }
    }
    stream.finish()?;
    for ((_, line), (count, untranslated)) in CHECKPOINTS.iter().zip(&tallies) {
        eprintln!(
            "replay_load_map at {line}: {count} maps; not reached: {}",
            untranslated.join(", ")
        );
    }
    Ok(())
}

/// Load one capture's map to `checkpoint` and compare it with the sample
/// at `line`; why not when the capture has no sample there or the
/// loader reaches untranslated code first.
fn replay_capture(
    capture: &Value,
    checkpoint: Checkpoint,
    line: Site,
) -> ReplayResult<Result<(), String>> {
    let name = text(field(capture, "map")?)?;
    let entry = field(capture, "entry")?;
    let wanted = json!(line.line());
    let Some(sample) = field(capture, "samples")?.as_array().and_then(|samples| {
        samples
            .iter()
            .find(|sample| sample.get("line") == Some(&wanted))
    }) else {
        return Ok(Err(format!("no sample at {line}")));
    };
    let (mut state, mut world, mut level, input) = prepared(entry, name)?;
    for draw in field(sample, "draws")?.as_array().ok_or("expected draws")? {
        state.draws.push_back(number(field(draw, "bits")?)?);
    }
    let clock = number(field(sample, "clock")?)?;
    let mut events = Vec::new();
    let result = load_map_to(
        &mut state,
        &mut world,
        &mut level,
        &input,
        (&mut || clock, &mut events),
        checkpoint,
    );
    if let Err(LoadError::Untranslated(stop)) = result {
        return Ok(Err(format!("untranslated {stop}")));
    }
    assert_eq!(result, Ok(()), "{name}");
    assert!(state.draws.is_empty(), "{name}: draws left");
    if let Some(recorded) = sample.get("stopAddress").and_then(Value::as_str) {
        assert_eq!(
            level.stop_address.to_text(),
            recorded,
            "{name}: stop address at {line}"
        );
    }
    if field(sample, "globals")?.is_null() {
        return Ok(Ok(()));
    }
    let written = object(field(sample, "globals")?)?;
    let mut model = modeled(&state, &world, &level);
    drop_unread_accessors(written, entry, &mut model);
    drop_unwritten_gun_keys(written, entry, &mut model);
    for key in written.keys() {
        assert!(
            model.contains_key(key.as_str()) || DISPLAY_GLOBALS.contains(&key.as_str()),
            "{name}: unmodeled global {key}"
        );
    }
    for (key, value) in &model {
        let recorded = written.get(*key).or_else(|| entry.get(*key));
        let recorded = recorded.ok_or_else(|| format!("{name}: {key} is not recorded"))?;
        compare(&format!("{name}: {key}"), recorded, value)?;
    }
    if let Some(recorded) = written.get("lamps_sprites") {
        compare_lamp_sprites(name, recorded, &state)?;
    }
    let root = written.get("root").or_else(|| entry.get("root"));
    if let Some(text_value) = root.and_then(|root| root.get("@packed_text")) {
        assert_eq!(text(text_value)?, level.map_text, "{name}: map text");
    }
    Ok(Ok(()))
}

/// The lamps' sprites, whose drawing is display: which ones there are,
/// an object or a hole each, as recorded; an update that gives up drops
/// them all.
fn compare_lamp_sprites(name: &str, recorded: &Value, state: &State) -> ReplayResult<()> {
    let recorded: Vec<bool> = recorded
        .as_array()
        .ok_or_else(|| format!("{name}: lamps_sprites"))?
        .iter()
        .map(Value::is_object)
        .collect();
    let modeled: Vec<bool> = state
        .light_map
        .lamps_sprites
        .iter()
        .map(Option::is_some)
        .collect();
    assert_eq!(modeled, recorded, "{name}: lamps_sprites");
    Ok(())
}

/// A gun's `picken_by` is an accessor, which `tools/oracle/sample-values.ts`
/// reads only since it learned to call that getter: a capture written
/// before holds no `picken_by` on its guns, so the model leaves it out
/// there.
fn drop_unread_accessors(
    written: &Map<String, Value>,
    entry: &Value,
    model: &mut BTreeMap<&'static str, Value>,
) {
    let recorded = written.get("guns").or_else(|| entry.get("guns"));
    let first = recorded
        .and_then(Value::as_array)
        .and_then(|guns| guns.first());
    let is_read = first.is_none_or(|gun| gun.get("picken_by").is_some());
    if is_read {
        return;
    }
    if let Some(Value::Array(guns)) = model.get_mut("guns") {
        for gun in guns {
            if let Value::Object(fields) = gun {
                fields.remove("picken_by");
            }
        }
    }
}

fn object(value: &Value) -> ReplayResult<&Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| format!("expected object, got {value}").into())
}

/// `ondeath` as the sample encodes it.
fn use_target(target: &UseTarget) -> Value {
    match target {
        UseTarget::Name(name) => json!(name),
        UseTarget::Index(index) => hex(*index),
    }
}

/// The voice object of character `index`: written out where it is first
/// met, otherwise the path of the character that holds it first.
fn voice_value(level: &Level, index: usize) -> ReplayResult<Value> {
    let record = level.characters.get(index).ok_or("no record")?;
    let first = level
        .characters
        .iter()
        .position(|other| other.voice == record.voice)
        .ok_or("no voice")?;
    if first < index {
        return Ok(json!(["same", format!("mens.{first}.voice")]));
    }
    let voice = voice(record.voice).ok_or("unknown voice")?;
    Ok(voice_object(voice.dying))
}

/// A voice object as sampled: only its `dying` list, of sounds with a
/// `play` method.
fn voice_object(dying: f64) -> Value {
    let mut lines = Vec::new();
    let mut left = dying;
    while left > 0.0 {
        lines.push(json!({"play": ["function"]}));
        left -= 1.0;
    }
    json!({ "dying": lines })
}

/// Every character with the properties the loader and its callees wrote.
fn characters(state: &State, world: &World, level: &Level) -> ReplayResult<Value> {
    let mut list = Vec::new();
    for (index, (player, record)) in world.mens.iter().zip(&level.characters).enumerate() {
        let function = json!(["function"]);
        let models = &player.models;
        let mut pairs = vec![
            ("x", hex(player.position_horizontal)),
            ("y", hex(player.position_vertical)),
            ("startx", hex(record.startx)),
            ("starty", hex(record.starty)),
            ("idd", hex(player.idd)),
            ("respawns", hex(player.respawns)),
            ("kills", hex(record.kills)),
            ("deaths", hex(record.deaths)),
            ("info", script(record.info, &json!(["undefined"]))),
            ("@skin_animating", json!(record.skin_animating)),
            ("@skin_animation_time", hex(record.skin_animation_time)),
            ("no_psi", json!(player.no_psi)),
            ("sword_life", hex(player.sword_life)),
            ("@fire_pending", json!(player.fire_pending)),
            ("exp_potential", hex(record.exp_potential)),
            ("side", hex(player.side)),
            ("hea", hex(player.hea)),
            ("hmax", hex(player.hmax)),
            ("@part_models", function.clone()),
            ("@set_part_models", function.clone()),
            ("nickname", json!(record.nickname)),
            ("palette", json!(record.palette)),
            ("voice", voice_value(level, index)?),
            ("real_hea", hex(player.real_hea)),
            ("last_shoot_chance", json!(player.last_shoot_chance)),
            ("list_only", json!(player.list_only)),
            ("@sync_owner", hex(record.sync_owner)),
            ("boost", hex(player.boost)),
            ("defih", hex(player.defih)),
            ("@voice_quiet_until", hex(player.voice_quiet_until)),
            ("antigravity", hex(player.antigravity)),
            ("antigravity_radius", hex(player.antigravity_radius)),
            ("can_be_hit", json!(player.can_be_hit)),
            ("can_drop_guns", json!(player.can_drop_guns)),
            ("is_ghost", json!(player.is_ghost)),
            ("jump_scale", hex(player.jump_scale)),
            ("scale", hex(player.scale_number(&[]))),
            ("sword_spam_strength", hex(player.sword_spam_strength)),
            ("@set_blending", function.clone()),
            ("mp_controlled", json!(player.mp_controlled)),
            ("mp_packets", hex(record.mp_packets)),
            ("mp_aliveping", hex(record.mp_aliveping)),
            ("mp_x", hex(player.mp_x)),
            ("mp_y", hex(player.mp_y)),
            ("mp_tox", hex(player.mp_tox)),
            ("mp_toy", hex(player.mp_toy)),
            (
                "mp_must_shoot_once",
                script(player.mp_must_shoot_once, &json!(["undefined"])),
            ),
            ("last_contact", hex(player.last_contact)),
            ("enemy_vis_tim", hex(player.enemy_vis_tim)),
            (
                "@assigned_body",
                match &player.lastshot {
                    Hit::Name(name) => json!(name),
                    Hit::Number(number) => hex(*number),
                },
            ),
            ("lastshotby", hex(player.lastshotby)),
            ("whenlastshot", hex(player.whenlastshot)),
            (
                "lastshotbygun",
                match player.lastshotbygun {
                    LastShotByGun::Number(number) => hex(number),
                    LastShotByGun::Text(text) => json!(text),
                },
            ),
            ("botaction", hex(player.botaction)),
            ("io", json!(player.io)),
            ("deadtim", hex(player.deadtim)),
            ("login", json!(record.login_name)),
            ("auth_id", hex(record.auth_id)),
            ("step_sound_phase", hex(player.step_sound_phase)),
            ("pressure", hex(player.pressure)),
            ("wep_pause", hex(player.wep_pause)),
            ("voice_channel", json!({})),
            ("idle_phase", hex(player.idle_phase)),
            ("moving_speed", hex(player.moving_speed)),
            ("stand", json!(player.stand)),
            ("sit", hex(player.sit)),
            ("tox", hex(player.tox)),
            ("toy", hex(player.toy)),
            ("armored", hex(player.armored)),
            ("melee_ani", hex(player.melee_ani)),
            ("melee_tim", hex(player.melee_tim)),
            ("tarx", hex(player.tarx)),
            ("tary", hex(player.tary)),
            ("regentim", hex(player.regentim)),
            ("hunt", hex(player.hunt)),
            ("mobility", hex(player.mobility)),
            ("team", hex(player.team)),
            ("rand", hex(player.rand)),
            ("rand2", hex(player.rand2)),
            ("rand3", hex(player.rand3)),
            ("randtim", hex(player.randtim)),
            ("act_fire", json!(player.act_fire)),
            ("act_movex", hex(player.act_movex)),
            ("act_movey", hex(player.act_movey)),
            ("key_fall", json!(player.key_fall)),
            ("@ltox", hex(record.ltox)),
            ("@ltoy", hex(record.ltoy)),
            ("ang", hex(player.ang)),
            (
                "incar",
                player
                    .incar_text
                    .as_ref()
                    .map_or_else(|| hex(player.incar), |text| json!(text)),
            ),
            ("@holding_vehicle", hex(player.holding_vehicle)),
            ("stability", hex(player.stability)),
            ("curwea", hex(player.curwea)),
            ("waiting", hex(player.waiting)),
            ("inwater", json!(player.inwater)),
            ("dead", json!(player.dead)),
            ("blood_red", hex(player.blood_red)),
            ("blood_green", hex(player.blood_green)),
            ("blood_blue", hex(player.blood_blue)),
            ("ping", hex(player.ping)),
            ("hp_head", hex(player.hp_head)),
            ("hp_body", hex(player.hp_body)),
            ("hp_legs", hex(player.hp_legs)),
            ("hp_arms", hex(player.hp_arms)),
            ("brk_head", json!(player.brk_head)),
            ("brk_body", json!(player.brk_body)),
            ("brk_legs", json!(player.brk_legs)),
            ("brk_arms", json!(player.brk_arms)),
            ("dying", json!(player.dying)),
            ("notspawned", json!(player.notspawned)),
            ("notseen", json!(player.notseen)),
            ("b_toe", hex(pb2_game::atom::id_number(player.b_toe))),
            ("b_leg1", hex(pb2_game::atom::id_number(player.b_leg1))),
            ("b_leg2", hex(pb2_game::atom::id_number(player.b_leg2))),
            ("b_arm1", hex(pb2_game::atom::id_number(player.b_arm1))),
            ("b_arm2", hex(pb2_game::atom::id_number(player.b_arm2))),
            ("b_body", hex(pb2_game::atom::id_number(player.b_body))),
            ("b_brk1", hex(pb2_game::atom::id_number(player.b_brk1))),
            ("b_brk2", hex(pb2_game::atom::id_number(player.b_brk2))),
            (
                "b_head_start",
                hex(pb2_game::atom::id_number(player.b_head_start)),
            ),
            (
                "b_head_end",
                hex(pb2_game::atom::id_number(player.b_head_end)),
            ),
            ("ch_leg1_max", hex(player.ch_leg1_max)),
            ("ch_leg2_max", hex(player.ch_leg2_max)),
            ("ch_leg1_min", hex(record.ch_leg1_min)),
            ("ch_leg2_min", hex(record.ch_leg2_min)),
            ("ch_leg1_damp", hex(player.ch_leg1_damp)),
            ("ch_leg2_damp", hex(player.ch_leg2_damp)),
            ("ch_arm1_max", hex(record.ch_arm1_max)),
            ("ch_arm2_max", hex(record.ch_arm2_max)),
            ("ch_arm1_min", hex(record.ch_arm1_min)),
            ("ch_arm2_min", hex(record.ch_arm2_min)),
            ("ch_body", hex(player.ch_body)),
            ("ch_spine", hex(player.ch_spine)),
            ("ch_shoulder", hex(record.ch_shoulder)),
            ("ch_head", hex(record.ch_head)),
            ("ch_body_ang1", hex(player.ch_body_ang1)),
            ("ch_body_ang2", hex(player.ch_body_ang2)),
            ("ch_body_ang3", hex(record.ch_body_ang3)),
            ("ch_body_ang4", hex(record.ch_body_ang4)),
            ("ch_body_ang4b", hex(record.ch_body_ang4b)),
            ("ch_body_ang5", hex(record.ch_body_ang5)),
            ("mdl_leg1_upper", character_json(&models.leg1_upper)),
            ("mdl_leg1_middle", character_json(&models.leg1_middle)),
            ("mdl_leg1_lower", character_json(&models.leg1_lower)),
            ("mdl_leg2_upper", character_json(&models.leg2_upper)),
            ("mdl_leg2_middle", character_json(&models.leg2_middle)),
            ("mdl_leg2_lower", character_json(&models.leg2_lower)),
            ("mdl_arm1_upper", character_json(&models.arm1_upper)),
            ("mdl_arm1_lower", character_json(&models.arm1_lower)),
            ("mdl_arm2_upper", character_json(&models.arm2_upper)),
            ("mdl_arm2_lower", character_json(&models.arm2_lower)),
            ("mdl_toe", character_json(&models.toe)),
            ("mdl_body", character_json(&models.body)),
            ("mdl_head", character_json(&models.head)),
            ("redraw_character", function.clone()),
            ("@release_holds", function.clone()),
            ("@stop_voice", function.clone()),
            ("@report_health", function.clone()),
            ("effects", json!([])),
            ("ondeath", use_target(&player.ondeath)),
            ("char", character_json(&character_value(player))),
            ("charset_by_user", json!(record.charset_by_user)),
            ("isplayer", json!(player.isplayer)),
            (
                "nick_color",
                player
                    .nick_color
                    .map_or(json!(["undefined"]), |color| json!(color.text())),
            ),
        ];
        let is_favoring = state.mp_favor_the_shooter && state.mp_mode;
        if !is_favoring {
            pairs.push(("mp_offset_x", hex(player.mp_offset_x)));
            pairs.push(("mp_offset_y", hex(player.mp_offset_y)));
        }
        if let Some(memory) = &record.spawn_memory {
            pairs.push(("@team#2", hex(memory.team)));
            pairs.push(("@side", hex(memory.side)));
            pairs.push(("@botaction#2", hex(memory.botaction)));
            pairs.push(("@char", character_json(&memory.char)));
        }
        list.push(build_object(pairs));
    }
    Ok(Value::Array(list))
}

/// The global `voices` as sampled: a voice a character holds is the path
/// of the first character that holds it.
fn voices_object(level: &Level) -> Value {
    let mut voices = Map::new();
    for found in VOICES {
        let holder = level
            .characters
            .iter()
            .position(|record| record.voice == found.name);
        let value = match holder {
            Some(index) => json!(["same", format!("mens.{index}.voice")]),
            None => voice_object(found.dying),
        };
        voices.insert(String::from(found.name), value);
    }
    Value::Object(voices)
}

/// The level start before `LoadMap` (`StartGame`), run on a page that
/// only made its declarations
/// ([`pb2_game::main_timeline::page::declare_page`]), gives every global
/// `LoadMap`'s first sample records the recorded bits. The inputs are
/// what the observer's page holds that neither decides: the multiplayer
/// switches, the `HQ` setting and the clock. [`UNASSIGNED_GLOBALS`] are
/// recorded `undefined` or `null`, which their fields cannot hold.
#[test]
fn replay_level_start() -> ReplayResult<()> {
    let mut count = 0_usize;
    let mut differences = BTreeMap::new();
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut stream = captures(&["--entry"])?;
    for capture in &mut stream {
        let capture = capture?;
        let name = text(field(&capture, "map")?)?.to_owned();
        let entry = field(&capture, "entry")?;
        let mut state = State::default();
        let mut world = World::default();
        let mut level = Level::default();
        state.draws.push_back(0.0);
        let fps_last = entry_number(entry, "fps_last")?;
        pb2_game::main_timeline::page::declare_page(
            &mut state,
            &mut world,
            &mut level,
            &mut || fps_last,
        )
        .ok_or("declare_page")?;
        state.mp_mode = truthy(field(entry, "mp_mode")?);
        state.mp_app = truthy(field(entry, "mp_app")?);
        state.hq = truthy(field(entry, "hq")?);
        let mut events = pb2_game::contact::Events::default();
        pb2_game::main_timeline::start_game::prepare_level(
            &mut state,
            &mut world,
            &mut level,
            &mut events,
            &mut || 0.0,
        )
        .map_err(|error| format!("{name}: {error:?}"))?;
        for (key, value) in &modeled(&state, &world, &level) {
            let Some(recorded) = entry.get(*key) else {
                continue;
            };
            if UNASSIGNED_GLOBALS.contains(key) {
                assert!(
                    *recorded == json!(["undefined"]) || recorded.is_null(),
                    "{name}: {key} is {recorded}"
                );
                continue;
            }
            let label = format!("{name}: {key}");
            let same = std::panic::catch_unwind(|| compare(&label, recorded, value));
            if !matches!(same, Ok(Ok(()))) {
                differences
                    .entry(*key)
                    .or_insert_with(|| format!("{name}: recorded {recorded}, start {value}"));
            }
        }
        count += 1;
    }
    stream.finish()?;
    std::panic::set_hook(hook);
    let listed: Vec<String> = differences
        .iter()
        .map(|(key, text)| format!("{key}: {text}"))
        .collect();
    assert!(listed.is_empty(), "{}", listed.join("\n"));
    eprintln!("replay_level_start: {count} maps");
    assert!(count > 0);
    Ok(())
}

/// Globals declared without a value or with `null` and not assigned
/// before `LoadMap`, whose fields hold a number or a list.
const UNASSIGNED_GLOBALS: [&str; 42] = [
    "@grenade_refill_calls",
    "@door_order",
    "@trigger_sprites",
    "a_rectangle_max_x",
    "a_rectangle_max_y",
    "a_rectangle_min_x",
    "a_rectangle_min_y",
    "cr_i4",
    "crjoint_cycle",
    "cx",
    "cy",
    "dm_slots_on_spawn",
    "dx",
    "flakes_total",
    "g_maxx",
    "g_maxy",
    "g_minx",
    "g_miny",
    "i2",
    "i3",
    "i5",
    "i7",
    "level_variables",
    "max_x",
    "max_y",
    "min_x",
    "min_y",
    "near_box_bsp",
    "near_box_bsp_bottom",
    "near_box_bsp_height",
    "near_box_bsp_left",
    "near_box_bsp_right",
    "near_box_bsp_top",
    "near_box_bsp_width",
    "on_user_connected_trigger",
    "retux",
    "retuy",
    "tmp2",
    "upd_weps_i2",
    "user_says_trigger",
    "v",
    "vtr_i2",
];

/// A gun clip's scale as the sample records it.
fn scale_json(scale: &pb2_game::level_variables::VariableValue) -> Value {
    match scale {
        pb2_game::level_variables::VariableValue::Number(found) => hex(*found),
        pb2_game::level_variables::VariableValue::Undefined => json!(["undefined"]),
        pb2_game::level_variables::VariableValue::Text(found) => json!(found),
        pb2_game::level_variables::VariableValue::Array(found) => json!(["array", found.0]),
        pb2_game::level_variables::VariableValue::Object(found) => json!(["object", found.0]),
        pb2_game::level_variables::VariableValue::Inherited(
            pb2_game::level_variables::Inherited::Method(name),
        ) => json!(["function", name]),
        pb2_game::level_variables::VariableValue::Inherited(
            pb2_game::level_variables::Inherited::Prototype,
        ) => json!(["prototype"]),
    }
}
