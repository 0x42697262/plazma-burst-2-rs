//! Replay the whole game loop `onEnterFrame`
//! ([`pb2_game::frame::on_enter_frame`]) against the Chrome snapshots that
//! `tools/oracle/player-capture.sh` takes with `PB2_SCOPE=whole` into
//! `target/frame-whole`: each sample records, at the frame's entry and
//! exit, every global the frame and every function it calls name, with the
//! properties they read of the objects they hold
//! (`tools/oracle/physics-scope.ts`). Every global this crate models is
//! loaded ([`whole_frame`]), the frame runs with the recorded clock
//! (`getTimer()` and `Date.now()` are one clock, which stands still while
//! the frame runs) and the tick's `Math.random` draws of the original, and
//! every recorded global and every draw is compared by bits after it.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

mod evidence;
mod names;
mod whole_frame;

use pb2_game::contact::{Event, Events};
use pb2_game::frame::FrameInput;
use pb2_game::local_time::{LocalTimeZone, ZoneChange};
use pb2_game::region::UseTarget;
use serde_json::Value;
use std::collections::BTreeMap;
use std::{path::Path, process::Command};
use whole_frame::{Game, ReplayResult, field, flag, number, object};

/// The samples of the whole frame, one JSON object per line of
/// `replay-values.ts on_enter_frame whole`.
fn samples() -> ReplayResult<Vec<Value>> {
    let output = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg("tools/oracle/replay-values.ts")
        .arg("on_enter_frame")
        .arg("whole")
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
        .map(|row| Ok(names::readable(serde_json::from_str(row)?)?))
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
///
/// `chat#37`: the tick after the chat's `kill` killed the local player in
/// the key handler (whose death shake moved `game` before the tick). Loaded
/// from this sample alone the tick places `game` 4 units off; run on the
/// page's own state from the scene's first tick
/// (`the_page_replays_the_key_scenes`, `crates/game/tests/page_replay.rs`)
/// the same tick matches: the loader misses a value the page carries.
const OPEN_GAPS: [(&str, &str, &str); 1] = [(
    "frame-whole-keys/30-full/chat#37",
    ".game.position_horizontal",
    "the loader misses a value the page carries after a death in the key handler",
)];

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

/// The inline caches of V8 a page keeps from tick to tick: the trigger
/// runner's keyed store sites into the atom arrays
/// ([`pb2_game::double_elements::ElementStoreSites`]) and into the level
/// variables ([`pb2_game::level_variables::StoreCaches`]). A capture's
/// samples are its page's ticks in order, every tick that calls the
/// runner, so each sample starts with what the samples before it in the
/// same capture left; the first starts with none.
#[derive(Debug, Default, Clone)]
struct PageCaches {
    element_store_sites: pb2_game::double_elements::ElementStoreSites,
    variable_store_caches: pb2_game::level_variables::StoreCaches,
}

impl PageCaches {
    /// Give `state` the caches.
    fn lend(&self, state: &mut pb2_game::contact::State) {
        state.element_store_sites = self.element_store_sites.clone();
        state.variable_store_caches = self.variable_store_caches.clone();
    }

    /// Keep the caches `state` left.
    fn keep(&mut self, state: &pb2_game::contact::State) {
        self.element_store_sites = state.element_store_sites.clone();
        self.variable_store_caches = state.variable_store_caches.clone();
    }
}

/// Replay one sample.
fn replay_sample(sample: &Value, caches: &mut PageCaches) -> ReplayResult<Outcome> {
    if !flag(field(sample, "complete")?)? {
        return Ok(Outcome::Skipped("incomplete"));
    }
    let input = object(field(field(sample, "input")?, "globals")?)?;
    let expected = object(field(field(sample, "output")?, "globals")?)?;
    let mut game = Game::default();
    whole_frame::load(&mut game, input)?;
    caches.lend(&mut game.state);
    whole_frame::hud::load_trail(&mut game.state, input)?;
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
    let mut clock = RecordedClock::from_sample(sample, clock_value)?;
    game.state.performance_reads = performance_reads(sample)?;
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
        &mut || clock.read(),
    );
    caches.keep(&game.state);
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
    whole_frame::screens::apply_screens(&events, &game.state, &mut actual, &wanted);
    whole_frame::hud::apply_trail(&game.state, &mut actual);
    whole_frame::sound::apply_sounds(&events, input, &mut actual, &wanted)?;
    whole_frame::mix::apply_loop_sounds(&events, input, &mut actual, &wanted)?;
    whole_frame::subjects::apply_subjects(&game.state, &mut actual);
    whole_frame::riders::apply_riders(&game.world, &mut actual);
    log_action_errors(&events, &mut actual, &wanted)?;
    let mut found = whole_frame::differences(&wanted, &actual, DIFFERENCES_SHOWN);
    found.extend(whole_frame::sound::stranded_difference(
        &game.state,
        expected,
    ));
    if left > 0 {
        found.push(format!("{left} draws left"));
    }
    if let Some(difference) = clock.difference() {
        found.push(difference);
    }
    if found.is_empty() {
        return Ok(Outcome::Passed);
    }
    Ok(Outcome::Failed(found.join("\n    ")))
}

