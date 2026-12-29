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

mod evidence;
mod names;
#[expect(
    dead_code,
    reason = "The sample reader serves replays that read the parsed samples too"
)]
mod sample_reader;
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
use sample_reader::SampleLines;
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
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
    reader: Option<SampleLines>,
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
                let mut command = sample_reader::command(&["on_enter_frame", "input-script"]);
                command.env("PB2_INPUT_SCRIPT_ROOT", &segment);
                self.reader = Some(SampleLines::spawn(command)?);
            }
            let Some(lines) = &mut self.reader else {
                continue;
            };
            let Some(line) = lines.next() else {
                if let Some(ended) = self.reader.take() {
                    ended.finish()?;
                }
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
    load_game_on(page, sample, whole_frame::Game::default())
}

/// [`load_game`] on `base` instead of a new game: the globals the sample
/// does not hold keep `base`'s values.
fn load_game_on(page: &mut Page, sample: &Value, base: whole_frame::Game) -> ReplayResult<()> {
    let input = object(field(field(sample, "input")?, "globals")?)?;
    let mut loaded = base;
    let mut save = page.save.clone();
    let mut settings = page.settings;
    load_settings(&mut save, &mut loaded.state, &mut settings);
    whole_frame::load(&mut loaded, input)?;
    whole_frame::hud::load_trail(&mut loaded.state, input)?;
    let timeouts = std::mem::take(&mut page.game.timeouts);
    loaded.state.quick_save = std::mem::take(&mut page.game.state.quick_save);
    let is_first = page.game.world.mens.is_empty();
    keep_chat_trigger(&mut loaded.level, (!is_first).then_some(&page.game.level));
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

/// The level's chat trigger `user_says_trigger`, which no sample of the
/// frame holds and only a chat line reads: the page's value, or before
/// the first tick the one `LoadMap` sets (-1, no trigger), which the key
/// scenes' maps leave.
fn keep_chat_trigger(
    loaded: &mut pb2_game::map_load::level::Level,
    page: Option<&pb2_game::map_load::level::Level>,
) {
    loaded.user_says_trigger = page.map_or(NO_CHAT_TRIGGER, |level| level.user_says_trigger);
}

/// `user_says_trigger` as `LoadMap` sets it.
const NO_CHAT_TRIGGER: f64 = -1.0;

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
    let performance = if let Some(Value::Array(list)) = sample.get("performance") {
        list.iter().map(number).collect::<ReplayResult<_>>()?
    } else {
        let standing = number(field(sample, "clock")?)?;
        std::iter::repeat_n(standing, STANDING_READS).collect()
    };
    Ok((draws, performance))
}

/// `performance.now()` reads given to a tick whose sample lists none: a
/// sample of the whole frame under virtual time, whose clock stands still
/// while the tick runs. The trigger runner reads it around each action;
/// only the differences of two reads (0) reach the game.
const STANDING_READS: usize = 256;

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

/// The captures of the key scenes (`tools/oracle/input.ts` `menu`,
/// `quicksave`, `tab`, `chat`) and of the songs maps (`maps/test/songs.xml`
/// and `songs_none.xml`, whose triggers set the fade intervals of
/// `custom_song_play`) and of the quick saves and loads while a rocket's
/// barrels break and grenades fly (`maps/test/barrel_break.xml` and
/// `fire_gl.xml`, `tools/oracle/input.ts` `blade_quicksave`) and while the
/// player drives a car and a timer's delay is half counted
/// (`maps/test/quicksave_vehicle.xml`, `drive_quicksave`), every tick
/// sampled whole.
const KEY_SCENES: [&str; 4] = [
    "target/frame-whole-keys",
    "target/logic-whole1",
    "target/logic-whole2",
    "target/logic-whole3",
];

/// The page's `keyCode` of each key name the scenes press
/// (`tools/oracle/input.ts` `virtualCode`).
fn key_code(name: &str) -> ReplayResult<u32> {
    let code = match name {
        "Tab" => 9,
        "Enter" => 13,
        "Escape" => 27,
        "F5" => 116,
        "F9" => 120,
        "Space" => 32,
        letter if letter.len() == 1 => u32::from(letter.as_bytes().first().copied().ok_or("key")?),
        _ => return Err(format!("unknown key {name}").into()),
    };
    Ok(code)
}

