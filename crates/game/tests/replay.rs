//! Replay the paired Chrome fixtures through the translated functions.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

use std::{error::Error, path::Path, process::Command};

fn samples(line: u32) -> Result<String, Box<dyn Error>> {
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
    assert!(!rows.is_empty(), "No samples for line {line}");
    Ok(rows)
}

fn replay_unary(line: u32, function: fn(f64) -> f64) -> Result<(), Box<dyn Error>> {
    for row in samples(line)?.lines() {
        let mut fields = row.split_whitespace();
        let sample = fields.next().ok_or("missing sample")?;
        let argument = u64::from_str_radix(fields.next().ok_or("missing argument")?, 16)?;
        let expected = u64::from_str_radix(fields.next().ok_or("missing result")?, 16)?;
        let actual = function(f64::from_bits(argument)).to_bits();
        assert_eq!(
            expected, actual,
            "{sample} return expected {expected:016x}, actual {actual:016x}"
        );
    }
    Ok(())
}

#[test]
fn replay_math_abs() -> Result<(), Box<dyn Error>> {
    replay_unary(5443, pb2_game::physics::math_abs)
}

#[test]
fn replay_math_pow2() -> Result<(), Box<dyn Error>> {
    replay_unary(5450, pb2_game::physics::math_pow2)
}

use pb2_game::spatial::SpatialIndex;
use serde_json::Value;

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

fn number(value: &Value) -> ReplayResult<f64> {
    Ok(f64::from_bits(u64::from_str_radix(
        value.as_str().ok_or("expected binary64")?,
        16,
    )?))
}

fn list<Item>(
    value: &Value,
    read: impl Fn(&Value) -> ReplayResult<Item>,
) -> ReplayResult<Vec<Item>> {
    value
        .as_array()
        .ok_or("expected array")?
        .iter()
        .map(read)
        .collect()
}

fn indices(value: &Value) -> ReplayResult<Vec<usize>> {
    list(value, |element| {
        let original = number(element)?;
        let index = original.to_string().parse::<u32>()?;
        assert_eq!(original.to_bits(), f64::from(index).to_bits());
        Ok(usize::try_from(index)?)
    })
}

#[test]
fn replay_get_near_box_bsp_at() -> ReplayResult<()> {
    for row in samples(10348)?.lines() {
        let sample: Value = serde_json::from_str(row)?;
        let globals = sample.get("globals").ok_or("missing globals")?;
        let label = sample.get("label").ok_or("missing label")?;
        let grid = SpatialIndex {
            near_box_bsp_left: number(
                globals
                    .get("near_box_bsp_left")
                    .ok_or("missing near_box_bsp_left")?,
            )?,
            near_box_bsp_top: number(
                globals
                    .get("near_box_bsp_top")
                    .ok_or("missing near_box_bsp_top")?,
            )?,
            near_box_bsp_stepsize: number(
                globals
                    .get("near_box_bsp_stepsize")
                    .ok_or("missing near_box_bsp_stepsize")?,
            )?,
            near_box_bsp_width: number(
                globals
                    .get("near_box_bsp_width")
                    .ok_or("missing near_box_bsp_width")?,
            )?,
            near_box_bsp_height: number(
                globals
                    .get("near_box_bsp_height")
                    .ok_or("missing near_box_bsp_height")?,
            )?,
            near_box_bsp: list(
                globals.get("near_box_bsp").ok_or("missing near_box_bsp")?,
                |column| list(column, indices),
            )?,
            near_box_bsp_empty: indices(
                globals
                    .get("near_box_bsp_empty")
                    .ok_or("missing near_box_bsp_empty")?,
            )?,
            ..SpatialIndex::default()
        };
        let mut horizontal = number(sample.pointer("/args/0").ok_or("missing coordinate")?)?;
        let mut vertical = number(sample.pointer("/args/1").ok_or("missing coordinate")?)?;
        let actual = grid
            .get_near_box_bsp_at(&mut horizontal, &mut vertical)
            .ok_or("missing grid cell")?;
        for (index, value) in [horizontal, vertical].into_iter().enumerate() {
            assert_eq!(
                number(
                    sample
                        .pointer(&format!("/exit/{index}"))
                        .ok_or("missing exit")?
                )?
                .to_bits(),
                value.to_bits(),
                "{label} argument {index}"
            );
        }
        let expected = indices(sample.get("returned").ok_or("missing result")?)?;
        assert_eq!(expected, actual, "{label} return");
    }
    Ok(())
}