/// Reads of `performance.now()` a sample without its list stands for:
/// more than any tick of the captures makes.
const STANDING_READS: usize = 4096;

/// The `performance.now()` values the frame reads: the recorded reads of
/// its tick in order where the sample lists them (a replay from page
/// load), else a clock that stands still, as virtual time does while a
/// tick runs, the sample's `clock` read again and again: the trigger
/// runner's profile adds only where the clock moved.
fn performance_reads(sample: &Value) -> ReplayResult<std::collections::VecDeque<f64>> {
    if let Some(Value::Array(list)) = sample.get("performance") {
        return list.iter().map(number).collect();
    }
    let standing = number(field(sample, "clock")?)?;
    Ok(std::iter::repeat_n(standing, STANDING_READS).collect())
}

/// The clock the frame reads, `Date.now()` and `getTimer()`. A sample of
/// a replay from page load (`tools/oracle/replay-load.ts`) lists the
/// recorded reads of its tick in order (`clocks`), as the player's clock
/// moved while the tick ran: each read takes the next. Any other sample
/// has one value, virtual time standing still while a tick runs.
#[derive(Debug)]
struct RecordedClock {
    /// The recorded reads, when the sample lists them.
    reads: Option<Vec<f64>>,
    /// The reads made so far.
    taken: usize,
    /// The sample's clock: every read without a list, and a read past it.
    value: f64,
}

impl RecordedClock {
    /// The clock of `sample`, whose one value is `value`.
    fn from_sample(sample: &Value, value: f64) -> ReplayResult<Self> {
        let reads = match sample.get("clocks") {
            Some(Value::Array(list)) => Some(list.iter().map(number).collect::<ReplayResult<_>>()?),
            _ => None,
        };
        Ok(Self {
            reads,
            taken: 0,
            value,
        })
    }

    /// One read of the clock.
    fn read(&mut self) -> f64 {
        let recorded = self
            .reads
            .as_ref()
            .and_then(|reads| reads.get(self.taken))
            .copied();
        self.taken = self.taken.saturating_add(1);
        recorded.unwrap_or(self.value)
    }

    /// How the reads differ from the recorded ones in number, if they do.
    fn difference(&self) -> Option<String> {
        let recorded = self.reads.as_ref()?.len();
        if recorded == self.taken {
            return None;
        }
        Some(format!(
            "clock reads: {} made, {recorded} recorded",
            self.taken
        ))
    }
}

