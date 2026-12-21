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
    eprint!("{}", String::from_utf8_lossy(&output.stderr));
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

/// Collision draws for its `flow_at` arguments from the tick's queue at
/// frame2.js:23829, 23831, 23956 and 23958, in call order, so every call of
/// a tick must be sampled. Its callees `hurt`, `hurt_my_player`,
/// `inc_badge` and `turn_bone` write state outside Collision's snapshot;
/// they are counted as owed.
#[test]
fn replay_collision() -> ReplayResult<()> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut count = 0_usize;
    let mut owed = BTreeMap::<String, usize>::new();
    for row in samples(23609)?.lines() {
        let sample: Value = serde_json::from_str(row)?;
        let label = field(&sample, "label")?
            .as_str()
            .ok_or("missing sample label")?;
        assert!(
            flag(field(&sample, "complete")?)?,
            "{label} belongs to a partly sampled run; its draws cannot be placed"
        );
        let key = (
            field(&sample, "directory")?
                .as_str()
                .ok_or("missing directory")?
                .to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("missing tick")?,
        );
        let draws = field(&sample, "draws")?;
        let recorded_draws = if draws.is_null() {
            VecDeque::new()
        } else {
            list(draws, number)?.into()
        };
        let queue = queues.entry(key).or_insert(recorded_draws);
        let geometry = field(&sample, "world")?;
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
            spatial: spatial_index(geometry)?,
            draws: std::mem::take(queue),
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
            ..Player::default()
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
        let result = collision(&mut state, &mut player, &mut contact, &mut events);
        *queue = std::mem::take(&mut state.draws);
        result.ok_or_else(|| format!("{label} missing world geometry or random draws"))?;
        for event in &events.0 {
            if is_replayed_boundary(event) {
                continue;
            }
            assert!(
                matches!(
                    event,
                    Event::Hurt(..)
                        | Event::HurtMyPlayer(..)
                        | Event::IncBadge(..)
                        | Event::TurnBone(..)
                ),
                "{label} lacks boundary evidence for {event:?}"
            );
            let name = format!("{event:?}");
            let kind = name.split('(').next().unwrap_or_default().to_owned();
            *owed.entry(kind).or_default() += 1;
        }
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
        count += 1;
    }
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    assert!(count > 0);
    eprintln!("replay_collision: {count} samples replayed, owed events {owed:?}");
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

use pb2_game::atom::{Atoms, Barrel, Projectile, Vehicle, World};
use pb2_game::contact::Event;
use pb2_game::phys_hit::{Obstacle, phys_hit};
use pb2_game::spatial::Door;
use pb2_game::trace::{check_cross_simple, trace_point_no_ragdolls};
use std::collections::{BTreeMap, VecDeque};

fn argument(values: &Value, index: usize) -> ReplayResult<&Value> {
    values
        .get(index)
        .ok_or_else(|| format!("missing argument {index}").into())
}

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
            ..Door::default()
        })
    })
}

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

fn optional_list(value: &Value) -> ReplayResult<Vec<Option<f64>>> {
    list(value, |element| {
        if element.is_null() {
            return Ok(None);
        }
        Ok(Some(number(element)?))
    })
}

fn flags(value: &Value) -> ReplayResult<Vec<bool>> {
    list(value, flag)
}

fn character(value: &Value) -> ReplayResult<Player> {
    Ok(Player {
        stability: number(field(value, "stability")?)?,
        isplayer: flag(field(value, "isplayer")?)?,
        b_leg1: number(field(value, "b_leg1")?)?,
        b_leg2: number(field(value, "b_leg2")?)?,
        hp_legs: number(field(value, "hp_legs")?)?,
        b_body: number(field(value, "b_body")?)?,
        b_toe: number(field(value, "b_toe")?)?,
        hp_body: number(field(value, "hp_body")?)?,
        b_head_end: number(field(value, "b_head_end")?)?,
        b_head_start: number(field(value, "b_head_start")?)?,
        hp_head: number(field(value, "hp_head")?)?,
        b_arm1: number(field(value, "b_arm1")?)?,
        b_arm2: number(field(value, "b_arm2")?)?,
        hp_arms: number(field(value, "hp_arms")?)?,
        lastshot: hit(field(value, "lastshot")?)?,
        lastshotbygun: number(field(value, "lastshotbygun")?)?,
        armored: number(field(value, "armored")?)?,
        hea: number(field(value, "hea")?)?,
        ..Player::default()
    })
}

fn projectile(value: &Value) -> ReplayResult<Option<Projectile>> {
    if value.is_null() {
        return Ok(None);
    }
    Ok(Some(Projectile {
        current_frame: number(field(value, "current_frame")?)?,
        life: number(field(value, "life")?)?,
        maxbulletlife: number(field(value, "maxbulletlife")?)?,
        ..Projectile::default()
    }))
}

