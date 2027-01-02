//! The desktop window on the translated game `pb2_game` (feature `game`).
//!
//! The window is the browser around the page ([`pb2_game::page`]): the
//! level starts as the page starts it ([`start::load`]), with the settings
//! of the save file ([`save`]). Each redraw of the window is one animation
//! frame of the browser: the page's two frame callbacks run in their
//! order ([`pb2_game::page::main_loop::tick_frame`], then
//! [`pb2_game::page::main_loop::render_frame`]), which run a tick when it
//! is time and draw the stage at the moment the page chooses. The page's
//! timers (the catch-up timer and the game's own timeouts) run when they
//! are due, also while the window is hidden. Keys and the mouse reach the
//! page's handlers as the window gets them ([`pb2_game::page::input`]),
//! with the key codes of [`input`] and the pointer in page pixels, which
//! the page's layout maps onto the stage. Where the game stops, the window
//! shows the original line it reached ([`tick`]). The window draws no
//! mission failed screen: a click on it is a click on its retry button.
//!
//! The window has no settings screen: Ctrl+1, Ctrl+2 and Ctrl+3 press its
//! frame rate buttons (20, 30, 60), Ctrl+4 its physics quality button
//! (high, low), Ctrl+5 its screen refresh button; each change is saved as
//! the screen's closing saves it. Ctrl+Q closes the window. A browser keeps
//! these combinations for its tabs and itself, so the game never sees
//! them; every other key, F1 to F12 and Escape among them, reaches the
//! game's handlers ([`shortcut`]).
pub(crate) mod display;
mod draw;
mod draws;
mod host;
mod input;
#[cfg(test)]
mod long_run;
mod save;
mod start;
mod stop;
mod tick;
mod time_zone;

use crate::desktop::game::draw::View;
use crate::desktop::game::draws::Draws;
use crate::desktop::game::host::Host;
use crate::desktop::game::save::SaveFile;
use crate::desktop::game::stop::Stop;
use crate::desktop::media::Assets;
use crate::desktop::{HEIGHT, WIDTH, overlay};
use num_traits::ToPrimitive;
use pb2_game::frame::FrameInput;
use pb2_game::page::main_loop::Visibility;
use pb2_game::page::pointer::{STAGE_HEIGHT, STAGE_WIDTH};
use pb2_game::page::{Page, PageStop};
use pixels::{Pixels, SurfaceTexture};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{path::PathBuf, sync::Arc};
use tiny_skia::{Pixmap, Rect, Transform};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

/// Start in menus when `PB2_MAP` is unset, or load a direct map file when set.
const TITLE: &str = "Plazma Burst 2 • pb2_game   |   Ctrl+1–3 20, 30, 60 FPS   Ctrl+4 physics   Ctrl+5 refresh   |   Ctrl+Q exit";
const STATUS_TOP: usize = 4;
const STOP_TOP: usize = 16;
const RENDER_ERROR: &str = "Cannot draw the frame";

/// The frame rate buttons' values.
const FRAMERATES: [(KeyCode, f64); 3] = [
    (KeyCode::Digit1, 1.0),
    (KeyCode::Digit2, 2.0),
    (KeyCode::Digit3, 3.0),
];

/// A button of the window's own, pressed with Ctrl and a key.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shortcut {
    /// A frame rate button (1 for 20, 2 for 30, 3 for 60).
    Framerate(f64),
    /// The physics quality button.
    Physics,
    /// The screen refresh button.
    Refresh,
    /// Close the window.
    Quit,
}

/// The window's button `key` presses with Ctrl held, if any; every other
/// key goes to the game.
fn shortcut(key: KeyCode, is_ctrl_held: bool) -> Option<Shortcut> {
    if !is_ctrl_held {
        return None;
    }
    if let Some((_, framerate)) = FRAMERATES.iter().find(|(each, _)| *each == key) {
        return Some(Shortcut::Framerate(*framerate));
    }
    match key {
        KeyCode::Digit4 => Some(Shortcut::Physics),
        KeyCode::Digit5 => Some(Shortcut::Refresh),
        KeyCode::KeyQ => Some(Shortcut::Quit),
        _ => None,
    }
}