#[test]
fn trace_point_only_boxes_checks_inclusive_edges() {
    let grid = SpatialIndex {
        near_box_bsp_stepsize: 10.0,
        near_box_bsp_width: 1.0,
        near_box_bsp_height: 1.0,
        near_box_bsp: vec![vec![vec![0, 1]]],
        boxx: vec![0.0, 2.0],
        boxy: vec![0.0, 2.0],
        boxw: vec![1.0, 3.0],
        boxh: vec![1.0, 3.0],
        ..SpatialIndex::default()
    };
    let mut tracep = 0;
    assert_eq!(
        grid.trace_point_only_boxes(5.0, 5.0, &mut tracep),
        Some(false)
    );
    assert_eq!(tracep, 1);
    assert_eq!(
        grid.trace_point_only_boxes(5.1, 5.0, &mut tracep),
        Some(true)
    );
}

use pb2_game::contact::{Contact, Events, Hit, Player, State, collision};

fn field<'data>(object: &'data Value, key: &str) -> ReplayResult<&'data Value> {
    object
        .get(key)
        .ok_or_else(|| format!("missing {key}").into())
}

fn flag(value: &Value) -> ReplayResult<bool> {
    value.as_bool().ok_or_else(|| "expected boolean".into())
}

fn hit(value: &Value) -> ReplayResult<Hit> {
    let text = value.as_str().ok_or("missing hit")?;
    if text.len() == 16 && text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(Hit::Number(number(value)?));
    }
    Ok(Hit::Name(text.to_owned()))
}

fn optional_number(value: &Value) -> ReplayResult<Option<f64>> {
    if value == &serde_json::json!(["undefined"]) {
        return Ok(None);
    }
    Ok(Some(number(value)?))
}

fn compare_number(
    label: &str,
    field_name: &str,
    actual: f64,
    expected: &Value,
) -> ReplayResult<()> {
    let actual = actual.to_bits();
    let expected = number(expected)?.to_bits();
    assert_eq!(
        actual, expected,
        "{label} {field_name} expected {expected:016x}, actual {actual:016x}"
    );
    Ok(())
}

