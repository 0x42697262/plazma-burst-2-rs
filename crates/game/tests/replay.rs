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