/// The `key` of each key name the scenes press, as the oracle sends it
/// (`tools/oracle/input.ts` `transition`): a letter in lower case, a space
/// for `Space`, else the name.
fn key_text(name: &str) -> String {
    match name {
        "Space" => " ".to_owned(),
        letter if letter.len() == 1 => letter.to_lowercase(),
        other => other.to_owned(),
    }
}

/// The host of a key scene: the clock the test sets, the tick's recorded
/// draws, and the state the frame handler starts on, compared with the
/// sample's input.
#[derive(Debug, Default)]
struct SceneHost {
    now: f64,
    armed: Option<(VecDeque<f64>, VecDeque<f64>)>,
    /// The sample whose input the frame handler's start is compared with.
    entry: Option<Value>,
    /// The differences at the frame handler's start.
    entry_differences: Vec<String>,
    frame_reads: Option<Vec<f64>>,
    ended: Option<(Vec<f64>, Events)>,
}

impl PageHost for SceneHost {
    fn date_now(&mut self) -> f64 {
        if let Some(reads) = &mut self.frame_reads {
            reads.push(self.now);
        }
        self.now
    }

    fn timer_now(&mut self) -> f64 {
        self.now
    }

    fn supply(&mut self, state: &mut State) {
        if let Some((draws, performance)) = self.armed.take() {
            state.draws = draws;
            state.performance_reads = performance;
        }
    }

    fn frame_handler_starts(&mut self, game: &Game) {
        self.frame_reads = Some(Vec::new());
        if let Some(sample) = self.entry.take() {
            self.entry_differences = match entry_differences(game, &sample) {
                Ok(found) => found,
                Err(error) => vec![error.to_string()],
            };
        }
    }

    fn frame_handler_ended(&mut self, events: Events) {
        let reads = self.frame_reads.take().unwrap_or_default();
        self.ended = Some((reads, events));
    }

    fn draw(&mut self, _game: &Game, _time: f64) {}
}

/// The differences of the game at the frame handler's start from the
/// sample's input.
fn entry_differences(game: &Game, sample: &Value) -> ReplayResult<Vec<String>> {
    let input = object(field(field(sample, "input")?, "globals")?)?;
    let mut copy = whole_frame::Game {
        state: game.state.clone(),
        world: game.world.clone(),
        level: game.level.clone(),
    };
    let mut wanted = input.clone();
    wanted.retain(|key, _| !whole_frame::FRAME_LOCALS.contains(&key.as_str()));
    let actual = whole_frame::dump(&mut copy, input, input, &Events::default())?;
    Ok(whole_frame::differences(
        &Value::Object(wanted),
        &Value::Object(actual),
        DIFFERENCES_SHOWN,
    ))
}

/// The samples of one scene's capture, in tick order.
fn scene_samples(directory: &Path) -> ReplayResult<Vec<Value>> {
    let mut command = sample_reader::command(&["on_enter_frame", "whole"]);
    command.env("PB2_WHOLE_ROOTS", directory);
    let mut lines = SampleLines::spawn(command)?;
    let mut samples: Vec<Value> = Vec::new();
    for line in &mut lines {
        samples.push(names::readable(serde_json::from_str(&line?)?)?);
    }
    if !lines.finish()? {
        return Ok(Vec::new());
    }
    samples.sort_by_key(|sample| sample.get("tick").and_then(Value::as_u64));
    Ok(samples)
}

