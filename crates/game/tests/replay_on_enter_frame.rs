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
mod sample_reader;
mod whole_frame;

use pb2_game::contact::{Event, Events};
use pb2_game::frame::FrameInput;
use pb2_game::local_time::{LocalTimeZone, ZoneChange};
use pb2_game::region::UseTarget;
use sample_reader::{SampleLines, Samples};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use whole_frame::{Game, ReplayResult, field, flag, number, object};

/// The samples of the whole frame, one JSON object per line of
/// `replay-values.ts on_enter_frame whole`, read while they are replayed.
fn samples() -> ReplayResult<Samples> {
    Ok(Samples::spawn(
        sample_reader::command(&["on_enter_frame", "whole"]),
        names::readable,
    )?)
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
    set_sample_requests(sample)?;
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
    if std::env::var("PB2_EVENTS").is_ok() && finished.is_none() {
        for event in &events.0 {
            let text = format!("{event:?}");
            eprintln!("EVENT {}", text.chars().take(600).collect::<String>());
        }
        eprintln!("EXCEPTION {:?}", game.state.exception);
    }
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
    let mut actual_globals = whole_frame::dump(&mut game, input, expected, &events)?;
    let text_differences = json_text_differences(&mut actual_globals, &mut wanted)?;
    let wanted = Value::Object(wanted);
    let mut actual = Value::Object(actual_globals);
    whole_frame::display::apply_display(&events, input, &mut actual, &wanted);
    whole_frame::screens::apply_screens(&events, &game.state, &mut actual, &wanted);
    whole_frame::hud::apply_trail(&game.state, &mut actual);
    whole_frame::sound::apply_sounds(&events, input, &mut actual, &wanted)?;
    whole_frame::mix::apply_loop_sounds(&events, input, &mut actual, &wanted)?;
    whole_frame::subjects::apply_subjects(&game.state, &mut actual);
    whole_frame::riders::apply_riders(&game.world, &mut actual);
    log_action_errors(&events, &mut actual, &wanted)?;
    let mut found = whole_frame::differences(&wanted, &actual, DIFFERENCES_SHOWN);
    found.extend(text_differences);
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
    let mut stream = samples()?;
    for sample in &mut stream {
        let sample = sample?;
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
    stream.finish()?;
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
/// `replay-values.ts exec_trigger`, read while they are replayed.
fn trigger_samples() -> ReplayResult<Samples> {
    Ok(Samples::spawn(
        sample_reader::command(&[TRIGGER_RUNNER_KEY]),
        names::readable,
    )?)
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
            clock: pb2_game::trigger::Clock(&|| clock_value, None),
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
    whole_frame::trigger_sprites::apply_keys_listed_at_exit(&input, &wanted, &mut actual);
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
    let mut stream = trigger_samples()?;
    for sample in &mut stream {
        let sample = sample?;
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
    stream.finish()?;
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

/// The threads that replay the input-script samples: each holds one
/// sample of a campaign level and its game while it replays it (tens of
/// MB), beside the reader, which holds one segment. Four keep up with the
/// reader.
const SCRIPT_WORKERS: usize = 4;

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
    let lines = std::sync::Mutex::new(SampleLines::spawn(sample_reader::command(&[
        "on_enter_frame",
        "input-script",
    ]))?);
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..SCRIPT_WORKERS {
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
    lines
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .finish()?;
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

/// The globals that the page's other tasks between two frames write,
/// which the replays of the time between two ticks do not run: the
/// drawing (its starts, the global `xx` of the interpolation and the heal
/// hint's animation), the end of a sound (its channel and transform) and
/// the key handlers of the scene's input.
const UNRUN_TASK_PATHS: [&str; 10] = [
    ".@render_frame_starts",
    ".xx:",
    ".trans:",
    ".minus_trans:",
    ".@heal_hint.",
    ".s_channel[",
    ".vol3d[",
    ".key_",
    ".@key_",
    ".@keys_down",
];

/// The cursor's lines as the page holds them, a JSON text compared parsed.
const CURSOR_LINES: &str = "cursor.lines";

/// Remove the recorded JSON-text globals (`timeouts.calls`,
/// `cursor.lines`) from `actual` and `wanted` and compare their parsed
/// JSON values, independent of key serialization order.
fn json_text_differences(
    actual: &mut serde_json::Map<String, Value>,
    wanted: &mut serde_json::Map<String, Value>,
) -> ReplayResult<Vec<String>> {
    let mut found = Vec::new();
    for key in [whole_frame::timers::TIMER_CALLS, CURSOR_LINES] {
        let (Some(actual_text), Some(wanted_text)) = (actual.remove(key), wanted.remove(key))
        else {
            continue;
        };
        let parsed = |text: &Value| -> ReplayResult<Value> {
            Ok(serde_json::from_str(text.as_str().ok_or("not a text")?)?)
        };
        for difference in whole_frame::differences(
            &parsed(&wanted_text)?,
            &parsed(&actual_text)?,
            DIFFERENCES_SHOWN,
        ) {
            found.push(format!("{key}{difference}"));
        }
    }
    Ok(found)
}

/// The globals the level badge's timer (a page timeout of the level
/// start) writes when it runs: the badge, its chat line (`str` and the
/// chat clip) and sound (`last_channel`). A capture made before the page
/// logged its timers (`timer` in `page-inputs.jsonl`) does not say when
/// it ran: there these are left out where the badge was given; a
/// capture that logs them runs it ([`run_page_timer`]).
const BADGE_TIMER_PATHS: [&str; 8] = [
    ".badge_",
    ".@chat_clip.",
    ".globalThis.@chat_clip.",
    ".root.@chat_clip.",
    ".@last_badge",
    ".last_badge",
    ".last_channel:",
    ".str:",
];

/// The badge the level badge's timer gives in a match.
const BADGE_GIVEN: &str = ".badge_reached[";

/// The network's fields the page keeps besides it: the loop's
/// `connection_due` and the observed `performance.now()`.
const PAGE_FIELDS: [&str; 2] = ["connection_due", "performance_now"];

/// The fields of a gun's clip the drawing places from its atoms between
/// two frames (`place_from_atoms`), under the names the samples reach the
/// guns by.
const DRAWN_GUN_FIELDS: [&str; 4] = [
    ".position_horizontal:",
    ".position_vertical:",
    ".rotation:",
    ".@atom_",
];

/// The prefixes the samples reach a gun's clip by: the list `guns`, the
/// vehicles' list and the last guns referenced, `mc` and `mc2`.
const DRAWN_GUN_OWNERS: [&str; 10] = [
    ".vehicles[",
    ".guns[",
    ".globalThis.guns[",
    ".root.guns[",
    ".mc.",
    ".globalThis.mc.",
    ".root.mc.",
    ".mc2.",
    ".globalThis.mc2.",
    ".root.mc2.",
];

/// The clips of a character's parts, whose place and turn the drawing
/// sets from the atoms between two frames (`redraw_character`), under
/// the names the samples reach them by.
const DRAWN_PARTS: [&str; 9] = [
    ".gui.",
    ".@animated_parts[",
    ".arm1.",
    ".arm2.",
    ".leg1.",
    ".leg2.",
    ".head.",
    ".body.",
    ".toe.",
];

/// The result of the last occlusion test of a clip, which the drawing
/// writes as it culls the clips off the view.
const OCCLUSION_RESULT: &str = ".last_occlusion_result:";

/// The fields of a character's voice channel that the end of its sound
/// (a page task between two frames) writes.
const VOICE_END_FIELDS: [&str; 2] = [
    ".voice_channel.isPlaying:",
    ".voice_channel.sound_transform._proxied_update_callback.",
];

/// A difference the drawing between two frames makes.
fn is_drawn(difference: &str) -> bool {
    if difference.contains(OCCLUSION_RESULT) {
        return true;
    }
    if VOICE_END_FIELDS
        .iter()
        .any(|field| difference.contains(field))
    {
        return true;
    }
    let is_part = DRAWN_PARTS.iter().any(|part| difference.contains(part))
        && DRAWN_GUN_FIELDS
            .iter()
            .any(|field| difference.contains(field));
    if is_part {
        return true;
    }
    let is_unrun = UNRUN_TASK_PATHS
        .iter()
        .any(|path| difference.starts_with(path));
    let is_gun = DRAWN_GUN_OWNERS
        .iter()
        .any(|owner| difference.starts_with(owner))
        && DRAWN_GUN_FIELDS
            .iter()
            .any(|field| difference.contains(field));
    is_unrun || is_gun
}

/// The match capture of one client on a local private lobby server whose
/// samples record the network ([`whole_frame::network`]).
const MATCH_NETWORK_ROOT: &str = "target/mp-net1";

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

/// A frame of `frames.jsonl`: its direction, its tick and the packet of a
/// socket.io message event (`42["m", packet]`), `None` for the
/// transport's own frames. A sent frame's tick is the tick count when it
/// was seen; a received one's is that of the next packet sent after it,
/// as the connection handles what arrived before it sends (a packet that
/// arrived after a tick's dispatch began is handled by the next).
struct SocketFrame {
    /// It was received.
    received: bool,
    /// The ticks recorded when it was seen.
    ticks: u64,
    /// The connection index for peer frames (`peer-frames.jsonl`), or
    /// `None` for lobby socket frames (`frames.jsonl`).
    connection: Option<usize>,
    /// The packet.
    packet: Option<String>,
}

/// The frames of a match capture: WebSocket frames from `frames.jsonl`
/// and, when present, WebRTC peer packets from `peer-frames.jsonl`.
/// When the peer sends the state, the lobby sends no periodic packet.
/// Its bare acknowledgements need no reply and stay at receipt, not at
/// the next unrelated chat message's reply.
fn socket_frames(root: &Path) -> ReplayResult<Vec<SocketFrame>> {
    let text = std::fs::read_to_string(root.join("frames.jsonl"))?;
    let mut frames = Vec::new();
    for line in text.lines() {
        let row: Value = serde_json::from_str(line)?;
        let payload = field(&row, "payload")?.as_str().ok_or("payload")?;
        let packet = match payload.strip_prefix("42") {
            Some(event) => {
                let event: Value = serde_json::from_str(event)?;
                event
                    .as_array()
                    .and_then(|parts| parts.get(1))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            }
            None => None,
        };
        frames.push(SocketFrame {
            received: field(&row, "direction")?.as_str() == Some("received"),
            ticks: field(&row, "ticks")?.as_u64().ok_or("ticks")?,
            connection: None,
            packet,
        });
    }
    let peer_path = root.join("peer-frames.jsonl");
    let hosted = peer_path.exists();
    let mut handled = None;
    for frame in frames.iter_mut().rev() {
        if !frame.received && frame.packet.is_some() {
            handled = Some(frame.ticks);
        } else if frame.received {
            let needs_ack = frame
                .packet
                .as_deref()
                .is_some_and(|packet| !packet_numbers(packet).is_empty());
            if !hosted || needs_ack {
                frame.ticks = handled.unwrap_or(frame.ticks);
            }
        }
    }
    if hosted {
        let peer_text = std::fs::read_to_string(peer_path)?;
        let mut peer_frames = Vec::new();
        for line in peer_text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let row: Value = serde_json::from_str(line)?;
            let connection =
                usize::try_from(field(&row, "connection")?.as_u64().ok_or("connection")?)?;
            peer_frames.push(SocketFrame {
                received: field(&row, "direction")?.as_str() == Some("received"),
                ticks: field(&row, "ticks")?.as_u64().ok_or("ticks")?,
                connection: Some(connection),
                packet: Some(field(&row, "packet")?.as_str().ok_or("packet")?.to_owned()),
            });
        }
        let mut peer_handled = None;
        for frame in peer_frames.iter_mut().rev() {
            if !frame.received && frame.packet.is_some() {
                peer_handled = Some(frame.ticks);
            } else if frame.received {
                frame.ticks = peer_handled.unwrap_or(frame.ticks);
            }
        }
        frames.extend(peer_frames);
    }
    Ok(frames)
}

/// An input event the first page of a match capture got
/// (`page-inputs.jsonl`, tools/oracle/lobby.ts `installInputLog`), as the
/// page received it, with the page's dispatch count when it was sent and
/// what the page held then; or the end of a sound the page played.
struct PageInput {
    /// The event's type: `keydown`, `keyup`, `mousedown`, `mouseup` or
    /// `pointermove`, or `ended` for a sound's end.
    kind: String,
    /// The end of a sound: its name, the `ended` listeners the page's
    /// code held on its source, and whether the page had stopped it.
    sound_end: Option<SoundEnd>,
    /// A page timer that ran (`timer`): the name of its call.
    timer_call: Option<String>,
    /// The dispatches before it.
    counter: u64,
    /// `keyCode`.
    key_code: u32,
    /// `key`.
    key: Option<String>,
    /// `ctrlKey`.
    ctrl: bool,
    /// `pageX` and `pageY`.
    page_place: (f64, f64),
    /// `window.innerWidth` and `window.innerHeight`.
    window: (f64, f64),
    /// The log panel's `visible`, `None` while the panel does not exist.
    log_panel: Option<bool>,
    /// The stage's mouse down listeners hold the game's handler.
    mouse_down: bool,
    /// The stage's mouse up listeners hold the game's handler.
    mouse_up: bool,
}

/// The end of a sound the page played (an `ended` entry of
/// `page-inputs.jsonl`).
struct SoundEnd {
    /// The sound's name in the page's sound library, `None` for a sound
    /// it does not list.
    sound: Option<String>,
    /// The `ended` listeners the page's code held on the sound's source:
    /// the sound's own, and a channel's `SOUND_COMPLETE` listener.
    listeners: u64,
    /// The page stopped the source before: its listeners went, and its
    /// end runs nothing of the page.
    stopped: bool,
}

/// The type of a sound's end in `page-inputs.jsonl`.
const SOUND_ENDED: &str = "ended";

/// The type of a page timer's run in `page-inputs.jsonl`
/// (tools/oracle/lobby.ts `pageTimerPlaces`).
const PAGE_TIMER: &str = "timer";

/// The call of the level badge's timer.
const AWARD_LEVEL_BADGE: &str = "award_level_badge";

/// The input events of a match capture, none where it logged none.
fn page_inputs(root: &Path) -> ReplayResult<Vec<PageInput>> {
    let path = root.join("page-inputs.jsonl");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let mut inputs = Vec::new();
    for line in std::fs::read_to_string(path)?.lines() {
        let row: Value = serde_json::from_str(line)?;
        let kind = field(&row, "type")?.as_str().ok_or("type")?;
        if kind == SOUND_ENDED {
            inputs.push(sound_end(&row)?);
            continue;
        }
        if kind == PAGE_TIMER {
            let mut timer = task_input(&row, PAGE_TIMER)?;
            timer.timer_call = Some(field(&row, "call")?.as_str().ok_or("call")?.to_owned());
            inputs.push(timer);
            continue;
        }
        inputs.push(PageInput {
            sound_end: None,
            timer_call: None,
            kind: kind.to_owned(),
            counter: field(&row, "counter")?.as_u64().ok_or("counter")?,
            key_code: u32::try_from(row.get("keyCode").and_then(Value::as_u64).unwrap_or(0))?,
            key: row.get("key").and_then(Value::as_str).map(str::to_owned),
            ctrl: row.get("ctrlKey").and_then(Value::as_bool).unwrap_or(false),
            page_place: match kind {
                "keydown" | "keyup" => (f64::NAN, f64::NAN),
                _ => (
                    field(&row, "pageX")?.as_f64().ok_or("pageX")?,
                    field(&row, "pageY")?.as_f64().ok_or("pageY")?,
                ),
            },
            window: (
                field(&row, "innerWidth")?.as_f64().ok_or("innerWidth")?,
                field(&row, "innerHeight")?.as_f64().ok_or("innerHeight")?,
            ),
            log_panel: field(&row, "logPanel")?.as_bool(),
            mouse_down: field(&row, "mouseDown")?.as_bool().ok_or("mouseDown")?,
            mouse_up: field(&row, "mouseUp")?.as_bool().ok_or("mouseUp")?,
        });
    }
    Ok(inputs)
}

/// A sound's end of `page-inputs.jsonl`, which holds no input fields.
fn sound_end(row: &Value) -> ReplayResult<PageInput> {
    let mut end = task_input(row, SOUND_ENDED)?;
    end.sound_end = Some(SoundEnd {
        sound: field(row, "sound")?.as_str().map(str::to_owned),
        listeners: field(row, "listeners")?.as_u64().ok_or("listeners")?,
        stopped: field(row, "stopped")?.as_bool().ok_or("stopped")?,
    });
    Ok(end)
}

/// A page task of `page-inputs.jsonl` of type `kind`, which holds no
/// input fields.
fn task_input(row: &Value, kind: &str) -> ReplayResult<PageInput> {
    Ok(PageInput {
        kind: kind.to_owned(),
        sound_end: None,
        timer_call: None,
        counter: field(row, "counter")?.as_u64().ok_or("counter")?,
        key_code: 0,
        key: None,
        ctrl: false,
        page_place: (0.0, 0.0),
        window: (0.0, 0.0),
        log_panel: None,
        mouse_down: false,
        mouse_up: false,
    })
}

/// The sounds the beep channel `hpbeepch` plays, and only it: the death
/// beep and the low health beep.
const BEEP_SOUNDS: [&str; 2] = ["hp_dead", "hp_warn"];

/// The menu song name whose non-looped channel disposes itself on end.
const MAIN_SONG_SOUND: &str = "main_song";

/// The `ended` listeners of a beep whose channel holds a `SOUND_COMPLETE`
/// listener: the sound's own and that one.
const COMPLETING_LISTENERS: u64 = 2;

/// The page task of a sound's end: a beep's (unless the page stopped it)
/// runs [`pb2_game::hurt_feedback::end_beep`], with what the recorded
/// listeners say its end does where the channel plays (a sample does not
/// record it); an unlooped menu song without a `SOUND_COMPLETE` listener
/// disposes its channel and transform callback. Another sound's end is
/// not run.
fn run_sound_end(
    page: &mut pb2_game::page::Page,
    events: &mut Events,
    end: &SoundEnd,
) -> Option<()> {
    if end.stopped {
        return Some(());
    }
    if end.sound.as_deref() == Some(MAIN_SONG_SOUND) && end.listeners < COMPLETING_LISTENERS {
        events.0.push(pb2_game::contact::Event::LoopSound(
            pb2_game::gravitator_sound::LoopSound::MainSong,
            pb2_game::gravitator_sound::LoopSoundAction::Ended,
        ));
        return Some(());
    }
    let is_beep = end
        .sound
        .as_deref()
        .is_some_and(|sound| BEEP_SOUNDS.contains(&sound));
    if !is_beep {
        return Some(());
    }
    let feedback = &mut page.game.state.hurt_feedback;
    if let pb2_game::hurt_feedback::BeepChannel::Playing(_) = feedback.beep_channel {
        let ends = if end.listeners >= COMPLETING_LISTENERS {
            pb2_game::hurt_feedback::BeepEnd::HandlesHpBeep
        } else {
            pb2_game::hurt_feedback::BeepEnd::Disposes
        };
        feedback.beep_channel = pb2_game::hurt_feedback::BeepChannel::Playing(ends);
    }
    pb2_game::hurt_feedback::end_beep(&mut page.game.state, &page.game.world, events)
}

/// The page between the network's work and the next dispatch: the input
/// events sent after the dispatch of the recorded tick `tick` run as the
/// window's handlers (`pb2_game::page::input`: the game's key handlers,
/// its mouse handlers while the stage's listeners hold them, with the log
/// panel and the listeners as the page held them at the event; a pointer
/// move keeps the place the page got, in the window's layout). Then the next dispatch starts: the pointer's move is
/// taken (`apply_mouse_move`, from the stage mouse the last tick left),
/// the cursor follows it, the stage's timer listener runs and the cursor
/// advances, as the page's `enter_frame` does before the game's frame
/// handler. Returns the stage mouse.
fn run_page(
    game: &mut Game,
    events: &mut Events,
    (inputs, trace, tick): (&[PageInput], &Value, usize),
    (left, clock): (&serde_json::Map<String, Value>, f64),
) -> ReplayResult<(f64, f64)> {
    let counter = field(trace, "ticks")?
        .as_array()
        .and_then(|ticks| ticks.get(tick))
        .and_then(|traced| traced.get("expected"))
        .and_then(|expected| expected.get("counter"))
        .and_then(Value::as_u64)
        .ok_or("no dispatch count")?;
    let mut page = pb2_game::page::Page::default();
    page.game.state = std::mem::take(&mut game.state);
    page.game.world = std::mem::take(&mut game.world);
    page.game.level = std::mem::take(&mut game.level);
    keep_pointer_place(&mut page, inputs, counter);
    page.pointer.has_moved = false;
    page.pointer.stage_mouse = (
        left.get("mouseX").map(number).transpose()?.unwrap_or(0.0),
        left.get("mouseY").map(number).transpose()?.unwrap_or(0.0),
    );
    let ran = run_inputs(&mut page, events, inputs, counter, clock);
    let finished = ran.and_then(|()| {
        pb2_game::page::pointer::apply_mouse_move(
            &mut page.pointer,
            &page.layout,
            &mut page.game.state,
        );
        pb2_game::page::cursor::follow_pointer(&mut page, events);
        let state = &mut page.game.state;
        pb2_game::timeouts::run_timeouts(
            state,
            &mut page.game.world,
            &mut page.game.level,
            events,
            &mut || clock,
        )
        .ok_or("the timer listener stopped")?;
        pb2_game::page::cursor::advance_cursor(&mut page, events);
        Ok(())
    });
    game.state = std::mem::take(&mut page.game.state);
    game.world = std::mem::take(&mut page.game.world);
    game.level = std::mem::take(&mut page.game.level);
    finished?;
    Ok(page.pointer.stage_mouse)
}

/// The place and scale a projectile's glow `rot_glow` copies from its
/// clip in its own `ENTER_FRAME` listener (the clip library's
/// `AssembleProjectileMovieClip`): display the crate does not hold.
const GLOW_FOLLOWS: [&str; 4] = [
    "position_horizontal",
    "position_vertical",
    "scale_x",
    "scale_y",
];

/// The glows' listeners of the dispatch that ran the frame `left` ends:
/// the stage's dispatch runs the clips holding `ENTER_FRAME` listeners
/// in the order of their last draw (`getGlobalListenersByEventType`,
/// `_last_draw_index` set as a clip is drawn), so a drawn glow, deeper
/// than the main timeline, runs after the game's frame handler; and it
/// runs only the clips listed when it started (`listeners_tot`), so a
/// glow made during that dispatch (a
/// projectile made by the frame) waits for the next one. Each glow of a
/// projectile in its slot at the frame's entry (`entered`) and after it
/// (`left`) takes that clip's place and scale after the frame, before the
/// network's work of the interval moves anything; the next dispatch runs
/// it again only after the next frame's entry.
fn follow_glows(
    actual: &mut Value,
    entered: &serde_json::Map<String, Value>,
    left: &serde_json::Map<String, Value>,
) {
    let listed = entered.get("puls").and_then(Value::as_array);
    let after_frame = left.get("puls").and_then(Value::as_array);
    let Some(projectiles) = actual.get_mut("puls").and_then(Value::as_array_mut) else {
        return;
    };
    for (position, projectile) in projectiles.iter_mut().enumerate() {
        let was_listed = listed
            .and_then(|list| list.get(position))
            .is_some_and(Value::is_object);
        let Some(clip) = after_frame
            .and_then(|list| list.get(position))
            .and_then(Value::as_object)
        else {
            continue;
        };
        if !was_listed {
            continue;
        }
        let copied: Vec<(&str, Value)> = GLOW_FOLLOWS
            .iter()
            .filter_map(|key| clip.get(*key).map(|value| (*key, value.clone())))
            .collect();
        let Some(glow) = projectile
            .as_object_mut()
            .and_then(|fields| fields.get_mut("rot_glow"))
            .and_then(Value::as_object_mut)
        else {
            continue;
        };
        for (key, value) in copied {
            if glow.contains_key(key) {
                glow.insert(key.to_owned(), value);
            }
        }
    }
}

/// The page position the page kept from its last pointer move before
/// dispatch count `counter`, in the window's layout of that event: what
/// a move without a new event (a clip's scheduled mouse listeners)
/// computes the stage mouse from.
fn keep_pointer_place(page: &mut pb2_game::page::Page, inputs: &[PageInput], counter: u64) {
    let last = inputs
        .iter()
        .rev()
        .find(|input| input.kind == "pointermove" && input.counter < counter);
    if let Some(input) = last {
        let (width, height) = input.window;
        pb2_game::page::input::resize(page, width, height);
        let (horizontal, vertical) = input.page_place;
        page.pointer.page_position = (horizontal, vertical);
    }
}

/// A page timer's task: the level badge's timer
/// ([`pb2_game::badge::award_level_badge`]) as the page runs it, an
/// exception reported and the page going on.
fn run_page_timer(
    page: &mut pb2_game::page::Page,
    events: &mut Events,
    call: &str,
    clock: f64,
) -> ReplayResult<()> {
    if call != AWARD_LEVEL_BADGE {
        return Err(format!("a page timer this replay does not run: {call}").into());
    }
    let state = &mut page.game.state;
    if pb2_game::badge::award_level_badge(state, events, &|| clock).is_none()
        && pb2_game::thrown::catch(state).is_none()
    {
        return Err("the level badge's timer stopped".into());
    }
    Ok(())
}

/// The input events of dispatch count `counter`, in order.
fn run_inputs(
    page: &mut pb2_game::page::Page,
    events: &mut Events,
    inputs: &[PageInput],
    counter: u64,
    clock: f64,
) -> ReplayResult<()> {
    for input in inputs.iter().filter(|input| input.counter == counter) {
        if let Some(end) = &input.sound_end {
            run_sound_end(page, events, end).ok_or("the end of a sound stopped")?;
            continue;
        }
        if let Some(call) = &input.timer_call {
            run_page_timer(page, events, call, clock)?;
            continue;
        }
        let timeline = &mut page.game.state.main_timeline;
        timeline.listeners.mouse_down = input.mouse_down;
        timeline.listeners.mouse_up = input.mouse_up;
        timeline.mp_logs_shown = input.log_panel;
        let game = &mut page.game;
        let ran = match input.kind.as_str() {
            "keydown" => {
                let press = pb2_game::chat_input::KeyPress {
                    code: input.key_code,
                    key: input.key.clone(),
                    ctrl: input.ctrl,
                };
                let handled = pb2_game::key_handlers::key_down(
                    &mut game.state,
                    &mut game.world,
                    &mut game.level,
                    events,
                    &press,
                    &mut || clock,
                );
                handled.or_else(|| pb2_game::thrown::catch(&mut game.state).map(|_| ()))
            }
            "keyup" => pb2_game::key_handlers::key_up(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                events,
                input.key_code,
                &mut || clock,
            ),
            "mousedown" if game.state.main_timeline.listeners.mouse_down => {
                pb2_game::key_handlers::mouse_down(
                    &mut game.state,
                    &game.world,
                    &game.level,
                    events,
                )
            }
            "mouseup" if game.state.main_timeline.listeners.mouse_up => {
                pb2_game::key_handlers::mouse_up(&mut game.state);
                Some(())
            }
            "pointermove" => {
                let (width, height) = input.window;
                pb2_game::page::input::resize(page, width, height);
                let (horizontal, vertical) = input.page_place;
                pb2_game::page::input::pointer_move(page, horizontal, vertical);
                Some(())
            }
            _ => Some(()),
        };
        ran.ok_or_else(|| format!("the {} handler stopped", input.kind))?;
    }
    Ok(())
}

/// The clock of the time between two ticks: virtual time stands while a
/// task runs, so every read of a task gives its time; `performance.now()`
/// is the recorded one of the frame that follows.
struct TaskClock {
    /// `Date.now()` and `getTimer()`.
    now: f64,
    /// `performance.now()`.
    performance: f64,
    /// The `Date.now()` of each message received, in order, which the
    /// receiving task read.
    arrivals: std::collections::VecDeque<f64>,
}

impl pb2_game::multiplayer::NetworkClock for TaskClock {
    fn date_now(&mut self) -> f64 {
        self.arrivals.pop_front().unwrap_or(self.now)
    }
    fn timer(&mut self) -> f64 {
        self.now
    }
    fn performance_now(&mut self) -> f64 {
        self.performance
    }
}

/// The recorded network of a sample's globals, parsed.
fn recorded_network(globals: &serde_json::Map<String, Value>) -> ReplayResult<Value> {
    whole_frame::network::parsed(
        globals
            .get(whole_frame::network::NETWORK)
            .ok_or("no recorded network")?,
    )
}

/// The `time` the recorded network keeps for each received message of
/// `numbers`, in order: the receiving task's `Date.now()`.
fn arrival_times(
    network: &Value,
    connection_index: usize,
    numbers: &[f64],
) -> ReplayResult<Vec<f64>> {
    let received = network
        .get("connections")
        .and_then(Value::as_array)
        .and_then(|list| list.get(connection_index))
        .and_then(|connection| connection.get("received"))
        .and_then(Value::as_array)
        .ok_or("received")?;
    let mut times = Vec::new();
    for wanted in numbers {
        let mut time = f64::NAN;
        for pair in received {
            let pair = pair.as_array().ok_or("pair")?;
            let bits = |value: &Value| -> ReplayResult<f64> {
                let text = value.get("bits").and_then(Value::as_str).ok_or("bits")?;
                Ok(f64::from_bits(u64::from_str_radix(text, 16)?))
            };
            let key = bits(pair.first().ok_or("key")?)?;
            if key.to_bits() == wanted.to_bits() {
                time = bits(field(pair.get(1).ok_or("message")?, "time")?)?;
            }
        }
        times.push(time);
    }
    Ok(times)
}

/// The numbers of the reliable messages of a packet.
fn packet_numbers(packet: &str) -> Vec<f64> {
    packet
        .split('\u{1}')
        .skip(2)
        .step_by(2)
        .map(pb2_game::script_text::parse_int)
        .collect()
}

/// What the replay of the time between two ticks found.
struct Between {
    /// The tick that follows.
    tick: u64,
    /// The differences of the globals, the network's field by field.
    differences: Vec<String>,
    /// The packets sent that differ from the recorded ones.
    packets: Vec<String>,
    /// Draws taken before the frame, and left.
    draws: (usize, usize),
}

/// The data of the reliable messages the page sent before tick `tick`
/// (the capture's frames), which loading a sample of that tick reads
/// ([`whole_frame::network::SENT_REQUESTS`]).
fn set_sent_requests(frames: &[SocketFrame], tick: u64) {
    let sent_requests: Vec<String> = frames
        .iter()
        .filter(|frame| !frame.received && frame.ticks < tick)
        .filter_map(|frame| frame.packet.as_deref())
        .flat_map(|packet| {
            packet
                .split('\u{1}')
                .skip(3)
                .step_by(2)
                .map(|data| {
                    pb2_game::multiplayer::codec::unescape(
                        data,
                        pb2_game::multiplayer::codec::Escapes::Messages,
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
    whole_frame::network::SENT_REQUESTS.with(|requests| *requests.borrow_mut() = sent_requests);
}

/// For a sample of a match capture (its label `<root>#<index>`, whose
/// root holds `frames.jsonl`), the requests the page sent before its
/// tick ([`set_sent_requests`]); none for another sample.
fn set_sample_requests(sample: &Value) -> ReplayResult<()> {
    let (Some(label), Some(tick)) = (
        sample.get("label").and_then(Value::as_str),
        sample.get("tick").and_then(Value::as_u64),
    ) else {
        set_sent_requests(&[], 0);
        return Ok(());
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(label.split('#').next().unwrap_or_default());
    let frames = if root.join("frames.jsonl").exists() {
        socket_frames(&root)?
    } else {
        Vec::new()
    };
    set_sent_requests(&frames, tick);
    Ok(())
}

/// The page between tick `before` and the next tick `after` of a match:
/// from the globals tick `before` left, the connections run after the
/// frame at its clock (the page loop's last call), the packets the
/// capture received before the next tick's arrive, the next animation
/// frame runs the connections (once when the loop's `connection_due` has
/// passed, once before its dispatch) at the next clock with the draws
/// the trace holds before
/// the next frame, then the stage's timer listener runs; the globals must
/// equal those at the next frame's entry and the packets those sent.
///
/// `None` where the game's own timer list holds an entry due by the next
/// tick: its closures are not recorded, so the time cannot be replayed.
fn replay_between(
    before: &Value,
    after: &Value,
    trace: &Value,
    (frames, inputs): (&[SocketFrame], &[PageInput]),
) -> ReplayResult<Option<Between>> {
    let left = object(field(field(before, "output")?, "globals")?)?;
    let entry = object(field(field(after, "input")?, "globals")?)?;
    let tick = field(after, "tick")?.as_u64().ok_or("tick")?;
    let clock = number(field(after, "clock")?)?;
    let names_timers = whole_frame::timers::has_calls(left);
    if !names_timers && has_due_game_timer(left, clock)? {
        return Ok(None);
    }
    set_sent_requests(frames, tick);
    let mut game = Game::default();
    whole_frame::load(&mut game, left)?;
    if let Some(library) = entry.get(whole_frame::sound::SOUND_LIBRARY) {
        whole_frame::sound::load_sound_library(
            &mut game.state,
            whole_frame::sound::SOUND_LIBRARY,
            library,
        )?;
    }
    let tick_index = usize::try_from(tick)?;
    let traced_tick = field(trace, "ticks")?
        .as_array()
        .and_then(|ticks| ticks.get(tick_index))
        .ok_or("no traced tick")?;
    let traced = field(field(traced_tick, "input")?, "draws")?
        .as_array()
        .ok_or("draws")?;
    let own = field(after, "draws")?.as_array().ok_or("draws")?.len();
    let before_frame = traced
        .len()
        .checked_sub(own)
        .ok_or("fewer traced draws than the frame's")?;
    let mut draws = std::collections::VecDeque::new();
    for draw in traced.iter().take(before_frame) {
        draws.push_back(number(draw)?);
    }
    game.state.draws = draws;
    let left_clock = number(field(before, "clock")?)?;
    let wanted_network = recorded_network(entry)?;
    let left_network = recorded_network(left)?;
    let performance_of = |network: &Value| -> ReplayResult<f64> {
        let text = network
            .get("performance_now")
            .and_then(|found| found.get("bits"))
            .and_then(Value::as_str)
            .ok_or("performance_now")?;
        Ok(f64::from_bits(u64::from_str_radix(text, 16)?))
    };
    let mut events = Events::default();
    let mut task = TaskClock {
        now: left_clock,
        performance: performance_of(&left_network)?,
        arrivals: std::collections::VecDeque::new(),
    };
    let stop = |stop: pb2_game::multiplayer::NetworkStop| {
        format!("the network stopped ({:?} at {})", stop.kind, stop.site)
    };
    pb2_game::multiplayer::run_connections(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        left_clock,
        &mut task,
    )
    .map_err(stop)?;
    let lobby = game
        .state
        .multiplayer
        .lobby_connection
        .ok_or("no lobby connection")?;
    for frame in frames
        .iter()
        .filter(|frame| frame.received && frame.ticks == tick)
    {
        let Some(packet) = &frame.packet else {
            continue;
        };
        let connection = frame.connection.unwrap_or(lobby);
        let arrivals = arrival_times(&wanted_network, connection, &packet_numbers(packet))?;
        task.arrivals = arrivals.into();
        pb2_game::multiplayer::connection::receive(&mut game.state, connection, packet, &mut task)
            .map_err(stop)?;
        task.arrivals.clear();
    }
    let [due_field, _] = PAGE_FIELDS;
    let connection_due = left_network
        .get(due_field)
        .and_then(|found| found.get("bits"))
        .and_then(Value::as_str)
        .map(|text| u64::from_str_radix(text, 16).map(f64::from_bits))
        .transpose()?
        .unwrap_or(f64::NAN);
    task.now = clock;
    task.performance = performance_of(&wanted_network)?;
    let mut runs = 1;
    if clock >= connection_due {
        runs += 1;
    }
    for _ in 0..runs {
        pb2_game::multiplayer::run_connections(
            &mut game.state,
            &mut game.world,
            &mut game.level,
            &mut events,
            clock,
            &mut task,
        )
        .map_err(stop)?;
    }
    let before_index = tick_index.checked_sub(1).ok_or("no tick before")?;
    let stage_mouse = run_page(
        &mut game,
        &mut events,
        (inputs, trace, before_index),
        (left, clock),
    )?;
    let left_draws = game.state.draws.len();
    let sent: Vec<(usize, String)> = game.state.multiplayer.socket_outbox.drain(..).collect();
    let recorded_sent: Vec<(usize, String)> = frames
        .iter()
        .filter(|frame| !frame.received && frame.ticks == tick)
        .filter_map(|frame| {
            frame
                .packet
                .clone()
                .map(|packet| (frame.connection.unwrap_or(lobby), packet))
        })
        .collect();
    let mut packets = Vec::new();
    if sent != recorded_sent {
        packets.push(format!("sent {sent:?}, recorded {recorded_sent:?}"));
    }
    let mut wanted = entry.clone();
    wanted.retain(|key, _| !whole_frame::FRAME_LOCALS.contains(&key.as_str()));
    let mut actual_globals = whole_frame::dump(&mut game, left, entry, &events)?;
    let actual_network = actual_globals
        .remove(whole_frame::network::NETWORK)
        .map(|found| whole_frame::network::parsed(&found))
        .transpose()?;
    wanted.remove(whole_frame::network::NETWORK);
    if names_timers {
        actual_globals.insert(
            whole_frame::timers::TIMEOUTS.to_owned(),
            whole_frame::timers::dump_times(&game),
        );
    }
    let text_differences = json_text_differences(&mut actual_globals, &mut wanted)?;
    let wanted = Value::Object(wanted);
    let (mouse_horizontal, mouse_vertical) = stage_mouse;
    for (key, value) in [("mouseX", mouse_horizontal), ("mouseY", mouse_vertical)] {
        if actual_globals.contains_key(key) {
            actual_globals.insert(key.to_owned(), whole_frame::hex(value));
        }
    }
    let mut actual = Value::Object(actual_globals);
    follow_glows(
        &mut actual,
        object(field(field(before, "input")?, "globals")?)?,
        left,
    );
    whole_frame::display::apply_display(&events, left, &mut actual, &wanted);
    whole_frame::screens::apply_screens(&events, &game.state, &mut actual, &wanted);
    whole_frame::hud::apply_trail(&game.state, &mut actual);
    whole_frame::sound::apply_sounds(&events, left, &mut actual, &wanted)?;
    whole_frame::mix::apply_loop_sounds(&events, left, &mut actual, &wanted)?;
    whole_frame::subjects::apply_subjects(&game.state, &mut actual);
    whole_frame::riders::apply_riders(&game.world, &mut actual);
    let mut differences: Vec<String> =
        whole_frame::differences(&wanted, &actual, DIFFERENCES_SHOWN)
            .into_iter()
            .filter(|difference| !is_drawn(difference))
            .collect();
    differences.extend(text_differences);
    let logs_page_timers = inputs.iter().any(|input| input.kind == PAGE_TIMER);
    let badge_given = !logs_page_timers
        && differences
            .iter()
            .any(|difference| difference.starts_with(BADGE_GIVEN));
    if badge_given {
        differences.retain(|difference| {
            !BADGE_TIMER_PATHS
                .iter()
                .any(|path| difference.starts_with(path))
        });
    }
    let mut wanted_network = wanted_network;
    if let (Some(mut actual_network), Some(fields)) =
        (actual_network, wanted_network.as_object_mut())
    {
        for page_field in PAGE_FIELDS {
            fields.remove(page_field);
            if let Some(found) = actual_network.as_object_mut() {
                found.remove(page_field);
            }
        }
        for difference in
            whole_frame::differences(&wanted_network, &actual_network, DIFFERENCES_SHOWN)
        {
            differences.push(format!("network{difference}"));
        }
    } else {
        differences.push(String::from("network: not dumped"));
    }
    Ok(Some(Between {
        tick,
        differences,
        packets,
        draws: (before_frame, left_draws),
    }))
}

/// The game's own timer list `timeouts` of the globals holds an entry due
/// at `clock`.
fn has_due_game_timer(globals: &serde_json::Map<String, Value>, clock: f64) -> ReplayResult<bool> {
    let Some(entries) = globals.get("@timeouts").and_then(Value::as_array) else {
        return Ok(false);
    };
    for entry in entries {
        if number(field(entry, "t")?)? <= clock {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The samples of a match capture, read while they are replayed, its trace
/// and its frames.
type MatchCapture = (Samples, Value, Vec<SocketFrame>, Vec<PageInput>);

/// The trace of a match capture, which records its network.
const MATCH_TRACE: &str = "entry.pb2trace";

/// The samples of the match capture with the network, its trace and its
/// frames, from the capture folder `capture`; `None` when the reader found
/// no evidence in it.
///
/// The replays of a match capture are ignored tests that name their
/// capture, run on demand where it exists: a missing folder (a capture
/// renamed or deleted under the test) fails instead of passing as skipped.
fn match_network(capture: &str) -> ReplayResult<Option<MatchCapture>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !root.join(capture).is_dir() {
        return Err(format!("the match capture {capture} is missing").into());
    }
    let mut command = sample_reader::command(&["on_enter_frame", "whole"]);
    command.env("PB2_WHOLE_ROOTS", capture);
    let samples = Samples::spawn(command, names::readable)?;
    let trace_path = root.join(capture).join(MATCH_TRACE);
    if !trace_path.exists() {
        if samples.finish()? {
            return Err(format!("{capture} holds samples but no {MATCH_TRACE}").into());
        }
        return Ok(None);
    }
    let trace: Value = serde_json::from_str(&std::fs::read_to_string(trace_path)?)?;
    let frames = socket_frames(&root.join(capture))?;
    let inputs = page_inputs(&root.join(capture))?;
    Ok(Some((samples, trace, frames, inputs)))
}

/// The time between every two recorded ticks of a match on a local
/// private lobby server ([`replay_between`]): the connections' work, the
/// received packets' handlers and the packets the page sends, compared
/// with the next tick's entry and the captured frames.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-net1; run with --ignored"]
fn replay_match_network() -> ReplayResult<()> {
    replay_network(MATCH_NETWORK_ROOT, "replay_match_network", Stops::Fail)
}

/// The capture of two clients in one match on a local private lobby
/// server, the first sampled: every state the server sends carries the
/// other player's health and body.
const TWO_CLIENTS_ROOT: &str = "target/mp-two5";

/// [`replay_match_network`] on the first client of two in one match
/// (`target/mp-two5`): the other player's health, body, guns and keys
/// from the server's state.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-two5; run with --ignored"]
fn replay_two_clients_network() -> ReplayResult<()> {
    replay_network(TWO_CLIENTS_ROOT, "replay_two_clients_network", Stops::Fail)
}

/// How a replay of the time between ticks takes the network's stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stops {
    /// Any stop fails.
    Fail,
    /// A stop where the translation ends is reported, not failed: every
    /// interval that runs must match.
    Reported,
}

/// The text of a stop where the translation ends.
const UNTRANSLATED_STOP: &str = "(Untranslated at ";

/// The capture of two clients in one match where the second fires rockets
/// at the first, the first sampled: its projectiles, explosions, damage
/// reports, changed properties and death reach the first client.
const DUEL_ROOT: &str = "target/mp-duel5";

/// [`replay_match_network`] on `target/mp-duel5`: the first sync, the
/// other player's projectiles made and removed, its damage reports and
/// changed weapon properties, and its death.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-duel5; run with --ignored"]
fn replay_duel_network() -> ReplayResult<()> {
    replay_network(DUEL_ROOT, "replay_duel_network", Stops::Fail)
}

/// The capture of a duel where both clients fire, the first sampled: the
/// first page's key and mouse events between its ticks
/// (`page-inputs.jsonl`) run before its next dispatch.
const DUEL_BOTH_ROOT: &str = "target/mp-duel12";

/// [`replay_match_network`] on `target/mp-duel12`, with the first page's
/// input events ([`run_inputs`]). The messages whose handlers are not
/// translated yet stop their interval, which is reported; every other
/// interval must match.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-duel12; run with --ignored"]
fn replay_duel_both_network() -> ReplayResult<()> {
    replay_network(DUEL_BOTH_ROOT, "replay_duel_both_network", Stops::Reported)
}

/// The capture of a duel with rocket launchers on the test map `duel`
/// (served by `PB2_LOBBY_MAPS`), the first sampled: both clients fire
/// rockets; the first's rocket explodes and it reports the damage.
const DUEL_ROCKETS_ROOT: &str = "target/mp-duel13";

/// [`replay_match_network`] on `target/mp-duel13`, with the first page's
/// input events ([`run_inputs`]). The messages whose handlers are not
/// translated yet stop their interval, which is reported; every other
/// interval must match.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-duel13; run with --ignored"]
fn replay_duel_rockets_network() -> ReplayResult<()> {
    replay_network(
        DUEL_ROCKETS_ROOT,
        "replay_duel_rockets_network",
        Stops::Reported,
    )
}

/// The capture of a co-operative match on the test map `round_barrels`
/// (served by `PB2_LOBBY_MAPS`) whose owner, the second client, ends the
/// round from the chat (`PB2_LOBBY_SECOND_CHAT`): the server's partial
/// updates of the match's details move its co-op state, and at its second
/// state the first client starts a new round, which makes the map's
/// barrels (one of a model no class names shares the clip before it), and
/// a timer's trigger then copies barrels to a region.
const ROUND_ROOT: &str = "target/mp-round3";

/// [`replay_match_network`] on `target/mp-round3`: the round's end and
/// the new round.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-round3; run with --ignored"]
fn replay_round_network() -> ReplayResult<()> {
    replay_network(ROUND_ROOT, "replay_round_network", Stops::Fail)
}

/// The capture of a match on the test map `acid_floor` (served by
/// `PB2_LOBBY_MAPS`), the first client's sounds' ends logged
/// (`PB2_LOBBY_LOG`): it stands in a damaging water, its health falls
/// under half and the low health beep plays; each time the beep's sound
/// ends its listener `handle_hp_beep` plays it again.
const LOW_HEALTH_ROOT: &str = "target/mp-beep2";

/// [`replay_match_network`] on `target/mp-beep2`: the beep's ends between
/// the ticks ([`run_sound_end`]).
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-beep2; run with --ignored"]
fn replay_low_health_beep_network() -> ReplayResult<()> {
    replay_network(
        LOW_HEALTH_ROOT,
        "replay_low_health_beep_network",
        Stops::Fail,
    )
}

/// The capture of [`LOW_HEALTH_ROOT`]'s match with the first client's
/// request of the low health beep's sound failed (`PB2_LOBBY_FAIL`): the
/// sound never gets its data, so when the health falls under half the
/// beep's `play` gives no channel, no end comes and the beep does not
/// play again.
const LOW_HEALTH_PENDING_ROOT: &str = "target/mp-beep-failed1";

/// [`replay_match_network`] on `target/mp-beep-failed1`: a sound without
/// its data ([`pb2_game::sound_library::SoundLibrary`]) played by the
/// game.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-beep-failed1; run with --ignored"]
fn replay_low_health_beep_pending_network() -> ReplayResult<()> {
    replay_network(
        LOW_HEALTH_PENDING_ROOT,
        "replay_low_health_beep_pending_network",
        Stops::Fail,
    )
}

/// The capture of a match on `duel` with `/audio_overrides/am_wind.ogg`
/// held until tick 15 (`PB2_LOBBY_DELAY`) while virtual time advances
/// without pausing for pending fetches: `am_wind` stays pending across
/// ticks 0 to 16 and decodes between ticks 16 and 17.
const LATE_SOUND_ROOT: &str = "target/mp-late-sound3";

/// [`replay_match_network`] on `target/mp-late-sound3`: a sound whose
/// fetch is held and arrives mid-match.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-late-sound3; run with --ignored"]
fn replay_late_sound_network() -> ReplayResult<()> {
    replay_network(LATE_SOUND_ROOT, "replay_late_sound_network", Stops::Fail)
}

/// The capture of a match the first client joins as a spectator (the
/// match browser's spectate button, 741,186): it receives the players'
/// states and sends no character of its own.
const SPECTATOR_ROOT: &str = "target/mp-spec1";

/// [`replay_match_network`] on `target/mp-spec1`.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-spec1; run with --ignored"]
fn replay_spectator_network() -> ReplayResult<()> {
    replay_network(SPECTATOR_ROOT, "replay_spectator_network", Stops::Fail)
}

/// The capture of a duel match on the test map `duel` the first client
/// plays while a third client joins it as a spectator
/// (`PB2_LOBBY_THIRD_CLICK=40:741,186`, 200 ticks, the level badge's timer near tick 117): at tick 47 the server sends the
/// spectator's first state, in a slot past the players, which the first
/// client keeps as a stand-in player.
const SPECTATOR_JOIN_ROOT: &str = "target/mp-spec-join3";

/// [`replay_match_network`] on `target/mp-spec-join3`.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-spec-join3; run with --ignored"]
fn replay_spectator_join_network() -> ReplayResult<()> {
    replay_network(
        SPECTATOR_JOIN_ROOT,
        "replay_spectator_join_network",
        Stops::Fail,
    )
}

/// The capture of a match on the test map `use_region` (served by
/// `PB2_LOBBY_MAPS`): both players stand in a region whose trigger runs
/// as they enter it; each client queues the trigger's message for the
/// others with its next state, and the server relays the second client's.
const USE_REGION_ROOT: &str = "target/mp-use1";

/// [`replay_match_network`] on `target/mp-use1`.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-use1; run with --ignored"]
fn replay_use_region_network() -> ReplayResult<()> {
    replay_network(USE_REGION_ROOT, "replay_use_region_network", Stops::Fail)
}

/// The capture of a match on the test map `match_bots` (served by
/// `PB2_LOBBY_MAPS`): two bots stand near the players; each client sends
/// the state of the bots it owns, and the server relays the other's.
const BOTS_ROOT: &str = "target/mp-bots1";

/// [`replay_match_network`] on `target/mp-bots1`.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-bots1; run with --ignored"]
fn replay_bots_network() -> ReplayResult<()> {
    replay_network(BOTS_ROOT, "replay_bots_network", Stops::Fail)
}

/// The capture of a team deathmatch on the test map `duel` (served by
/// `PB2_LOBBY_MAPS`, `PB2_LOBBY_DUEL=a50,b75,a150,b175`): the HUD holds
/// the blue and red team buttons; a kill changes the teams' scores, which
/// remakes them.
const TEAM_DEATHMATCH_ROOT: &str = "target/mp-tdm2";

/// [`replay_match_network`] on `target/mp-tdm2`.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-tdm2; run with --ignored"]
fn replay_team_deathmatch_network() -> ReplayResult<()> {
    replay_network(
        TEAM_DEATHMATCH_ROOT,
        "replay_team_deathmatch_network",
        Stops::Fail,
    )
}

/// The capture of a player-hosted (P2P) match on `duel` (`target/mp-p2p2`,
/// 45 ticks): `Second` hosts the match locally (`p2p: true`) and `Observer`
/// connects over WebRTC (`pending_connection`, connection 1) while keeping
/// the lobby socket (connection 0) open for chat.
const HOSTED_MATCH_ROOT: &str = "target/mp-p2p2";

/// [`replay_match_network`] on `target/mp-p2p2`.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-p2p2; run with --ignored"]
fn replay_hosted_match_network() -> ReplayResult<()> {
    replay_network(
        HOSTED_MATCH_ROOT,
        "replay_hosted_match_network",
        Stops::Fail,
    )
}

/// The capture of a multiplayer match on `page_values` (`target/mp-team-chat4`,
/// `PB2_LOBBY_SCENE=team_chat`): `T` opens team chat (`box_mode_frame == 2`),
/// running trigger case 463's team-chat branch (`v_chat = 2`), then `Enter`
/// closes it.
const TEAM_CHAT_ROOT: &str = "target/mp-team-chat4";

/// [`replay_match_network`] on `target/mp-team-chat4`.
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-team-chat4; run with --ignored"]
fn replay_team_chat_network() -> ReplayResult<()> {
    replay_network(TEAM_CHAT_ROOT, "replay_team_chat_network", Stops::Fail)
}

/// The time between every two recorded ticks of the match capture
/// `capture` ([`replay_between`]), reported under `name`.
fn replay_network(capture: &str, name: &str, stops: Stops) -> ReplayResult<()> {
    let Some((mut samples, trace, frames, inputs)) = match_network(capture)? else {
        return Ok(());
    };
    let mut replayed = 0;
    let mut failed = 0;
    let mut skipped = 0;
    let mut stopped = 0;
    let mut previous: Option<Value> = None;
    for sample in &mut samples {
        let after_sample = sample?;
        let Some(before_sample) = previous.replace(after_sample) else {
            continue;
        };
        let (before, Some(after)) = (&before_sample, previous.as_ref()) else {
            continue;
        };
        let tick = field(after, "tick")?.as_u64().ok_or("tick")?;
        if field(before, "tick")?.as_u64() != Some(tick - 1) {
            continue;
        }
        let found = replay_between(before, after, &trace, (&frames, &inputs));
        match found {
            Ok(None) => {
                skipped += 1;
                continue;
            }
            Ok(Some(between)) => {
                let is_same = between.differences.is_empty()
                    && between.packets.is_empty()
                    && between.draws.1 == 0;
                if !is_same {
                    failed += 1;
                    if failed <= FAILED_TICKS_SHOWN {
                        eprintln!("{name}: tick {}, draws {:?}", between.tick, between.draws);
                        for difference in between.differences.iter().chain(&between.packets) {
                            eprintln!("    {difference}");
                        }
                    }
                }
            }
            Err(error) => {
                let message = error.to_string();
                let is_untranslated = message.contains(UNTRANSLATED_STOP);
                if stops == Stops::Reported && is_untranslated {
                    stopped += 1;
                } else {
                    failed += 1;
                }
                eprintln!("{name}: tick {tick}: {message}");
            }
        }
        replayed += 1;
    }
    drop(previous);
    samples.finish()?;
    eprintln!(
        "{name}: {replayed} replayed, {failed} differ, {stopped} stopped where the translation ends, {skipped} skipped (a game timer due)"
    );
    assert_eq!(failed, 0, "the time between two ticks differs");
    assert!(replayed > 0 || evidence::skipped(), "no ticks");
    Ok(())
}

/// The respawn of a match on a local private lobby server through the
/// server's respawn queue (the model `"v2"`): from the globals the frame
/// left at the last tick the local player is dead, the queue's answer
/// `"k"` arrives in the next tick's packets (`target/mp-net1/frames.jsonl`),
/// the connection handles it, the timer of its search runs in the stage's
/// timer listener with the draws the trace holds before the next tick's
/// frame, and the globals are those of the next tick's frame at its entry
/// ([`replay_between`]).
///
/// Ignored by default: it reads the local capture. Run with `--ignored`.
#[test]
#[ignore = "reads the local match capture target/mp-net1; run with --ignored"]
fn replay_respawn_queue_answer() -> ReplayResult<()> {
    let Some((mut samples, trace, frames, inputs)) = match_network(MATCH_NETWORK_ROOT)? else {
        return Ok(());
    };
    let mut replayed = 0;
    let mut previous: Option<Value> = None;
    for sample in &mut samples {
        let after_sample = sample?;
        let Some(before_sample) = previous.replace(after_sample) else {
            continue;
        };
        let (before, Some(after)) = (&before_sample, previous.as_ref()) else {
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
        let between = replay_between(before, after, &trace, (&frames, &inputs))?
            .ok_or("a game timer is due")?;
        eprintln!(
            "replay_respawn_queue_answer: tick {tick}, draws {:?}, {} differences",
            between.draws,
            between.differences.len()
        );
        for difference in between.differences.iter().chain(&between.packets) {
            eprintln!("    {difference}");
        }
        assert!(
            between.differences.is_empty() && between.packets.is_empty() && between.draws.1 == 0,
            "the respawn differs"
        );
        replayed += 1;
    }
    drop(previous);
    samples.finish()?;
    assert!(
        replayed > 0 || evidence::skipped(),
        "no respawn through the queue"
    );
    Ok(())
}