/// Every complete sample passes bit for bit: 179 samples of
/// `target/frame-whole-probe` (floor), `target/frame-whole` (barrel,
/// death, floor, gun, walk), `target/frame-whole-door-snow` (door,
/// snow: a moving door and 300 flakes), `target/frame-whole-attach` (a
/// moving door and what is attached to it), `target/frame-whole-gravitator2`,
/// `target/frame-whole-jump-nan` (every tick of the `jump_nan` scene: a NaN
/// jump, after which physics throws into the frame's `catch` on every
/// tick) and `target/frame-whole-tracked`
/// (bot, fire), which replaces the bot and fire captures of
/// `target/frame-whole`: those were sampled before the sampler read the
/// projectiles' tracked `x`, `y`, `nx` and `ny` (replay-values.ts prints
/// each superseded capture), and the campaign levels c2a and c1a played
/// with no input, 24 ticks each, in `target/campaign-whole2`: 12 more.
/// The whole frame sampled while replaying a `.pb2ml` recording
/// (`tools/oracle/replay-recording.ts --samples`) into
/// `target/recorded-play/<name>` is read too: 8 samples of an oracle-made
/// walk on the corridor map in `target/recorded-play/self-walk-2`.
/// No sample is excluded; a skipped one is counted and printed with its
/// reason, and a sample at an open gap ([`OPEN_GAPS`]) must fail there.
///
/// `PB2_ONLY=<label end>` replays only the samples whose label ends so;
/// `PB2_EVENTS=1` prints each replayed sample's events.
#[test]
fn replay_on_enter_frame() -> ReplayResult<()> {
    let mut by_directory: BTreeMap<String, PageCaches> = BTreeMap::new();
    let mut passed = 0_usize;
    let mut skipped: BTreeMap<&str, usize> = BTreeMap::new();
    let mut failures = Vec::new();
    for sample in samples()? {
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        if std::env::var("PB2_ONLY").is_ok_and(|only| !label.ends_with(&only)) {
            continue;
        }
        let directory = field(&sample, "directory")?
            .as_str()
            .ok_or("directory")?
            .to_owned();
        let outcome = replay_sample(&sample, by_directory.entry(directory).or_default());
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
    assert!(passed > 0 || evidence::skipped(), "no onEnterFrame samples");
    Ok(())
}

/// The samples of the trigger runner, one JSON object per line of
/// `replay-values.ts exec_trigger`.
fn trigger_samples() -> ReplayResult<Vec<Value>> {
    let output = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg("tools/oracle/replay-values.ts")
        .arg(TRIGGER_RUNNER_KEY)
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
        .map(|row| Ok(names::readable(serde_json::from_str(row)?)?))
        .collect()
}

/// The sample key of the trigger runner `exec_trigger`
/// (tools/oracle/physics-scope.ts `sampleKey`).
const TRIGGER_RUNNER_KEY: &str = "exec_trigger";

/// The runner's parameters `a` and `unused_parameter` and its `var`
/// locals, by the name `replay-values.ts` gives them: the sampler reads
/// each name in the runner's scope, where such a local hides the global of
/// the same name that callees use (`b`, `str`, `mc`, `r`, `g`). They are
/// neither loaded nor compared, as [`whole_frame::FRAME_LOCALS`].
const RUNNER_LOCALS: [&str; 49] = [
    "a",
    "@unused_parameter",
    "model",
    "id",
    "@color_value",
    "red",
    "green",
    "blue",
    "@wants_sight",
    "@regions_see_each_other",
    "power",
    "accuracy",
    "c",
    "key",
    "@array_name",
    "@array_key",
    "mc",
    "palette",
    "@request_url",
    "@loader",
    "request",
    "@url_variables",
    "@alpha_numerator",
    "diff",
    "@inventory_text",
    "@weapon_list_text",
    "@color_text",
    "@color_number",
    "r",
    "g",
    "b",
    "str",
    "@parsed_number",
    "@sound_to_play",
    "@view_width",
    "@view_height",
    "@decor_index",
    "r1",
    "r2",
    "@color_transform",
    "@custom_image",
    "@region_matrix",
    "@gun_index_485",
    "@gun_485",
    "@box_index_487",
    "@box_index_488",
    "@box_index_491",
    "@box_index_hits",
    "@box_hit",
];

/// `currentLabel` of a sample as the main timeline's frame: the runner
/// only asks whether it is `gaming`.
fn main_timeline_frame(label: &Value) -> ReplayResult<f64> {
    match label.as_str() {
        Some("gaming") => Ok(pb2_game::main_timeline::FrameLabel::Gaming.frame()),
        _ => Err(format!("a sample on the label {label}").into()),
    }
}

/// The local time zone of a trigger sample, by the IANA name the page
/// reported (`time_zone`, UTC for a capture older than the field): UTC,
/// or `America/Havana`, the zone of the zones map (maps/test/README.md),
/// with its changes around the dates the map asks for as the IANA
/// database lists them (`northamerica`, Zone America/Havana and Rule
/// Cuba: local mean time -5:29:28 until 1890, Havana mean time -5:29:36
/// until 19 July 1925 at 12:00, then -5, with daylight time, -4, from 8
/// March 2020 at 0:00 to 1 November 2020 at 1:00). `None` for another
/// zone.
fn local_time_zone(sample: &Value) -> Option<LocalTimeZone> {
    let name = sample
        .get("time_zone")
        .and_then(Value::as_str)
        .unwrap_or(UTC_ZONE);
    match name {
        UTC_ZONE => Some(LocalTimeZone::default()),
        HAVANA_ZONE => Some(LocalTimeZone {
            first_offset: HAVANA_CHANGES.0,
            changes: HAVANA_CHANGES
                .1
                .iter()
                .map(|&(at, offset)| ZoneChange { at, offset })
                .collect(),
        }),
        _ => None,
    }
}

/// The IANA name of UTC.
const UTC_ZONE: &str = "UTC";

/// The IANA name of the zones map's zone.
const HAVANA_ZONE: &str = "America/Havana";

/// `America/Havana`'s first offset and its changes around the zones
/// map's dates, as [`local_time_zone`] lists them, in milliseconds.
const HAVANA_CHANGES: (f64, [(f64, f64); 4]) = (
    -19_768_000.0,
    [
        (-2_524_501_832_000.0, -19_776_000.0),
        (-1_402_813_824_000.0, -18_000_000.0),
        (1_583_643_600_000.0, -14_400_000.0),
        (1_604_206_800_000.0, -18_000_000.0),
    ],
);

/// Replay one sample of the trigger runner: load every global the runner
/// and its callees name, run [`pb2_game::trigger::exec_trigger`] on the
/// recorded trigger with the recorded draws, and compare its return,
/// every global and every draw by bits.
fn replay_trigger_sample(sample: &Value, caches: &mut PageCaches) -> ReplayResult<Outcome> {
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
    caches.lend(&mut game.state);
    if let Some(global_mc) = input.get("globalThis").and_then(|found| found.get("mc")) {
        whole_frame::subjects::load_mc(&mut game.state, &input, global_mc);
    }
    game.state.main_timeline_frame =
        main_timeline_frame(input.get("currentLabel").ok_or("missing currentLabel")?)?;
    whole_frame::screens::settle_frame_change(&mut game.state);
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
    let clock_value = number(field(sample, "clock")?)?;
    game.state.performance_reads = performance_reads(sample)?;
    let Some(zone) = local_time_zone(sample) else {
        return Ok(Outcome::Skipped("time zone"));
    };
    game.state.local_time_zone = zone;
    let returned = pb2_game::trigger::exec_trigger(
        &mut pb2_game::trigger::Game {
            state: &mut game.state,
            world: &mut game.world,
            level: &mut game.level,
            events: &mut events,
            clock: pb2_game::trigger::Clock(&|| clock_value),
        },
        &target,
    );
    caches.keep(&game.state);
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
    whole_frame::screens::apply_screens(&events, &game.state, &mut actual, &wanted);
    whole_frame::sound::apply_sounds(&events, &input, &mut actual, &wanted)?;
    whole_frame::mix::apply_loop_sounds(&events, &input, &mut actual, &wanted)?;
    whole_frame::display::apply_decor_masks(&events, &mut actual);
    whole_frame::subjects::apply_subjects(&game.state, &mut actual);
    whole_frame::subjects::apply_mc3(&game.state, &mut actual, &wanted);
    whole_frame::subjects::apply_former_gun(&mut game.state, &input, &wanted, &mut actual);
    log_action_errors(&events, &mut actual, &wanted)?;
    let mut found = whole_frame::differences(&wanted, &actual, DIFFERENCES_SHOWN);
    found.extend(whole_frame::sound::stranded_difference(
        &game.state,
        &expected,
    ));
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

/// The level logic error list `error_log`, which only the error screen
/// reads.
const ERROR_LOG: &str = "@error_log";

/// The longest the error list grows.
const ERROR_LOG_LIMIT: usize = 32;

/// The start of the line the game loop's `catch` puts at the front of
/// the error list for [`Event::FrameError`]: `frame_error_line`, then
/// `", Engine Error: "`.
const FRAME_ERROR_LINE: &str = "Level logic error: Some level objects or logic have caused error within game loop, Engine Error: ";

/// The runner's `catch` puts a line at the front of the error list:
/// `"Level logic error: Trigger "+uid+", Action #"+n+", Engine Error: "`
/// and the exception's text, which this crate does not model; the game
/// loop's `catch` puts [`FRAME_ERROR_LINE`] and the exception's text. For
/// each [`pb2_game::trigger::events::TriggerEvent::ActionError`] and
/// [`Event::FrameError`], in order, the expected line must start with that
/// text; it is taken from the expected list.
fn log_action_errors(events: &Events, actual: &mut Value, wanted: &Value) -> ReplayResult<()> {
    let errors: Vec<String> = events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::Trigger(pb2_game::trigger::events::TriggerEvent::ActionError(
                uid,
                number,
                _,
            )) => Some(format!(
                "Level logic error: Trigger {uid}, Action #{}, Engine Error: ",
                pb2_game::number_text::number_to_string(*number)
            )),
            Event::Trigger(pb2_game::trigger::events::TriggerEvent::CharacterNotFound(
                uid,
                number,
                index,
            )) => Some(format!(
                "Level logic error: Trigger {uid}, Action #{}: Character with ID \"{index}\" wasn't found., Engine Error: ",
                pb2_game::number_text::number_to_string(*number)
            )),
            Event::FrameError => Some(FRAME_ERROR_LINE.to_owned()),
            _ => None,
        })
        .collect();
    if errors.is_empty() {
        return Ok(());
    }
    let expected = wanted
        .get(ERROR_LOG)
        .and_then(Value::as_array)
        .ok_or("no recorded error list")?;
    let Some(list) = actual.get_mut(ERROR_LOG).and_then(Value::as_array_mut) else {
        return Err("no error list".into());
    };
    for (oldest, prefix) in errors.iter().enumerate() {
        let line = expected
            .get(errors.len() - 1 - oldest)
            .and_then(Value::as_str)
            .filter(|line| line.starts_with(prefix.as_str()))
            .ok_or_else(|| format!("no error line {prefix}…"))?;
        list.insert(0, Value::String(line.to_owned()));
    }
    list.truncate(ERROR_LOG_LIMIT);
    Ok(())
}