/// The keys held during each tick of a scene's trace and the clock at
/// which keys went down or up before a tick.
fn scene_keys(directory: &Path) -> ReplayResult<SceneKeys> {
    let trace_path = std::fs::read_dir(directory)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.extension()
                .is_some_and(|extension| extension == "pb2trace")
        })
        .ok_or("no trace")?;
    let trace: Value = serde_json::from_str(&std::fs::read_to_string(trace_path)?)?;
    let held = field(&trace, "ticks")?
        .as_array()
        .ok_or("ticks")?
        .iter()
        .map(|tick| {
            Ok(field(field(tick, "input")?, "keys")?
                .as_array()
                .ok_or("keys")?
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect())
        })
        .collect::<ReplayResult<_>>()?;
    let primary = field(&trace, "ticks")?
        .as_array()
        .ok_or("ticks")?
        .iter()
        .map(|tick| {
            tick.get("input")
                .and_then(|input| input.get("primary"))
                .and_then(Value::as_bool)
                .unwrap_or(false)
        })
        .collect();
    let clocks = field(&trace, "keyClocks")?
        .as_array()
        .ok_or("keyClocks")?
        .iter()
        .map(|entry| {
            Ok((
                field(entry, "tick")?.as_u64().ok_or("tick")?,
                field(entry, "clock")?.as_f64().ok_or("clock")?,
            ))
        })
        .collect::<ReplayResult<_>>()?;
    let badge_timer = trace
        .get("start")
        .and_then(|start| start.get("loaded"))
        .and_then(|loaded| loaded.get("badgeTimerClock"))
        .and_then(Value::as_f64);
    let counters: Vec<u64> = field(&trace, "ticks")?
        .as_array()
        .ok_or("ticks")?
        .iter()
        .map(|tick| {
            field(field(tick, "expected")?, "counter")?
                .as_u64()
                .ok_or_else(|| "counter".into())
        })
        .collect::<ReplayResult<_>>()?;
    let mut timer_runs = Vec::new();
    for run in trace
        .get("timerRuns")
        .and_then(Value::as_array)
        .ok_or("no timer runs in the trace")?
    {
        let counter = field(run, "counter")?.as_u64().ok_or("counter")?;
        let after = counters
            .iter()
            .position(|found| *found == counter)
            .ok_or("a timer ran outside the ticks")?;
        let call = match field(run, "place")?.as_str() {
            Some("quick_save_timer") => NotedTimer::Call(PageTimeoutCall::QuickSave),
            Some("quick_load_timer") => NotedTimer::Call(PageTimeoutCall::QuickLoad),
            Some("level_badge_timer_run") => NotedTimer::Call(PageTimeoutCall::AwardLevelBadge),
            Some("song_fade_run") => NotedTimer::SongFade(field(run, "id")?.as_f64()),
            _ => return Err("an unknown timer".into()),
        };
        let clock = field(run, "clock")?.as_f64().ok_or("clock")?;
        timer_runs.push((u64::try_from(after)?, call, clock));
    }
    Ok(SceneKeys {
        held,
        primary,
        clocks,
        badge_timer,
        timer_runs,
    })
}

/// What a scene's trace says of its keys and timers.
struct SceneKeys {
    /// The keys held during each tick.
    held: Vec<Vec<String>>,
    /// Whether the left button is held during each tick (`blade`): the
    /// trace presses and lets it go before a tick, where the pointer is.
    primary: Vec<bool>,
    /// The clock at which keys went down or up before a tick.
    clocks: BTreeMap<u64, f64>,
    /// The clock at which the level start set the level badge's timer.
    badge_timer: Option<f64>,
    /// The page's timers the capture saw run, each after the tick it
    /// follows: the tick, the timer and the clock.
    timer_runs: Vec<(u64, NotedTimer, f64)>,
}

/// A timer run the capture noted.
#[derive(Debug, Clone, Copy)]
enum NotedTimer {
    /// A timeout of the page.
    Call(PageTimeoutCall),
    /// A run of the fade interval of `custom_song_play` whose closure
    /// holds this song number (`None` for one that is no number).
    SongFade(Option<f64>),
}

/// The pending timeout a noted run is: the timeout itself, or the fade
/// interval due first whose closure holds the noted song number.
fn noted_index(page: &Page, timer: NotedTimer) -> Option<usize> {
    match timer {
        NotedTimer::Call(call) => page
            .game
            .timeouts
            .iter()
            .position(|pending| pending.call == call),
        NotedTimer::SongFade(id) => page
            .game
            .timeouts
            .iter()
            .enumerate()
            .filter(|(_, pending)| {
                let PageTimeoutCall::SongFade(handle) = pending.call else {
                    return false;
                };
                page.game.state.song_player.fades.iter().any(|fade| {
                    fade.handle == handle && fade.id.map(f64::to_bits) == id.map(f64::to_bits)
                })
            })
            .min_by(|(_, left), (_, right)| left.due.total_cmp(&right.due))
            .map(|(index, _)| index),
    }
}

/// Run the page's pending timeout `timer` as the capture saw it run, at
/// `clock`.
fn run_noted_timeout(
    page: &mut Page,
    host: &mut SceneHost,
    timer: NotedTimer,
    clock: f64,
) -> ReplayResult<()> {
    let index = noted_index(page, timer)
        .ok_or_else(|| format!("{timer:?} ran in the original, none is pending"))?;
    host.now = clock;
    page.run_timeout(index, host)
        .map_err(|stop| format!("timeout {timer:?}: {stop:?}"))?;
    Ok(())
}

