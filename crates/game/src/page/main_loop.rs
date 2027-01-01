//! The page's game loop.
//!
//! Two animation frame callbacks run on every frame of the browser, in
//! the order they were requested: [`tick_frame`] runs a tick once the
//! clock has reached the next tick time, which then moves on by whole
//! ticks of the chosen frame rate; [`render_frame`] draws the stage when
//! the screen refresh rate is unlimited (otherwise the tick draws it). A
//! timer ([`catch_up_timer`]) runs a late tick while no animation frame
//! comes, as in a hidden window; every animation frame puts it off by a
//! second.
//!
//! A tick ([`dispatch`]) first gives the game the pointer's position,
//! then runs the stage's frame listeners: the game's timer lists, then the
//! game's frame handler while it listens. The drawing ([`render`]) places
//! the characters and guns at their positions interpolated to a moment
//! between the last two ticks when the refresh rate is unlimited.
use crate::contact::{Events, js_min};
use crate::frame::FrameInput;
use crate::page::pointer::apply_mouse_move;
use crate::page::{Page, PageAction, PageHost, PageStop};
use alloc::collections::VecDeque;

/// Milliseconds in a second.
const SECOND: f64 = 1000.0;

/// Ticks per second for `framerate` 1, 2 and anything else.
const RATES: (f64, f64, f64) = (20.0, 30.0, 60.0);

/// The `framerate` values of the two slower rates.
const FRAMERATES: (f64, f64) = (1.0, 2.0);

/// How late past the next tick time the catch-up timer runs a tick.
const CATCH_UP_LATENESS: f64 = 75.0;

/// The catch-up timer's delay while the page is visible.
const CATCH_UP_DELAY: f64 = 75.0;

/// The catch-up timer's delay while the page is hidden, and after an
/// animation frame.
const CATCH_UP_IDLE_DELAY: f64 = 1000.0;

/// How far past the end of the last tick a drawing interpolates at most.
const INTERPOLATION_REACH: f64 = 64.0;

/// Drawing durations the interpolation lead averages.
const RENDER_DURATIONS: usize = 6;

/// Whether the browser shows the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    /// The page is shown.
    Visible,
    /// The page is hidden (`document.visibilityState` is not `visible`).
    Hidden,
}

/// The loop's variables.
#[derive(Debug, Clone, PartialEq)]
pub struct MainLoop {
    /// The time of the next tick: 0 where it is declared.
    pub next_tick: f64,
    /// Deadline of the next connection pass between ticks.
    pub next_network: f64,
    /// The time from which the next animation frame draws: 0 where it is
    /// declared, infinite once it drew.
    pub render_due: f64,
    /// The end of the last tick: 0 where it is declared.
    pub last_tick_end: f64,
    /// The average duration of the last drawings, which the
    /// interpolation time leads by: 0 where it is declared.
    pub render_lead: f64,
    /// The end and duration of each tick of the last second.
    pub tick_durations: VecDeque<(f64, f64)>,
    /// The durations of the last drawings, at most six.
    pub render_durations: VecDeque<f64>,
    /// The end and duration of each drawing of the last second.
    pub render_times: VecDeque<(f64, f64)>,
    /// When the catch-up timer is due on the host's timer clock, `None`
    /// while it is not set.
    pub catch_up_due: Option<f64>,
}

impl Default for MainLoop {
    fn default() -> Self {
        Self {
            next_tick: 0.0,
            next_network: 0.0,
            render_due: 0.0,
            last_tick_end: 0.0,
            render_lead: 0.0,
            tick_durations: VecDeque::new(),
            render_durations: VecDeque::new(),
            render_times: VecDeque::new(),
            catch_up_due: None,
        }
    }
}

/// The time between two ticks for `framerate`, in milliseconds.
#[expect(clippy::float_cmp, reason = "The original compares with `===`")]
#[must_use]
pub fn tick_delay(framerate: f64) -> f64 {
    let (slow, middle, fast) = RATES;
    let (slow_setting, middle_setting) = FRAMERATES;
    match framerate {
        setting if setting == slow_setting => SECOND / slow,
        setting if setting == middle_setting => SECOND / middle,
        _ => SECOND / fast,
    }
}

/// Set the catch-up timer `delay` milliseconds ahead.
fn set_catch_up_timer(page: &mut Page, host: &mut impl PageHost, delay: f64) {
    page.main_loop.catch_up_due = Some(host.timer_now() + delay);
}