/// Every complete sample of the trigger runner `exec_trigger` passes bit
/// for bit: the captures of `target/campaign-trigger4`
/// (`PB2_SCOPE=trigger`, c41a and c40a played with no input for 60 ticks):
/// the cases 0, 25, 26, 28 and 32 with the draws of the copied character,
/// and 42 with the chat line `dialog_say` shows. No sample is excluded; a
/// skipped one is counted and printed with its reason, and a sample at an
/// open gap ([`OPEN_GAPS`]) must fail there.
///
/// `PB2_ONLY=<label end>` replays only the samples whose label ends so.
#[test]
fn replay_trigger_runner() -> ReplayResult<()> {
    let mut by_directory: BTreeMap<String, PageCaches> = BTreeMap::new();
    let mut passed = 0_usize;
    let mut skipped: BTreeMap<&str, usize> = BTreeMap::new();
    let mut failures = Vec::new();
    for sample in trigger_samples()? {
        let label = field(&sample, "label")?.as_str().ok_or("label")?.to_owned();
        if std::env::var("PB2_ONLY").is_ok_and(|only| !label.ends_with(&only)) {
            continue;
        }
        let directory = field(&sample, "directory")?
            .as_str()
            .ok_or("directory")?
            .to_owned();
        let outcome = replay_trigger_sample(&sample, by_directory.entry(directory).or_default());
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
    assert!(
        passed > 0 || evidence::skipped(),
        "no trigger runner samples"
    );
    Ok(())
}

/// The heap `replay-values.ts` gets for the input-script segments: one
/// segment of 100 whole-frame samples of a campaign level deserializes to
/// several GB, more than Node's default heap.
const SCRIPT_HEAP: &str = "--max-old-space-size=16384";

/// Most failed ticks listed per recording, one line each.
const FAILED_TICKS_SHOWN: usize = 30;

/// What became of the samples of one recording played as an input script.
#[derive(Debug, Default)]
struct ScriptTally {
    passed: usize,
    skipped: usize,
    /// Every failed tick with its differences, by tick.
    failed: BTreeMap<u64, String>,
}

/// The recording a sample of an input-script run belongs to: the
/// directory under the root, before `/samples/`.
fn script_of(label: &str) -> String {
    label
        .split("/samples/")
        .next()
        .unwrap_or(label)
        .rsplit('/')
        .next()
        .unwrap_or(label)
        .to_owned()
}

/// Replay one line of `replay-values.ts on_enter_frame input-script`: its label,
/// tick and outcome, errors as text so a worker thread can send them.
fn replay_script_line(row: &str) -> (String, u64, Result<Outcome, String>) {
    let parsed: Result<Value, String> = serde_json::from_str(row)
        .map_err(|error| error.to_string())
        .and_then(names::readable);
    let sample = match parsed {
        Ok(sample) => sample,
        Err(error) => return (String::from("?"), 0, Err(error)),
    };
    let label = sample
        .get("label")
        .and_then(Value::as_str)
        .unwrap_or("?")
        .to_owned();
    let tick = sample.get("tick").and_then(Value::as_u64).unwrap_or(0);
    let outcome =
        replay_sample(&sample, &mut PageCaches::default()).map_err(|error| error.to_string());
    (label, tick, outcome)
}

/// Every tick of the players' recordings played as input scripts in the
/// original (`tools/oracle/input-script-capture.sh`, whole-frame samples
/// of every tick under `target/input-script/<recording>/samples/`) replays
/// bit for bit, as [`replay_on_enter_frame`] replays its scenes. Prints per
/// recording the ticks that match and the first that does not.
///
/// Ignored by default: the captures are local and large (one sample of a
/// campaign level is about 4 MB of JSON). Run with `--ignored`;
/// `PB2_INPUT_SCRIPT_ROOT` reads another root, `PB2_ONLY=<label end>` one
/// sample.
#[test]
#[ignore = "reads the input-script captures under target/input-script; run with --ignored"]
fn replay_input_scripts() -> ReplayResult<()> {
    let mut child = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg(SCRIPT_HEAP)
        .arg("tools/oracle/replay-values.ts")
        .arg("on_enter_frame")
        .arg("input-script")
        .stdout(std::process::Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().ok_or("no output of replay-values.ts")?;
    let lines = std::sync::Mutex::new(std::io::BufRead::lines(std::io::BufReader::new(stdout)));
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let sender = sender.clone();
            let lines = &lines;
            scope.spawn(move || {
                loop {
                    let next = lines.lock().ok().and_then(|mut guard| guard.next());
                    let Some(Ok(row)) = next else { break };
                    if std::env::var("PB2_ONLY").is_ok_and(|only| {
                        !row.split("\"label\":\"")
                            .nth(1)
                            .and_then(|rest| rest.split('"').next())
                            .is_some_and(|label| label.ends_with(&only))
                    }) {
                        continue;
                    }
                    if sender.send(replay_script_line(&row)).is_err() {
                        break;
                    }
                }
            });
        }
    });
    drop(sender);
    assert!(child.wait()?.success(), "replay-values.ts failed");
    let mut tallies: BTreeMap<String, ScriptTally> = BTreeMap::new();
    for (label, tick, outcome) in receiver {
        let tally = tallies.entry(script_of(&label)).or_default();
        match outcome {
            Ok(Outcome::Passed) => tally.passed += 1,
            Ok(Outcome::Skipped(reason)) => {
                tally.skipped += 1;
                eprintln!("replay_input_scripts skipped {label}: {reason}");
            }
            Ok(Outcome::Failed(reason)) => {
                tally.failed.insert(tick, format!("{label}:\n    {reason}"));
            }
            Err(error) => {
                tally.failed.insert(tick, format!("{label}: {error}"));
            }
        }
    }
    for (script, tally) in &tallies {
        for (tick, reason) in tally.failed.iter().take(FAILED_TICKS_SHOWN) {
            let first_line = reason.lines().nth(1).unwrap_or(reason).trim();
            eprintln!("replay_input_scripts {script} tick {tick}: {first_line}");
        }
        let mut paths: BTreeMap<&str, (usize, u64)> = BTreeMap::new();
        for (tick, reason) in &tally.failed {
            let first_line = reason.lines().nth(1).unwrap_or(reason).trim();
            let path = first_line.split(':').next().unwrap_or(first_line);
            let entry = paths.entry(path).or_insert((0, *tick));
            entry.0 += 1;
        }
        for (path, (count, first)) in &paths {
            eprintln!(
                "replay_input_scripts {script} first difference {path}: {count} ticks from tick {first}"
            );
        }
        let first = tally
            .failed
            .first_key_value()
            .map_or(String::from("none"), |(tick, reason)| {
                format!("tick {tick}: {reason}")
            });
        eprintln!(
            "replay_input_scripts {script}: {} passed, {} failed, {} skipped; first failure {first}",
            tally.passed,
            tally.failed.len(),
            tally.skipped
        );
    }
    let failed: usize = tallies.values().map(|tally| tally.failed.len()).sum();
    let passed: usize = tallies.values().map(|tally| tally.passed).sum();
    assert_eq!(failed, 0, "input-script samples failed");
    assert!(passed > 0 || evidence::skipped(), "no input-script samples");
    Ok(())
}

