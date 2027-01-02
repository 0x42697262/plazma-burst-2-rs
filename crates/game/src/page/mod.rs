//! The page around the game: what the browser page does between the
//! game's own functions, so that a host (the desktop window, a replay)
//! drives the game exactly as the page does.
//!
//! - [`settings`]: the saved settings, loaded at the page's start and
//!   stored when the game saves.
//! - [`main_loop`]: the page's two animation frame callbacks and its
//!   catch-up timer, which decide when a tick runs, and the drawing of the
//!   stage after it.
//! - [`pointer`]: the stage's layout in the window and the pointer, whose
//!   position reaches the game's `mouseX` and `mouseY` only when a tick or
//!   a drawing starts.
//! - [`input`]: the page's key and mouse handlers, which run the stage's
//!   listeners as soon as the browser dispatches the event.
//!
//! A host implements [`PageHost`]: the clock, the random draws, and the
//! drawing. It calls the page's entry points in the order the browser
//! would: [`main_loop::tick_frame`] then [`main_loop::render_frame`] on
//! each animation frame, [`main_loop::catch_up_timer`] when its timer is
//! due, the handlers of [`input`] as events arrive and
//! [`Game::run_page_timeouts`] for the game's own timeouts.
pub mod cursor;
pub mod input;
pub mod integrity;
pub mod main_loop;
pub mod pointer;
pub mod quick_load;
pub mod settings;
pub mod stage_api;
pub mod startup;
pub mod text_field;
pub mod url_loader;

use crate::atom::World;
use crate::contact::{Events, State};
use crate::main_timeline::{FrameLabel, PageTimeoutCall, go_to_and_stop};
use crate::map_load::LoadInput;
use crate::map_load::level::Level;
use crate::page::main_loop::MainLoop;
use crate::page::pointer::{Layout, Pointer};
use crate::page::settings::{PageSettings, SaveData};
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

/// The page: the game and what the page keeps around it.
#[derive(Debug, Clone, Default)]
pub struct Page {
    /// The game.
    pub game: Game,
    /// The game loop's variables.
    pub main_loop: MainLoop,
    /// The pointer.
    pub pointer: Pointer,
    /// The stage's place in the window.
    pub layout: Layout,
    /// The settings the page holds.
    pub settings: PageSettings,
    /// The save's `data` object.
    pub save: SaveData,
    /// The page's integrity guard.
    pub guard: crate::page::integrity::PageGuard,
    /// Browser state from the window load task. Desktop levels without
    /// a script environment have no browser globals to inspect.
    pub window: Option<Window>,
    /// Effects of the page's own callbacks, in dispatch order. The host
    /// drains them between calls, separately from the game's frame events.
    pub actions: Vec<PageAction>,
}

/// Host objects that remain live after the window load task. A view
/// must read current functions and identities, not the setup snapshot.
#[derive(Debug, Clone)]
pub struct Window {
    /// The current location, read on the first integrity pass.
    pub location: String,
    /// The live script environment. Cloning a page keeps its identity.
    pub view: alloc::sync::Arc<dyn integrity::GuardView + Send + Sync>,
    /// The quick-play popup which takes Escape before a screen does.
    pub quick_panel_visible: bool,
    /// The running performance counters.
    pub benchmark: startup::BenchmarkStats,
    /// Resource completions and total requests, in that order.
    pub files: (f64, f64),
}

/// Effects delivered to the browser outside the game's own frame listener.
#[derive(Debug, Clone, PartialEq)]
pub enum PageAction {
    /// The benchmark traces the text, then sends the serialized payload.
    PerformanceReport(String, String),
    /// A menu click or browser effect after the key listeners ran.
    Keyboard(input::PageKeyAction),
    /// A guard action for the host's timer or location.
    Integrity(integrity::GuardAction),
}

/// What a level start needs from the host.
#[derive(Debug, Clone)]
pub struct LevelStart {
    /// The map's text.
    pub map_text: String,
    /// The name the player typed.
    pub nickname: String,
    /// The save's `data` object, empty without a save.
    pub save: SaveData,
    /// The window's inner width and height.
    pub window: (f64, f64),
    /// The maps the page's script holds by name, `cached_maps`: the
    /// campaign's levels, each the text the script gives it.
    pub cached_maps: Vec<(String, String)>,
}