/// The page's start of the loop: the catch-up timer is set 75
/// milliseconds ahead, and both animation frame callbacks are requested.
pub fn start(page: &mut Page, host: &mut impl PageHost) {
    set_catch_up_timer(page, host, CATCH_UP_DELAY);
}

/// The first animation frame callback: a tick when it is time, then the
/// catch-up timer, if set, is put off by a second.
///
/// # Errors
/// As [`dispatch`].
pub fn tick_frame(page: &mut Page, host: &mut impl PageHost) -> Result<(), PageStop> {
    dispatch(page, host, Dispatch::Tick)?;
    if page.main_loop.catch_up_due.is_some() {
        set_catch_up_timer(page, host, CATCH_UP_IDLE_DELAY);
    }
    Ok(())
}

/// The second animation frame callback: the drawing, when the refresh
/// rate is unlimited.
///
/// # Errors
/// As [`dispatch`].
pub fn render_frame(page: &mut Page, host: &mut impl PageHost) -> Result<(), PageStop> {
    page.main_loop.render_due = host.date_now();
    dispatch(page, host, Dispatch::Render)
}

/// The catch-up timer: a tick when the next tick is 75 milliseconds late,
/// then the timer is set again, a second ahead while the page is hidden.
///
/// # Errors
/// As [`dispatch`].
pub fn catch_up_timer(
    page: &mut Page,
    host: &mut impl PageHost,
    visibility: Visibility,
) -> Result<(), PageStop> {
    page.main_loop.catch_up_due = None;
    let now = host.date_now();
    if now >= page.main_loop.next_tick + CATCH_UP_LATENESS {
        dispatch(page, host, Dispatch::Tick)?;
    }
    let delay = match visibility {
        Visibility::Visible => CATCH_UP_DELAY,
        Visibility::Hidden => CATCH_UP_IDLE_DELAY,
    };
    set_catch_up_timer(page, host, delay);
    Ok(())
}

/// Which of the loop's two kinds of call a dispatch is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dispatch {
    /// May run a tick.
    Tick,
    /// May draw.
    Render,
}

/// The loop's dispatch: a tick when asked for one and the clock has
/// reached the next tick time; a drawing when asked for one, the refresh
/// rate is unlimited and the clock has reached the drawing's time.
///
/// # Errors
/// What the tick's listeners or the drawing return, or the site where
/// a connection or the periodic integrity scan stopped.
pub fn dispatch(page: &mut Page, host: &mut impl PageHost, kind: Dispatch) -> Result<(), PageStop> {
    let now = host.date_now();
    if now >= page.main_loop.next_network {
        schedule_network(page, host, now)?;
    }
    if kind == Dispatch::Tick && now >= page.main_loop.next_tick {
        schedule_network(page, host, now)?;
        apply_mouse_move(&mut page.pointer, &page.layout, &mut page.game.state);
        let started = host.date_now();
        enter_frame(page, host)?;
        let ended = host.date_now();
        let duration = ended - started;
        let main_loop = &mut page.main_loop;
        main_loop.tick_durations.push_back((ended, duration));
        while main_loop
            .tick_durations
            .front()
            .is_some_and(|(end, _)| *end < ended - SECOND)
        {
            main_loop.tick_durations.pop_front();
        }
        main_loop.last_tick_end = ended;
        if let Some(window) = &mut page.window
            && page.game.state.system_non_stop
            && window.files.0 >= window.files.1
            && crate::main_timeline::FrameLabel::from_frame(page.game.state.main_timeline_frame)
                == Some(crate::main_timeline::FrameLabel::Gaming)
            && let Some((trace, payload)) = window.benchmark.record_tick(
                duration,
                (page.layout.canvas_width, page.layout.canvas_height),
                page.layout.display_scale,
            )
        {
            page.actions
                .push(PageAction::PerformanceReport(trace, payload));
        }
        let delay = tick_delay(page.settings.framerate);
        if main_loop.next_tick < now - SECOND {
            main_loop.next_tick = now - SECOND;
        }
        while main_loop.next_tick <= now {
            main_loop.next_tick += delay;
        }
        if !page.game.state.unlimited_screen_refresh_rate {
            render(page, host)?;
        }
        run_network(page, host, now)?;
        scan_page(page, host)?;
    }
    let is_render_due = kind == Dispatch::Render
        && page.game.state.unlimited_screen_refresh_rate
        && now >= page.main_loop.render_due;
    if is_render_due {
        render(page, host)?;
        page.main_loop.render_due = f64::INFINITY;
    }
    Ok(())
}