fn world(values: &Value) -> ReplayResult<World> {
    Ok(World {
        atoms: Atoms {
            ax: list(field(values, "ax")?, number)?,
            ay: list(field(values, "ay")?, number)?,
            atox: list(field(values, "atox")?, number)?,
            atoy: list(field(values, "atoy")?, number)?,
            arad: list(field(values, "arad")?, number)?,
            around: flags(field(values, "around")?)?,
            amat: list(field(values, "amat")?, number)?,
            acollided: optional_list(field(values, "acollided")?)?,
            aof: list(field(values, "aof")?, number)?,
            lax: list(field(values, "lax")?, number)?,
            lay: list(field(values, "lay")?, number)?,
            ..Atoms::default()
        },
        mens: list(field(values, "mens")?, character)?,
        barrels: list(field(values, "barrels")?, |barrel| {
            Ok(Barrel {
                hea: number(field(barrel, "hea")?)?,
            })
        })?,
        vehicles: list(field(values, "vehicles")?, |vehicle| {
            Ok(Vehicle {
                hea: number(field(vehicle, "hea")?)?,
            })
        })?,
        puls: list(field(values, "puls")?, projectile)?,
        ..World::default()
    })
}

fn obstacle(label: &str, values: &Value) -> ReplayResult<Obstacle> {
    if !argument(values, 7)?.is_null() {
        return Err(format!("{label} has a held atom; its point is not recorded").into());
    }
    Ok(Obstacle {
        atom_index: number(argument(values, 0)?)?,
        left: number(argument(values, 1)?)?,
        top: number(argument(values, 2)?)?,
        width: number(argument(values, 3)?)?,
        height: number(argument(values, 4)?)?,
        surface_horizontal: number(argument(values, 5)?)?,
        surface_vertical: number(argument(values, 6)?)?,
        anchor: None,
        previous_horizontal: number(argument(values, 8)?)?,
        previous_vertical: number(argument(values, 9)?)?,
        uses_sweep: flag(argument(values, 10)?)?,
        atom_left: number(argument(values, 11)?)?,
        atom_top: number(argument(values, 12)?)?,
        atom_right: number(argument(values, 13)?)?,
        atom_bottom: number(argument(values, 14)?)?,
        sweep_left: number(argument(values, 15)?)?,
        sweep_top: number(argument(values, 16)?)?,
        sweep_right: number(argument(values, 17)?)?,
        sweep_bottom: number(argument(values, 18)?)?,
    })
}

fn compare_flag(label: &str, name: &str, actual: bool, expected: &Value) -> ReplayResult<()> {
    assert_eq!(actual, flag(expected)?, "{label} {name}");
    Ok(())
}