/// A game after the page's declarations, which give the globals no sample
/// of the frame holds the values the page starts with (such as
/// `QUICK_SAVE_ENABLED`, which F5 and F9 read). Their draws and clock
/// reads are placeholders: every value they make that the frame reads is
/// in the sample.
fn declared_game() -> ReplayResult<whole_frame::Game> {
    let mut game = whole_frame::Game::default();
    game.state.draws = std::iter::repeat_n(0.0, DECLARATION_DRAWS).collect();
    pb2_game::main_timeline::page::declare_page(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut || 0.0,
    )
    .ok_or("the declarations ran out of draws")?;
    game.state.draws.clear();
    Ok(game)
}

/// The oracle's window (`tools/oracle/whole.ts`, `viewport`).
const ORACLE_VIEW: (f64, f64) = (800.0, 600.0);

/// The page position of the oracle's last pointer event before the level:
/// its last menu click, `400,320` (`tools/oracle/whole.ts` `actions`).
const ORACLE_POINTER: (f64, f64) = (400.0, 320.0);

/// Draws the page's declarations may take.
const DECLARATION_DRAWS: usize = 64;

/// One key scene: the game is loaded from its first tick's sample (with
/// the level badge's timer pending, which the level start set before it);
/// from then on, before each tick, the keys the capture pressed or let go
/// reach the page's handlers at the clock the capture noted (the sample
/// records their draws with the tick's: they take the first), each tick runs
/// through
/// the page's tick callback on the tick's recorded clock and draws, then
/// its drawing callback at the same moment, as one animation frame, and
/// the page's timers the capture saw run after it (the quick save's, the
/// quick load's, the level badge's) run then, at the clock it noted: under
/// virtual time a timer may run past its due time. The
/// state at each frame handler's start is compared with the sample's
/// input and its end with the sample's output.
fn replay_key_scene(directory: &Path) -> ReplayResult<(u64, Vec<String>)> {
    let samples = scene_samples(directory)?;
    if samples.is_empty() {
        return Ok((0, Vec::new()));
    }
    let SceneKeys {
        held,
        primary,
        clocks,
        badge_timer,
        timer_runs,
    } = scene_keys(directory)?;
    let mut page = Page {
        save: SaveData::from([("plays".to_owned(), SaveValue::Number(1.0))]),
        ..Page::default()
    };
    let mut host = SceneHost::default();
    let declared = declared_game()?;
    let mut failures = Vec::new();
    let mut passed = 0;
    let mut reload = false;
    for (index, sample) in samples.iter().enumerate() {
        let tick = sample.get("tick").and_then(Value::as_u64).ok_or("tick")?;
        let clock = number(field(sample, "clock")?)?;
        if index == 0 || reload {
            reload = false;
            load_game_on(&mut page, sample, declared.clone())?;
            pb2_game::page::input::resize(&mut page, ORACLE_VIEW.0, ORACLE_VIEW.1);
            page.pointer.page_position = ORACLE_POINTER;
            page.pointer.has_moved = false;
            let input = object(field(field(sample, "input")?, "globals")?)?;
            page.pointer.stage_mouse = (
                input.get("mouseX").map(number).transpose()?.unwrap_or(0.0),
                input.get("mouseY").map(number).transpose()?.unwrap_or(0.0),
            );
            if let Some(set_at) = badge_timer
                && index == 0
            {
                page.game.timeouts.push(PendingTimeout {
                    due: set_at + pb2_game::badge::LEVEL_BADGE_DELAY,
                    delay: pb2_game::badge::LEVEL_BADGE_DELAY,
                    call: PageTimeoutCall::AwardLevelBadge,
                });
            }
        } else {
            if let Some(at) = clocks.get(&tick) {
                host.now = *at;
                host.armed = Some(draws_of(sample)?);
                let before = held
                    .get(usize::try_from(tick - 1)?)
                    .cloned()
                    .unwrap_or_default();
                let after = held
                    .get(usize::try_from(tick)?)
                    .cloned()
                    .unwrap_or_default();
                for name in before.iter().filter(|name| !after.contains(name)) {
                    pb2_game::page::input::key_up(&mut page, &mut host, key_code(name)?)
                        .map_err(|stop| format!("tick {tick}: key up {name}: {stop:?}"))?;
                }
                for name in after.iter().filter(|name| !before.contains(name)) {
                    let press = pb2_game::chat_input::KeyPress {
                        code: key_code(name)?,
                        key: Some(key_text(name)),
                        ctrl: false,
                    };
                    pb2_game::page::input::key_press(&mut page, &mut host, &press)
                        .map_err(|stop| format!("tick {tick}: key down {name}: {stop:?}"))?;
                }
            }
            let was_held = primary
                .get(usize::try_from(tick - 1)?)
                .copied()
                .unwrap_or(false);
            let is_held = primary
                .get(usize::try_from(tick)?)
                .copied()
                .unwrap_or(false);
            if is_held && !was_held {
                pb2_game::page::input::mouse_down(&mut page)
                    .map_err(|stop| format!("tick {tick}: mouse down: {stop:?}"))?;
            }
            if was_held && !is_held {
                pb2_game::page::input::mouse_up(&mut page);
            }
            host.entry = Some(sample.clone());
        }
        host.now = clock;
        if host.armed.is_none() && !clocks.contains_key(&tick) {
            host.armed = Some(draws_of(sample)?);
        }
        page.main_loop.next_tick = f64::NEG_INFINITY;
        if let Err(stop) = tick_frame(&mut page, &mut host) {
            failures.push(format!("tick {tick}: the page stopped: {stop:?}"));
            host.ended = None;
            reload = true;
            continue;
        }
        let (reads, events) = host.ended.take().ok_or("the frame handler did not run")?;
        let mut found = std::mem::take(&mut host.entry_differences)
            .into_iter()
            .map(|difference| format!("entry {difference}"))
            .collect::<Vec<_>>();
        found.extend(compare(&mut page, sample, &reads, &events)?);
        if let Err(stop) = render_frame(&mut page, &mut host) {
            found.push(format!("the drawing stopped: {stop:?}"));
        }
        for (_, call, at) in timer_runs.iter().filter(|(after, _, _)| *after == tick) {
            if let Err(error) = run_noted_timeout(&mut page, &mut host, *call, *at) {
                found.push(error.to_string());
            }
        }
        if found.is_empty() {
            passed += 1;
        } else {
            failures.push(format!("tick {tick}:\n    {}", found.join("\n    ")));
            reload = true;
        }
    }
    Ok((passed, failures))
}

