//! Replay the whole game loop `onEnterFrame` (frame2.js:38276–42104,
//! [`pb2_game::frame::on_enter_frame`]) against the Chrome snapshots that
//! `tools/oracle/player-capture.sh` takes with `PB2_SCOPE=whole` into
//! `target/frame-whole`: each sample records, at the frame's entry and
//! exit, every global the frame and every function it calls name, with the
//! properties they read of the objects they hold
//! (`tools/oracle/physics-scope.ts`). Every global this crate models is
//! loaded ([`whole_frame`]), the frame runs with the recorded clock
//! (`getTimer()` and `Date.now()` are one clock, which stands still while
//! the frame runs) and the tick's `Math.random` draws of frame2.js, and
//! every recorded global and every draw is compared by bits after it.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

mod whole_frame;

use pb2_game::contact::Events;
use pb2_game::frame::FrameInput;
use serde_json::Value;
use std::collections::BTreeMap;
use std::{path::Path, process::Command};
use whole_frame::{Game, ReplayResult, field, flag, number, object};

/// The samples of the whole frame, one JSON object per line of
/// `replay-values.ts 38276 whole`.
fn samples() -> ReplayResult<Vec<Value>> {
    let output = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg("tools/oracle/replay-values.ts")
        .arg("38276")
        .arg("whole")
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

/// What became of one sample.
#[derive(Debug)]
enum Outcome {
    /// Every global and draw matched.
    Passed,
    /// Not replayed, for the reason given.
    Skipped(&'static str),
    /// A difference or an error.
    Failed(String),
}

/// Most differences listed for one failed sample.
const DIFFERENCES_SHOWN: usize = 400;

/// Replay one sample.
fn replay_sample(sample: &Value) -> ReplayResult<Outcome> {
    if !flag(field(sample, "complete")?)? {
        return Ok(Outcome::Skipped("incomplete"));
    }
    let input = object(field(field(sample, "input")?, "globals")?)?;
    let expected = object(field(field(sample, "output")?, "globals")?)?;
    let mut game = Game::default();
    whole_frame::load(&mut game, input)?;
    let draws = field(sample, "draws")?;
    if draws.is_null() {
        return Ok(Outcome::Skipped("no trace"));
    }
    game.state.draws = draws
        .as_array()
        .ok_or("draws")?
        .iter()
        .map(number)
        .collect::<ReplayResult<_>>()?;
    let clock_value = number(field(sample, "clock")?)?;
    let mut clock = || clock_value;
    let stage_mouse = (
        input.get("mouseX").map(number).transpose()?.unwrap_or(0.0),
        input.get("mouseY").map(number).transpose()?.unwrap_or(0.0),
    );
    let mut events = Events::default();
    let finished = pb2_game::frame::on_enter_frame(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        FrameInput { stage_mouse },
        &mut clock,
    );
    if finished.is_none() {
        let mut again = Game::default();
        whole_frame::load(&mut again, input)?;
        again.state.draws = draws
            .as_array()
            .ok_or("draws")?
            .iter()
            .map(number)
            .collect::<ReplayResult<_>>()?;
        let callee =
            whole_frame::locate::first_none(&mut again, FrameInput { stage_mouse }, clock_value);
        return Ok(Outcome::Failed(format!(
            "on_enter_frame returned None in {callee}"
        )));
    }
    if std::env::var("PB2_EVENTS").is_ok() {
        for event in &events.0 {
            let text = format!("{event:?}");
            eprintln!("EVENT {}", text.chars().take(600).collect::<String>());
        }
    }
    let left = game.state.draws.len();
    let mut wanted = expected.clone();
    wanted.retain(|key, _| !whole_frame::FRAME_LOCALS.contains(&key.as_str()));
    let wanted = Value::Object(wanted);
    let mut actual = Value::Object(whole_frame::dump(&mut game, input, expected, &events)?);
    whole_frame::display::apply_display(&events, input, &mut actual, &wanted);
    whole_frame::sound::apply_sounds(&events, input, &mut actual, &wanted, clock_value)?;
    whole_frame::subjects::apply_subjects(&game.state, &mut actual);
    let mut found = whole_frame::differences(&wanted, &actual, DIFFERENCES_SHOWN);
    if left > 0 {
        found.push(format!("{left} draws left"));
    }
    if found.is_empty() {
        return Ok(Outcome::Passed);
    }
    Ok(Outcome::Failed(found.join("\n    ")))
}

/// Every complete sample passes bit for bit: 120 samples of
/// `target/frame-whole-probe` (floor), `target/frame-whole` (barrel,
/// death, floor, gun, walk), `target/frame-whole-door-snow` (door,
/// snow: a moving door and 300 flakes) and `target/frame-whole-tracked`
/// (bot, fire), which replaces the bot and fire captures of
/// `target/frame-whole`: those were sampled before the sampler read the
/// projectiles' tracked `x`, `y`, `nx` and `ny` (replay-values.ts prints
/// each superseded capture). No sample is excluded; a skipped one is
/// counted and printed with its reason.
///
/// `PB2_ONLY=<label end>` replays only the samples whose label ends so;
/// `PB2_EVENTS=1` prints each replayed sample's events.
#[test]
fn replay_on_enter_frame() -> ReplayResult<()> {
    let mut passed = 0_usize;
    let mut skipped: BTreeMap<&str, usize> = BTreeMap::new();
    let mut failures = Vec::new();
    for sample in samples()? {
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        if std::env::var("PB2_ONLY").is_ok_and(|only| !label.ends_with(&only)) {
            continue;
        }
        match replay_sample(&sample) {
            Ok(Outcome::Passed) => passed += 1,
            Ok(Outcome::Skipped(reason)) => *skipped.entry(reason).or_default() += 1,
            Ok(Outcome::Failed(reason)) => failures.push(format!("{label}:\n    {reason}")),
            Err(error) => failures.push(format!("{label}: {error}")),
        }
    }
    for failure in &failures {
        eprintln!("replay_on_enter_frame failed {failure}");
    }
    eprintln!(
        "replay_on_enter_frame: {passed} passed, {} failed, skipped {skipped:?}",
        failures.len()
    );
    assert!(failures.is_empty(), "onEnterFrame samples failed");
    assert!(passed > 0, "no onEnterFrame samples");
    Ok(())
}
