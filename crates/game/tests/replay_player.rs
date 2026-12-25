//! Replay the callees of `PlayerLogic` against the Chrome snapshots that
//! `tools/oracle/player-capture.sh` writes to `target/player-values/`.
//! Every recorded argument and global is loaded by name and compared by
//! bits after the call; a recorded global this file does not know fails
//! the replay.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

mod evidence;

use pb2_game::atom::World;
use pb2_game::bone::turn_bone;
use pb2_game::contact::{Player, State};
use serde_json::{Map, Value, json};
use std::{error::Error, path::Path, process::Command};

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

fn samples(root: &str) -> ReplayResult<Vec<Value>> {
    let output = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg("tools/oracle/replay-values.ts")
        .arg(root)
        .output()?;
    if evidence::is_missing(&output)? {
        return Ok(Vec::new());
    }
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

fn number(value: &Value) -> ReplayResult<f64> {
    Ok(f64::from_bits(u64::from_str_radix(
        value
            .as_str()
            .ok_or_else(|| format!("expected binary64, got {value}"))?,
        16,
    )?))
}

fn numbers(value: &Value) -> ReplayResult<Vec<f64>> {
    value
        .as_array()
        .ok_or_else(|| format!("expected array, got {value}"))?
        .iter()
        .map(number)
        .collect()
}

fn hex(value: f64) -> Value {
    json!(format!("{:016x}", value.to_bits()))
}

fn hexes(values: &[f64]) -> Value {
    Value::Array(values.iter().copied().map(hex).collect())
}

fn argument(values: &Value, index: usize) -> ReplayResult<&Value> {
    field(values, "args")?
        .as_array()
        .and_then(|args| args.get(index))
        .ok_or_else(|| format!("missing argument {index}").into())
}

fn object(value: &Value) -> ReplayResult<&Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| format!("expected object, got {value}").into())
}

/// The owner argument as recorded: `idd`, `tox` and `toy` only.
fn owner(value: &Value) -> ReplayResult<Player> {
    for key in object(value)?.keys() {
        assert!(
            matches!(key.as_str(), "idd" | "tox" | "toy"),
            "unexpected owner field {key}"
        );
    }
    Ok(Player {
        idd: number(field(value, "idd")?)?,
        tox: number(field(value, "tox")?)?,
        toy: number(field(value, "toy")?)?,
        b_toe: Some(0.0),
        b_body: Some(0.0),
        b_arm1: Some(0.0),
        b_arm2: Some(0.0),
        b_leg1: Some(0.0),
        b_leg2: Some(0.0),
        b_head_start: Some(0.0),
        b_head_end: Some(0.0),
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    })
}

fn global<'data>(globals: &'data Map<String, Value>, key: &str) -> ReplayResult<&'data Value> {
    globals
        .get(key)
        .ok_or_else(|| format!("missing global {key}").into())
}

fn owner_json(character: &Player) -> Value {
    json!({"idd": hex(character.idd), "tox": hex(character.tox), "toy": hex(character.toy)})
}

