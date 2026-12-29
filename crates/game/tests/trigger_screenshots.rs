//! Case 243 of the trigger runner on hand-built triggers, where no capture
//! reaches: a region that exists makes `upload_screenshot` send the
//! screenshot, which the oracle refuses; the wait after a screenshot is
//! kept in two locals of the level start's block, which the sampler
//! cannot read, so a second screenshot within it is not replayed (the
//! screens map, target/custom-trigger91, takes one with no region).

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State};
use pb2_game::main_timeline::{FrameLabel, PageTimeout, PageTimeoutCall};
use pb2_game::map_load::level::{ActionTarget, Level, MapText, TriggerRecord};
use pb2_game::region::{Region, Trigger, UseTarget};
use pb2_game::screenshot::{ScreenshotEvent, UploadAnswer, answer_screenshot_upload};
use pb2_game::trigger::{Clock, Game, exec_trigger, stop_of};

/// `performance.now()` reads given to one run.
const STANDING_READS: usize = 64;

/// Run case 243 on region `region` with one region of 200 by 100 at
/// (10, 20).
fn screenshot(state: &mut State, region: &str) -> Events {
    let text = |value: &str| ActionTarget::Text(MapText::Text(value.to_owned()));
    state.main_timeline_frame = FrameLabel::Gaming.frame();
    state.performance_reads = std::iter::repeat_n(0.0, STANDING_READS).collect();
    state.main_timeline.level_start.allow_screenshoting = true;
    let mut world = World {
        triggers: vec![Some(Trigger {
            enabledd: true,
            maxcalls: -1.0,
            region_call_flag: None,
        })],
        regions: vec![Region {
            position_horizontal: 10.0,
            position_vertical: 20.0,
            width: 200.0,
            height: 100.0,
            ..Region::default()
        }],
        ..World::default()
    };
    let mut level = Level {
        triggers: vec![TriggerRecord {
            actions_total: 1.0,
            actions_type: vec![243.0],
            actions_target_a: vec![text(region)],
            actions_target_b: vec![text("0")],
            uid: MapText::Text("#t".to_owned()),
            ..TriggerRecord::default()
        }],
        ..Level::default()
    };
    let mut events = Events::default();
    let ran = exec_trigger(
        &mut Game {
            state,
            world: &mut world,
            level: &mut level,
            events: &mut events,
            clock: Clock(&|| 0.0, None),
        },
        &UseTarget::Index(0.0),
    );
    assert_eq!(ran, Some(true));
    events
}

/// The screenshots the events hand on.
fn screenshot_events(events: &Events) -> Vec<ScreenshotEvent> {
    events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::Screenshot(found) => Some(found.clone()),
            _ => None,
        })
        .collect()
}

/// A region that exists is drawn at 400 over its longer side from its
/// corner, the labels come back and the screenshot is sent; a second
/// call within the wait does nothing.
#[test]
fn a_region_screenshot_is_drawn_and_sent_once() {
    let mut state = State {
        mp_map_name: "map".to_owned(),
        ..State::default()
    };
    let events = screenshot(&mut state, "0");
    assert_eq!(stop_of(&events), None);
    assert_eq!(
        state.main_timeline.page_timeouts,
        vec![PageTimeout {
            call: PageTimeoutCall::ScreenshotReady,
            delay: 1000.0,
        }]
    );
    assert_eq!(
        screenshot_events(&events),
        vec![
            ScreenshotEvent::HideLabels,
            ScreenshotEvent::Draw {
                scale: 2.0,
                corner: Some((10.0, 20.0)),
            },
            ScreenshotEvent::RestoreLabels,
            ScreenshotEvent::Upload {
                map_id: "map".to_owned(),
                login: None,
            },
        ]
    );
    assert!(!state.screenshot.ready);
    let again = screenshot(&mut state, "0");
    assert!(screenshot_events(&again).is_empty());
}

/// The page's answers set the next wait; a text other than `"."` is a
/// chat line and shows the screenshot.
#[test]
fn the_answer_sets_the_next_wait() {
    let mut state = State::default();
    let mut events = Events::default();
    answer_screenshot_upload(&mut state, &mut events, UploadAnswer::Data(".".to_owned()));
    assert_eq!(state.screenshot.delay.to_bits(), 30000.0_f64.to_bits());
    answer_screenshot_upload(&mut state, &mut events, UploadAnswer::InputError);
    assert_eq!(state.screenshot.delay.to_bits(), 10000.0_f64.to_bits());
}

/// A host whose timer clock is `now`.
#[derive(Debug, Default)]
struct TimerHost {
    now: f64,
}

impl pb2_game::page::PageHost for TimerHost {
    fn date_now(&mut self) -> f64 {
        self.now
    }

    fn timer_now(&mut self) -> f64 {
        self.now
    }

    fn supply(&mut self, _state: &mut State) {}

    fn frame_handler_starts(&mut self, _game: &pb2_game::page::Game) {}

    fn frame_handler_ended(&mut self, _events: Events) {}

    fn draw(&mut self, _game: &pb2_game::page::Game, _time: f64) {}
}

/// The page runs the wait's timer once its delay has passed: a screenshot
/// may be taken again then, not before.
#[test]
fn the_page_ends_the_wait_after_its_delay() -> Result<(), String> {
    let mut page = pb2_game::page::Page::default();
    page.game.state.screenshot.ready = false;
    page.game
        .state
        .main_timeline
        .page_timeouts
        .push(PageTimeout {
            call: PageTimeoutCall::ScreenshotReady,
            delay: 1000.0,
        });
    let mut host = TimerHost { now: 50.0 };
    page.game.take_timeouts(&mut host);
    page.run_page_timeouts(1049.0, &mut host)
        .map_err(|stop| format!("{stop:?}"))?;
    assert!(!page.game.state.screenshot.ready);
    host.now = 1050.0;
    page.run_page_timeouts(1050.0, &mut host)
        .map_err(|stop| format!("{stop:?}"))?;
    assert!(page.game.state.screenshot.ready);
    assert!(page.game.timeouts.is_empty());
    Ok(())
}
