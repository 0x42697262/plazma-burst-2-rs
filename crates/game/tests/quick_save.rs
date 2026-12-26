//! The quick save and load of F5 and F9 (`pb2_game::quick_save`) through
//! the page's key handler and timers, on the test map `floor`.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::indexing_slicing,
    reason = "The restored values are compared exactly; the saves read by place"
)]

use pb2_game::contact::{Events, State};
use pb2_game::main_timeline::PageTimeoutCall;
use pb2_game::page::main_loop::tick_frame;
use pb2_game::page::settings::SaveData;
use pb2_game::page::{Game, LevelStart, Page, PageHost, PageStop};

/// F5.
const SAVE_KEY: u32 = 116;

/// F9.
const LOAD_KEY: u32 = 120;

/// D, the right key.
const RIGHT_KEY: u32 = 68;

/// The milliseconds between two ticks at 60 a second, rounded up.
const TICK: f64 = 17.0;

/// A host whose clock the test sets.
#[derive(Debug, Default)]
struct Host {
    now: f64,
}

impl PageHost for Host {
    fn date_now(&mut self) -> f64 {
        self.now
    }

    fn timer_now(&mut self) -> f64 {
        self.now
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

    fn frame_handler_ended(&mut self, _events: Events) {}

    fn draw(&mut self, _game: &Game, _time: f64) {}
}

/// A page stop as text.
#[expect(clippy::needless_pass_by_value, reason = "Used as `map_err(text)`")]
fn text(stop: PageStop) -> String {
    format!("{stop:?}")
}

/// The test map `floor`.
const FLOOR: &str = include_str!("../../../maps/test/floor.xml");

/// The level `floor`, started as the page starts it, at 1000 ms.
fn floor_level(host: &mut Host) -> Result<Page, String> {
    host.now = 1000.0;
    let start = LevelStart {
        map_text: FLOOR.to_owned(),
        nickname: "Player".into(),
        save: SaveData::new(),
        window: (1600.0, 800.0),
        cached_maps: Vec::new(),
    };
    Page::start(start, host).map_err(text)
}

/// Run `count` ticks, one each `TICK` ms, then the timers due.
fn run_ticks(page: &mut Page, host: &mut Host, count: usize) -> Result<(), String> {
    for _ in 0..count {
        host.now += TICK;
        tick_frame(page, host).map_err(text)?;
        let now = host.now;
        page.run_page_timeouts(now, host).map_err(text)?;
    }
    Ok(())
}

#[test]
fn f5_saves_and_f9_brings_the_game_back() -> Result<(), String> {
    let mut host = Host::default();
    let mut page = floor_level(&mut host)?;
    run_ticks(&mut page, &mut host, 40)?;
    pb2_game::page::input::key_down(&mut page, &mut host, SAVE_KEY).map_err(text)?;
    assert_eq!(
        page.game.timeouts.len(),
        2,
        "the badge's timer and the save's"
    );
    run_ticks(&mut page, &mut host, 1)?;
    assert_eq!(page.game.state.quick_save.saves.len(), 1);
    assert!(!page.game.state.quick_save.is_first_save);
    let saved_world = page.game.state.quick_save.saves[0].world.clone();
    pb2_game::page::input::key_down(&mut page, &mut host, RIGHT_KEY).map_err(text)?;
    run_ticks(&mut page, &mut host, 20)?;
    assert_ne!(page.game.world.atoms, saved_world.atoms);
    pb2_game::page::input::key_down(&mut page, &mut host, LOAD_KEY).map_err(text)?;
    assert!(page.game.state.quick_save.is_load_pending);
    host.now += 500.0;
    let now = host.now;
    page.run_page_timeouts(now, &mut host).map_err(text)?;
    assert!(!page.game.state.quick_save.is_load_pending);
    assert_eq!(page.game.world.atoms, saved_world.atoms);
    assert!(!page.game.state.key_right, "the keys are let go");
    assert!(page.game.state.main_timeline.page_guard_restarted);
    assert_eq!(page.game.state.main_timeline.page_guard_started_at, now);
    assert_eq!(page.game.state.fps_now, now);
    assert!(page.pointer.has_moved);
    assert_eq!(page.game.state.quick_save.saves.len(), 1);
    Ok(())
}

#[test]
fn f9_twice_goes_one_save_back_and_cancels_the_first_timer() -> Result<(), String> {
    let mut host = Host::default();
    let mut page = floor_level(&mut host)?;
    for _ in 0..3 {
        pb2_game::page::input::key_down(&mut page, &mut host, SAVE_KEY).map_err(text)?;
        run_ticks(&mut page, &mut host, 2)?;
    }
    assert_eq!(page.game.state.quick_save.saves.len(), 3);
    pb2_game::page::input::key_down(&mut page, &mut host, LOAD_KEY).map_err(text)?;
    pb2_game::page::input::key_down(&mut page, &mut host, LOAD_KEY).map_err(text)?;
    assert_eq!(page.game.state.quick_save.load_index, 1.0);
    let loads = page
        .game
        .timeouts
        .iter()
        .filter(|pending| pending.call == PageTimeoutCall::QuickLoad)
        .count();
    assert_eq!(loads, 1, "the first timer was cleared");
    for _ in 0..5 {
        pb2_game::page::input::key_down(&mut page, &mut host, LOAD_KEY).map_err(text)?;
    }
    assert_eq!(
        page.game.state.quick_save.load_index, 2.0,
        "the oldest at most"
    );
    Ok(())
}

#[test]
fn six_saves_keep_the_last_five() -> Result<(), String> {
    let mut host = Host::default();
    let mut page = floor_level(&mut host)?;
    for _ in 0..6 {
        pb2_game::page::input::key_down(&mut page, &mut host, SAVE_KEY).map_err(text)?;
        run_ticks(&mut page, &mut host, 1)?;
    }
    assert_eq!(page.game.state.quick_save.saves.len(), 5);
    Ok(())
}

#[test]
fn a_load_with_no_save_and_a_forbidden_save_change_nothing() -> Result<(), String> {
    let mut host = Host::default();
    let mut page = floor_level(&mut host)?;
    let atoms = page.game.world.atoms.clone();
    pb2_game::page::input::key_down(&mut page, &mut host, LOAD_KEY).map_err(text)?;
    host.now += 500.0;
    let now = host.now;
    page.run_page_timeouts(now, &mut host).map_err(text)?;
    assert_eq!(page.game.world.atoms, atoms);
    assert!(!page.game.state.main_timeline.page_guard_restarted);
    page.game.level.quick_save = false;
    pb2_game::page::input::key_down(&mut page, &mut host, SAVE_KEY).map_err(text)?;
    run_ticks(&mut page, &mut host, 1)?;
    assert!(page.game.state.quick_save.saves.is_empty());
    Ok(())
}

#[test]
fn a_second_load_of_a_save_made_after_a_load_throws_at_the_guard() -> Result<(), String> {
    let mut host = Host::default();
    let mut page = floor_level(&mut host)?;
    pb2_game::page::input::key_down(&mut page, &mut host, SAVE_KEY).map_err(text)?;
    run_ticks(&mut page, &mut host, 1)?;
    pb2_game::page::input::key_down(&mut page, &mut host, LOAD_KEY).map_err(text)?;
    host.now += 500.0;
    let now = host.now;
    page.run_page_timeouts(now, &mut host).map_err(text)?;
    pb2_game::page::input::key_down(&mut page, &mut host, SAVE_KEY).map_err(text)?;
    run_ticks(&mut page, &mut host, 1)?;
    assert!(
        page.game.state.quick_save.saves[1]
            .state
            .main_timeline
            .page_guard_restarted
    );
    pb2_game::page::input::key_down(&mut page, &mut host, LOAD_KEY).map_err(text)?;
    host.now += 500.0;
    let now = host.now;
    page.run_page_timeouts(now, &mut host).map_err(text)?;
    assert!(
        page.game.state.exception.is_none(),
        "the page took the error"
    );
    assert!(!page.game.state.quick_save.is_load_pending);
    Ok(())
}