/// The key scenes replay through the page bit for bit: Escape opens and
/// closes the menu, F5 saves, F9 loads (twice within its delay: an
/// earlier save), and Tab hands the control to an ally with casual rules;
/// the songs scenes run each fade interval where the capture saw it run.
#[test]
fn the_page_replays_the_key_scenes() -> ReplayResult<()> {
    let mut directories: Vec<PathBuf> = Vec::new();
    for scenes in KEY_SCENES {
        let scenes_root = root().join(scenes).join("30-full");
        if !scenes_root.exists() {
            evidence::record(&format!(
                "the_page_replays_the_key_scenes skipped: missing {}\n",
                scenes_root.display()
            ))?;
            continue;
        }
        let mut found: Vec<PathBuf> = std::fs::read_dir(&scenes_root)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect();
        found.sort();
        directories.extend(found);
    }
    let mut failed = Vec::new();
    for directory in directories {
        let (passed, failures) = replay_key_scene(&directory)?;
        eprintln!(
            "the_page_replays_the_key_scenes {}: {passed} passed, {} failed",
            directory.display(),
            failures.len()
        );
        for failure in failures.iter().take(FAILURES_SHOWN) {
            eprintln!("  {failure}");
        }
        failed.extend(failures);
    }
    assert!(failed.is_empty(), "{} ticks differ", failed.len());
    Ok(())
}

/// The recording of the chat's commands played as an input script on a
/// campaign level with every level passed (`tools/oracle/pb2ml-scripts.ts`
/// `cheats`), without `PB2_KEY_SCRIPT_RECORDING`.
const KEY_SCRIPT_RECORDING: &str = "target/logic-cheats/rec/recording.pb2ml";

/// The runs and samples of that input script, without
/// `PB2_KEY_SCRIPT_SAMPLES`.
const KEY_SCRIPT_SAMPLES: &str = "target/logic-cheats";

/// The key events given before each tick of an input script, by tick
/// (`tools/oracle/script-keys.ts`).
fn script_keys(recording: &Path) -> ReplayResult<Vec<(u64, Vec<Value>)>> {
    let output = Command::new("node")
        .current_dir(root())
        .arg("tools/oracle/script-keys.ts")
        .arg(recording)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)?
        .lines()
        .map(|line| {
            let row: Value = serde_json::from_str(line)?;
            if row.get("other").is_some() {
                return Err("a tick with input other than keys".into());
            }
            let tick = field(&row, "tick")?.as_u64().ok_or("tick")?;
            let keys = field(&row, "keys")?.as_array().ok_or("keys")?.clone();
            Ok((tick, keys))
        })
        .collect()
}

