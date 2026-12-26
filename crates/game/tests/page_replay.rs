//! The window's own path replays a player's recording: the page around
//! the game ([`pb2_game::page`], which the desktop window runs) gets the
//! recording's raw tasks in order from page load, each animation frame
//! callback, timer and input event with the `Date.now()` values the page
//! read during it, and every tick it runs is compared bit for bit with
//! the whole-frame sample the original took at that tick.
//!
//! `tools/oracle/page-tasks.ts` lists the tasks of the recording
//! (`PB2_PAGE_RECORDING`, by default
//! `inventory/recordings/pb2ml/2026-12-24_03-12-08_c7a.pb2ml`) and the
//! samples are those `tools/oracle/replay-load.ts` took of its replay from
//! page load (`PB2_PAGE_SAMPLES`, by default `target/pb2ml-v8/c7a-samples`,
//! read one segment at a time by `replay-values.ts`).
//!
//! The page starts as the recorded page did: its save's settings, then
//! from page load each animation frame runs the page's two callbacks
//! ([`pb2_game::page::main_loop::tick_frame`] and
//! [`pb2_game::page::main_loop::render_frame`]), each pointer move and
//! window size goes to the page's handlers. The menus and the level's
//! start, which this crate does not draw, run before the recording's
//! first tick: there the game is loaded from the first tick's sample, at
//! its frame handler's entry, and from then on the game is never loaded
//! again. Keys, buttons, pointer moves and the game's own timeouts reach
//! the page's handlers in the order the browser dispatched them, the
//! clock gives each task its recorded reads in order, and the random
//! draws of each tick are the recorded ones.
//!
//! For every animation frame the test checks that the page ticks exactly
//! where the recorded page did (a recorded tick callback that read the
//! clock more than once ran a tick); for every recorded tick, that its
//! frame handler read the recorded clock values and no other, that the
//! game's `mouseX` and `mouseY` are the recorded ones, that it used every
//! recorded draw, and that every global the sample holds is equal.
//!
//! One input is read from state the page samples do not hold: Q (with
//! `Q_KEY_ACTION` 1) goes back through the weapon slots the player chose
//! last, a page global the page keeps from page load on (`[0]` then) and
//! the frame never reads. The recorded page had played a level before the
//! recording's first tick, whose ticks have no samples, so that list at
//! the first tick comes from a sample that records it
//! ([`SLOT_SAMPLES`]: the oracle's replay from page load, which plays
//! that level too, sampled at the first tick). Without it, a tick after a
//! Q press that differs is listed apart and loads the next sample; any
//! other difference fails. Each later reload of the game from a sample
//! takes the list that sample holds, if it holds one.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

#[expect(dead_code, reason = "The reader here is spawned, not waited on")]
mod evidence;
mod names;
#[expect(
    dead_code,
    unused_imports,
    reason = "The whole-frame harness serves replay_on_enter_frame too"
)]
mod whole_frame;

use pb2_game::contact::{Event, Events, State};
use pb2_game::main_timeline::PageTimeoutCall;
use pb2_game::page::main_loop::{render_frame, tick_frame};
use pb2_game::page::settings::{SaveData, SaveValue, load_settings};
use pb2_game::page::{Game, Page, PageHost, PendingTimeout};
use serde_json::Value;
use std::collections::VecDeque;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use whole_frame::{ReplayResult, field, flag, number, object};

/// The recording replayed without `PB2_PAGE_RECORDING`.
const RECORDING: &str = "inventory/recordings/pb2ml/2026-12-24_03-12-08_c7a.pb2ml";

/// Its samples without `PB2_PAGE_SAMPLES`.
const SAMPLES: &str = "target/pb2ml-v8/c7a-samples";