impl Page {
    /// The window load hook runs exactly once. The benchmark is initially
    /// disabled on localhost. The guard saves its own copy of the live
    /// reference identities and non-native function sources.
    pub fn window_loaded(
        &mut self,
        location: String,
        hostname: &str,
        is_compiled: bool,
        view: alloc::sync::Arc<dyn integrity::GuardView + Send + Sync>,
        host: &mut impl PageHost,
    ) {
        if self.guard.loaded {
            return;
        }
        let mut benchmark = startup::BenchmarkStats::default();
        if hostname != "localhost" {
            benchmark.reset();
        }
        self.guard
            .on_load(is_compiled, view.as_ref(), host.date_now());
        self.window = Some(Window {
            location,
            view,
            benchmark,
            files: (0.0, 0.0),
            quick_panel_visible: false,
        });
    }

    /// Run the timeouts due at `now` on the timer clock, each as its own
    /// task, in the order they were set.
    ///
    /// # Errors
    /// As [`Page::run_timeout`].
    pub fn run_page_timeouts(
        &mut self,
        now: f64,
        host: &mut impl PageHost,
    ) -> Result<(), PageStop> {
        while let Some(index) = self
            .game
            .timeouts
            .iter()
            .position(|pending| pending.due <= now)
        {
            self.run_timeout(index, host)?;
        }
        Ok(())
    }

    /// Run the pending timeout at `index` as its own task: the quick
    /// load ([`quick_load::load_now`]) or the game's own.
    ///
    /// # Errors
    /// What the task returns.
    pub fn run_timeout(&mut self, index: usize, host: &mut impl PageHost) -> Result<(), PageStop> {
        let Some(pending) = self.game.timeouts.get(index).copied() else {
            return Ok(());
        };
        if pending.call == PageTimeoutCall::QuickLoad {
            self.game.timeouts.remove(index);
            return quick_load::load_now(self, host);
        }
        self.game.run_timeout(index, host)
    }

    /// Start the page and a level on it: the page's declarations, the
    /// settings loaded from the save (once where the game's script runs
    /// and once where the page starts), the window's size, the loop's
    /// start, then the stage goes to `gaming`, whose frame change starts
    /// the level.
    ///
    /// # Errors
    /// [`PageStop::Draws`] where the declarations run out of draws,
    /// [`PageStop::FrameChange`] where the level start stops.
    pub fn start(start: LevelStart, host: &mut impl PageHost) -> Result<Self, PageStop> {
        Self::start_from(start, host, MapChoice::Direct)
    }

    /// Start the page in the menu flow, beginning at the name prompt screen
    /// (which immediately queues the transition to the main menu when a
    /// nickname is already saved).
    ///
    /// # Errors
    /// [`PageStop::Draws`] where declarations run out of random draws, or
    /// [`PageStop::FrameChange`] where entering the initial screen fails.
    pub fn start_menus(
        save: SaveData,
        window: (f64, f64),
        cached_maps: Vec<(String, String)>,
        host: &mut impl PageHost,
    ) -> Result<Self, PageStop> {
        let mut page = Self {
            save,
            ..Self::default()
        };
        let game = &mut page.game;
        host.supply(&mut game.state);
        crate::main_timeline::page::declare_page(
            &mut game.state,
            &mut game.world,
            &mut game.level,
            &mut || host.date_now(),
        )
        .ok_or(PageStop::Draws)?;
        page.game.state.cached_maps = cached_maps;
        settings::load_settings(&mut page.save, &mut page.game.state, &mut page.settings);
        settings::load_settings(&mut page.save, &mut page.game.state, &mut page.settings);
        crate::main_timeline::menu_screens::apply_menu_save_defaults(
            &mut page.game.state,
            &page.save,
        );
        let (width, height) = window;
        input::resize(&mut page, width, height);
        main_loop::start(&mut page, host);
        page.game.state.main_timeline.load_input.has_blood_overlays = true;
        page.game.change_frame(FrameLabel::NamePrompt, host)?;
        Ok(page)
    }