/// The site prefix of the draws of the page's library: before the frame
/// the network's handlers draw there, a handler this crate does not
/// translate; the other draws before the frame are the search's.
const PAGE_LIBRARY_SITE: &str = "scripts/libs/";

/// The globals that the page's other tasks between the two frames write,
/// which [`replay_respawn_queue_answer`] does not run: the drawing of the
/// stage (the drawing starts, the global `xx` of the interpolation and the
/// heal hint's animation) and the network's handlers of the match's sync
/// message (`mp_ping1` and the local player's `mp_aliveping`, the
/// message's `Date.now()`) and of the ping (the connection's `ping`),
/// which are not translated.
const UNRUN_TASK_PATHS: [&str; 7] = [
    ".@render_frame_starts:",
    ".xx:",
    ".@heal_hint.",
    ".multiplayer.lobby_connection.ping:",
    ".mp_ping1:",
    ".mens[0].mp_aliveping:",
    ".mc2.mp_aliveping:",
];

/// The match capture whose respawn [`replay_respawn_queue_answer`] replays.
const RESPAWN_QUEUE_ROOT: &str = "target/mp-clock3";

/// The local player of a sample's globals is dead.
fn is_local_player_dead(globals: &serde_json::Map<String, Value>) -> ReplayResult<bool> {
    let myid = number(globals.get("mp_myid").ok_or("mp_myid")?)?;
    let index = usize::try_from(pb2_js_number::to_int32(myid))?;
    let mens = globals
        .get("mens")
        .and_then(Value::as_array)
        .ok_or("mens")?;
    flag(field(mens.get(index).ok_or("the local player")?, "dead")?)
}