#[test]
fn replay_collision() -> ReplayResult<()> {
    for row in samples(23609)?.lines() {
        let sample: Value = serde_json::from_str(row)?;
        let label = field(&sample, "label")?
            .as_str()
            .ok_or("missing sample label")?;
        let input = field(&sample, "input")?;
        let output = field(&sample, "output")?;

        let values = field(input, "globals")?;
        let mut state = State {
            sitmax: number(field(values, "sitmax")?)?,
            hup: flag(field(values, "hup")?)?,
            ok: flag(field(values, "ok")?)?,
            mp_mode: flag(field(values, "mp_mode")?)?,
            gspeed2: number(field(values, "gspeed2")?)?,
            mp_myid: number(field(values, "mp_myid")?)?,
            gspeed: number(field(values, "gspeed")?)?,
            ok2: flag(field(values, "ok2")?)?,
            horizontal_contact: number(field(values, "horizontal_contact")?)?,
            vertical_contact: number(field(values, "vertical_contact")?)?,
            player_width: number(field(values, "player_width")?)?,
            fall_impact_stability: flag(field(values, "fall_impact_stability")?)?,
            fall_impact_height: number(field(values, "fall_impact_height")?)?,
            global_fall_sensitivity_mult: number(field(values, "global_fall_sensitivity_mult")?)?,
            mp_spectator: flag(field(values, "mp_spectator")?)?,
            effcolor: optional_number(field(values, "effcolor")?)?,
            game_mode: number(field(values, "game_mode")?)?,
            global_fall_damage_mult: number(field(values, "global_fall_damage_mult")?)?,
            global_fall_damage_mult_limbs: number(field(values, "global_fall_damage_mult_limbs")?)?,
            body_hit: number(field(values, "body_hit")?)?,
            wall_hit: number(field(values, "wall_hit")?)?,
            rx: number(field(values, "rx")?)?,
            retux: number(field(values, "retux")?)?,
            thispulspeed: number(field(values, "thispulspeed")?)?,
            gravity: number(field(values, "gravity")?)?,
            retuy: number(field(values, "retuy")?)?,
            ry: number(field(values, "ry")?)?,
            ..State::default()
        };
        let values = field(input, "player")?;
        let mut player = Player {
            inwater: flag(field(values, "inwater")?)?,
            position_horizontal: number(field(values, "position_horizontal")?)?,
            position_vertical: number(field(values, "position_vertical")?)?,
            scale: number(field(values, "scale")?)?,
            sit: number(field(values, "sit")?)?,
            tox: number(field(values, "tox")?)?,
            toy: number(field(values, "toy")?)?,
            mobility: number(field(values, "mobility")?)?,
            stability: number(field(values, "stability")?)?,
            isplayer: flag(field(values, "isplayer")?)?,
            hea: number(field(values, "hea")?)?,
            hp_body: number(field(values, "hp_body")?)?,
            hp_legs: number(field(values, "hp_legs")?)?,
            lastshot: hit(field(values, "lastshot")?)?,
            lastshotbygun: number(field(values, "lastshotbygun")?)?,
            act_movey: number(field(values, "act_movey")?)?,
            act_movex: number(field(values, "act_movex")?)?,
            jump_scale: number(field(values, "jump_scale")?)?,
            b_leg1: number(field(values, "b_leg1")?)?,
            b_leg2: number(field(values, "b_leg2")?)?,
            hp_head: number(field(values, "hp_head")?)?,
            stand: flag(field(values, "stand")?)?,
        };
        let values = field(input, "args")?;
        let mut contact = Contact {
            player_index: number(values.get(0).ok_or("missing argument 0")?)?,
            left: number(values.get(1).ok_or("missing argument 1")?)?,
            right: number(values.get(2).ok_or("missing argument 2")?)?,
            top: number(values.get(3).ok_or("missing argument 3")?)?,
            bottom: number(values.get(4).ok_or("missing argument 4")?)?,
            width: number(values.get(5).ok_or("missing argument 5")?)?,
            height: number(values.get(6).ok_or("missing argument 6")?)?,
            resolve_contact: flag(values.get(7).ok_or("missing argument 7")?)?,
            surface_horizontal: number(values.get(8).ok_or("missing argument 8")?)?,
            surface_vertical: number(values.get(9).ok_or("missing argument 9")?)?,
        };
        let mut events = Events::default();
        collision(&mut state, &mut player, &mut contact, &mut events)
            .ok_or_else(|| format!("{label} missing world geometry or random draws"))?;
        assert!(
            events.0.is_empty(),
            "{label} lacks boundary evidence for {:?}",
            events.0
        );
        let values = field(output, "globals")?;
        compare_number(label, "sitmax", state.sitmax, field(values, "sitmax")?)?;
        assert_eq!(state.hup, flag(field(values, "hup")?)?, "{label} hup");
        assert_eq!(state.ok, flag(field(values, "ok")?)?, "{label} ok");
        assert_eq!(
            state.mp_mode,
            flag(field(values, "mp_mode")?)?,
            "{label} mp_mode"
        );
        compare_number(label, "gspeed2", state.gspeed2, field(values, "gspeed2")?)?;
        compare_number(label, "mp_myid", state.mp_myid, field(values, "mp_myid")?)?;
        compare_number(label, "gspeed", state.gspeed, field(values, "gspeed")?)?;
        assert_eq!(state.ok2, flag(field(values, "ok2")?)?, "{label} ok2");
        compare_number(
            label,
            "horizontal_contact",
            state.horizontal_contact,
            field(values, "horizontal_contact")?,
        )?;
        compare_number(
            label,
            "vertical_contact",
            state.vertical_contact,
            field(values, "vertical_contact")?,
        )?;
        compare_number(
            label,
            "player_width",
            state.player_width,
            field(values, "player_width")?,
        )?;
        assert_eq!(
            state.fall_impact_stability,
            flag(field(values, "fall_impact_stability")?)?,
            "{label} fall_impact_stability"
        );
        compare_number(
            label,
            "fall_impact_height",
            state.fall_impact_height,
            field(values, "fall_impact_height")?,
        )?;
        compare_number(
            label,
            "global_fall_sensitivity_mult",
            state.global_fall_sensitivity_mult,
            field(values, "global_fall_sensitivity_mult")?,
        )?;
        assert_eq!(
            state.mp_spectator,
            flag(field(values, "mp_spectator")?)?,
            "{label} mp_spectator"
        );
        assert_eq!(
            state.effcolor,
            optional_number(field(values, "effcolor")?)?,
            "{label} effcolor"
        );
        compare_number(
            label,
            "game_mode",
            state.game_mode,
            field(values, "game_mode")?,
        )?;
        compare_number(
            label,
            "global_fall_damage_mult",
            state.global_fall_damage_mult,
            field(values, "global_fall_damage_mult")?,
        )?;
        compare_number(
            label,
            "global_fall_damage_mult_limbs",
            state.global_fall_damage_mult_limbs,
            field(values, "global_fall_damage_mult_limbs")?,
        )?;
        compare_number(
            label,
            "body_hit",
            state.body_hit,
            field(values, "body_hit")?,
        )?;
        compare_number(
            label,
            "wall_hit",
            state.wall_hit,
            field(values, "wall_hit")?,
        )?;
        compare_number(label, "rx", state.rx, field(values, "rx")?)?;
        compare_number(label, "retux", state.retux, field(values, "retux")?)?;
        compare_number(
            label,
            "thispulspeed",
            state.thispulspeed,
            field(values, "thispulspeed")?,
        )?;
        compare_number(label, "gravity", state.gravity, field(values, "gravity")?)?;
        compare_number(label, "retuy", state.retuy, field(values, "retuy")?)?;
        compare_number(label, "ry", state.ry, field(values, "ry")?)?;
        let values = field(output, "player")?;
        assert_eq!(
            player.inwater,
            flag(field(values, "inwater")?)?,
            "{label} inwater"
        );
        compare_number(
            label,
            "position_horizontal",
            player.position_horizontal,
            field(values, "position_horizontal")?,
        )?;
        compare_number(
            label,
            "position_vertical",
            player.position_vertical,
            field(values, "position_vertical")?,
        )?;
        compare_number(label, "scale", player.scale, field(values, "scale")?)?;
        compare_number(label, "sit", player.sit, field(values, "sit")?)?;
        compare_number(label, "tox", player.tox, field(values, "tox")?)?;
        compare_number(label, "toy", player.toy, field(values, "toy")?)?;
        compare_number(
            label,
            "mobility",
            player.mobility,
            field(values, "mobility")?,
        )?;
        compare_number(
            label,
            "stability",
            player.stability,
            field(values, "stability")?,
        )?;
        assert_eq!(
            player.isplayer,
            flag(field(values, "isplayer")?)?,
            "{label} isplayer"
        );
        compare_number(label, "hea", player.hea, field(values, "hea")?)?;
        compare_number(label, "hp_body", player.hp_body, field(values, "hp_body")?)?;
        compare_number(label, "hp_legs", player.hp_legs, field(values, "hp_legs")?)?;
        assert_eq!(
            player.lastshot,
            hit(field(values, "lastshot")?)?,
            "{label} lastshot"
        );
        compare_number(
            label,
            "lastshotbygun",
            player.lastshotbygun,
            field(values, "lastshotbygun")?,
        )?;
        compare_number(
            label,
            "act_movey",
            player.act_movey,
            field(values, "act_movey")?,
        )?;
        compare_number(
            label,
            "act_movex",
            player.act_movex,
            field(values, "act_movex")?,
        )?;
        compare_number(
            label,
            "jump_scale",
            player.jump_scale,
            field(values, "jump_scale")?,
        )?;
        compare_number(label, "b_leg1", player.b_leg1, field(values, "b_leg1")?)?;
        compare_number(label, "b_leg2", player.b_leg2, field(values, "b_leg2")?)?;
        compare_number(label, "hp_head", player.hp_head, field(values, "hp_head")?)?;
        assert_eq!(
            player.stand,
            flag(field(values, "stand")?)?,
            "{label} stand"
        );
        let values = field(output, "args")?;
        compare_number(
            label,
            "player_index",
            contact.player_index,
            values.get(0).ok_or("missing argument 0")?,
        )?;
        compare_number(
            label,
            "left",
            contact.left,
            values.get(1).ok_or("missing argument 1")?,
        )?;
        compare_number(
            label,
            "right",
            contact.right,
            values.get(2).ok_or("missing argument 2")?,
        )?;
        compare_number(
            label,
            "top",
            contact.top,
            values.get(3).ok_or("missing argument 3")?,
        )?;
        compare_number(
            label,
            "bottom",
            contact.bottom,
            values.get(4).ok_or("missing argument 4")?,
        )?;
        compare_number(
            label,
            "width",
            contact.width,
            values.get(5).ok_or("missing argument 5")?,
        )?;
        compare_number(
            label,
            "height",
            contact.height,
            values.get(6).ok_or("missing argument 6")?,
        )?;
        assert_eq!(
            contact.resolve_contact,
            flag(values.get(7).ok_or("missing argument 7")?)?,
            "{label} resolve_contact"
        );
        compare_number(
            label,
            "surface_horizontal",
            contact.surface_horizontal,
            values.get(8).ok_or("missing argument 8")?,
        )?;
        compare_number(
            label,
            "surface_vertical",
            contact.surface_vertical,
            values.get(9).ok_or("missing argument 9")?,
        )?;
    }
    Ok(())
}