/// Every argument, global and property `turn_bone` reads or writes,
/// compared by bits after the call; the reduced-physics setting comes from
/// the capture directory. The original reassigns its `power` parameter,
/// which the sloppy-mode `arguments` object mirrors at exit.
#[test]
fn replay_turn_bone() -> ReplayResult<()> {
    let rows = samples("turn_bone")?;
    let mut count = 0_usize;
    for row in &rows {
        let label = field(row, "label")?;
        let input = field(row, "input")?;
        let expected = field(row, "output")?;
        let globals = object(field(input, "globals")?)?;
        for key in globals.keys() {
            assert!(
                matches!(
                    key.as_str(),
                    "mp_myid"
                        | "gspeed2"
                        | "gspeed"
                        | "ax"
                        | "ay"
                        | "lax"
                        | "lay"
                        | "atox"
                        | "atoy"
                ),
                "{label}: unknown global {key}"
            );
        }
        let state = State {
            mp_myid: number(global(globals, "mp_myid")?)?,
            gspeed2: number(global(globals, "gspeed2")?)?,
            gspeed: number(global(globals, "gspeed")?)?,
            lite_phys: field(row, "lite")?.as_bool().ok_or("lite is not a flag")?,
            ..State::default()
        };
        let mut world = World::default();
        world.atoms.ax = numbers(global(globals, "ax")?)?;
        world.atoms.ay = numbers(global(globals, "ay")?)?;
        world.atoms.lax = numbers(global(globals, "lax")?)?;
        world.atoms.lay = numbers(global(globals, "lay")?)?;
        world.atoms.atox = numbers(global(globals, "atox")?)?;
        world.atoms.atoy = numbers(global(globals, "atoy")?)?;
        world.mens = vec![owner(argument(input, 3)?)?];
        let atom = number(argument(input, 0)?)?;
        let target = (number(argument(input, 1)?)?, number(argument(input, 2)?)?);
        let power = number(argument(input, 4)?)?;
        let share =
            turn_bone(&state, &mut world, atom, target, 0, power).ok_or("turn_bone failed")?;
        let actual = json!({
            "globals": {
                "mp_myid": hex(state.mp_myid),
                "gspeed2": hex(state.gspeed2),
                "gspeed": hex(state.gspeed),
                "ax": hexes(&world.atoms.ax),
                "ay": hexes(&world.atoms.ay),
                "lax": hexes(&world.atoms.lax),
                "lay": hexes(&world.atoms.lay),
                "atox": hexes(&world.atoms.atox),
                "atoy": hexes(&world.atoms.atoy),
            },
            "args": [
                hex(atom),
                hex(target.0),
                hex(target.1),
                owner_json(world.mens.first().ok_or("no owner")?),
                hex(share),
            ],
        });
        assert_eq!(&actual, expected, "{label}");
        assert_eq!(field(row, "returned")?, &json!(["undefined"]), "{label}");
        count += 1;
    }
    assert!(
        count > 0 || evidence::skipped(),
        "no turn_bone snapshots in target/player-values"
    );
    println!("replay_turn_bone: {count} snapshots");
    Ok(())
}

/// Stand-in for `undefined` in a number global: a NaN with a payload no
/// arithmetic produces, so an untouched global keeps its bits.
const UNDEFINED_NUMBER: u64 = 0x7ff8_dead_0000_0001;