/// A pass due on its own clock or immediately before a tick resets the
/// deadline; the pass after drawing does not. Both can run at one time.
fn schedule_network(page: &mut Page, host: &mut impl PageHost, now: f64) -> Result<(), PageStop> {
    let (socket, peer) = crate::multiplayer::connection::SEND_DELAY;
    let delay = if page.game.state.multiplayer.pending_connection.is_some() {
        peer
    } else {
        socket
    };
    page.main_loop.next_network = now + delay;
    run_network(page, host, now)
}

/// A connection reads the wall clock for both game clocks, and the
/// host's monotonic timer for fine-grained elapsed time.
struct NetworkTime<'host, Host>(&'host mut Host);

impl<Host: PageHost> crate::multiplayer::NetworkClock for NetworkTime<'_, Host> {
    fn date_now(&mut self) -> f64 {
        self.0.date_now()
    }
    fn timer(&mut self) -> f64 {
        self.0.date_now()
    }
    fn performance_now(&mut self) -> f64 {
        self.0.timer_now()
    }
}

/// Dispatch the connection list at the dispatch's original wall time.
fn run_network(page: &mut Page, host: &mut impl PageHost, now: f64) -> Result<(), PageStop> {
    let game = &mut page.game;
    let mut events = Events::default();
    let result = crate::multiplayer::run_connections(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        now,
        &mut NetworkTime(host),
    );
    if result.is_ok() && !game.state.multiplayer.is_server {
        events
            .0
            .retain(|event| !matches!(event, crate::contact::Event::TamperSnapshot));
        page.guard
            .close_protected_arrays(&mut game.level, &mut events);
    }
    if !events.0.is_empty() {
        host.page_events(events);
    }
    result.map_err(|stop| PageStop::PageTask(stop.site))
}

/// Before the window has loaded, the scan callback has an empty body.
fn scan_page(page: &mut Page, host: &mut impl PageHost) -> Result<(), PageStop> {
    let Some(window) = &page.window else {
        return Ok(());
    };
    let mut events = Events::default();
    let actions = page
        .guard
        .scan(
            &mut page.game.state,
            &mut page.game.level,
            &mut events,
            &window.location,
            window.view.as_ref(),
            &mut NetworkTime(host),
        )
        .map_err(PageStop::PageTask)?;
    if !events.0.is_empty() {
        host.page_events(events);
    }
    page.actions
        .extend(actions.into_iter().map(PageAction::Integrity));
    Ok(())
}

/// The stage's frame listeners, in the order they were added: the
/// cursor's ([`crate::page::cursor::follow_pointer`]), the game's timer
/// lists, the cursor's animation
/// ([`crate::page::cursor::advance_cursor`], added at the page's start
/// after the scripts), then the game's frame handler while it listens,
/// then those of the display clips, which the host runs
/// ([`PageHost::display_frame_listeners`]).
///
/// # Errors
/// [`PageStop::TimerLists`] or [`PageStop::Frame`] where they return
/// `None`, [`PageStop::Draws`] where the draws ran out in the frame.
fn enter_frame(page: &mut Page, host: &mut impl PageHost) -> Result<(), PageStop> {
    let mut events = Events::default();
    crate::page::cursor::follow_pointer(page, &mut events);
    host.supply(&mut page.game.state);
    let game = &mut page.game;
    crate::timeouts::run_timeouts(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        &mut || host.date_now(),
    )
    .ok_or(PageStop::TimerLists)?;
    page.game.take_timeouts(host);
    crate::page::cursor::advance_cursor(page, &mut events);
    if !page.game.state.main_timeline.listeners.enter_frame {
        let mut events = Events::default();
        if run_decor_listeners(page, host, &mut events).is_err() {
            return Err(PageStop::Frame(events));
        }
        host.frame_change_ended(events);
        host.display_frame_listeners(&page.game);
        return Ok(());
    }
    host.supply(&mut page.game.state);
    host.frame_handler_starts(&page.game);
    let mut events = Events::default();
    let input = FrameInput {
        stage_mouse: page.pointer.stage_mouse,
    };
    let game = &mut page.game;
    let finished = crate::frame::on_enter_frame(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        input,
        &mut || host.date_now(),
    );
    if finished.is_none() {
        if page.game.state.draws.is_empty() {
            return Err(PageStop::Draws);
        }
        return Err(PageStop::Frame(events));
    }
    if run_decor_listeners(page, host, &mut events).is_err() {
        return Err(PageStop::Frame(events));
    }
    host.frame_handler_ended(events);
    page.game.take_timeouts(host);
    host.display_frame_listeners(&page.game);
    Ok(())
}

