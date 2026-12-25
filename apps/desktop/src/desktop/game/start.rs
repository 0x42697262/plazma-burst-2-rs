//! Start a level as the page does: the page's declarations
//! ([`pb2_game::main_timeline::page::declare_page`]), then the stage goes
//! to `gaming`, whose frame change runs the level start `StartGame`
//! ([`pb2_game::main_timeline::start_game::start_game`]) with its call of
//! `LoadMap`. The page timeouts the game sets run here at their time
//! ([`Game::run_page_timeouts`]).
use crate::desktop::game::stop::Stop;
use pb2_game::atom::World;
use pb2_game::contact::{Events, State};
use pb2_game::main_timeline::{FrameLabel, PageTimeoutCall, go_to_and_stop};
use pb2_game::map_load::LoadInput;
use pb2_game::map_load::level::Level;

/// The game's state between ticks.
#[derive(Debug, Clone, Default)]
pub(crate) struct Game {
    pub(crate) state: State,
    pub(crate) world: World,
    pub(crate) level: Level,
    /// The page's pending `setTimeout` calls, with the clock time each is
    /// due.
    pub(crate) timeouts: Vec<(f64, PageTimeoutCall)>,
}

/// The name the player types in the name prompt (`$1еT1Н`, declared `""`
/// at game/scripts/frame2.js:2393); the window has no name prompt.
const NICKNAME: &str = "Player";

/// Load `map_text` into a new game. `clock` is `getTimer()`; random draws
/// come from the queue of the returned state, filled by `fill`.
///
/// # Errors
/// [`Stop`] where the page's declarations run out of draws, or the level
/// start reaches code not translated yet, writes a value this crate
/// cannot hold, or throws.
pub(crate) fn load(
    map_text: String,
    clock: &mut impl FnMut() -> f64,
    fill: &mut impl FnMut(&mut State),
) -> Result<Game, Stop> {
    let mut game = Game::default();
    fill(&mut game.state);
    pb2_game::main_timeline::page::declare_page(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut *clock,
    )
    .ok_or(Stop::Draws)?;
    game.state.main_timeline.load_input = LoadInput {
        map_text,
        nickname: NICKNAME.into(),
        has_blood_overlays: true,
        ..game.state.main_timeline.load_input.clone()
    };
    game.change_frame(FrameLabel::Gaming, clock)?;
    Ok(game)
}

impl Game {
    /// `gotoAndStop(label)` of the stage, which runs the frame change and,
    /// for `gaming`, the level start. Where it returns `None`, the level
    /// start runs again on the state from before to say where it stopped.
    fn change_frame(
        &mut self,
        label: FrameLabel,
        clock: &mut impl FnMut() -> f64,
    ) -> Result<(), Stop> {
        let before = self.clone();
        let mut events = Events::default();
        let Self {
            state,
            world,
            level,
            ..
        } = self;
        if go_to_and_stop(state, world, level, &mut events, label, clock).is_some() {
            self.take_timeouts(clock());
            return Ok(());
        }
        Err(locate(before, label, clock))
    }

    /// Move the timeouts the game set into the list, due `delay`
    /// milliseconds from `now`.
    pub(crate) fn take_timeouts(&mut self, now: f64) {
        for timeout in self.state.main_timeline.page_timeouts.drain(..) {
            self.timeouts.push((now + timeout.delay, timeout.call));
        }
    }

    /// Run the timeouts due at `now`, each as its own task, in the order
    /// they were set. A task that throws (`None` with the exception
    /// recorded, such as the badge timer's sound on a stranded channel)
    /// ends there: the page reports the error and goes on.
    ///
    /// # Errors
    /// [`Stop::Timeout`] where one returns `None` without an exception,
    /// and as `load` where one starts a level.
    pub(crate) fn run_page_timeouts(
        &mut self,
        now: f64,
        clock: &mut impl FnMut() -> f64,
    ) -> Result<(), Stop> {
        while let Some(index) = self.timeouts.iter().position(|(due, _)| *due <= now) {
            let (_, call) = self.timeouts.remove(index);
            let before = self.clone();
            let mut events = Events::default();
            let Self {
                state,
                world,
                level,
                ..
            } = self;
            let ran = match call {
                PageTimeoutCall::StartLevelAfterLoading => {
                    pb2_game::main_timeline::screens::start_level_after_loading(
                        state,
                        world,
                        level,
                        &mut events,
                        clock,
                    )
                }
                PageTimeoutCall::ShrinkDarkness => {
                    pb2_game::main_timeline::start_game::finish::shrink_darkness(&mut events);
                    Some(())
                }
                PageTimeoutCall::LeaveFailedLevel => {
                    pb2_game::main_timeline::start_game::leave_failed_level(
                        state,
                        world,
                        level,
                        &mut events,
                        clock,
                    )
                }
                PageTimeoutCall::AwardLevelBadge => {
                    let shared = std::cell::RefCell::new(&mut *clock);
                    let timer = || (shared.borrow_mut())();
                    pb2_game::badge::award_level_badge(state, &mut events, &timer)
                }
            };
            let is_page_error = ran.is_none() && pb2_game::thrown::catch(state).is_some();
            if ran.is_none() && !is_page_error {
                return Err(match call {
                    PageTimeoutCall::StartLevelAfterLoading => {
                        locate(before, FrameLabel::Gaming, clock)
                    }
                    PageTimeoutCall::ShrinkDarkness
                    | PageTimeoutCall::LeaveFailedLevel
                    | PageTimeoutCall::AwardLevelBadge => Stop::Timeout,
                });
            }
            self.take_timeouts(clock());
        }
        Ok(())
    }
}

/// Where a frame change to `label` stopped: for `gaming`, the level
/// start's own error on a copy of the state from before.
fn locate(mut before: Game, label: FrameLabel, clock: &mut impl FnMut() -> f64) -> Stop {
    if label != FrameLabel::Gaming {
        return Stop::FrameChange;
    }
    before.state.main_timeline_frame = label.frame();
    let mut events = Events::default();
    match pb2_game::main_timeline::start_game::start_game(
        &mut before.state,
        &mut before.world,
        &mut before.level,
        &mut events,
        clock,
    ) {
        Ok(()) => Stop::FrameChange,
        Err(error) => Stop::Start(error),
    }
}
