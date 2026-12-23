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
use pb2_game::region::UseTarget;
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

/// Samples that fail at a known gap of the translation, by label end:
/// each must still fail with a difference at the given path, and is
/// counted as skipped with its reason; one that passes or fails
/// elsewhere fails the test, so a fix or a new difference shows.
const OPEN_GAPS: [(&str, &str, &str); 4] = [
    (
        "campaign-whole2/20-full/c1a#1",
        ".minus_trans:",
        "the leg and arm poses $THIeА and $МOocM (frame2.js:20401–20521), which redraw_character does not call, write trans and minus_trans",
    ),
    (
        "campaign-whole2/20-full/c1a#2",
        ".minus_trans:",
        "the leg and arm poses $THIeА and $МOocM (frame2.js:20401–20521), which redraw_character does not call, write trans and minus_trans",
    ),
    (
        "campaign-trigger4/20-full/c40a#1",
        ".$pОеlО.item0",
        "case 42 shows its line through dialog_say (frame2.js:43718–43767), an event, not the chat lines and counters it writes",
    ),
    (
        "campaign-trigger4/20-full/c40a#3",
        ".$pОеlО.item2",
        "case 42 shows its line through dialog_say (frame2.js:43718–43767), an event, not the chat lines and counters it writes",
    ),
];