/// Milliseconds in a second.
const SECOND: f64 = 1000.0;

/// The tick time of the default frame rate, before a page starts.
const DEFAULT_TICK: f64 = 1000.0 / 60.0;

/// The page's time between ticks at `framerate`.
fn tick_delay(framerate: f64) -> f64 {
    pb2_game::page::main_loop::tick_delay(framerate)
}

/// `Date.now()`: whole milliseconds since 1970.
fn date_now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| elapsed.as_millis().to_f64())
        .unwrap_or_default()
}

/// The level, the page around it and what the window shows.
struct Session {
    page: Option<Page>,
    stop: Option<Stop>,
    host: Host<fn() -> f64>,
    save: SaveFile,
    visibility: Visibility,
    scale_factor: f64,
    is_ctrl_held: bool,
    /// The text the chat last cut or copied, which a paste reads: the
    /// window's own clipboard.
    clipboard: String,
    frame: Pixmap,
    assets: Assets,
}

impl Session {
    fn start_menus(assets: Assets, draws: Draws, window: (f64, f64)) -> Result<Self, String> {
        let mut host: Host<fn() -> f64> = Host::new(date_now, draws);
        host.enable_custom_image_network();
        let save = SaveFile::open();
        let (page, stop) = match start::load_menus(save.data(), window, &mut host) {
            Ok(page) => (Some(page), None),
            Err(stop) => (None, Some(stop)),
        };
        let mut session = Self {
            page,
            stop,
            host,
            save,
            visibility: Visibility::Visible,
            scale_factor: 1.0,
            is_ctrl_held: false,
            clipboard: String::new(),
            frame: Pixmap::new(WIDTH, HEIGHT).ok_or(RENDER_ERROR)?,
            assets,
        };
        session.write_save();
        Ok(session)
    }

    fn start(
        map: &PathBuf,
        assets: Assets,
        draws: Draws,
        window: (f64, f64),
    ) -> Result<Self, String> {
        let text =
            std::fs::read_to_string(map).map_err(|error| format!("{} — {error}", map.display()))?;
        let mut host: Host<fn() -> f64> = Host::new(date_now, draws);
        host.enable_custom_image_network();
        let save = SaveFile::open();
        let (page, stop) = match start::load(text, save.data(), window, &mut host) {
            Ok(page) => (Some(page), None),
            Err(stop) => (None, Some(stop)),
        };
        let mut session = Self {
            page,
            stop,
            host,
            save,
            visibility: Visibility::Visible,
            scale_factor: 1.0,
            is_ctrl_held: false,
            clipboard: String::new(),
            frame: Pixmap::new(WIDTH, HEIGHT).ok_or(RENDER_ERROR)?,
            assets,
        };
        session.write_save();
        Ok(session)
    }

    /// The page's result: a stop is kept and shown.
    fn follow(&mut self, result: Result<(), PageStop>) {
        if let Err(stop) = result {
            let input = self.frame_input();
            self.stop = Some(start::stop_of(stop, &mut self.host, input));
        }
        if self.host.wants_save {
            self.host.wants_save = false;
            self.write_save();
        }
    }

    fn frame_input(&self) -> FrameInput {
        FrameInput {
            stage_mouse: self
                .page
                .as_ref()
                .map(|page| page.pointer.stage_mouse)
                .unwrap_or_default(),
        }
    }

    /// The page's running page, unless it stopped.
    fn running(&mut self) -> Option<&mut Page> {
        match (&mut self.page, self.stop) {
            (Some(page), None) => Some(page),
            _ => None,
        }
    }

    /// Run the page's timers that are due: the catch-up timer, then the
    /// game's timeouts.
    fn run_timers(&mut self) {
        let now = date_now();
        let visibility = self.visibility;
        let is_catch_up_due = self
            .page
            .as_ref()
            .and_then(|page| page.main_loop.catch_up_due)
            .is_some_and(|due| due <= now);
        if is_catch_up_due {
            let result = self.with_host(|page, host| {
                pb2_game::page::main_loop::catch_up_timer(page, host, visibility)
            });
            self.follow(result);
        }
        let result = self.with_host(|page, host| page.run_page_timeouts(now, host));
        self.follow(result);
    }