fn number_or_undefined(value: &Value) -> ReplayResult<f64> {
    if value == &json!(["undefined"]) {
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

fn script_value(value: &Value) -> ReplayResult<pb2_game::script_value::ScriptValue> {
    use pb2_game::script_value::ScriptValue;
    if let Some(flag) = value.as_bool() {
        return Ok(ScriptValue::Boolean(flag));
    }
    if value == &json!(["undefined"]) {
        return Ok(ScriptValue::Undefined);
    }
    Ok(ScriptValue::Number(number(value)?))
}

/// Every global `trace_line` reads or writes, compared by bits after the
/// call, with its result. The scratch globals start `undefined` in some
/// snapshots and must stay so where the trace does not reach them.
#[test]
fn replay_trace_line() -> ReplayResult<()> {
    use pb2_game::atom::Vehicle;
    use pb2_game::line_trace::trace_line;
    let rows = samples("trace_line")?;
    let mut count = 0_usize;
    for row in &rows {
        let label = field(row, "label")?;
        let input = field(row, "input")?;
        let globals = object(field(input, "globals")?)?;
        let scratch = [
            "tracer_i4",
            "a_rectangle_min_x",
            "a_rectangle_min_y",
            "a_rectangle_max_x",
            "a_rectangle_max_y",
            "min_x",
            "max_x",
            "min_y",
            "max_y",
            "dx",
            "a",
            "b",
            "tmp2",
        ];
        for key in globals.keys() {
            assert!(
                scratch.contains(&key.as_str())
                    || matches!(
                        key.as_str(),
                        "boxestotal"
                            | "doorstotal"
                            | "boxx"
                            | "boxy"
                            | "boxw"
                            | "boxh"
                            | "doors"
                            | "atotal"
                            | "aio"
                            | "arad"
                            | "aof"
                            | "owner_base_vehicles"
                            | "owner_range"
                            | "vehicles"
                            | "ax"
                            | "ay"
                    ),
                "{label}: unknown global {key}"
            );
        }
        assert_eq!(global(globals, "doors")?, &json!([]), "{label}: doors");
        let mut state = State {
            boxestotal: number(global(globals, "boxestotal")?)?,
            doorstotal: number(global(globals, "doorstotal")?)?,
            atotal: number(global(globals, "atotal")?)?,
            owner_base_vehicles: number(global(globals, "owner_base_vehicles")?)?,
            owner_range: number(global(globals, "owner_range")?)?,
            ..State::default()
        };
        state.spatial.boxx = numbers(global(globals, "boxx")?)?;
        state.spatial.boxy = numbers(global(globals, "boxy")?)?;
        state.spatial.boxw = numbers(global(globals, "boxw")?)?;
        state.spatial.boxh = numbers(global(globals, "boxh")?)?;
        let mut scratch_values = Vec::new();
        for key in scratch {
            scratch_values.push(number_or_undefined(global(globals, key)?)?);
        }
        let [
            tracer_i4,
            rectangle_left,
            rectangle_top,
            rectangle_right,
            rectangle_bottom,
            min_x,
            max_x,
            min_y,
            max_y,
            dx,
            slope,
            intercept,
            tmp2,
        ] = <[f64; 13]>::try_from(scratch_values).map_err(|_| "scratch count")?;
        state.tracer_i4 = tracer_i4;
        state.a_rectangle_min_x = rectangle_left;
        state.a_rectangle_min_y = rectangle_top;
        state.a_rectangle_max_x = rectangle_right;
        state.a_rectangle_max_y = rectangle_bottom;
        state.min_x = min_x;
        state.max_x = max_x;
        state.min_y = min_y;
        state.max_y = max_y;
        state.dx = dx;
        state.slope = slope;
        state.intercept = intercept;
        state.tmp2 = tmp2;
        let mut world = World::default();
        world.atoms.ax = numbers(global(globals, "ax")?)?;
        world.atoms.ay = numbers(global(globals, "ay")?)?;
        world.atoms.arad = numbers(global(globals, "arad")?)?;
        world.atoms.aof = numbers(global(globals, "aof")?)?;
        world.atoms.aio = global(globals, "aio")?
            .as_array()
            .ok_or("aio is not a list")?
            .iter()
            .map(script_value)
            .collect::<ReplayResult<_>>()?;
        let vehicles = global(globals, "vehicles")?;
        world.vehicles = vehicles
            .as_array()
            .ok_or("vehicles is not a list")?
            .iter()
            .map(|vehicle| {
                Ok(Vehicle {
                    dead: field(vehicle, "dead")?.as_bool().ok_or("dead")?,
                    io: field(vehicle, "io")?.as_bool().ok_or("io")?,
                    ..Vehicle::default()
                })
            })
            .collect::<ReplayResult<_>>()?;
        let result = trace_line(
            &mut state,
            &world,
            number(argument(input, 0)?)?,
            number(argument(input, 1)?)?,
            number(argument(input, 2)?)?,
            number(argument(input, 3)?)?,
        )
        .ok_or("trace_line failed")?;
        let mut actual = globals.clone();
        for (key, value) in [
            ("tracer_i4", state.tracer_i4),
            ("a_rectangle_min_x", state.a_rectangle_min_x),
            ("a_rectangle_min_y", state.a_rectangle_min_y),
            ("a_rectangle_max_x", state.a_rectangle_max_x),
            ("a_rectangle_max_y", state.a_rectangle_max_y),
            ("min_x", state.min_x),
            ("max_x", state.max_x),
            ("min_y", state.min_y),
            ("max_y", state.max_y),
            ("dx", state.dx),
            ("a", state.slope),
            ("b", state.intercept),
            ("tmp2", state.tmp2),
        ] {
            actual.insert(key.to_owned(), hex_or_undefined(value));
        }
        let expected = object(field(field(row, "output")?, "globals")?)?;
        assert_eq!(&actual, expected, "{label}");
        assert_eq!(field(row, "returned")?, &json!(result), "{label}");
        count += 1;
    }
    assert!(
        count > 0 || evidence::skipped(),
        "no trace_line snapshots in target/player-values"
    );
    println!("replay_trace_line: {count} snapshots");
    Ok(())
}
