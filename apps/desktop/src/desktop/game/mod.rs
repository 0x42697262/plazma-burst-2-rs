//! The desktop window on the translated game `pb2_game` (feature `game`).
//!
//! The level starts as the page starts it ([`start::load`]): the page's
//! declarations, then the frame change to `gaming` with the level start
//! `StartGame`. While the frame handler is on, each tick is
//! [`pb2_game::frame::on_enter_frame`] at the page's tick times
//! ([`schedule::Schedule`]) with the clock and the random draws supplied
//! here, and keys and the mouse go through the original's handlers
//! ([`pb2_game::key_handlers`], with the key codes of [`input`]). Where a tick returns `None`, the game stops and the window
//! shows the original line it reached ([`tick`]). The window draws no
//! mission failed screen: a click on it is a click on its retry button
//! ([`pb2_game::main_timeline::screens::retry_mission`]).
mod draw;
mod draws;
mod input;
#[cfg(test)]
mod long_run;
mod schedule;
mod start;
mod stop;
mod tick;

use crate::desktop::game::draws::Draws;
use crate::desktop::game::schedule::{Schedule, date_now};
use crate::desktop::game::start::Game;
use crate::desktop::game::stop::Stop;
use crate::desktop::media::Assets;
use crate::desktop::{HEIGHT, WIDTH, overlay};
use num_traits::ToPrimitive;
use pb2_game::contact::Events;
use pb2_game::frame::FrameInput;
use pixels::{Pixels, SurfaceTexture};
use std::{path::PathBuf, sync::Arc};
use tiny_skia::Pixmap;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

/// The level `PB2_MAP` names when it is not set: campaign level 25.
const DEFAULT_MAP: &str = "maps/campaign/c24a.map";
const TITLE: &str = "Plazma Burst 2 • pb2_game   |   F1–F3 20, 30, 60 Hz   |   Esc exit";
const STATUS_TOP: usize = 4;
const STOP_TOP: usize = 16;
const RENDER_ERROR: &str = "Cannot draw the frame";

/// The level, its input and what the window shows.
struct Session {
    game: Option<Game>,
    stop: Option<Stop>,
    draws: Draws,
    schedule: Schedule,
    cursor: (f64, f64),
    ticks: u64,
    frame: Pixmap,
    assets: Assets,
}

impl Session {
    fn start(map: &PathBuf, assets: Assets, mut draws: Draws) -> Result<Self, String> {
        let text =
            std::fs::read_to_string(map).map_err(|error| format!("{} — {error}", map.display()))?;
        let (game, stop) = match start::load(text, &mut date_now, &mut |state| draws.fill(state)) {
            Ok(game) => (Some(game), None),
            Err(stop) => (None, Some(stop)),
        };
        Ok(Self {
            game,
            stop,
            draws,
            schedule: Schedule::default(),
            cursor: (0.0, 0.0),
            ticks: 0,
            frame: Pixmap::new(WIDTH, HEIGHT).ok_or(RENDER_ERROR)?,
            assets,
        })
    }

    fn advance(&mut self) {
        let time = date_now();
        let (Some(game), None) = (&mut self.game, self.stop) else {
            return;
        };
        self.draws.fill(&mut game.state);
        if let Err(stop) = game.run_page_timeouts(time, &mut date_now) {
            self.stop = Some(stop);
            return;
        }
        if !self.schedule.poll(time) {
            return;
        }
        self.draws.fill(&mut game.state);
        if let Err(stop) = tick::run_timeouts(game, &mut date_now) {
            self.stop = Some(stop);
            return;
        }
        if !game.state.main_timeline.listeners.enter_frame {
            return;
        }
        self.draws.fill(&mut game.state);
        let input = FrameInput {
            stage_mouse: self.cursor,
        };
        match tick::tick(game, input, &mut date_now) {
            Ok(_) => self.ticks += 1,
            Err(stop) => self.stop = Some(stop),
        }
        game.take_timeouts(time);
    }