/// The draws the input handlers made before each tick of the script's
/// first run (`input.between` of its trace), by tick.
fn between_draws(samples_root: &Path) -> ReplayResult<Vec<VecDeque<f64>>> {
    let trace: Value = serde_json::from_str(&std::fs::read_to_string(
        samples_root.join("script/runs/first/input.pb2trace"),
    )?)?;
    field(&trace, "ticks")?
        .as_array()
        .ok_or("ticks")?
        .iter()
        .map(|tick| {
            field(field(tick, "input")?, "between")?
                .as_array()
                .ok_or("between")?
                .iter()
                .map(|draw| {
                    let text = draw.as_str().ok_or("a draw")?;
                    let bits = text.rsplit(' ').next().ok_or("a draw's bits")?;
                    Ok(f64::from_bits(u64::from_str_radix(bits, 16)?))
                })
                .collect()
        })
        .collect()
}

/// An input script replays through the page from its first sampled tick:
/// before each tick the keys the page got reach its handlers (with the
/// draws they made, at the last tick's clock), the tick runs through the
/// page's tick callback on the tick's recorded clock and draws, then its
/// drawing callback; the state at each frame handler's start is compared
/// with the sample's input and its end with the sample's output. The
/// chat's commands of the `cheats` script on c1a: god, give all, skin 5,
/// skin enemies 3 and grow, each typed and sent with Enter.
#[test]
#[ignore = "reads a local input script and its samples; run with --ignored"]
fn the_page_replays_the_keys_of_an_input_script() -> ReplayResult<()> {
    let recording = path_of("PB2_KEY_SCRIPT_RECORDING", KEY_SCRIPT_RECORDING);
    let samples_root = path_of("PB2_KEY_SCRIPT_SAMPLES", KEY_SCRIPT_SAMPLES);
    for required in [&recording, &samples_root] {
        if !required.exists() {
            evidence::record(&format!(
                "the_page_replays_the_keys_of_an_input_script skipped: missing {}\n",
                required.display()
            ))?;
            return Ok(());
        }
    }
    let keys: BTreeMap<u64, Vec<Value>> = script_keys(&recording)?.into_iter().collect();
    let draws = between_draws(&samples_root)?;
    let mut samples = Samples::new(segments(&samples_root)?);
    let mut page = Page {
        save: SaveData::from([("plays".to_owned(), SaveValue::Number(1.0))]),
        ..Page::default()
    };
    let mut host = SceneHost::default();
    let declared = declared_game()?;
    let mut passed = 0;
    let mut failures = Vec::new();
    let mut last_clock = None;
    let mut tick = 0;
    while let Some(sample) = samples.take(tick)? {
        let clock = number(field(&sample, "clock")?)?;
        match last_clock {
            None => {
                load_game_on(&mut page, &sample, declared.clone())?;
                pb2_game::page::input::resize(&mut page, ORACLE_VIEW.0, ORACLE_VIEW.1);
                page.pointer.page_position = ORACLE_POINTER;
                page.pointer.has_moved = false;
                let input = object(field(field(&sample, "input")?, "globals")?)?;
                page.pointer.stage_mouse = (
                    input.get("mouseX").map(number).transpose()?.unwrap_or(0.0),
                    input.get("mouseY").map(number).transpose()?.unwrap_or(0.0),
                );
            }
            Some(previous) => {
                if let Some(events) = keys.get(&tick) {
                    host.now = previous;
                    let between = draws
                        .get(usize::try_from(tick)?)
                        .cloned()
                        .unwrap_or_default();
                    host.armed = Some((between, VecDeque::new()));
                    for event in events {
                        let code =
                            u32::try_from(field(event, "keyCode")?.as_u64().ok_or("keyCode")?)?;
                        let result = if flag(field(event, "down")?)? {
                            let press = pb2_game::chat_input::KeyPress {
                                code,
                                key: event.get("key").and_then(Value::as_str).map(str::to_owned),
                                ctrl: flag(field(event, "ctrl")?)?,
                            };
                            pb2_game::page::input::key_press(&mut page, &mut host, &press)
                        } else {
                            pb2_game::page::input::key_up(&mut page, &mut host, code)
                        };
                        if let Err(stop) = result {
                            failures.push(format!("tick {tick}: a key stopped the page: {stop:?}"));
                        }
                    }
                    host.armed = None;
                }
                host.entry = Some(sample.clone());
            }
        }
        host.now = clock;
        host.armed = Some(draws_of(&sample)?);
        page.main_loop.next_tick = f64::NEG_INFINITY;
        if let Err(stop) = tick_frame(&mut page, &mut host) {
            failures.push(format!("tick {tick}: the page stopped: {stop:?}"));
            last_clock = None;
            tick += 1;
            continue;
        }
        let (reads, events) = host.ended.take().ok_or("the frame handler did not run")?;
        let mut found = std::mem::take(&mut host.entry_differences)
            .into_iter()
            .map(|difference| format!("entry {difference}"))
            .collect::<Vec<_>>();
        found.extend(compare(&mut page, &sample, &reads, &events)?);
        if let Err(stop) = render_frame(&mut page, &mut host) {
            found.push(format!("the drawing stopped: {stop:?}"));
        }
        if found.is_empty() {
            passed += 1;
            last_clock = Some(clock);
        } else {
            failures.push(format!("tick {tick}:\n    {}", found.join("\n    ")));
            last_clock = None;
        }
        tick += 1;
    }
    eprintln!(
        "the_page_replays_the_keys_of_an_input_script: {passed} passed, {} failed",
        failures.len()
    );
    for failure in failures.iter().take(FAILURES_SHOWN) {
        eprintln!("  {failure}");
    }
    assert!(passed > 0 || evidence::skipped(), "no ticks");
    assert!(failures.is_empty(), "{} ticks differ", failures.len());
    Ok(())
}