/// Samples of the recording that record the weapon slot order, which the
/// samples of [`SAMPLES`] were taken before the sampler read, without
/// `PB2_PAGE_SLOT_SAMPLES`: a replay from page load sampled at its first
/// tick (`PB2_SCOPE=whole PB2_SNAPSHOTS=1 PB2_SAMPLE_RANGE=0-1
/// tools/oracle/replay-load.ts`).
const SLOT_SAMPLES: &str = "target/pb2ml-slot-order/c7a";

/// The heap `replay-values.ts` gets for one segment of samples.
const SCRIPT_HEAP: &str = "--max-old-space-size=16384";

/// Most differences listed for one failed tick.
const DIFFERENCES_SHOWN: usize = 60;

/// Most failed ticks listed.
const FAILURES_SHOWN: usize = 20;

/// The global the error log of the game is sampled under.
const ERROR_LOG: &str = "@error_log";

/// Lines the error log keeps.
const ERROR_LOG_LIMIT: usize = 32;

/// The line the game loop's `catch` puts in the error log.
const FRAME_ERROR_LINE: &str = "Level logic error: Some level objects or logic have caused error within game loop, Engine Error: ";

/// The error lines of the tick's events, as
/// `replay_on_enter_frame.rs` takes them: the exception's text, which
/// this crate does not model, is taken from the recorded line that starts
/// with the line's known part.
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

/// The page's input tags of the recording format (tools/oracle/recording.ts).
const KEY_DOWN: u64 = 1;
const KEY_UP: u64 = 2;
const POINTER_MOVE: u64 = 3;
const MOUSE_DOWN: u64 = 4;
const MOUSE_UP: u64 = 5;
const VIEW: u64 = 13;

/// The Q key's `keyCode`.
const SWITCH_BACK_KEY: u32 = 81;

/// An input entry's flag: the recorder's console took the event.
const APP_TOOK: u64 = 1 << 5;

/// The repository's root.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The path of the variable `name`, or `default` under the root.
fn path_of(name: &str, default: &str) -> PathBuf {
    std::env::var_os(name).map_or_else(|| root().join(default), PathBuf::from)
}

/// The tasks of the recording, by `page-tasks.ts`.
fn tasks(recording: &Path) -> ReplayResult<Vec<Value>> {
    let output = Command::new("node")
        .current_dir(root())
        .arg("tools/oracle/page-tasks.ts")
        .arg(recording)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)?
        .lines()
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

/// The sampled segments under `root`, by their first tick.
fn segments(root: &Path) -> ReplayResult<Vec<(u64, PathBuf)>> {
    let mut found = Vec::new();
    for run in std::fs::read_dir(root)? {
        let samples = run?.path().join("samples");
        let Ok(entries) = std::fs::read_dir(&samples) else {
            continue;
        };
        for entry in entries {
            let path = entry?.path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            let first = name.split('-').next().and_then(|first| first.parse().ok());
            if let (Some(first), true) = (first, path.join("manifest.json").exists()) {
                found.push((first, path));
            }
        }
    }
    found.sort();
    found.dedup_by_key(|(first, _)| *first);
    Ok(found)
}

/// The samples of the segments in tick order, read one segment at a time.
struct Samples {
    segments: VecDeque<(u64, PathBuf)>,
    reader: Option<(Child, std::io::Lines<std::io::BufReader<ChildStdout>>)>,
    waiting: std::collections::BTreeMap<u64, Value>,
}

impl Samples {
    fn new(segments: Vec<(u64, PathBuf)>) -> Self {
        Self {
            segments: segments.into(),
            reader: None,
            waiting: std::collections::BTreeMap::new(),
        }
    }