    /// Run `step` on the page and the host, unless the page stopped.
    fn with_host(
        &mut self,
        step: impl FnOnce(&mut Page, &mut Host<fn() -> f64>) -> Result<(), PageStop>,
    ) -> Result<(), PageStop> {
        match (&mut self.page, self.stop) {
            (Some(page), None) => step(page, &mut self.host),
            _ => Ok(()),
        }
    }

    /// When the next timer is due, on the clock of [`date_now`].
    fn next_due(&self) -> Option<f64> {
        let page = self.page.as_ref()?;
        let timeouts = page.game.timeouts.iter().map(|pending| pending.due);
        page.main_loop
            .catch_up_due
            .into_iter()
            .chain(timeouts)
            .reduce(f64::min)
    }

    /// One animation frame of the browser: the page's two callbacks.
    fn animation_frame(&mut self) {
        let result = self.with_host(pb2_game::page::main_loop::tick_frame);
        self.follow(result);
        let result = self.with_host(pb2_game::page::main_loop::render_frame);
        self.follow(result);
    }

    fn key(&mut self, key: KeyCode, pressed: bool, text: String) {
        match shortcut(key, self.is_ctrl_held) {
            Some(Shortcut::Framerate(framerate)) => {
                if pressed && let Some(page) = self.running() {
                    pb2_game::page::settings::choose_framerate(&mut page.settings, framerate);
                    self.store_settings();
                }
                return;
            }
            Some(Shortcut::Physics) => {
                if pressed && let Some(page) = self.running() {
                    let is_low = !page.game.state.lite_phys;
                    let game = &mut page.game;
                    if pb2_game::page::settings::choose_lite_phys(
                        &mut game.state,
                        &mut game.world,
                        is_low,
                    )
                    .is_none()
                    {
                        self.stop = Some(Stop::Render);
                    }
                    self.store_settings();
                }
                return;
            }
            Some(Shortcut::Refresh) => {
                if pressed && let Some(page) = self.running() {
                    let is_unlimited = !page.game.state.unlimited_screen_refresh_rate;
                    pb2_game::page::settings::choose_unlimited_screen_refresh_rate(
                        &mut page.game.state,
                        is_unlimited,
                    );
                    self.store_settings();
                }
                return;
            }
            Some(Shortcut::Quit) | None => {}
        }
        let Some(code) = input::key_code(key) else {
            return;
        };
        if pressed
            && let (Some(page), None) = (&mut self.page, self.stop)
            && crate::desktop::game::display::screens::handle_key(page, &mut self.host, code, &text)
        {
            if self.host.wants_save {
                self.host.wants_save = false;
                self.write_save();
            }
            return;
        }
        let is_ctrl_held = self.is_ctrl_held;
        let result = if pressed {
            let press = pb2_game::chat_input::KeyPress {
                code,
                key: Some(text),
                ctrl: is_ctrl_held,
            };
            self.with_host(|page, host| pb2_game::page::input::key_press(page, host, &press))
        } else {
            self.with_host(|page, host| pb2_game::page::input::key_up(page, host, code))
        };
        self.follow(result);
        self.settle_clipboard();
    }

    /// The chat's clipboard calls, settled at once on the window's own
    /// clipboard: a cut or a copy keeps its text, a paste reads it.
    fn settle_clipboard(&mut self) {
        let Some(page) = &mut self.page else {
            return;
        };
        let calls = pb2_game::chat_input::take_clipboard_calls(&mut page.game.state);
        for call in calls {
            let result = match &call {
                pb2_game::chat_input::ClipboardCall::Cut(text)
                | pb2_game::chat_input::ClipboardCall::Copy(text) => {
                    self.clipboard.clone_from(text);
                    String::new()
                }
                pb2_game::chat_input::ClipboardCall::Paste => self.clipboard.clone(),
            };
            let mut events = pb2_game::contact::Events::default();
            pb2_game::chat_input::clipboard_settled(
                &mut page.game.state,
                &mut events,
                &call,
                pb2_game::chat_input::ClipboardResult::Done(result),
            );
        }
    }