/// The screenshot capture of the character states map whose draws the
/// page start below takes (`draws.json`, whole.ts with `PB2_SCREENSHOT`).
const STATES_SCREENSHOT: &str = "target/screens/character_states";

/// The whole frame of every tick of the same map
/// (`tools/oracle/player-capture.sh`, scene `character_states`).
const STATES_SAMPLES: &str = "target/frame-whole-character-states/20-full/character_states";

/// The prefixes of the recorded globals the comparison reads: the
/// characters and the atoms, which the page's start and its ticks move.
/// The page's own path to the map (the menus, the custom map's name, the
/// volumes, the chat, the badges) differs from the oracle's and is left
/// out.
const WORLD_KEYS: [&str; 11] = [
    ".mens",
    ".ax[",
    ".ay[",
    ".lax",
    ".lay",
    ".atox",
    ".atoy",
    ".aio",
    ".atim",
    ".atom_interpolation",
    ".atom_pos",
];

/// The clock of the oracle's page when the level loaded: its first
/// dispatch came 10 ms later (`elapsed.txt`), its second sample's at
/// `1800000012400`.
const STATES_LOAD_CLOCK: f64 = 1_800_000_012_340.0;

/// The dispatches the screenshot capture recorded the draws of.
const STATES_DISPATCHES: u64 = 61;

/// The dispatch of the whole frame capture's sample `0`: its second.
const SAMPLE_DISPATCH_OFFSET: u64 = 2;

/// The time to the first dispatch and between dispatches.
const STATES_STEPS: (f64, f64) = (10.0, 50.0);

/// A page host that gives the page's declarations placeholder draws and
/// the level's start and ticks the recorded ones, and compares the world
/// at each frame handler's start with a sample.
#[derive(Default)]
struct StatesHost {
    now: f64,
    fills: usize,
    values: VecDeque<f64>,
    entry: Option<Value>,
    found: Vec<String>,
}

/// The draws the page's declarations take: the page drew those values when
/// it loaded, before the capture recorded any.
const STATES_DECLARATION_DRAWS: usize = 4096;

impl PageHost for StatesHost {
    fn date_now(&mut self) -> f64 {
        self.now
    }
    fn timer_now(&mut self) -> f64 {
        self.now
    }
    fn supply(&mut self, state: &mut State) {
        self.fills += 1;
        if self.fills == 1 {
            state.draws = VecDeque::from(vec![0.5; STATES_DECLARATION_DRAWS]);
        } else if self.fills == 2 {
            state.draws = std::mem::take(&mut self.values);
        }
        while state.performance_reads.len() < STATES_DECLARATION_DRAWS {
            state.performance_reads.push_back(0.0);
        }
    }
    fn frame_handler_starts(&mut self, game: &Game) {
        let Some(sample) = self.entry.take() else {
            return;
        };
        self.found = match world_differences(game, &sample) {
            Ok(found) => found,
            Err(error) => vec![error.to_string()],
        };
    }
    fn frame_handler_ended(&mut self, _events: Events) {}
    fn draw(&mut self, _game: &Game, _time: f64) {}
}