    /// The sample of `tick`, `None` past the samples.
    fn take(&mut self, tick: u64) -> ReplayResult<Option<Value>> {
        loop {
            if let Some(sample) = self.waiting.remove(&tick) {
                return Ok(Some(sample));
            }
            if self.reader.is_none() {
                let Some((_, segment)) = self.segments.pop_front() else {
                    return Ok(None);
                };
                let mut child = Command::new("node")
                    .current_dir(root())
                    .env("PB2_INPUT_SCRIPT_ROOT", &segment)
                    .arg(SCRIPT_HEAP)
                    .arg("tools/oracle/replay-values.ts")
                    .arg("on_enter_frame")
                    .arg("input-script")
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()?;
                let stdout = child.stdout.take().ok_or("no output of replay-values.ts")?;
                self.reader = Some((child, std::io::BufReader::new(stdout).lines()));
            }
            let Some((child, lines)) = &mut self.reader else {
                continue;
            };
            let Some(line) = lines.next() else {
                child.wait()?;
                self.reader = None;
                continue;
            };
            let sample = names::readable(serde_json::from_str(&line?)?)?;
            let found = sample.get("tick").and_then(Value::as_u64).ok_or("tick")?;
            if found >= tick {
                self.waiting.insert(found, sample);
            }
        }
    }
}

/// The host of the page in the replay: each task's recorded reads, the
/// tick's recorded draws.
#[derive(Debug, Default)]
struct RecordedHost {
    /// The reads of the running task not given yet.
    dates: VecDeque<f64>,
    /// The last value given.
    last: f64,
    /// Reads the page made past the task's recorded ones.
    overread: usize,
    /// The draws and `performance.now()` reads of the next frame handler.
    armed: Option<(VecDeque<f64>, VecDeque<f64>)>,
    /// The reads the frame handler made, while it runs.
    frame_reads: Option<Vec<f64>>,
    /// The frame handler's reads and events, once it ended.
    ended: Option<(Vec<f64>, Events)>,
    /// The frame handler is running.
    frames: u64,
}

impl RecordedHost {
    /// Start a task with its recorded reads.
    fn begin(&mut self, task: &Value) -> ReplayResult<()> {
        self.dates = task
            .get("dates")
            .and_then(Value::as_array)
            .ok_or("dates")?
            .iter()
            .map(|value| value.as_f64().ok_or("a date"))
            .collect::<Result<_, _>>()?;
        Ok(())
    }
}

impl PageHost for RecordedHost {
    fn date_now(&mut self) -> f64 {
        match self.dates.pop_front() {
            Some(value) => self.last = value,
            None => self.overread += 1,
        }
        if let Some(reads) = &mut self.frame_reads {
            reads.push(self.last);
        }
        self.last
    }

    fn timer_now(&mut self) -> f64 {
        self.last
    }

    fn supply(&mut self, state: &mut State) {
        if let Some((draws, performance)) = self.armed.take() {
            state.draws = draws;
            state.performance_reads = performance;
        }
    }

    fn frame_handler_starts(&mut self, _game: &Game) {
        self.frame_reads = Some(Vec::new());
    }

    fn frame_handler_ended(&mut self, events: Events) {
        self.frames += 1;
        let reads = self.frame_reads.take().unwrap_or_default();
        self.ended = Some((reads, events));
    }

    fn draw(&mut self, _game: &Game, _time: f64) {
        while self.dates.len() > 1 {
            self.dates.pop_front();
        }
    }
}

/// The save's values as the page holds them.
fn save_data(save: &Value) -> SaveData {
    let Some(data) = save.get("data").and_then(Value::as_object) else {
        return SaveData::new();
    };
    data.iter()
        .map(|(key, value)| {
            let held = match value {
                Value::Null => SaveValue::Null,
                Value::Bool(flag) => SaveValue::Boolean(*flag),
                Value::Number(number) => SaveValue::Number(number.as_f64().unwrap_or(f64::NAN)),
                Value::String(text) => SaveValue::Text(text.clone()),
                Value::Array(_) | Value::Object(_) => SaveValue::Object(value.to_string()),
            };
            (key.clone(), held)
        })
        .collect()
}

/// A field of a task as a number.
fn task_number(task: &Value, name: &str) -> ReplayResult<f64> {
    Ok(field(task, name)?.as_f64().ok_or(name.to_owned())?)
}