    fn key(&mut self, key: KeyCode, pressed: bool) {
        let (Some(game), Some(code)) = (&mut self.game, input::key_code(key)) else {
            return;
        };
        let handled = if pressed {
            let mut events = Events::default();
            pb2_game::key_handlers::key_down(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                &mut events,
                code,
                &mut date_now,
            )
        } else {
            let mut events = Events::default();
            pb2_game::key_handlers::key_up(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                &mut events,
                code,
                &mut date_now,
            )
        };
        if handled.is_none() {
            self.stop = Some(Stop::KeyHandler(code));
        }
    }

    fn mouse(&mut self, pressed: bool) {
        let Some(game) = &mut self.game else {
            return;
        };
        let is_failed =
            pb2_game::main_timeline::FrameLabel::from_frame(game.state.main_timeline_frame)
                == Some(pb2_game::main_timeline::FrameLabel::Main);
        if pressed && is_failed {
            let mut events = Events::default();
            let retried = pb2_game::main_timeline::screens::retry_mission(
                &mut game.state,
                &mut game.world,
                &mut game.level,
                &mut events,
                &mut date_now,
            );
            match retried {
                Some(()) => game.take_timeouts(date_now()),
                None => self.stop = Some(Stop::FrameChange),
            }
            return;
        }
        if pressed {
            pb2_game::key_handlers::mouse_down(&mut game.state);
        } else {
            pb2_game::key_handlers::mouse_up(&mut game.state);
        }
    }

    fn render(&mut self) {
        match &self.game {
            Some(game) => draw::draw(&mut self.frame, &self.assets, game),
            None => self.frame.fill(tiny_skia::Color::BLACK),
        }
        let rate = match self.schedule.framerate {
            1 => 20,
            2 => 30,
            _ => 60,
        };
        let status = format!("tick {}  {} Hz", self.ticks, rate);
        overlay::label(&mut self.frame, &status, STATUS_TOP, false);
        if let Some(stop) = self.stop {
            overlay::label(&mut self.frame, &stop.to_string(), STOP_TOP, true);
        }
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
            }
            WindowEvent::CursorMoved { position, .. } => {
                let physical = (
                    position.x.to_f32().ok_or(RENDER_ERROR)?,
                    position.y.to_f32().ok_or(RENDER_ERROR)?,
                );
                let (across, down) = screen
                    .pixels
                    .window_pos_to_pixel(physical)
                    .unwrap_or_else(|outside| screen.pixels.clamp_pixel_pos(outside));
                self.session.cursor = (
                    across.to_f64().ok_or(RENDER_ERROR)?,
                    down.to_f64().ok_or(RENDER_ERROR)?,
                );
                if let Some(game) = &mut self.session.game {
                    pb2_game::key_handlers::mouse_move(&mut game.state);
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => self.session.mouse(state == ElementState::Pressed),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    match key {
                        KeyCode::Escape => events.exit(),
                        KeyCode::F1 => self.session.schedule.framerate = 1,
                        KeyCode::F2 => self.session.schedule.framerate = 2,
                        KeyCode::F3 => self.session.schedule.framerate = 3,
                        _ => self.session.key(key, pressed),
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.session.advance();
                self.session.render();
                if let (Some(stop), false) = (self.session.stop, self.stop_reported) {
                    eprintln!("{stop}");
                    screen.window.set_title(&format!("{TITLE}   |   {stop}"));
                    self.stop_reported = true;
                }
                screen
                    .pixels
                    .frame_mut()
                    .copy_from_slice(self.session.frame.data());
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
                let surface = SurfaceTexture::new(size.width, size.height, window.clone());
                let pixels =
                    Pixels::new(WIDTH, HEIGHT, surface).map_err(|error| error.to_string())?;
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
}

/// Open the window on the level `PB2_MAP` (a map file, by default
/// campaign level 25) with the assets of `settings`.
pub(crate) fn run(settings: &crate::desktop::settings::Settings) -> Result<(), String> {
    let map = std::env::var_os("PB2_MAP").map_or_else(|| PathBuf::from(DEFAULT_MAP), PathBuf::from);
    let assets = Assets::load(&settings.assets)?;
    let session = Session::start(&map, assets, Draws::from_system()?)?;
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