    /// The settings screen closes: the settings go into the save.
    fn store_settings(&mut self) {
        if let Some(page) = &mut self.page {
            pb2_game::page::settings::store_settings(
                &mut page.save,
                &page.game.state,
                &page.settings,
            );
        }
        self.write_save();
    }

    fn write_save(&mut self) {
        if let Some(page) = &mut self.page {
            pb2_game::page::settings::store_settings(
                &mut page.save,
                &page.game.state,
                &page.settings,
            );
            if let Err(error) = self.save.write(&page.save) {
                eprintln!("The save was not written: {error}");
            }
        }
    }

    fn mouse(&mut self, pressed: bool) {
        let (Some(page), None) = (&mut self.page, self.stop) else {
            return;
        };
        if pressed && start::is_failed(page) {
            if let Err(stop) = start::retry(page, &mut self.host) {
                self.stop = Some(stop);
            }
            return;
        }
        if pressed {
            let cursor = page.pointer.stage_mouse;
            let texts = self.assets.stage.ui_texts();
            if crate::desktop::game::display::screens::handle_click(
                page,
                &mut self.host,
                texts,
                cursor,
            ) {
                if self.host.wants_save {
                    self.host.wants_save = false;
                    self.write_save();
                }
                return;
            }
            let result = pb2_game::page::input::mouse_down(page);
            self.follow(result);
        } else {
            pb2_game::page::input::mouse_up(page);
        }
    }

    /// Mouse wheel scrolled on the window.
    fn wheel(&mut self, delta_y: f64) {
        if let (Some(page), None) = (&mut self.page, self.stop) {
            let _ = crate::desktop::game::display::screens::handle_wheel(
                page,
                &mut self.host.menu_screen,
                delta_y,
            );
        }
    }

    /// The window's inner size changed, in physical pixels.
    fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        self.frame = Pixmap::new(width, height).ok_or(RENDER_ERROR)?;
        if let Some(page) = &mut self.page {
            pb2_game::page::input::resize(
                page,
                f64::from(width) / self.scale_factor,
                f64::from(height) / self.scale_factor,
            );
        }
        Ok(())
    }

    /// The pointer moved to `position`, in physical pixels.
    fn pointer(&mut self, horizontal: f64, vertical: f64) {
        let scale = self.scale_factor;
        if let Some(page) = &mut self.page {
            pb2_game::page::input::pointer_move(page, horizontal / scale, vertical / scale);
            crate::desktop::game::display::screens::handle_hover(
                page,
                &mut self.host.menu_screen,
                page.pointer.stage_mouse,
            );
        }
    }

    /// Draw what the page asked to draw, if it did.
    fn render(&mut self) {
        let Some(time) = self.host.drawn_at.take() else {
            if self.page.is_none() {
                self.frame.fill(tiny_skia::Color::BLACK);
                self.label();
            }
            return;
        };
        if let Some(page) = &self.page {
            let layout = &page.layout;
            let stage_scale = layout.canvas_width / STAGE_WIDTH * layout.display_scale;
            let scale = self.scale_factor;
            let stage_transform = Transform::from_row(
                (stage_scale * scale).to_f32().unwrap_or(1.0),
                0.0,
                0.0,
                (stage_scale * scale).to_f32().unwrap_or(1.0),
                (layout.left * scale).to_f32().unwrap_or_default(),
                (layout.top * scale).to_f32().unwrap_or_default(),
            );
            let label = pb2_game::main_timeline::FrameLabel::from_frame(
                page.game.state.main_timeline_frame,
            );
            let view = View {
                stage: stage_transform,
                time,
                clock: self.host.drawn_clock,
                camera: self.host.layers.position(&page.game.state, time),
                cursor: page.pointer.stage_mouse,
                sky: self.host.sky.clone(),
                backgrounds: self.host.backgrounds.clone(),
                lights: &self.host.lights,
                decors: &self.host.decors,
                characters: &self.host.characters,
                hud: &self.host.hud,
            };
            if label == Some(pb2_game::main_timeline::FrameLabel::Gaming) {
                draw::draw(&mut self.frame, &mut self.assets, &page.game, &view);
            } else {
                self.frame.fill(tiny_skia::Color::BLACK);
                self.assets.stage.draw_screen(
                    &mut self.frame,
                    stage_transform,
                    &page.game,
                    &page.settings,
                    &self.host.menu_screen,
                    page.pointer.stage_mouse,
                    self.host.drawn_clock,
                );
            }
            letterbox(&mut self.frame, &view);
        }
        self.label();
    }

    fn label(&mut self) {
        let rate = self.page.as_ref().map_or(SECOND / DEFAULT_TICK, |page| {
            SECOND / tick_delay(page.settings.framerate)
        });
        let physics = match self.page.as_ref().map(|page| page.game.state.lite_phys) {
            Some(true) => "low",
            _ => "high",
        };
        let mut status = format!("{rate:.0} FPS  physics {physics}");
        if let Some(page) = self.page.as_ref() {
            status.push_str(&game_status(&page.game.state));
        }
        overlay::label(&mut self.frame, &status, STATUS_TOP, false);
        if let Some(stop) = self.stop {
            overlay::label(&mut self.frame, &stop.to_string(), STOP_TOP, true);
        }
    }
}