fn compare_world(label: &str, actual: &World, values: &Value) -> ReplayResult<()> {
    let atoms = &actual.atoms;
    compare_list(label, "ax", &atoms.ax, field(values, "ax")?)?;
    compare_list(label, "ay", &atoms.ay, field(values, "ay")?)?;
    compare_list(label, "atox", &atoms.atox, field(values, "atox")?)?;
    compare_list(label, "atoy", &atoms.atoy, field(values, "atoy")?)?;
    compare_list(label, "arad", &atoms.arad, field(values, "arad")?)?;
    assert_eq!(
        atoms.around,
        flags(field(values, "around")?)?,
        "{label} around"
    );
    compare_list(label, "amat", &atoms.amat, field(values, "amat")?)?;
    let expected = optional_list(field(values, "acollided")?)?;
    assert_eq!(
        atoms
            .acollided
            .iter()
            .map(|slot| slot.map(f64::to_bits))
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(|slot| slot.map(f64::to_bits))
            .collect::<Vec<_>>(),
        "{label} acollided"
    );
    compare_list(label, "aof", &atoms.aof, field(values, "aof")?)?;
    compare_list(label, "lax", &atoms.lax, field(values, "lax")?)?;
    compare_list(label, "lay", &atoms.lay, field(values, "lay")?)?;
    let mens = field(values, "mens")?.as_array().ok_or("missing mens")?;
    assert_eq!(actual.mens.len(), mens.len(), "{label} mens length");
    for (index, (player, expected)) in actual.mens.iter().zip(mens).enumerate() {
        let name = |key: &str| format!("mens[{index}].{key}");
        let expected_player = character(expected)?;
        for (key, actual, wanted) in [
            ("stability", player.stability, expected_player.stability),
            ("b_leg1", player.b_leg1, expected_player.b_leg1),
            ("b_leg2", player.b_leg2, expected_player.b_leg2),
            ("hp_legs", player.hp_legs, expected_player.hp_legs),
            ("b_body", player.b_body, expected_player.b_body),
            ("b_toe", player.b_toe, expected_player.b_toe),
            ("hp_body", player.hp_body, expected_player.hp_body),
            ("b_head_end", player.b_head_end, expected_player.b_head_end),
            (
                "b_head_start",
                player.b_head_start,
                expected_player.b_head_start,
            ),
            ("hp_head", player.hp_head, expected_player.hp_head),
            ("b_arm1", player.b_arm1, expected_player.b_arm1),
            ("b_arm2", player.b_arm2, expected_player.b_arm2),
            ("hp_arms", player.hp_arms, expected_player.hp_arms),
            (
                "lastshotbygun",
                player.lastshotbygun,
                expected_player.lastshotbygun,
            ),
            ("armored", player.armored, expected_player.armored),
            ("hea", player.hea, expected_player.hea),
        ] {
            let actual = actual.to_bits();
            let wanted = wanted.to_bits();
            assert_eq!(
                actual,
                wanted,
                "{label} {} expected {wanted:016x}, actual {actual:016x}",
                name(key)
            );
        }
        assert_eq!(
            player.isplayer,
            expected_player.isplayer,
            "{label} {}",
            name("isplayer")
        );
        assert_eq!(
            player.lastshot,
            expected_player.lastshot,
            "{label} {}",
            name("lastshot")
        );
    }
    let barrels = list(field(values, "barrels")?, |barrel| {
        number(field(barrel, "hea")?)
    })?;
    let actual_barrels: Vec<f64> = actual.barrels.iter().map(|barrel| barrel.hea).collect();
    assert_eq!(
        actual_barrels
            .iter()
            .map(|hea| hea.to_bits())
            .collect::<Vec<_>>(),
        barrels.iter().map(|hea| hea.to_bits()).collect::<Vec<_>>(),
        "{label} barrels"
    );
    let vehicles = list(field(values, "vehicles")?, |vehicle| {
        number(field(vehicle, "hea")?)
    })?;
    let actual_vehicles: Vec<f64> = actual.vehicles.iter().map(|vehicle| vehicle.hea).collect();
    assert_eq!(
        actual_vehicles
            .iter()
            .map(|hea| hea.to_bits())
            .collect::<Vec<_>>(),
        vehicles.iter().map(|hea| hea.to_bits()).collect::<Vec<_>>(),
        "{label} vehicles"
    );
    assert_eq!(
        actual.puls,
        list(field(values, "puls")?, projectile)?,
        "{label} puls"
    );
    Ok(())
}

/// Events with recorded outcomes elsewhere, or none at all: sounds, visual
/// effects and `p_alert`, whose only write in these captures is `alert_i5`
/// (line 17934 samples, one player).
fn is_replayed_boundary(event: &Event) -> bool {
    matches!(
        event,
        Event::PlaySound(..) | Event::Effect(..) | Event::FlowAt(..) | Event::PAlert(..)
    )
}