#[test]
fn replay_dist2_d() -> ReplayResult<()> {
    for row in samples(6896)?.lines() {
        let mut fields = row.split_whitespace();
        let label = fields.next().ok_or("missing label")?;
        let mut argument = || -> ReplayResult<f64> {
            Ok(f64::from_bits(u64::from_str_radix(
                fields.next().ok_or("missing argument")?,
                16,
            )?))
        };
        let actual = pb2_game::physics::dist2_d(argument()?, argument()?, argument()?, argument()?)
            .to_bits();
        let expected = argument()?.to_bits();
        assert_eq!(
            actual, expected,
            "{label} return expected {expected:016x}, actual {actual:016x}"
        );
    }
    Ok(())
}

#[test]
fn replay_get_lite_phys() -> ReplayResult<()> {
    for row in samples(336)?.lines() {
        let mut fields = row.split_whitespace();
        let label = fields.next().ok_or("missing sample")?;
        let setting = fields.next().ok_or("missing setting")?.parse()?;
        let expected: bool = fields.next().ok_or("missing result")?.parse()?;
        assert_eq!(
            pb2_game::physics::get_lite_phys(setting),
            expected,
            "{label} return"
        );
    }
    Ok(())
}

use pb2_game::spatial::Door;
use pb2_game::trace::{check_cross_simple, trace_point_no_ragdolls};