    /// [`Page::start`] of a map the player typed into the custom map
    /// screen: before the level starts, the screen's frame script resets
    /// the volumes and the gravitator's sound, zeroes `fun_time_spend` and
    /// sets `force_custom_map` (custom maps keep their characters' own
    /// heads, among others), as the page does when it shows the screen.
    ///
    /// # Errors
    /// As [`Page::start`], and [`PageStop::FrameChange`] where the
    /// gravitator's sound stops.
    pub fn start_custom_map(start: LevelStart, host: &mut impl PageHost) -> Result<Self, PageStop> {
        Self::start_from(start, host, MapChoice::CustomMapScreen)
    }

    /// [`Page::start`] with the way the player chose the map.
    fn start_from(
        start: LevelStart,
        host: &mut impl PageHost,
        choice: MapChoice,
    ) -> Result<Self, PageStop> {
        let mut page = Self {
            save: start.save,
            ..Self::default()
        };
        let game = &mut page.game;
        host.supply(&mut game.state);
        crate::main_timeline::page::declare_page(
            &mut game.state,
            &mut game.world,
            &mut game.level,
            &mut || host.date_now(),
        )
        .ok_or(PageStop::Draws)?;
        page.game.state.cached_maps = start.cached_maps;
        settings::load_settings(&mut page.save, &mut page.game.state, &mut page.settings);
        settings::load_settings(&mut page.save, &mut page.game.state, &mut page.settings);
        let (width, height) = start.window;
        input::resize(&mut page, width, height);
        main_loop::start(&mut page, host);
        let state = &mut page.game.state;
        state.main_timeline.load_input = LoadInput {
            map_text: start.map_text,
            nickname: start.nickname,
            has_blood_overlays: true,
            ..state.main_timeline.load_input.clone()
        };
        match choice {
            MapChoice::Direct => {}
            MapChoice::CustomMapScreen => {
                let before = page.game.clone();
                let game = &mut page.game;
                let mut events = crate::contact::Events::default();
                crate::main_timeline::screens::reset_vol(&mut game.state);
                crate::gravitator_sound::update_gravitator_vol(
                    &mut game.state,
                    &game.world,
                    &mut game.level,
                    &mut events,
                    &mut || host.date_now(),
                )
                .ok_or_else(|| PageStop::FrameChange(FrameLabel::Custom, Box::new(before)))?;
                game.state.fun_time_spend = 0.0;
                game.state.force_custom_map = true;
                host.frame_change_ended(events);
            }
        }
        page.game.change_frame(FrameLabel::Gaming, host)?;
        Ok(page)
    }
}

/// How the player came to the level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MapChoice {
    /// The page starts the level at once.
    Direct,
    /// Through the custom map screen.
    CustomMapScreen,
}

/// The game's state between tasks of the page.
#[derive(Debug, Clone, Default)]
pub struct Game {
    /// The globals.
    pub state: State,
    /// The atoms, characters and objects.
    pub world: World,
    /// The level.
    pub level: Level,
    /// The page's pending `setTimeout` and `setInterval` calls of the game.
    pub timeouts: Vec<PendingTimeout>,
}

/// A `setTimeout` call of the game the page has not run yet, or the next
/// run of a `setInterval`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PendingTimeout {
    /// When it is due, on the host's timer clock ([`PageHost::timer_now`]).
    pub due: f64,
    /// The delay it was set with, in milliseconds.
    pub delay: f64,
    /// What it runs.
    pub call: PageTimeoutCall,
}