/// A tick whose calls were only partly sampled cannot place a sample in the
/// tick's draw queue, so its samples are skipped unless the tick drew
/// nothing at the random sites of `phys_hit`.
#[test]
fn replay_phys_hit() -> ReplayResult<()> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut count = 0_usize;
    let mut skipped = 0_usize;
    for row in samples(24281)?.lines() {
        let sample: Value = serde_json::from_str(row)?;
        let label = field(&sample, "label")?.as_str().ok_or("missing label")?;
        let draws = field(&sample, "draws")?;
        let draws_nothing = draws.as_array().is_some_and(Vec::is_empty);
        if !flag(field(&sample, "complete")?)? && !draws_nothing {
            skipped += 1;
            continue;
        }
        let key = (
            field(&sample, "directory")?
                .as_str()
                .ok_or("missing directory")?
                .to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("missing tick")?,
        );
        let recorded_draws = if draws.is_null() {
            VecDeque::new()
        } else {
            list(draws, number)?.into()
        };
        let queue = queues.entry(key).or_insert(recorded_draws);
        let geometry = field(&sample, "world")?;
        let input = field(&sample, "input")?;
        let values = field(input, "globals")?;
        let mut state = State {
            retux: number(field(values, "retux")?)?,
            retuy: number(field(values, "retuy")?)?,
            pres_left: flag(field(values, "pres_left")?)?,
            pres_right: flag(field(values, "pres_right")?)?,
            pres_top: flag(field(values, "pres_top")?)?,
            pres_bottom: flag(field(values, "pres_bottom")?)?,
            pres_ok: flag(field(values, "pres_ok")?)?,
            xx: number(field(values, "xx")?)?,
            yy: number(field(values, "yy")?)?,
            thispulspeed: number(field(values, "thispulspeed")?)?,
            i3: number(field(values, "i3")?)?,
            owner_base_barrels: number(field(values, "owner_base_barrels")?)?,
            owner_base_vehicles: number(field(values, "owner_base_vehicles")?)?,
            owner_base_projectiles: number(field(values, "owner_base_projectiles")?)?,
            global_fall_sensitivity_mult: number(field(values, "global_fall_sensitivity_mult")?)?,
            mp_mode: flag(field(values, "mp_mode")?)?,
            mp_myid: number(field(values, "mp_myid")?)?,
            mp_spectator: flag(field(values, "mp_spectator")?)?,
            game_mode: number(field(values, "game_mode")?)?,
            global_fall_damage_mult: number(field(values, "global_fall_damage_mult")?)?,
            global_fall_damage_mult_limbs: number(field(values, "global_fall_damage_mult_limbs")?)?,
            body_hit: number(field(values, "body_hit")?)?,
            wall_hit: number(field(values, "wall_hit")?)?,
            effcolor: optional_number(field(values, "effcolor")?)?,
            gravity: number(field(values, "gravity")?)?,
            spatial: spatial_index(geometry)?,
            doors: doors(geometry)?,
            doorstotal: number(field(geometry, "doorstotal")?)?,
            draws: std::mem::take(queue),
            ..State::default()
        };
        let mut world = world(values)?;
        let arguments = obstacle(label, field(input, "args")?)?;
        let mut events = Events::default();
        let result = phys_hit(&mut state, &mut world, &arguments, &mut events);
        *queue = std::mem::take(&mut state.draws);
        result.ok_or_else(|| format!("{label} missing object, geometry or random draw"))?;
        assert!(
            events.0.iter().all(is_replayed_boundary),
            "{label} lacks boundary evidence for {:?}",
            events.0
        );
        assert_eq!(
            field(&sample, "returned")?,
            &json!(["undefined"]),
            "{label} return"
        );
        let output = field(&sample, "output")?;
        let values = field(output, "globals")?;
        compare_world(label, &world, values)?;
        compare_number(label, "retux", state.retux, field(values, "retux")?)?;
        compare_number(label, "retuy", state.retuy, field(values, "retuy")?)?;
        compare_flag(
            label,
            "pres_left",
            state.pres_left,
            field(values, "pres_left")?,
        )?;
        compare_flag(
            label,
            "pres_right",
            state.pres_right,
            field(values, "pres_right")?,
        )?;
        compare_flag(
            label,
            "pres_top",
            state.pres_top,
            field(values, "pres_top")?,
        )?;
        compare_flag(
            label,
            "pres_bottom",
            state.pres_bottom,
            field(values, "pres_bottom")?,
        )?;
        compare_flag(label, "pres_ok", state.pres_ok, field(values, "pres_ok")?)?;
        compare_number(label, "xx", state.xx, field(values, "xx")?)?;
        compare_number(label, "yy", state.yy, field(values, "yy")?)?;
        compare_number(
            label,
            "thispulspeed",
            state.thispulspeed,
            field(values, "thispulspeed")?,
        )?;
        compare_number(label, "i3", state.i3, field(values, "i3")?)?;
        compare_number(
            label,
            "owner_base_barrels",
            state.owner_base_barrels,
            field(values, "owner_base_barrels")?,
        )?;
        compare_number(
            label,
            "owner_base_vehicles",
            state.owner_base_vehicles,
            field(values, "owner_base_vehicles")?,
        )?;
        compare_number(
            label,
            "owner_base_projectiles",
            state.owner_base_projectiles,
            field(values, "owner_base_projectiles")?,
        )?;
        compare_number(
            label,
            "global_fall_sensitivity_mult",
            state.global_fall_sensitivity_mult,
            field(values, "global_fall_sensitivity_mult")?,
        )?;
        compare_flag(label, "mp_mode", state.mp_mode, field(values, "mp_mode")?)?;
        compare_number(label, "mp_myid", state.mp_myid, field(values, "mp_myid")?)?;
        compare_flag(
            label,
            "mp_spectator",
            state.mp_spectator,
            field(values, "mp_spectator")?,
        )?;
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
        assert_eq!(
            state.effcolor.map(f64::to_bits),
            optional_number(field(values, "effcolor")?)?.map(f64::to_bits),
            "{label} effcolor"
        );
        compare_number(label, "gravity", state.gravity, field(values, "gravity")?)?;
        let recorded = obstacle(label, field(output, "args")?)?;
        assert_eq!(
            format!("{arguments:?}"),
            format!("{recorded:?}"),
            "{label} arguments"
        );
        count += 1;
    }
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    assert!(count > 0);
    eprintln!("replay_phys_hit: {count} samples replayed, {skipped} skipped");
    Ok(())
}