/// A sample's outcome against [`OPEN_GAPS`].
fn open_gap(label: &str, outcome: ReplayResult<Outcome>) -> ReplayResult<Outcome> {
    let Some((_, path, reason)) = OPEN_GAPS.iter().find(|(end, _, _)| label.ends_with(end)) else {
        return outcome;
    };
    match outcome? {
        Outcome::Failed(found) if found.contains(path) => Ok(Outcome::Skipped(reason)),
        Outcome::Failed(found) => Ok(Outcome::Failed(format!(
            "an open gap failed elsewhere than {path}:\n    {found}"
        ))),
        Outcome::Passed | Outcome::Skipped(_) => Ok(Outcome::Failed(format!(
            "an open gap at {path} no longer fails: remove it from OPEN_GAPS"
        ))),
    }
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
/// each superseded capture), and the campaign levels c2a and c1a played
/// with no input, 24 ticks each, in `target/campaign-whole2`: 12 more.
/// No sample is excluded; a skipped one is counted and printed with its
/// reason, and two samples of c1a fail at an open gap ([`OPEN_GAPS`]).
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
        let outcome = replay_sample(&sample);
        match open_gap(&label, outcome) {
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

/// The samples of the trigger runner, one JSON object per line of
/// `replay-values.ts actions.js:47`.
fn trigger_samples() -> ReplayResult<Vec<Value>> {
    let output = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg("tools/oracle/replay-values.ts")
        .arg(TRIGGER_RUNNER_KEY)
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

/// The sample key of the trigger runner `exec_trigger`
/// (tools/oracle/physics-scope.ts `sampleKey`).
const TRIGGER_RUNNER_KEY: &str = "actions.js:47";

/// The runner's parameters `a` and `$e1o1А` (actions.js:47) and its `var`
/// locals, by the name `replay-values.ts` gives them: the sampler reads
/// each name in the runner's scope, where such a local hides the global of
/// the same name that callees use (`b`, `str`, `mc`, `r`, `g`). They are
/// neither loaded nor compared, as [`whole_frame::FRAME_LOCALS`].
const RUNNER_LOCALS: [&str; 49] = [
    "a",
    "$e1o1А",
    "model",
    "id",
    "$HAАOН",
    "red",
    "green",
    "blue",
    "$MеОрc",
    "$MММ1е",
    "power",
    "accuracy",
    "c",
    "key",
    "$рpТlе",
    "$HMТTТ",
    "mc",
    "palette",
    "$сОHl1",
    "$AMIрA",
    "request",
    "$ТТсМ",
    "$HOoНМ",
    "diff",
    "$оАepp",
    "$1oОTМ",
    "$OcНAM",
    "$HОТOo",
    "r",
    "g",
    "b",
    "str",
    "$lMeОТ",
    "$НТI1Т",
    "$AОp1М",
    "$00оТе",
    "$р0ОIl",
    "r1",
    "r2",
    "$еMТTТ",
    "$рTIep",
    "$O1ОlН",
    "$cHHНT",
    "$еTAAс",
    "$АеTcc",
    "$р11еA",
    "$HоHpМ",
    "$THоH0",
    "$МHО0с",
];

/// `currentLabel` of a sample as the main timeline's frame: the runner
/// only asks whether it is `gaming` (actions.js:66).
fn main_timeline_frame(label: &Value) -> ReplayResult<f64> {
    match label.as_str() {
        Some("gaming") => Ok(pb2_game::main_timeline::FrameLabel::Gaming.frame()),
        _ => Err(format!("a sample on the label {label}").into()),
    }
}

/// Replay one sample of the trigger runner: load every global the runner
/// and its callees name, run [`pb2_game::trigger::exec_trigger`] on the
/// recorded trigger with the recorded draws, and compare its return,
/// every global and every draw by bits.
fn replay_trigger_sample(sample: &Value) -> ReplayResult<Outcome> {
    if !flag(field(sample, "complete")?)? {
        return Ok(Outcome::Skipped("incomplete"));
    }
    let mut input = object(field(field(sample, "input")?, "globals")?)?.clone();
    let mut expected = object(field(field(sample, "output")?, "globals")?)?.clone();
    for local in RUNNER_LOCALS {
        input.remove(local);
        expected.remove(local);
    }
    let draws = field(sample, "draws")?;
    if draws.is_null() {
        return Ok(Outcome::Skipped("no draws"));
    }
    let mut game = Game::default();
    whole_frame::load(&mut game, &input)?;
    game.state.main_timeline_frame =
        main_timeline_frame(input.get("currentLabel").ok_or("missing currentLabel")?)?;
    game.state.draws = draws
        .as_array()
        .ok_or("draws")?
        .iter()
        .map(number)
        .collect::<ReplayResult<_>>()?;
    let arguments = field(field(sample, "input")?, "args")?
        .as_array()
        .ok_or("args")?;
    let first = arguments.first().ok_or("no trigger argument")?;
    let target = match first {
        Value::String(text) if !whole_frame::is_number(first) => UseTarget::Name(text.clone()),
        _ => UseTarget::Index(number(first)?),
    };
    let mut events = Events::default();
    let returned = pb2_game::trigger::exec_trigger(
        &mut pb2_game::trigger::Game {
            state: &mut game.state,
            world: &mut game.world,
            level: &mut game.level,
            events: &mut events,
        },
        &target,
    );
    let Some(returned) = returned else {
        let stop = pb2_game::trigger::stop_of(&events);
        return Ok(Outcome::Failed(format!(
            "exec_trigger returned None, stopped at {stop:?}"
        )));
    };
    let left = game.state.draws.len();
    let mut wanted = expected.clone();
    wanted.retain(|key, _| !whole_frame::FRAME_LOCALS.contains(&key.as_str()));
    let wanted = Value::Object(wanted);
    let mut actual = Value::Object(whole_frame::dump(&mut game, &input, &expected, &events)?);
    whole_frame::display::apply_display(&events, &input, &mut actual, &wanted);
    let clock_value = number(field(sample, "clock")?)?;
    whole_frame::sound::apply_sounds(&events, &input, &mut actual, &wanted, clock_value)?;
    whole_frame::subjects::apply_subjects(&game.state, &mut actual);
    let mut found = whole_frame::differences(&wanted, &actual, DIFFERENCES_SHOWN);
    if field(sample, "returned")? != &Value::Bool(returned) {
        found.push(format!(
            "returned {returned}, expected {}",
            field(sample, "returned")?
        ));
    }
    if left > 0 {
        found.push(format!("{left} draws left"));
    }
    if found.is_empty() {
        return Ok(Outcome::Passed);
    }
    Ok(Outcome::Failed(found.join("\n    ")))
}

/// Every complete sample of the trigger runner `exec_trigger`
/// (actions.js:47–6504) passes bit for bit: the captures of
/// `target/campaign-trigger4` (`PB2_SCOPE=trigger`, c41a and c40a played
/// with no input for 60 ticks): the cases 0, 25, 26, 28 and 32 with the
/// draws of the copied character. No sample is excluded; a skipped one is
/// counted and printed with its reason, and two samples of c40a fail at an
/// open gap ([`OPEN_GAPS`]).
///
/// `PB2_ONLY=<label end>` replays only the samples whose label ends so.
#[test]
fn replay_trigger_runner() -> ReplayResult<()> {
    let mut passed = 0_usize;
    let mut skipped: BTreeMap<&str, usize> = BTreeMap::new();
    let mut failures = Vec::new();
    for sample in trigger_samples()? {
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        if std::env::var("PB2_ONLY").is_ok_and(|only| !label.ends_with(&only)) {
            continue;
        }
        let outcome = replay_trigger_sample(&sample);
        match open_gap(&label, outcome) {
            Ok(Outcome::Passed) => passed += 1,
            Ok(Outcome::Skipped(reason)) => *skipped.entry(reason).or_default() += 1,
            Ok(Outcome::Failed(reason)) => failures.push(format!("{label}:\n    {reason}")),
            Err(error) => failures.push(format!("{label}: {error}")),
        }
    }
    for failure in &failures {
        eprintln!("replay_trigger_runner failed {failure}");
    }
    eprintln!(
        "replay_trigger_runner: {passed} passed, {} failed, skipped {skipped:?}",
        failures.len()
    );
    assert!(failures.is_empty(), "trigger runner samples failed");
    assert!(passed > 0, "no trigger runner samples");
    Ok(())
}
