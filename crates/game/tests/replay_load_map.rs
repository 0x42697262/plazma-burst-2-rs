//! Replay the map loader against the Chrome samples that
//! `tools/oracle/load-map-capture.sh` writes to `target/load-map/`, and
//! the committed ones in `tests/fixtures/load-map/`, read through
//! `tools/oracle/load-map-values.ts`. Each map's own file is loaded
//! from `maps/`, unpacked and read in Rust; the unpacked text and every
//! element must equal what the original reader made of the same map.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

use pb2_game::map_xml::unpack::{PACKED_PREFIX, unpack};
use pb2_game::map_xml::{XmlValue, read_xml};
use serde_json::Value;
use std::{error::Error, path::Path, path::PathBuf, process::Command};

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The committed captures (floor, pool and c24a, written by
/// `tools/oracle/load-map-fixture.ts`), then the local ones.
const ROOTS: [&str; 2] = ["crates/game/tests/fixtures/load-map", "target/load-map"];

/// One JSON line per capture.
fn captures(options: &[&str]) -> ReplayResult<Vec<Value>> {
    let output = Command::new("node")
        .current_dir(root())
        .arg("tools/oracle/load-map-values.ts")
        .args(options)
        .args(ROOTS)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    eprint!("{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout)?
        .lines()
        .map(|row| Ok(serde_json::from_str(row)?))
        .collect()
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

/// The original reader's elements of the text the loader parsed
/// (frame2.js:10612–10633) equal the Rust reader's, key by key in `for-in`
/// order; the unpacked text equals `root.$НМcрТр` after `LoadMap`.
#[test]
fn replay_map_xml() -> ReplayResult<()> {
    let mut count = 0_usize;
    for capture in captures(&["--xml"])? {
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
    eprintln!("replay_map_xml: {count} elements");
    Ok(())
}

use pb2_game::atom::{Barrel, Vehicle, World};
use pb2_game::contact::{Hit, State};
use pb2_game::last_shot_by_gun::LastShotByGun;
use pb2_game::map_load::level::{
    Attachment, AttachmentChild, ClipRef, Level, MapText, VehicleRecord,
};
use pb2_game::map_load::voices::{VOICES, voice};
use pb2_game::map_load::{Checkpoint, LoadError, LoadInput, load_map_to};
use pb2_game::region::UseTarget;
use pb2_game::script_value::ScriptValue;
use serde_json::{Map, json};
use std::collections::BTreeMap;

/// The checkpoints the replay compares, with the line the observer
/// samples at each.
const CHECKPOINTS: [(Checkpoint, u32); 2] = [
    (Checkpoint::SecondPass, 11659),
    (Checkpoint::AfterSecondPass, 12664),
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

fn holes(length: usize) -> Value {
    Value::Array(vec![json!(["hole"]); length])
}

/// Keys of display objects that only the screen reads; a character's
/// part clips (`leg1` to `head` and the list `$еТMТН`) among them.
const DISPLAY_KEYS: [&str; 27] = [
    "leg1",
    "leg2",
    "arm1",
    "arm2",
    "toe",
    "body",
    "head",
    "$еТMТН",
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
/// shows: `i` is its `var i` (frame2.js:12957). `upd_weps_i` and
/// `upd_weps_i2` are `update_weps`' loop variables, which only the weapon
/// bar's setup reads (frame18.js:364; see `pb2_game::weapon_bar`).
const DISPLAY_GLOBALS: [&str; 15] = [
    "upd_weps_i",
    "upd_weps_i2",
    "$1c10О",
    "m_shape",
    "game",
    "graphics_3d",
    "graphics_3d_front",
    "stage",
    "sky",
    "$MТcTH",
    "$e1eoО",
    "new_active",
    "i",
    "root",
    "$01clp1",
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
        ClipRef::Null => Value::Null,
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
/// to `g9`, then the halves `b1` and `b2` (spritesheets.js:1822, 1833).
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

fn vehicle_object(vehicle: &Vehicle, record: &VehicleRecord) -> Value {
    let mut pairs = vec![
        ("idd", hex(vehicle.idd)),
        ("current_frame", hex(record.frame)),
        ("typ", hex(vehicle.typ)),
        ("dead", json!(vehicle.dead)),
        ("master", hex(vehicle.master)),
        ("wep0", hex(record.weapons[0])),
        ("wep1", hex(record.weapons[1])),
        ("wep2", hex(record.weapons[2])),
        ("side", hex(vehicle.side)),
        ("ecosystem", json!(vehicle.ecosystem)),
        ("io", json!(vehicle.io)),
        ("nickname", json!(record.nickname)),
        ("voice_channel", Value::Null),
        ("$peрНo", json!(vehicle.shown)),
        ("x", hex(vehicle.position_horizontal)),
        ("y", hex(vehicle.position_vertical)),
        ("hea", hex(vehicle.hea)),
        ("hmax", hex(vehicle.hmax)),
        ("attached", hex(vehicle.attached)),
        ("resttim", hex(vehicle.resttim)),
    ];
    if record.holder_methods {
        let riders: Vec<f64> = vehicle
            .riders
            .iter()
            .map(|rider| f64::from(u32::try_from(*rider).unwrap_or(u32::MAX)))
            .collect();
        pairs.push(("$TIcоAe", hexes(&riders)));
        pairs.push(("$AeA1Оe", json!(["function"])));
        pairs.push(("$oАOТТI", json!(["function"])));
        pairs.push(("$НоH0lM", json!(["function"])));
    }
    build_object(pairs)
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
    put("lampstotal", hex(level.lampstotal));
    put("triggerstotal", hex(level.triggerstotal));
    put("timerstotal", hex(level.timerstotal));
    put("$о01lc", hex(level.backgrounds_total));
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
    put("$MММA0l", hexes(&level.door_order));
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
        "$НсОТе",
        Value::Array(vec![
            build_object(vec![("x", hex(0.0)), ("y", hex(0.0))]);
            level.water_clips
        ]),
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
                        ("$MМАНcН", hex(door.start_horizontal)),
                        ("$pIАlМ", hex(door.start_vertical)),
                        ("scale_x", hex(door.scale_x)),
                        ("scale_y", hex(door.scale_y)),
                        ("w", hex(moved.width)),
                        ("h", hex(moved.height)),
                        ("tox", hex(moved.tox)),
                        ("toy", hex(moved.toy)),
                        ("moving", json!(moved.moving)),
                        ("$1НOМAM", json!(door.start_moving)),
                        ("tarx", hex(door.tarx)),
                        ("tary", hex(door.tary)),
                        ("$IlHlH", hex(door.start_tarx)),
                        ("$еТрcО", hex(door.start_tary)),
                        ("use_target", hex(door.use_target)),
                        ("use_on", hex(door.use_on)),
                        ("maxspeed", hex(door.maxspeed)),
                        ("$0еТНl1", hex(door.start_maxspeed)),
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
                                ("$plс1Ac", hex(switch.switch_state)),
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
                .map(|trigger| {
                    build_object(vec![
                        ("enabledd", json!(trigger.enabledd)),
                        ("$1lTcТе", json!(trigger.execute)),
                        ("s_enabledd", json!(trigger.s_enabledd)),
                        ("maxcalls", hex(trigger.maxcalls)),
                        ("$оpMМ0", hex(trigger.start_maxcalls)),
                        ("actions_total", hex(trigger.actions_total)),
                        (
                            "actions_target_a",
                            Value::Array(
                                trigger.actions_target_a.iter().map(encode_text).collect(),
                            ),
                        ),
                        (
                            "actions_target_b",
                            Value::Array(
                                trigger.actions_target_b.iter().map(encode_text).collect(),
                            ),
                        ),
                        ("$НT0еM", hexes(&trigger.actions_type)),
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
                        ("$оpMМ0", hex(record.start_maxcalls)),
                        (
                            "actions_target",
                            match &timer.actions_target {
                                UseTarget::Name(name) => json!(name),
                                UseTarget::Index(index) => hex(*index),
                            },
                        ),
                        ("$cTOHl", hex(timer.ddelay)),
                        ("$pAopоH", hex(record.start_delay)),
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
                .zip(&level.barrels)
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
                        ("$сIeоеО", hex(record.ch_top)),
                        ("ch_left", hex(barrel.ch_left)),
                        ("ch_right", hex(barrel.ch_right)),
                        ("$соoIMО", hex(record.ch_bottom)),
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
    put("$НсAОМ", build_object(Vec::new()));
    put("dm_slots_on_spawn", hexes(&level.dm_slots_on_spawn));
    put("dm_max_guns_on_spawn", hex(level.dm_max_guns_on_spawn));
    put("user_says_trigger", hex(level.user_says_trigger));
    put(
        "on_user_connected_trigger",
        hex(level.on_user_connected_trigger),
    );
    put(
        "multiplayer_repsawn_timer_speed",
        hex(level.multiplayer_repsawn_timer_speed),
    );
    put(
        "enable_level_logic_errors",
        json!(level.enable_level_logic_errors),
    );
    put("optimalupd", json!(level.optimalupd));
    put("cur_music_volume", hex(level.cur_music_volume));
    put("music_colddown", hex(level.music_colddown));
    put("show_frag_messages", json!(level.show_frag_messages));
    put("tnds", hex(level.tnds));
    put("mxnds1", hex(level.mxnds1));
    put("mxnds2", hex(level.mxnds2));
    put("mxnds3", hex(level.mxnds3));
    put("$pcОсlH", hex(level.load_count));
    put("$THАMТ", json!(level.trigger_flag));
    put("$oepМ1", hexes(&level.trigger_pair));
    put("$0рAОТ1", json!(level.frame_guard));
    put("$рp1cAс", holes(level.timed_entries.len()));
    put("$pТоAеА", holes(level.error_log.len()));
    put("$TАeр1", json!(level.parsed_flag));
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
    globals
}

/// Every gun with the properties `make_gun_by_class` and the `onmade`
/// script of its class wrote that the sampler records: those named in
/// frame2.js's loader and its callees.
fn guns(world: &World, level: &Level) -> Value {
    let function = json!(["function"]);
    Value::Array(
        world
            .guns
            .iter()
            .zip(&level.guns)
            .map(|(gun, record)| {
                build_object(vec![
                    ("finish_reload", function.clone()),
                    ("place_from_atoms", function.clone()),
                    ("onmade", function.clone()),
                    ("custom_life", hex(gun.custom_life)),
                    ("custom_speed", hex(gun.custom_speed)),
                    ("onshot", use_target(&gun.onshot)),
                    ("onreload", use_target(&gun.clip.onreload)),
                    ("speed_multiplier", hex(gun.speed_multiplier)),
                    ("recoil_multiplier", hex(gun.recoil_multiplier)),
                    ("knockback_multiplier", hex(gun.knockback_multiplier)),
                    ("projectile_scale", hex(gun.projectile_scale)),
                    ("model", json!(gun.model)),
                    ("x", hex(gun.position_horizontal)),
                    ("y", hex(gun.position_vertical)),
                    ("$eТAeр", hex(gun.clip.atom_horizontal)),
                    ("$IHAOp", hex(gun.clip.atom_vertical)),
                    ("startx", hex(record.startx)),
                    ("starty", hex(record.starty)),
                    ("upg", hex(gun.clip.upg)),
                    ("command", hex(gun.command)),
                    ("wep", hex(gun.wep)),
                    ("stat_power", hex(gun.stat_power)),
                    ("stat_averange_min", hex(gun.clip.stat_averange_min)),
                    ("stat_class", hex(gun.stat_class)),
                    ("len1", hex(record.len1)),
                    ("len2", hex(record.len2)),
                    ("size1", hex(record.size1)),
                    ("size2", hex(record.size2)),
                    ("forcars", json!(gun.forcars)),
                    ("floatframe", hex(gun.floatframe)),
                    ("io", json!(gun.io)),
                    ("deadtim", hex(gun.clip.deadtim)),
                    ("av", hex(gun.av)),
                    ("idd", hex(gun.idd)),
                    ("b_p1", hex(gun.b_p1)),
                    ("b_p2", hex(gun.b_p2)),
                    ("ch_ch1", hex(gun.clip.ch_ch1)),
                    ("mouseChildren", json!(record.mouse_enabled)),
                    ("mouse_enabled", json!(record.mouse_enabled)),
                    ("current_frame", hex(gun.current_frame)),
                    ("alpha", hex(gun.clip.alpha)),
                    ("scale_y", hex(gun.clip.scale_y)),
                    ("rotation", hex(gun.rotation)),
                ])
            })
            .collect(),
    )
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
    level.timerstotal = entry_number(entry, "timerstotal")?;
    level.load_count = entry_number(entry, "$pcОсlH")?;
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
    let game = field(entry, "game")?;
    state.game_horizontal = number(field(game, "x")?)?;
    state.game_vertical = number(field(game, "y")?)?;
    let skin_model = field(entry, "skin_model")?
        .as_array()
        .ok_or("expected skin_model")?
        .iter()
        .map(|value| Ok(ScriptValue::Number(number(value)?)))
        .collect::<ReplayResult<Vec<_>>>()?;
    let input = LoadInput {
        map_text: map_file(name)?,
        nickname: text(field(entry, "$1еT1Н")?)?.to_owned(),
        psychoblood_mode: entry_number(entry, "psychoblood_mode")?,
        has_blood_overlays: true,
        background_check: truthy(field(entry, "$Аlоoe")?),
        nan_tracking: truthy(field(entry, "$p1TоА")?),
        skin_model,
        armor_a: entry_number(entry, "armorA")?,
        armor_b: entry_number(entry, "armorB")?,
        cur_loading: text(field(entry, "cur_loading")?)?.to_owned(),
        match_settings: text(field(entry, "$М1оAО")?)?.to_owned(),
    };
    Ok((state, world, level, input))
}

/// Load each captured map in Rust up to each checkpoint and compare every
/// global the original has written by then, and every global the
/// translation writes, with the sample at that line. A map whose loading
/// reaches untranslated code before the checkpoint is counted and left
/// out.
#[test]
fn replay_load_map() -> ReplayResult<()> {
    for (checkpoint, line) in CHECKPOINTS {
        let mut count = 0_usize;
        let mut untranslated = Vec::new();
        for capture in captures(&["--entry", &format!("--line={line}")])? {
            let name = text(field(&capture, "map")?)?;
            match replay_capture(&capture, checkpoint, line)? {
                Ok(()) => count += 1,
                Err(stop) => untranslated.push(format!("{name} ({stop})")),
            }
        }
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
    line: u32,
) -> ReplayResult<Result<(), String>> {
    let name = text(field(capture, "map")?)?;
    let entry = field(capture, "entry")?;
    let Some(sample) = field(capture, "samples")?
        .as_array()
        .and_then(|samples| samples.first())
    else {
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
    let written = object(field(sample, "globals")?)?;
    let model = modeled(&state, &world, &level);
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
    let root = written.get("root").or_else(|| entry.get("root"));
    if let Some(text_value) = root.and_then(|root| root.get("$НМcрТр")) {
        assert_eq!(text(text_value)?, level.map_text, "{name}: map text");
    }
    Ok(Ok(()))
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
        let models = record.models;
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
            ("$рAТTе", json!(record.skin_animating)),
            ("$оНeMТ", hex(record.skin_animation_time)),
            ("no_psi", json!(player.no_psi)),
            ("sword_life", hex(player.sword_life)),
            ("$pо1НО", json!(player.fire_pending)),
            ("exp_potential", hex(record.exp_potential)),
            ("side", hex(player.side)),
            ("hea", hex(player.hea)),
            ("hmax", hex(player.hmax)),
            ("$ООMМН", function.clone()),
            ("$pАрН1", function.clone()),
            ("nickname", json!(record.nickname)),
            ("palette", json!(record.palette)),
            ("voice", voice_value(level, index)?),
            ("real_hea", hex(player.real_hea)),
            ("last_shoot_chance", json!(player.last_shoot_chance)),
            ("list_only", json!(player.list_only)),
            ("$ОOсоH", hex(record.sync_owner)),
            ("boost", hex(player.boost)),
            ("defih", hex(player.defih)),
            ("$ТcОeН", hex(player.voice_quiet_until)),
            ("antigravity", hex(player.antigravity)),
            ("antigravity_radius", hex(player.antigravity_radius)),
            ("can_be_hit", json!(player.can_be_hit)),
            ("can_drop_guns", json!(player.can_drop_guns)),
            ("is_ghost", json!(player.is_ghost)),
            ("jump_scale", hex(player.jump_scale)),
            ("scale", hex(player.scale)),
            ("sword_spam_strength", hex(player.sword_spam_strength)),
            ("$Hpc1е", function.clone()),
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
                "$НHоАH",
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
            ("$ТoHрM", hex(record.ltox)),
            ("$eрoOlO", hex(record.ltoy)),
            ("ang", hex(player.ang)),
            ("incar", hex(player.incar)),
            ("$ОMррe", hex(player.holding_vehicle)),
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
            ("b_toe", hex(player.b_toe)),
            ("b_leg1", hex(player.b_leg1)),
            ("b_leg2", hex(player.b_leg2)),
            ("b_arm1", hex(player.b_arm1)),
            ("b_arm2", hex(player.b_arm2)),
            ("b_body", hex(player.b_body)),
            ("b_brk1", hex(player.b_brk1)),
            ("b_brk2", hex(player.b_brk2)),
            ("b_head_start", hex(player.b_head_start)),
            ("b_head_end", hex(player.b_head_end)),
            ("ch_leg1_max", hex(player.ch_leg1_max)),
            ("ch_leg2_max", hex(player.ch_leg2_max)),
            ("$рeOоо", hex(record.ch_leg1_min)),
            ("$AТеОо", hex(record.ch_leg2_min)),
            ("ch_leg1_damp", hex(player.ch_leg1_damp)),
            ("ch_leg2_damp", hex(player.ch_leg2_damp)),
            ("$сН0АА", hex(record.ch_arm1_max)),
            ("$Ooс01", hex(record.ch_arm2_max)),
            ("$1HоAA", hex(record.ch_arm1_min)),
            ("$leOе0", hex(record.ch_arm2_min)),
            ("ch_body", hex(player.ch_body)),
            ("ch_spine", hex(player.ch_spine)),
            ("$НА1eО", hex(record.ch_shoulder)),
            ("$Н10op", hex(record.ch_head)),
            ("ch_body_ang1", hex(player.ch_body_ang1)),
            ("ch_body_ang2", hex(player.ch_body_ang2)),
            ("$сMepо", hex(record.ch_body_ang3)),
            ("$MсoTO", hex(record.ch_body_ang4)),
            ("$1I0el", hex(record.ch_body_ang4b)),
            ("$ToрlI", hex(record.ch_body_ang5)),
            ("mdl_leg1_upper", hex(models.leg1_upper)),
            ("mdl_leg1_middle", hex(models.leg1_middle)),
            ("mdl_leg1_lower", hex(models.leg1_lower)),
            ("mdl_leg2_upper", hex(models.leg2_upper)),
            ("mdl_leg2_middle", hex(models.leg2_middle)),
            ("mdl_leg2_lower", hex(models.leg2_lower)),
            ("mdl_arm1_upper", hex(models.arm1_upper)),
            ("mdl_arm1_lower", hex(models.arm1_lower)),
            ("mdl_arm2_upper", hex(models.arm2_upper)),
            ("mdl_arm2_lower", hex(models.arm2_lower)),
            ("mdl_toe", hex(models.toe)),
            ("mdl_body", hex(models.body)),
            ("mdl_head", hex(models.head)),
            ("redraw_character", function.clone()),
            ("$ОНMIА", function.clone()),
            ("$Нc0eМ", function.clone()),
            ("$pHсоH", function.clone()),
            ("effects", json!([])),
            ("ondeath", use_target(&player.ondeath)),
            ("char", hex(player.char)),
            ("charset_by_user", json!(record.charset_by_user)),
            ("isplayer", json!(player.isplayer)),
            ("nick_color", json!(record.nick_color)),
        ];
        let is_favoring = state.mp_favor_the_shooter && state.mp_mode;
        if !is_favoring {
            pairs.push(("mp_offset_x", hex(player.mp_offset_x)));
            pairs.push(("mp_offset_y", hex(player.mp_offset_y)));
        }
        if let Some(memory) = record.spawn_memory {
            pairs.push(("$ОМlАAА", hex(memory.team)));
            pairs.push(("$AсоНТ0", hex(memory.side)));
            pairs.push(("$рHОМMM", hex(memory.botaction)));
            pairs.push(("$OОТpMо", hex(memory.char)));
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