/// Load the game from `sample`'s input, at its frame handler's entry:
/// the frame handler listens, as it runs. The settings come from the save
/// as the page loaded them (`Q_KEY_ACTION` is read by the Q key only, so
/// no sample of the frame holds it); a value the sample holds wins.
fn load_game(page: &mut Page, sample: &Value) -> ReplayResult<()> {
    let input = object(field(field(sample, "input")?, "globals")?)?;
    let mut loaded = whole_frame::Game::default();
    let mut save = page.save.clone();
    let mut settings = page.settings;
    load_settings(&mut save, &mut loaded.state, &mut settings);
    whole_frame::load(&mut loaded, input)?;
    whole_frame::hud::load_trail(&mut loaded.state, input)?;
    let timeouts = std::mem::take(&mut page.game.timeouts);
    loaded.state.quick_save = std::mem::take(&mut page.game.state.quick_save);
    keep_unsampled_panels(&mut loaded.state, &page.game.state, input);
    loaded.state.main_timeline.page_guard_restarted =
        page.game.state.main_timeline.page_guard_restarted;
    page.game = Game {
        state: loaded.state,
        world: loaded.world,
        level: loaded.level,
        timeouts,
    };
    page.game.state.main_timeline.listeners.enter_frame = true;
    page.game.state.main_timeline.listeners.mouse_down = true;
    page.game.state.main_timeline.listeners.mouse_up = true;
    Ok(())
}

/// The level's panels the samples do not record, which the key and mouse
/// handlers read: the log panel, the pause panel and `hud_root`. They keep
/// the page's values; before the first tick, the values the level's start
/// leaves (the HUD makes the log panel hidden, and the level start hides
/// the pause panel and `hud_root`).
fn keep_unsampled_panels(
    loaded: &mut pb2_game::contact::State,
    page: &pb2_game::contact::State,
    input: &serde_json::Map<String, Value>,
) {
    if !input.contains_key("@log_panel") {
        loaded.main_timeline.mp_logs_shown = page.main_timeline.mp_logs_shown.or(Some(false));
    }
    if !input.contains_key("@pause_panel") {
        loaded.esc_menu.pause_panel_shown = page.esc_menu.pause_panel_shown;
    }
    if !input.contains_key("@hud_root") {
        loaded.esc_menu.hud_root_shown = page.esc_menu.hud_root_shown;
    }
}

/// The weapon slot order the page held at `tick`, from a sample of
/// [`SLOT_SAMPLES`] that records it; `None` where none does.
fn slot_order(tick: u64) -> ReplayResult<Option<Vec<f64>>> {
    let root = path_of("PB2_PAGE_SLOT_SAMPLES", SLOT_SAMPLES);
    if !root.exists() {
        return Ok(None);
    }
    let mut samples = Samples::new(segments(&root)?);
    let Some(found) = samples.take(tick)? else {
        return Ok(None);
    };
    let input = object(field(field(&found, "input")?, "globals")?)?;
    input
        .get("weapon_slot_order")
        .map(|order| {
            order
                .as_array()
                .ok_or("weapon_slot_order")?
                .iter()
                .map(number)
                .collect::<ReplayResult<Vec<f64>>>()
        })
        .transpose()
}

/// The recorded draws and `performance.now()` reads of `sample`.
fn draws_of(sample: &Value) -> ReplayResult<(VecDeque<f64>, VecDeque<f64>)> {
    let draws = field(sample, "draws")?
        .as_array()
        .ok_or("draws")?
        .iter()
        .map(number)
        .collect::<ReplayResult<_>>()?;
    let performance = match sample.get("performance") {
        Some(Value::Array(list)) => list.iter().map(number).collect::<ReplayResult<_>>()?,
        _ => VecDeque::new(),
    };
    Ok((draws, performance))
}