/// The decorations' frame listeners after the game's frame handler
/// ([`crate::decor_listeners::run`]), their events added to `events`.
///
/// # Errors
/// The place where a listener throws or stops.
fn run_decor_listeners(
    page: &mut Page,
    host: &mut impl PageHost,
    events: &mut Events,
) -> Result<(), crate::site::Site> {
    let shared = core::cell::RefCell::new(host);
    let clock = || shared.borrow_mut().date_now();
    let game = &mut page.game;
    crate::decor_listeners::run(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        events,
        &clock,
    )
}

/// The page's drawing of the stage. The game first takes the pointer's
/// position and the cursor clip moves to it; the moment drawn is the end of the last tick plus up to 64
/// milliseconds, led by the average duration of the last drawings. With
/// an unlimited refresh rate while the game runs, each living character
/// and each gun is placed at its atoms' positions interpolated to that
/// moment (which also writes the globals `xx`, `trans` and `minus_trans`
/// and the gun clip fields of the global `mc`); then the host draws.
///
/// # Errors
/// [`PageStop::Render`] where a character or a gun cannot be placed.
///
/// # Incomplete
/// The display only parts are the host's: the cursor clip, the clips
/// interpolated with the atoms, the debug and performance texts and the
/// trajectory of a held grenade. The queue of HUD messages shown one at a
/// time is not translated.
pub fn render(page: &mut Page, host: &mut impl PageHost) -> Result<(), PageStop> {
    apply_mouse_move(&mut page.pointer, &page.layout, &mut page.game.state);
    crate::page::cursor::place_for_drawing(page);
    let time = js_min(
        page.main_loop.last_tick_end + INTERPOLATION_REACH,
        host.date_now(),
    ) + page.main_loop.render_lead;
    let started = host.date_now();
    let starts = &mut page.game.state.render_frame_starts;
    starts.push_back(started);
    while starts
        .front()
        .is_some_and(|start| *start < started - SECOND)
    {
        starts.pop_front();
    }
    let state = &page.game.state;
    if state.unlimited_screen_refresh_rate && state.system_non_stop {
        let placed = place_moving_objects(page, time).ok_or(PageStop::Render)?;
        host.moving_objects_placed(placed);
    }
    host.draw(&page.game, time);
    let ended = host.date_now();
    let duration = ended - started;
    let main_loop = &mut page.main_loop;
    main_loop.render_durations.push_back(duration);
    if main_loop.render_durations.len() > RENDER_DURATIONS {
        main_loop.render_durations.pop_front();
    }
    let mut sum = 0.0;
    for each in &main_loop.render_durations {
        sum += each;
    }
    let count =
        crate::atom::index_value(main_loop.render_durations.len()).ok_or(PageStop::Render)?;
    main_loop.render_lead = sum / count;
    main_loop.render_times.push_back((ended, duration));
    while main_loop
        .render_times
        .front()
        .is_some_and(|(end, _)| *end < ended - SECOND)
    {
        main_loop.render_times.pop_front();
    }
    if let Some(window) = &mut page.window
        && page.game.state.system_non_stop
        && window.files.0 >= window.files.1
    {
        window.benchmark.record_render(duration);
    }
    Ok(())
}

/// Each living character, then each gun, placed as at `time`; the
/// redraws' events, which place the characters' clips.
fn place_moving_objects(page: &mut Page, time: f64) -> Option<Events> {
    let game = &mut page.game;
    let mut events = Events::default();
    for index in 0..game.world.mens.len() {
        if game.world.mens.get(index)?.io {
            crate::character_redraw::redraw_character(
                &mut game.state,
                &mut game.world,
                &mut events,
                index,
                time,
            )?;
        }
    }
    let mut index = 0.0;
    while index < game.state.gunstotal {
        let gun = game.world.guns.get(crate::atom::slot(index)?)?;
        if gun.io {
            crate::gun_pickup::place_from_atoms(&game.state, &mut game.world, index, time)?;
        }
        index += 1.0;
    }
    Some(events)
}
