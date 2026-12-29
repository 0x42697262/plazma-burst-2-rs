//! The page around the game ([`pb2_game::page`]): the saved settings,
//! the game loop's schedule, the pointer's layout and the key handlers,
//! each on a small scene with a scripted clock.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built scenes, compared exactly as the original computes"
)]

use pb2_game::contact::{Events, State};
use pb2_game::page::main_loop::{Visibility, catch_up_timer, render_frame, tick_delay, tick_frame};
use pb2_game::page::pointer::Layout;
use pb2_game::page::settings::{
    PageSettings, SaveData, SaveValue, choose_lite_phys, load_settings, store_settings,
};
use pb2_game::page::{Game, LevelStart, Page, PageHost, PageStop};
use std::collections::VecDeque;

/// A host whose clock gives the queued values, then the last one again,
/// and which records every read and drawing.
#[derive(Debug, Default)]
struct ScriptedHost {
    clock: VecDeque<f64>,
    last: f64,
    reads: Vec<f64>,
    drawn: Vec<f64>,
    frames: usize,
}

impl ScriptedHost {
    /// The clock reads `values`, then stays at the last.
    fn reading(&mut self, values: &[f64]) {
        self.clock.extend(values);
    }
}

impl PageHost for ScriptedHost {
    fn date_now(&mut self) -> f64 {
        if let Some(value) = self.clock.pop_front() {
            self.last = value;
        }
        self.reads.push(self.last);
        self.last
    }

    fn timer_now(&mut self) -> f64 {
        self.last
    }

    fn supply(&mut self, state: &mut State) {
        while state.draws.len() < 4096 {
            state.draws.push_back(0.5);
        }
        while state.performance_reads.len() < 64 {
            state.performance_reads.push_back(0.0);
        }
    }

    fn frame_handler_starts(&mut self, _game: &Game) {}

    fn frame_handler_ended(&mut self, _events: Events) {
        self.frames += 1;
    }

    fn draw(&mut self, _game: &Game, time: f64) {
        self.drawn.push(time);
    }
}

/// A page stop as text.
#[expect(clippy::needless_pass_by_value, reason = "Used as `map_err(text)`")]
fn text(stop: PageStop) -> String {
    format!("{stop:?}")
}