/// The respawn of a match on a local private lobby server through the
/// server's respawn queue (the model `"v2"`): from the globals the frame
/// left at the last tick the local player is dead, the queue's answer
/// `"k"` arrives (`target/mp-clock3/frames.jsonl`), the timer of its
/// search runs in the stage's timer listener with the draws the trace
/// holds before the next tick's frame, and the globals are those of the
/// next tick's frame at its entry. The answer's and the timer's clock
/// reads take the next frame's clock: virtual time stands while a task
/// runs, and the answer came within the same tick, so its search's budget
/// (at least 100 ms) is not spent and only the run's own reads matter.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-clock3; run with --ignored"]
fn replay_respawn_queue_answer() -> ReplayResult<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new("node")
        .current_dir(&root)
        .env("PB2_WHOLE_ROOTS", RESPAWN_QUEUE_ROOT)
        .arg("tools/oracle/replay-values.ts")
        .arg("on_enter_frame")
        .arg("whole")
        .output()?;
    if evidence::is_missing(&output)? {
        return Ok(());
    }
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let samples: Vec<Value> = String::from_utf8(output.stdout)?
        .lines()
        .map(|row| Ok(names::readable(serde_json::from_str(row)?)?))
        .collect::<ReplayResult<_>>()?;
    let trace: Value = serde_json::from_str(&std::fs::read_to_string(
        root.join(RESPAWN_QUEUE_ROOT).join("entry.pb2trace"),
    )?)?;
    let frames = std::fs::read_to_string(root.join(RESPAWN_QUEUE_ROOT).join("frames.jsonl"))?;
    assert!(
        frames.contains("\\\\u0002k\\\\u0002k"),
        "no answer \"k\" of the respawn queue"
    );
    let mut replayed = 0;
    for pair in samples.windows(2) {
        let [before, after] = pair else {
            continue;
        };
        let left = object(field(field(before, "output")?, "globals")?)?;
        let entry = object(field(field(after, "input")?, "globals")?)?;
        let tick = field(after, "tick")?.as_u64().ok_or("tick")?;
        if field(before, "tick")?.as_u64() != Some(tick - 1)
            || !is_local_player_dead(left)?
            || is_local_player_dead(entry)?
        {
            continue;
        }
        let mut game = Game::default();
        whole_frame::load(&mut game, left)?;
        let tick_index = usize::try_from(tick)?;
        let traced_tick = field(&trace, "ticks")?
            .as_array()
            .and_then(|ticks| ticks.get(tick_index))
            .ok_or("no traced tick")?;
        let traced = field(field(traced_tick, "input")?, "draws")?
            .as_array()
            .ok_or("draws")?;
        let origins = field(field(traced_tick, "expected")?, "origins")?
            .as_array()
            .ok_or("origins")?;
        let own = field(after, "draws")?.as_array().ok_or("draws")?.len();
        let before_frame = traced
            .len()
            .checked_sub(own)
            .ok_or("fewer traced draws than the frame's")?;
        let mut draws = std::collections::VecDeque::new();
        for (draw, origin) in traced.iter().zip(origins).take(before_frame) {
            if origin
                .as_str()
                .is_some_and(|site| !site.starts_with(PAGE_LIBRARY_SITE))
            {
                draws.push_back(number(draw)?);
            }
        }
        let search_draws = draws.len();
        game.state.draws = draws;
        let clock = number(field(after, "clock")?)?;
        let load_count = game.level.load_count;
        pb2_game::respawn::queue::answer_respawn_queue(
            &mut game.state,
            &mut game.level,
            load_count,
            Some(pb2_game::respawn::RESPAWN_QUEUE_ACCEPTED),
            &mut || clock,
        );
        let mut events = Events::default();
        pb2_game::timeouts::run_timeouts(
            &mut game.state,
            &mut game.world,
            &mut game.level,
            &mut events,
            &mut || clock,
        )
        .ok_or("the timer listener stopped")?;
        let left_draws = game.state.draws.len();
        let mut wanted = entry.clone();
        wanted.retain(|key, _| !whole_frame::FRAME_LOCALS.contains(&key.as_str()));
        let wanted = Value::Object(wanted);
        let mut actual = Value::Object(whole_frame::dump(&mut game, left, entry, &events)?);
        whole_frame::display::apply_display(&events, left, &mut actual, &wanted);
        whole_frame::screens::apply_screens(&events, &game.state, &mut actual, &wanted);
        whole_frame::hud::apply_trail(&game.state, &mut actual);
        whole_frame::sound::apply_sounds(&events, left, &mut actual, &wanted)?;
        whole_frame::mix::apply_loop_sounds(&events, left, &mut actual, &wanted)?;
        whole_frame::subjects::apply_subjects(&game.state, &mut actual);
        whole_frame::riders::apply_riders(&game.world, &mut actual);
        let found: Vec<String> = whole_frame::differences(&wanted, &actual, DIFFERENCES_SHOWN)
            .into_iter()
            .filter(|difference| {
                !UNRUN_TASK_PATHS
                    .iter()
                    .any(|path| difference.starts_with(path))
            })
            .collect();
        eprintln!(
            "replay_respawn_queue_answer: tick {tick}, {search_draws} draws, {left_draws} left, {} differences",
            found.len()
        );
        for difference in &found {
            eprintln!("    {difference}");
        }
        assert!(found.is_empty() && left_draws == 0, "the respawn differs");
        replayed += 1;
    }
    assert!(
        replayed > 0 || evidence::skipped(),
        "no respawn through the queue"
    );
    Ok(())
}