/// The differences of the characters and atoms at the frame handler's
/// start from the sample's input.
fn world_differences(game: &Game, sample: &Value) -> ReplayResult<Vec<String>> {
    let input = object(field(field(sample, "input")?, "globals")?)?;
    let mut copy = whole_frame::Game {
        state: game.state.clone(),
        world: game.world.clone(),
        level: game.level.clone(),
    };
    let mut wanted = input.clone();
    wanted.retain(|key, _| !whole_frame::FRAME_LOCALS.contains(&key.as_str()));
    let actual = whole_frame::dump(&mut copy, input, input, &Events::default())?;
    Ok(
        whole_frame::differences(&Value::Object(wanted), &Value::Object(actual), usize::MAX)
            .into_iter()
            .filter(|line| WORLD_KEYS.iter().any(|key| line.starts_with(key)))
            .collect(),
    )
}

/// The page starts the character states map (`maps/test/character_states.xml`)
/// as the oracle's page did and runs its ticks: given the draws the
/// oracle's screenshot capture recorded from its level's load on, the
/// characters and atoms at each frame handler's start equal the whole
/// frame samples of the same map from the second dispatch to the last
/// one the screenshot recorded, whose own
/// ticks `replay_on_enter_frame` checks. This is the path of the desktop
/// app's screenshot tests. Ignored: it needs both local captures.
#[test]
#[ignore = "needs the screenshot and whole frame captures of the character states map under target/"]
fn the_page_starts_a_screenshot_map_as_the_oracle_did() -> ReplayResult<()> {
    let screenshot = root().join(STATES_SCREENSHOT);
    let samples_root = root().join(STATES_SAMPLES);
    if !screenshot.exists() || !samples_root.exists() {
        evidence::record(
            "the_page_starts_a_screenshot_map_as_the_oracle_did skipped: missing captures\n",
        )?;
        return Ok(());
    }
    let draws: Vec<Vec<Value>> =
        serde_json::from_str(&std::fs::read_to_string(screenshot.join("draws.json"))?)?;
    let values = draws
        .iter()
        .flatten()
        .map(|draw| draw.get("value").and_then(Value::as_f64).ok_or("a draw"))
        .collect::<Result<VecDeque<f64>, _>>()?;
    let samples = scene_samples(&samples_root)?;
    let mut host = StatesHost {
        now: STATES_LOAD_CLOCK,
        values,
        ..StatesHost::default()
    };
    let start = pb2_game::page::LevelStart {
        map_text: std::fs::read_to_string(root().join("maps/test/character_states.xml"))?,
        nickname: "Observer".to_owned(),
        save: SaveData::new(),
        window: ORACLE_VIEW,
        cached_maps: Vec::new(),
    };
    let mut page = Page::start_custom_map(start, &mut host).map_err(|stop| format!("{stop:?}"))?;
    pb2_game::page::input::pointer_move(&mut page, ORACLE_POINTER.0, ORACLE_POINTER.1);
    let (first, step) = STATES_STEPS;
    host.now += first;
    tick_frame(&mut page, &mut host).map_err(|stop| format!("{stop:?}"))?;
    render_frame(&mut page, &mut host).map_err(|stop| format!("{stop:?}"))?;
    let mut failures = Vec::new();
    let mut compared = 0_usize;
    for sample in &samples {
        let tick = sample.get("tick").and_then(Value::as_u64).ok_or("tick")?;
        if tick + SAMPLE_DISPATCH_OFFSET > STATES_DISPATCHES {
            break;
        }
        host.now += step;
        compared += 1;
        host.entry = Some(sample.clone());
        tick_frame(&mut page, &mut host).map_err(|stop| format!("{stop:?}"))?;
        render_frame(&mut page, &mut host).map_err(|stop| format!("{stop:?}"))?;
        let found = std::mem::take(&mut host.found);
        let is_load_time = found
            .iter()
            .all(|line| line.starts_with(".atom_hash_cells") || line.contains("last_touched"));
        if !found.is_empty() && !is_load_time {
            failures.push(format!("tick {tick}:\n    {}", found.join("\n    ")));
        }
    }
    eprintln!(
        "the_page_starts_a_screenshot_map_as_the_oracle_did: {compared} ticks, {} differ",
        failures.len()
    );
    for failure in failures.iter().take(FAILURES_SHOWN) {
        eprintln!("  {failure}");
    }
    assert!(failures.is_empty(), "{} ticks differ", failures.len());
    Ok(())
}