/// What the window says of the game's own state: the in-level menu (this
/// window does not draw it) or a pause, and the quick saves made.
fn game_status(state: &pb2_game::contact::State) -> String {
    let mut status = String::new();
    if state.frame_close.menu_shown {
        status.push_str("  menu open: Esc resumes");
    } else if !state.system_non_stop {
        status.push_str("  paused");
    }
    let saves = state.quick_save.saves.len();
    if saves > 0 {
        status = format!("{status}  quick saves {saves} (F9 loads)");
    }
    status
}

/// Black outside the stage, which the page clips its drawing to.
fn letterbox(frame: &mut Pixmap, view: &View<'_>) {
    let size = (STAGE_WIDTH.to_f32(), STAGE_HEIGHT.to_f32());
    let (Some(stage_width), Some(stage_height)) = size else {
        return;
    };
    let Some(stage) = Rect::from_xywh(0.0, 0.0, stage_width, stage_height)
        .and_then(|stage| stage.transform(view.stage))
    else {
        return;
    };
    let (width, height) = (frame.width().to_f32(), frame.height().to_f32());
    let (Some(width), Some(height)) = (width, height) else {
        return;
    };
    let black = tiny_skia::Paint {
        shader: tiny_skia::Shader::SolidColor(tiny_skia::Color::BLACK),
        ..tiny_skia::Paint::default()
    };
    let bars = [
        Rect::from_ltrb(0.0, 0.0, width, stage.top()),
        Rect::from_ltrb(0.0, stage.bottom(), width, height),
        Rect::from_ltrb(0.0, 0.0, stage.left(), height),
        Rect::from_ltrb(stage.right(), 0.0, width, height),
    ];
    for bar in bars.into_iter().flatten() {
        frame.fill_rect(bar, &black, Transform::identity(), None);
    }
}

struct Screen {
    window: Arc<Window>,
    pixels: Pixels<'static>,
}

struct App {
    session: Session,
    screen: Option<Screen>,
    error: Option<String>,
    window_size: [u32; 2],
    stop_reported: bool,
}

