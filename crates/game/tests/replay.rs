//! Replay the paired Chrome fixtures through the translated functions.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

use std::{error::Error, path::Path, process::Command};

fn replay_unary(line: u32, function: fn(f64) -> f64) -> Result<(), Box<dyn Error>> {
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
    for row in rows.lines() {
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