fn compare_list(label: &str, name: &str, actual: &[f64], expected: &Value) -> ReplayResult<()> {
    let expected = list(expected, number)?;
    assert_eq!(actual.len(), expected.len(), "{label} {name} length");
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        compare_number(
            label,
            &format!("{name}[{index}]"),
            *actual,
            &json!(format!("{:016x}", expected.to_bits())),
        )?;
    }
    Ok(())
}

use serde_json::json;

#[test]
fn replay_check_cross_simple() -> ReplayResult<()> {
    for row in samples(19551)?.lines() {
        let sample: Value = serde_json::from_str(row)?;
        let label = field(&sample, "label")?.as_str().ok_or("missing label")?;
        let values = field(field(&sample, "input")?, "globals")?;
        let mut state = State {
            vertical_contact: number(field(values, "vertical_contact")?)?,
            retux: number(field(values, "retux")?)?,
            retuy: number(field(values, "retuy")?)?,
            ..State::default()
        };
        let arguments = list(field(field(&sample, "input")?, "args")?, number)?;
        let [
            first_horizontal,
            first_vertical,
            second_horizontal,
            second_vertical,
            third_horizontal,
            third_vertical,
            fourth_horizontal,
            fourth_vertical,
        ] = arguments[..]
        else {
            return Err(format!("{label} expected eight arguments").into());
        };
        let returned = check_cross_simple(
            &mut state,
            first_horizontal,
            first_vertical,
            second_horizontal,
            second_vertical,
            third_horizontal,
            third_vertical,
            fourth_horizontal,
            fourth_vertical,
        );
        assert_eq!(
            returned,
            flag(field(&sample, "returned")?)?,
            "{label} return"
        );
        let output = field(&sample, "output")?;
        let values = field(output, "globals")?;
        compare_number(
            label,
            "v",
            state.vertical_contact,
            field(values, "vertical_contact")?,
        )?;
        compare_number(label, "retux", state.retux, field(values, "retux")?)?;
        compare_number(label, "retuy", state.retuy, field(values, "retuy")?)?;
        compare_list(label, "args", &arguments, field(output, "args")?)?;
    }
    Ok(())
}