/// A save with these values.
fn save(values: &[(&str, SaveValue)]) -> SaveData {
    values
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

/// A save that has not counted a page start gets every setting at its
/// default, and the settings take them: 60 ticks a second, high physics,
/// the fast computer's setting on (`super_computer`, which keeps the
/// light map's step), unlimited refresh rate; the start is counted.
#[test]
fn a_new_save_takes_the_defaults() {
    let mut data = SaveData::new();
    let mut state = State::default();
    let mut settings = PageSettings::default();
    load_settings(&mut data, &mut state, &mut settings);
    assert_eq!(settings.framerate, 3.0);
    assert!(!state.lite_phys);
    assert!(state.super_computer);
    assert!(state.unlimited_screen_refresh_rate);
    assert!(settings.is_new_save);
    assert_eq!(data.get("framerate"), Some(&SaveValue::Number(3.0)));
    assert_eq!(data.get("plays"), Some(&SaveValue::Number(2.0)));
}

/// A played save's settings are loaded: 30 ticks a second and low
/// physics, as the owner's recordings were played.
#[test]
fn a_played_save_gives_its_settings() {
    let mut data = save(&[
        ("plays", SaveValue::Number(318.0)),
        ("framerate", SaveValue::Number(2.0)),
        ("lite_phys", SaveValue::Boolean(true)),
    ]);
    let mut state = State::default();
    let mut settings = PageSettings::default();
    load_settings(&mut data, &mut state, &mut settings);
    assert_eq!(settings.framerate, 2.0);
    assert!(state.lite_phys);
    assert!(!settings.is_new_save);
    assert_eq!(data.get("plays"), Some(&SaveValue::Number(319.0)));
}

/// A saved text is read as the setting's type: `parseFloat` for a
/// number, the text `true` for a boolean.
#[test]
fn a_saved_text_is_read_as_the_setting_type() {
    let mut data = save(&[
        ("plays", SaveValue::Number(5.0)),
        ("framerate", SaveValue::Text("2.5 fps".into())),
        ("lite_phys", SaveValue::Text("true".into())),
        (
            "UNLIMITED_SCREEN_REFRESH_RATE",
            SaveValue::Text("yes".into()),
        ),
    ]);
    let mut state = State::default();
    let mut settings = PageSettings::default();
    load_settings(&mut data, &mut state, &mut settings);
    assert_eq!(settings.framerate, 2.5);
    assert!(state.lite_phys);
    assert!(!state.unlimited_screen_refresh_rate);
}

/// A save whose start count is 0 is new: its settings are replaced by
/// the defaults.
#[test]
fn a_save_without_starts_is_new() {
    let mut data = save(&[
        ("plays", SaveValue::Number(0.0)),
        ("framerate", SaveValue::Number(1.0)),
    ]);
    let mut state = State::default();
    let mut settings = PageSettings::default();
    load_settings(&mut data, &mut state, &mut settings);
    assert_eq!(settings.framerate, 3.0);
}

/// The store writes each setting's global into the save and keeps the
/// keys it does not know.
#[test]
fn the_store_writes_the_settings_back() {
    let mut data = save(&[("campaign", SaveValue::Text("kept".into()))]);
    let state = State {
        lite_phys: true,
        ..State::default()
    };
    let settings = PageSettings {
        framerate: 2.0,
        ..PageSettings::default()
    };
    store_settings(&mut data, &state, &settings);
    assert_eq!(data.get("framerate"), Some(&SaveValue::Number(2.0)));
    assert_eq!(data.get("lite_phys"), Some(&SaveValue::Boolean(true)));
    assert_eq!(data.get("campaign"), Some(&SaveValue::Text("kept".into())));
}

/// The physics button sets each atom's last position to its position.
#[test]
fn the_physics_button_stops_the_atoms() {
    let mut state = State {
        atotal: 2.0,
        ..State::default()
    };
    let mut world = pb2_game::atom::World::default();
    world.atoms.ax = vec![1.0, 2.0];
    world.atoms.ay = vec![3.0, 4.0];
    world.atoms.lax = vec![0.0, 0.0];
    world.atoms.lay = vec![0.0, 0.0];
    assert_eq!(choose_lite_phys(&mut state, &mut world, true), Some(()));
    assert!(state.lite_phys);
    assert_eq!(world.atoms.lax, vec![1.0, 2.0]);
    assert_eq!(world.atoms.lay, vec![3.0, 4.0]);
}

/// A page without a level, at `framerate`.
fn idle_page(framerate: f64, is_unlimited: bool) -> Page {
    let mut page = Page::default();
    page.settings.framerate = framerate;
    page.game.state.unlimited_screen_refresh_rate = is_unlimited;
    page
}

/// At 30 ticks a second, the first frame ticks, a frame 10 ms later does
/// not, and one at the next tick time does. (The next tick time moves by
/// sums of 1000 / 30, so from a clock of 1000 thirty of them pass it by a
/// rounding: 1000.0000000000005, as in the page.)
#[test]
fn a_tick_runs_once_the_clock_reaches_the_next_tick_time() -> Result<(), String> {
    let mut page = idle_page(2.0, true);
    let mut host = ScriptedHost::default();
    host.reading(&[0.0]);
    tick_frame(&mut page, &mut host).map_err(text)?;
    let next = page.main_loop.next_tick;
    assert_eq!(next, tick_delay(2.0));
    let reads = host.reads.len();
    host.reading(&[10.0]);
    tick_frame(&mut page, &mut host).map_err(text)?;
    assert_eq!(
        host.reads.len(),
        reads + 1,
        "a frame without a tick reads the clock once"
    );
    host.reading(&[next]);
    tick_frame(&mut page, &mut host).map_err(text)?;
    assert!(page.main_loop.next_tick > next);
    Ok(())
}

/// After a long pause the next tick time is moved up to a second before
/// the clock, then on by whole ticks past it: one tick runs, not the
/// missed ones.
#[test]
fn a_late_tick_does_not_run_the_missed_ones() -> Result<(), String> {
    let mut page = idle_page(1.0, true);
    let mut host = ScriptedHost::default();
    host.reading(&[0.0]);
    tick_frame(&mut page, &mut host).map_err(text)?;
    host.reading(&[5000.0]);
    tick_frame(&mut page, &mut host).map_err(text)?;
    assert_eq!(page.main_loop.next_tick, 5050.0);
    assert_eq!(page.main_loop.tick_durations.len(), 1);
    Ok(())
}

/// A tick reads the clock for its time, before and after the stage's
/// frame listeners, and once in the game's timer lists: four reads.
#[test]
fn a_tick_reads_the_clock_where_the_page_does() -> Result<(), String> {
    let mut page = idle_page(3.0, true);
    let mut host = ScriptedHost::default();
    host.reading(&[100.0, 101.0, 102.0, 103.0]);
    tick_frame(&mut page, &mut host).map_err(text)?;
    assert_eq!(host.reads, vec![100.0, 101.0, 102.0, 103.0]);
    assert_eq!(page.main_loop.last_tick_end, 103.0);
    assert_eq!(page.main_loop.tick_durations, vec![(103.0, 2.0)]);
    Ok(())
}

/// With an unlimited refresh rate the second frame callback draws, at
/// the end of the last tick plus at most 64 ms, led by the drawings'
/// average duration; once per frame.
#[test]
fn an_unlimited_refresh_rate_draws_between_ticks() -> Result<(), String> {
    let mut page = idle_page(2.0, true);
    let mut host = ScriptedHost::default();
    host.reading(&[100.0, 100.0, 100.0, 104.0]);
    tick_frame(&mut page, &mut host).map_err(text)?;
    host.reading(&[110.0, 110.0, 111.0, 112.0, 115.0]);
    render_frame(&mut page, &mut host).map_err(text)?;
    assert_eq!(host.drawn, vec![111.0]);
    assert_eq!(page.main_loop.render_lead, 3.0);
    host.reading(&[200.0, 200.0, 201.0, 202.0, 203.0]);
    render_frame(&mut page, &mut host).map_err(text)?;
    assert_eq!(host.drawn, vec![111.0, 104.0 + 64.0 + 3.0]);
    Ok(())
}

/// With a limited refresh rate the tick draws and the second frame
/// callback does not.
#[test]
fn a_limited_refresh_rate_draws_after_each_tick() -> Result<(), String> {
    let mut page = idle_page(2.0, false);
    let mut host = ScriptedHost::default();
    host.reading(&[100.0]);
    tick_frame(&mut page, &mut host).map_err(text)?;
    assert_eq!(host.drawn.len(), 1);
    host.reading(&[110.0]);
    render_frame(&mut page, &mut host).map_err(text)?;
    assert_eq!(host.drawn.len(), 1);
    Ok(())
}

/// The catch-up timer ticks only 75 ms past the next tick time, and an
/// animation frame puts it off by a second.
#[test]
fn the_catch_up_timer_runs_a_late_tick() -> Result<(), String> {
    let mut page = idle_page(2.0, true);
    let mut host = ScriptedHost::default();
    pb2_game::page::main_loop::start(&mut page, &mut host);
    assert_eq!(page.main_loop.catch_up_due, Some(75.0));
    host.reading(&[1000.0]);
    tick_frame(&mut page, &mut host).map_err(text)?;
    assert_eq!(page.main_loop.catch_up_due, Some(2000.0));
    let next = page.main_loop.next_tick;
    host.reading(&[next + 74.0]);
    catch_up_timer(&mut page, &mut host, Visibility::Visible).map_err(text)?;
    assert_eq!(page.main_loop.next_tick, next, "74 ms late: no tick");
    host.reading(&[next + 75.0]);
    catch_up_timer(&mut page, &mut host, Visibility::Hidden).map_err(text)?;
    assert!(page.main_loop.next_tick > next, "75 ms late: a tick");
    assert_eq!(page.main_loop.catch_up_due, Some(next + 75.0 + 1000.0));
    Ok(())
}

/// The stage fills the window at its proportions, centred: a window of
/// 1000 × 800 with `RENDER_RESOLUTION` 3 has a canvas 1000 × 500 shown at
/// its size, 150 page pixels down.
#[test]
fn the_stage_is_centred_in_the_window() {
    let mut layout = Layout::default();
    let settings = PageSettings {
        render_resolution: 3.0,
        ..PageSettings::default()
    };
    layout.resize(&settings, 1000.0, 800.0);
    assert_eq!(layout.render_scale, 1.25);
    assert_eq!((layout.canvas_width, layout.canvas_height), (1000.0, 500.0));
    assert_eq!(layout.display_scale, 1.0);
    assert_eq!((layout.left, layout.top), (0.0, 150.0));
    assert_eq!(layout.to_stage(500.0, 400.0), (400.0, 200.0));
}

/// A pointer move reaches `mouseX` and `mouseY` only when a tick starts,
/// limited to the stage.
#[test]
fn the_pointer_reaches_the_game_when_a_tick_starts() -> Result<(), String> {
    let mut page = idle_page(2.0, true);
    pb2_game::page::input::resize(&mut page, 1600.0, 800.0);
    pb2_game::page::input::pointer_move(&mut page, 300.0, 1000.0);
    assert_eq!(page.pointer.stage_mouse, (0.0, 0.0));
    let mut host = ScriptedHost::default();
    host.reading(&[1000.0]);
    tick_frame(&mut page, &mut host).map_err(text)?;
    assert_eq!(page.pointer.stage_mouse, (150.0, 400.0));
    assert!(
        !page.game.state.main_timeline.momove,
        "the move ran the mouse move listener, and the cursor's frame listener took it"
    );
    Ok(())
}

/// The test map `floor`, built into the test so that it runs on WASI too.
const FLOOR: &str = include_str!("../../../maps/test/floor.xml");

/// A level of the test maps, started as the page starts it.
fn floor_level(host: &mut ScriptedHost) -> Result<Page, String> {
    let start = LevelStart {
        map_text: FLOOR.to_owned(),
        nickname: "Player".into(),
        save: SaveData::new(),
        window: (1600.0, 800.0),
        cached_maps: Vec::new(),
    };
    Page::start(start, host).map_err(text)
}

/// A key reaches the game as soon as it goes down, between ticks: D holds
/// the right key before the next tick runs.
#[test]
fn a_key_reaches_the_game_between_ticks() -> Result<(), String> {
    let mut host = ScriptedHost::default();
    host.reading(&[1000.0]);
    let mut page = floor_level(&mut host)?;
    assert!(!page.game.state.key_right);
    pb2_game::page::input::key_down(&mut page, &mut host, 68).map_err(text)?;
    assert!(page.game.state.key_right);
    assert_eq!(host.frames, 0);
    pb2_game::page::input::key_up(&mut page, &mut host, 68).map_err(text)?;
    assert!(!page.game.state.key_right);
    Ok(())
}

/// A level started without a save plays at the defaults the page gives a
/// new save: 60 ticks a second and an unlimited refresh rate.
#[test]
fn a_level_without_a_save_runs_at_sixty_ticks() -> Result<(), String> {
    let mut host = ScriptedHost::default();
    host.reading(&[1000.0]);
    let page = floor_level(&mut host)?;
    assert_eq!(page.settings.framerate, 3.0);
    assert!(page.game.state.unlimited_screen_refresh_rate);
    assert_eq!(tick_delay(page.settings.framerate), 1000.0 / 60.0);
    Ok(())
}

/// A page in a running level: the stage at `gaming`, the game running and
/// the local player alive.
fn running_page() -> Page {
    let mut page = Page::default();
    let state = &mut page.game.state;
    state.main_timeline_frame = pb2_game::main_timeline::FrameLabel::Gaming.frame();
    state.system_non_stop = true;
    page.game
        .world
        .mens
        .push(pb2_game::contact::Player::default());
    page
}

/// After the pointer moved, the stage's first frame listener stops the
/// cursor at its aiming frame and moves it to the mouse.
#[test]
fn the_cursor_follows_the_mouse_at_a_tick() {
    let mut page = running_page();
    page.pointer.stage_mouse = (120.0, 80.0);
    page.game.state.main_timeline.momove = true;
    pb2_game::page::cursor::follow_pointer(&mut page, &mut pb2_game::contact::Events::default());
    assert_eq!(page.game.state.cursor_position, (120.0, 80.0));
    assert_eq!(page.game.state.crosshair.current_frame, 7.0);
    assert!(!page.game.state.main_timeline.momove);
}

/// Without a pointer move the listener leaves the cursor; the drawing
/// moves it anyway.
#[test]
fn the_drawing_moves_the_cursor() {
    let mut page = running_page();
    page.pointer.stage_mouse = (120.0, 80.0);
    pb2_game::page::cursor::follow_pointer(&mut page, &mut pb2_game::contact::Events::default());
    assert_eq!(page.game.state.cursor_position, (0.0, 0.0));
    pb2_game::page::cursor::place_for_drawing(&mut page);
    assert_eq!(page.game.state.cursor_position, (120.0, 80.0));
}