/// What the page asks of its host.
pub trait PageHost {
    /// `Date.now()`: each call is one read of the page's clock.
    fn date_now(&mut self) -> f64;
    /// The clock the browser's timers are due by. Reading it is not a read
    /// of the page.
    fn timer_now(&mut self) -> f64;
    /// Top up the game's queue of `Math.random()` values and its
    /// `performance.now()` reads, and give the loading of the sound
    /// library ([`State::sound_library`]), before game code runs.
    fn supply(&mut self, state: &mut State);
    /// Events from a page task outside the frame listener share the
    /// display's handling of events from an external frame change.
    fn page_events(&mut self, events: Events) {
        self.frame_change_ended(events);
    }
    /// The game's frame handler is about to run on `game`.
    fn frame_handler_starts(&mut self, game: &Game);
    /// The game's frame handler finished with these events.
    fn frame_handler_ended(&mut self, events: Events);
    /// The drawing placed the characters and guns as at its moment, with
    /// these events (the characters' redraws).
    fn moving_objects_placed(&mut self, events: Events) {
        let _ = events;
    }
    /// Draw the stage, the moving objects placed as at `time`.
    fn draw(&mut self, game: &Game, time: f64);
    /// A frame change of the stage outside the frame handler (the page's
    /// start of the level) finished with these events, which the screen
    /// follows as it follows the frame handler's.
    fn frame_change_ended(&mut self, events: Events) {
        drop(events);
    }
    /// A pending timeout of the game finished with these events.
    fn timeout_ended(&mut self, events: Events) {
        drop(events);
    }
    /// The stage's frame listeners the display clips added after the
    /// game's frame handler (a decoration's animation of its sprites) run
    /// now, reading the game as the frame handler left it.
    fn display_frame_listeners(&mut self, game: &Game) {
        let _ = game;
    }
}

/// Where the page stopped running the game.
#[derive(Debug)]
pub enum PageStop {
    /// The random draw queue ran out.
    Draws,
    /// A frame change of the stage returned `None`; the game from before
    /// it.
    FrameChange(FrameLabel, Box<Game>),
    /// A page timeout returned `None` without an exception; the game from
    /// before it.
    Timeout(PageTimeoutCall, Box<Game>),
    /// The stage's listener of the game's timer lists returned `None`.
    TimerLists,
    /// The frame handler returned `None`, with the events of the tick.
    Frame(Events),
    /// The key handler of this key code returned `None`, with its events.
    KeyHandler(u32, Events),
    /// The mouse down handler returned `None`.
    MouseHandler,
    /// A page callback outside the frame handler stopped at this site.
    PageTask(crate::site::Site),
    /// A character or a gun could not be placed for drawing.
    Render,
}

impl Game {
    /// `gotoAndStop(label)` of the stage, which runs the frame change and,
    /// for `gaming`, the level start.
    ///
    /// # Errors
    /// [`PageStop::FrameChange`] where it returns `None`.
    pub fn change_frame(
        &mut self,
        label: FrameLabel,
        host: &mut impl PageHost,
    ) -> Result<(), PageStop> {
        let before = self.clone();
        let mut events = Events::default();
        host.supply(&mut self.state);
        let Self {
            state,
            world,
            level,
            ..
        } = self;
        let changed = go_to_and_stop(state, world, level, &mut events, label, &mut || {
            host.date_now()
        });
        if changed.is_none() {
            return Err(PageStop::FrameChange(label, Box::new(before)));
        }
        host.frame_change_ended(events);
        self.take_timeouts(host);
        Ok(())
    }

    /// The answer of the server's respawn queue arrives, a task of the
    /// page: its handler ([`crate::respawn::queue::answer_respawn_queue`])
    /// runs with the request's `load_count` and the answer's first element.
    pub fn answer_respawn_queue(
        &mut self,
        load_count: f64,
        answer: Option<&str>,
        host: &mut impl PageHost,
    ) {
        crate::respawn::queue::answer_respawn_queue(
            &mut self.state,
            &mut self.level,
            load_count,
            answer,
            &mut || host.date_now(),
        );
    }