/// The differences of the game after tick `sample` from the sample's
/// output.
fn compare(
    page: &mut Page,
    sample: &Value,
    reads: &[f64],
    events: &Events,
) -> ReplayResult<Vec<String>> {
    let input = object(field(field(sample, "input")?, "globals")?)?;
    let expected = object(field(field(sample, "output")?, "globals")?)?;
    let mut found = Vec::new();
    let recorded_mouse = (
        input.get("mouseX").map(number).transpose()?.unwrap_or(0.0),
        input.get("mouseY").map(number).transpose()?.unwrap_or(0.0),
    );
    if page.pointer.stage_mouse != recorded_mouse {
        found.push(format!(
            "mouse: page {:?}, recorded {recorded_mouse:?}",
            page.pointer.stage_mouse
        ));
    }
    if let Some(Value::Array(clocks)) = sample.get("clocks") {
        let recorded: Vec<f64> = clocks.iter().map(number).collect::<ReplayResult<_>>()?;
        if recorded != reads {
            found.push(format!(
                "clock reads: {} made, {} recorded",
                reads.len(),
                recorded.len()
            ));
        }
    }
    let left = page.game.state.draws.len();
    if left > 0 {
        found.push(format!("{left} draws left"));
    }
    let mut game = whole_frame::Game {
        state: std::mem::take(&mut page.game.state),
        world: std::mem::take(&mut page.game.world),
        level: std::mem::take(&mut page.game.level),
    };
    let mut wanted = expected.clone();
    wanted.retain(|key, _| !whole_frame::FRAME_LOCALS.contains(&key.as_str()));
    let wanted = Value::Object(wanted);
    let dumped = whole_frame::dump(&mut game, input, expected, events);
    page.game.state = game.state;
    page.game.world = game.world;
    page.game.level = game.level;
    let mut actual = Value::Object(dumped?);
    whole_frame::display::apply_display(events, input, &mut actual, &wanted);
    whole_frame::screens::apply_screens(events, &page.game.state, &mut actual, &wanted);
    whole_frame::hud::apply_trail(&page.game.state, &mut actual);
    whole_frame::sound::apply_sounds(events, input, &mut actual, &wanted)?;
    whole_frame::mix::apply_loop_sounds(events, input, &mut actual, &wanted)?;
    whole_frame::subjects::apply_subjects(&page.game.state, &mut actual);
    whole_frame::riders::apply_riders(&page.game.world, &mut actual);
    log_action_errors(events, &mut actual, &wanted)?;
    carry_switches(&actual, &mut page.game.level)?;
    found.extend(whole_frame::differences(
        &wanted,
        &actual,
        DIFFERENCES_SHOWN,
    ));
    found.extend(whole_frame::sound::stranded_difference(
        &page.game.state,
        expected,
    ));
    Ok(found)
}

/// The region buttons' animation is the display's
/// ([`Event::AnimateRegionButton`]): the harness animates the dumped
/// clips as the drawing does, and the game keeps those values for the
/// next tick, as the page's clips keep theirs.
fn carry_switches(
    actual: &Value,
    level: &mut pb2_game::map_load::level::Level,
) -> ReplayResult<()> {
    let Some(regions) = actual.get("regions").and_then(Value::as_array) else {
        return Ok(());
    };
    for (region, record) in regions.iter().zip(level.regions.iter_mut()) {
        let (Some(clip), Some(switch)) = (region.get("mc"), record.switch.as_mut()) else {
            continue;
        };
        switch.float_frame = number(field(clip, "float_frame")?)?;
        switch.switch_state = number(field(clip, "@switch_state")?)?;
        switch.frame = number(field(clip, "current_frame")?)?;
    }
    Ok(())
}

/// What the replay found.
#[derive(Debug, Default)]
struct Tally {
    ticks: u64,
    passed: u64,
    failed: Vec<(u64, String)>,
    /// Ticks after a Q press that differ (see the module's doc).
    switched_back: Vec<(u64, String)>,
    schedule: Vec<String>,
    frames: u64,
    inputs: u64,
    timeouts: u64,
}