impl App {
    fn handle(&mut self, events: &ActiveEventLoop, event: WindowEvent) -> Result<(), String> {
        let Some(screen) = &mut self.screen else {
            return Ok(());
        };
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                screen
                    .pixels
                    .resize_surface(size.width, size.height)
                    .map_err(|error| error.to_string())?;
                screen
                    .pixels
                    .resize_buffer(size.width, size.height)
                    .map_err(|error| error.to_string())?;
                self.session.resize(size.width, size.height)?;
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.session.scale_factor = scale_factor;
                let size = screen.window.inner_size();
                self.session.resize(size.width, size.height)?;
            }
            WindowEvent::Occluded(is_hidden) => {
                let visibility = if is_hidden {
                    Visibility::Hidden
                } else {
                    Visibility::Visible
                };
                self.session.visibility = visibility;
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.session.pointer(position.x, position.y);
            }
            WindowEvent::MouseInput { state, .. } => {
                self.session.mouse(state == ElementState::Pressed);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let vertical = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, lines) => f64::from(-lines) * 40.0,
                    winit::event::MouseScrollDelta::PixelDelta(pos) => -pos.y,
                };
                self.session.wheel(vertical);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    if shortcut(key, self.session.is_ctrl_held) == Some(Shortcut::Quit) {
                        events.exit();
                    } else {
                        let text = input::key_text(&event.logical_key);
                        self.session
                            .key(key, event.state == ElementState::Pressed, text);
                    }
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.session.is_ctrl_held = modifiers.state().control_key();
            }
            WindowEvent::RedrawRequested => {
                self.session.run_timers();
                self.session.animation_frame();
                self.session.render();
                if let (Some(stop), false) = (self.session.stop, self.stop_reported) {
                    eprintln!("{stop}");
                    screen.window.set_title(&format!("{TITLE}   |   {stop}"));
                    self.stop_reported = true;
                }
                let pixels = screen.pixels.frame_mut();
                if pixels.len() == self.session.frame.data().len() {
                    pixels.copy_from_slice(self.session.frame.data());
                }
                screen.window.pre_present_notify();
                screen.pixels.render().map_err(|error| error.to_string())?;
                screen.window.request_redraw();
            }
            _ => {}
        }
        Ok(())
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.screen.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title(TITLE)
            .with_inner_size(LogicalSize::new(self.window_size[0], self.window_size[1]));
        let opened = events
            .create_window(attributes)
            .map_err(|error| error.to_string())
            .and_then(|window| {
                let window = Arc::new(window);
                let size = window.inner_size();
                self.session.scale_factor = window.scale_factor();
                let surface = SurfaceTexture::new(size.width, size.height, window.clone());
                let pixels = Pixels::new(size.width, size.height, surface)
                    .map_err(|error| error.to_string())?;
                self.session.resize(size.width, size.height)?;
                window.request_redraw();
                Ok(Screen { window, pixels })
            });
        match opened {
            Ok(screen) => self.screen = Some(screen),
            Err(error) => {
                self.error = Some(error);
                events.exit();
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _window: WindowId, event: WindowEvent) {
        if let Err(error) = self.handle(events, event) {
            self.error = Some(error);
            events.exit();
        }
    }

    /// The page's timers run when due, also while no redraw comes.
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        self.session.run_timers();
        let now = date_now();
        let flow = match self.session.next_due() {
            Some(due) if due > now => {
                let wait = Duration::from_millis((due - now).to_u64().unwrap_or_default());
                ControlFlow::WaitUntil(Instant::now() + wait)
            }
            Some(_) => ControlFlow::Poll,
            None => ControlFlow::Wait,
        };
        events.set_control_flow(flow);
    }
}

/// Open the window in the main menu flow (or directly on `PB2_MAP` when set)
/// with the assets of `settings`.
pub(crate) fn run(settings: &crate::desktop::settings::Settings) -> Result<(), String> {
    let assets = Assets::load(&settings.assets)?;
    let window = (f64::from(settings.window[0]), f64::from(settings.window[1]));
    let session = match std::env::var_os("PB2_MAP") {
        Some(path) => Session::start(&PathBuf::from(path), assets, Draws::from_system()?, window)?,
        None => Session::start_menus(assets, Draws::from_system()?, window)?,
    };
    if let Some(stop) = session.stop {
        eprintln!("{stop}");
    }
    let mut app = App {
        session,
        screen: None,
        error: None,
        window_size: settings.window,
        stop_reported: false,
    };
    let events = EventLoop::new().map_err(|error| error.to_string())?;
    events
        .run_app(&mut app)
        .map_err(|error| error.to_string())?;
    app.error.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests;