fn spatial_index(world: &Value) -> ReplayResult<SpatialIndex> {
    Ok(SpatialIndex {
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
            list(column, indices)
        })?,
        near_box_bsp_empty: indices(field(world, "near_box_bsp_empty")?)?,
    })
}

fn doors(world: &Value) -> ReplayResult<Vec<Door>> {
    list(field(world, "doors")?, |door| {
        Ok(Door {
            position_horizontal: number(field(door, "position_horizontal")?)?,
            position_vertical: number(field(door, "position_vertical")?)?,
            width: number(field(door, "w")?)?,
            height: number(field(door, "h")?)?,
        })
    })
}

#[test]
fn replay_trace_point_no_ragdolls() -> ReplayResult<()> {
    for row in samples(19660)?.lines() {
        let sample: Value = serde_json::from_str(row)?;
        let label = field(&sample, "label")?.as_str().ok_or("missing label")?;
        let input = field(&sample, "input")?;
        let values = field(input, "globals")?;
        let grid = field(&sample, "grid")?;
        let mut world = values.as_object().ok_or("missing globals")?.clone();
        world.extend(grid.as_object().ok_or("missing grid")?.clone());
        let world = Value::Object(world);
        let mut state = State {
            i3: number(field(values, "i3")?)?,
            doorstotal: number(field(values, "doorstotal")?)?,
            doors: doors(values)?,
            spatial: spatial_index(&world)?,
            ..State::default()
        };
        let arguments = list(field(input, "args")?, number)?;
        let [horizontal, vertical] = arguments[..] else {
            return Err(format!("{label} expected two arguments").into());
        };
        let returned = trace_point_no_ragdolls(&mut state, horizontal, vertical)
            .ok_or_else(|| format!("{label} missing geometry"))?;
        assert_eq!(
            returned,
            flag(field(&sample, "returned")?)?,
            "{label} return"
        );
        let output = field(&sample, "output")?;
        let values = field(output, "globals")?;
        compare_number(label, "i3", state.i3, field(values, "i3")?)?;
        compare_number(
            label,
            "doorstotal",
            state.doorstotal,
            field(values, "doorstotal")?,
        )?;
        assert_eq!(state.doors, doors(values)?, "{label} doors");
        compare_list(label, "boxx", &state.spatial.boxx, field(values, "boxx")?)?;
        compare_list(label, "boxy", &state.spatial.boxy, field(values, "boxy")?)?;
        compare_list(label, "boxw", &state.spatial.boxw, field(values, "boxw")?)?;
        compare_list(label, "boxh", &state.spatial.boxh, field(values, "boxh")?)?;
        compare_list(label, "args", &arguments, field(output, "args")?)?;
    }
    Ok(())
}