/// The page's ticks of the recording match the original's.
#[test]
#[ignore = "reads a local recording and its samples (about 1.4 GB); run with --ignored"]
fn the_page_replays_a_recording() -> ReplayResult<()> {
    let recording = path_of("PB2_PAGE_RECORDING", RECORDING);
    let samples_root = path_of("PB2_PAGE_SAMPLES", SAMPLES);
    for required in [&recording, &samples_root] {
        if !required.exists() {
            evidence::record(&format!(
                "the_page_replays_a_recording skipped: missing {}\n",
                required.display()
            ))?;
            return Ok(());
        }
    }
    let tasks = tasks(&recording)?;
    let mut samples = Samples::new(segments(&samples_root)?);
    let mut page = Page::default();
    let save = tasks.first().ok_or("no save")?;
    page.save = save_data(save);
    load_settings(&mut page.save, &mut page.game.state, &mut page.settings);
    load_settings(&mut page.save, &mut page.game.state, &mut page.settings);
    let mut host = RecordedHost::default();
    pb2_game::page::main_loop::start(&mut page, &mut host);
    let mut tally = Tally::default();
    let last_tick = std::env::var("PB2_PAGE_LAST_TICK")
        .ok()
        .and_then(|text| text.parse::<u64>().ok());
    let mut is_playing = false;
    let mut is_reloaded = false;
    let mut keys_since_tick: Vec<u32> = Vec::new();
    for (index, task) in tasks.iter().enumerate().skip(1) {
        host.begin(task)?;
        let kind = field(task, "kind")?.as_str().unwrap_or("");
        match kind {
            "frame" => {
                tally.frames += 1;
                let is_tick_callback = field(task, "callback")?.as_str() == Some("tick");
                if !is_tick_callback {
                    render_frame(&mut page, &mut host).map_err(|stop| format!("{stop:?}"))?;
                    continue;
                }
                let recorded_tick = task.get("tick").and_then(Value::as_u64);
                if recorded_tick.is_some_and(|tick| last_tick.is_some_and(|last| tick > last)) {
                    break;
                }
                let recorded_reads = host.dates.len();
                let mut sample = None;
                if let Some(tick) = recorded_tick {
                    let found = samples.take(tick)?.ok_or("no sample")?;
                    if !flag(field(&found, "complete")?)? {
                        return Err(format!("sample {tick} is incomplete").into());
                    }
                    if !is_playing || is_reloaded {
                        load_game(&mut page, &found)?;
                        if !is_playing {
                            if let Some(order) = slot_order(tick)? {
                                page.game.state.weapon_slot_order = order;
                            }
                            page.game.timeouts.push(PendingTimeout {
                                due: f64::INFINITY,
                                delay: pb2_game::badge::LEVEL_BADGE_DELAY,
                                call: PageTimeoutCall::AwardLevelBadge,
                            });
                        }
                        is_playing = true;
                        is_reloaded = false;
                    }
                    host.armed = Some(draws_of(&found)?);
                    sample = Some((tick, found));
                }
                let next_before = page.main_loop.next_tick;
                let frames_before = host.frames;
                let ticked = tick_frame(&mut page, &mut host);
                let has_ticked = page.main_loop.next_tick.to_bits() != next_before.to_bits();
                let recorded_ticked = recorded_reads > 1;
                if has_ticked != recorded_ticked {
                    tally.schedule.push(format!(
                        "task {index}: the page ticked: {has_ticked}, the recorded page ticked: {recorded_ticked}"
                    ));
                }
                if let Err(stop) = ticked {
                    return Err(format!("task {index}: the page stopped: {stop:?}").into());
                }
                let Some((tick, found)) = sample else {
                    if is_playing && host.frames != frames_before {
                        tally.schedule.push(format!(
                            "task {index}: a frame handler ran with no recorded tick"
                        ));
                    }
                    continue;
                };
                tally.ticks += 1;
                let Some((reads, events)) = host.ended.take() else {
                    tally
                        .failed
                        .push((tick, String::from("the frame handler did not run")));
                    is_reloaded = true;
                    continue;
                };
                let found_differences = compare(&mut page, &found, &reads, &events)?;
                let pressed_q = keys_since_tick.contains(&SWITCH_BACK_KEY);
                keys_since_tick.clear();
                if found_differences.is_empty() {
                    tally.passed += 1;
                } else if pressed_q {
                    tally
                        .switched_back
                        .push((tick, found_differences.join("\n    ")));
                    is_reloaded = true;
                } else {
                    tally.failed.push((tick, found_differences.join("\n    ")));
                    is_reloaded = true;
                }
            }
            "timeout" => {
                if !is_playing {
                    continue;
                }
                let delay = task_number(task, "delay")?;
                if let Some(at) = page
                    .game
                    .timeouts
                    .iter()
                    .position(|pending| pending.delay.to_bits() == delay.to_bits())
                {
                    tally.timeouts += 1;
                    page.run_timeout(at, &mut host)
                        .map_err(|stop| format!("task {index}: timeout: {stop:?}"))?;
                }
            }
            "input" => {
                let tag = field(task, "tag")?.as_u64().unwrap_or(0);
                let flags = field(task, "flags")?.as_u64().unwrap_or(0);
                if flags & APP_TOOK != 0 {
                    continue;
                }
                match tag {
                    POINTER_MOVE => pb2_game::page::input::pointer_move(
                        &mut page,
                        task_number(task, "pageX")?,
                        task_number(task, "pageY")?,
                    ),
                    VIEW => pb2_game::page::input::resize(
                        &mut page,
                        task_number(task, "innerWidth")?,
                        task_number(task, "innerHeight")?,
                    ),
                    KEY_DOWN | KEY_UP | MOUSE_DOWN | MOUSE_UP if is_playing => {
                        tally.inputs += 1;
                        let key_code = u32::try_from(
                            task.get("keyCode").and_then(Value::as_u64).unwrap_or(0),
                        )?;
                        let result = match tag {
                            KEY_DOWN => {
                                keys_since_tick.push(key_code);
                                pb2_game::page::input::key_down(&mut page, &mut host, key_code)
                            }
                            KEY_UP => pb2_game::page::input::key_up(&mut page, &mut host, key_code),
                            MOUSE_DOWN => pb2_game::page::input::mouse_down(&mut page),
                            _ => {
                                pb2_game::page::input::mouse_up(&mut page);
                                Ok(())
                            }
                        };
                        result.map_err(|stop| format!("task {index}: input: {stop:?}"))?;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    for (tick, reason) in tally.failed.iter().take(FAILURES_SHOWN) {
        eprintln!("the_page_replays_a_recording tick {tick}:\n    {reason}");
    }
    for (tick, reason) in tally.switched_back.iter().take(FAILURES_SHOWN) {
        let first = reason.lines().next().unwrap_or("");
        eprintln!("the_page_replays_a_recording tick {tick} after Q: {first}");
    }
    for line in tally.schedule.iter().take(FAILURES_SHOWN) {
        eprintln!("the_page_replays_a_recording schedule: {line}");
    }
    eprintln!(
        "the_page_replays_a_recording: {} animation frames, {} inputs, {} game timeouts; {} ticks: {} passed, {} failed, {} after Q differ; {} schedule differences; {} reads past a task",
        tally.frames,
        tally.inputs,
        tally.timeouts,
        tally.ticks,
        tally.passed,
        tally.failed.len(),
        tally.switched_back.len(),
        tally.schedule.len(),
        host.overread
    );
    assert!(tally.ticks > 0 || evidence::skipped(), "no recorded tick");
    assert!(tally.failed.is_empty(), "ticks differ");
    assert!(tally.schedule.is_empty(), "the schedule differs");
    Ok(())
}
