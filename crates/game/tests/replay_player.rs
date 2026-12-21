//! Replay the callees of `PlayerLogic` against the Chrome snapshots that
//! `tools/oracle/player-capture.sh` writes to `target/player-values/`.
//! Every recorded argument and global is loaded by name and compared by
//! bits after the call; a recorded global this file does not know fails
//! the replay.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

use pb2_game::atom::World;
use pb2_game::bone::turn_bone;
use pb2_game::contact::{Player, State};
use serde_json::{Map, Value, json};
use std::{error::Error, path::Path, process::Command};

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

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
    let rows = samples(17783)?;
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
    assert!(count > 0, "no turn_bone snapshots in target/player-values");
    println!("replay_turn_bone: {count} snapshots");
    Ok(())
}