    /// Drop the pending timeouts the game cleared, then move the timeouts
    /// it set into the list, due their delay from now on the timer clock.
    pub fn take_timeouts(&mut self, host: &mut impl PageHost) {
        for cleared in core::mem::take(&mut self.state.main_timeline.cleared_timeouts) {
            if let Some(index) = self
                .timeouts
                .iter()
                .position(|pending| pending.call == cleared)
            {
                self.timeouts.remove(index);
            }
        }
        if self.state.main_timeline.page_timeouts.is_empty() {
            return;
        }
        let now = host.timer_now();
        for timeout in self.state.main_timeline.page_timeouts.drain(..) {
            self.timeouts.push(PendingTimeout {
                due: now + timeout.delay,
                delay: timeout.delay,
                call: timeout.call,
            });
        }
    }

    /// Run the pending timeout at `index` as its own task. A task that
    /// throws (`None` with the exception recorded, such as the badge
    /// timer's sound on a stranded channel) ends there: the page reports
    /// the error and goes on. The quick load, which reaches the page, is
    /// [`Page::run_timeout`]'s.
    ///
    /// # Errors
    /// [`PageStop::Timeout`] where it returns `None` without an
    /// exception, and for the quick load.
    fn run_timeout(&mut self, index: usize, host: &mut impl PageHost) -> Result<(), PageStop> {
        if index >= self.timeouts.len() {
            return Ok(());
        }
        let pending = self.timeouts.remove(index);
        let before = self.clone();
        let mut events = Events::default();
        host.supply(&mut self.state);
        let Self {
            state,
            world,
            level,
            ..
        } = self;
        let clock = &mut || host.date_now();
        let ran = match pending.call {
            PageTimeoutCall::StartLevelAfterLoading => {
                crate::main_timeline::screens::start_level_after_loading(
                    state,
                    world,
                    level,
                    &mut events,
                    clock,
                )
            }
            PageTimeoutCall::ShrinkDarkness => {
                crate::main_timeline::start_game::finish::shrink_darkness(&mut events);
                Some(())
            }
            PageTimeoutCall::LeaveFailedLevel => {
                crate::main_timeline::start_game::leave_failed_level(
                    state,
                    world,
                    level,
                    &mut events,
                    clock,
                )
            }
            PageTimeoutCall::AwardLevelBadge => {
                let shared = core::cell::RefCell::new(clock);
                let timer = || (shared.borrow_mut())();
                crate::badge::award_level_badge(state, &mut events, &timer)
            }
            PageTimeoutCall::QuickSave => {
                crate::quick_save::save_now(state, world, level, &mut events, clock)
            }
            PageTimeoutCall::QuickLoad => None,
            PageTimeoutCall::ScreenshotReady => {
                crate::screenshot::screenshot_ready(state);
                Some(())
            }
            PageTimeoutCall::SongFade(handle) => {
                crate::custom_song::fade_tick(state, level, &mut events, handle, clock)
            }
            PageTimeoutCall::ForgetPlayerInfo(index) => {
                crate::experience::forget_player_info(state, world, level, index)
            }
            PageTimeoutCall::NamePromptContinue => {
                crate::main_timeline::menu_screens::continue_after_name_prompt(
                    state,
                    world,
                    level,
                    &mut events,
                    clock,
                )
            }
        };
        let is_page_error = ran.is_none() && crate::thrown::catch(state).is_some();
        if ran.is_none() && !is_page_error {
            return Err(PageStop::Timeout(pending.call, Box::new(before)));
        }
        host.timeout_ended(events);
        if pending.call.is_interval() {
            self.repeat_interval(pending, host);
        }
        self.take_timeouts(host);
        Ok(())
    }

    /// After a run of an interval: one its run cleared ends, any other is
    /// due again a whole number of delays after the time it was due, the
    /// next such time after now on the timer clock, as a repeating timer
    /// of the browser is (a late run does not move the later ones).
    fn repeat_interval(&mut self, pending: PendingTimeout, host: &mut impl PageHost) {
        let cleared = &mut self.state.main_timeline.cleared_timeouts;
        if let Some(at) = cleared.iter().position(|call| *call == pending.call) {
            cleared.remove(at);
            return;
        }
        let now = host.timer_now();
        let late = (now - pending.due) % pending.delay;
        self.timeouts.push(PendingTimeout {
            due: now + pending.delay - late,
            ..pending
        });
    }
}
