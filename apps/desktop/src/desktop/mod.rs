#[cfg(feature = "debug-views")]
mod debug;
#[cfg(feature = "game")]
mod game;
mod media;
mod overlay;
#[cfg(feature = "debug-views")]
mod replay;
mod settings;
mod stage;
use crate::desktop::media::{Assets, Audio};
use crate::desktop::settings::Settings;
use crate::desktop::stage::Stage;
use num_traits::ToPrimitive;
use pb2_preview::preview;
use pb2_sim::{
    DrawError, Equipment, Milliseconds, MovementInput, Offset, PhysicsQuality, Rate, Rectangle,
    Schedule, SpawnPose, ViewSamples, WallGrid, World,
};
use pixels::{Pixels, SurfaceTexture};
use std::{path::Path, sync::Arc, time::Instant};
use tiny_skia::{FilterQuality, Paint, Pattern, Pixmap, PixmapPaint, Rect, SpreadMode, Transform};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 400;

const CENTER: Offset = Offset {
    horizontal: 400.,
    vertical: 200.,
};
const FLOOR: Rectangle = Rectangle {
    left: 0.,
    top: 300.,
    width: 4000.,
    height: 20.,
};
const BOUNDS: Rectangle = Rectangle {
    left: 0.,
    top: 0.,
    width: FLOOR.width,
    height: 400.,
};
const LEFT_WALL: Rectangle = Rectangle {
    left: 0.,
    top: 0.,
    width: 40.,
    height: BOUNDS.height,
};
const RIGHT_WALL: Rectangle = Rectangle {
    left: BOUNDS.width - LEFT_WALL.width,
    ..LEFT_WALL
};
const WALL_COUNT: u32 = 3;
const START: (f64, f64) = (2000., 301.);
const TITLE: &str = "Plazma Burst 2 • Movement   |   Esc exit";
const SKIN: u16 = 1;
const SCENE_ERROR: &str = "Invalid movement scene";
const RANDOM_RANGE: f64 = 4_294_967_296.;

fn spawn() -> Result<World, String> {
    let grid = WallGrid::new(BOUNDS, WALL_COUNT).ok_or(SCENE_ERROR)?;
    World::new(grid, FLOOR, START, Equipment::EmptyHands)
        .and_then(|motion| motion.with_corridor(grid, LEFT_WALL, RIGHT_WALL))
        .map(World::with_floor_contacts)
        .ok_or_else(|| SCENE_ERROR.into())
}

struct View {
    time: Milliseconds,
    samples: ViewSamples,
    points: ViewSamples,
    previous: World,
    latest: World,
    prior_camera: Offset,
    camera: Offset,
}

impl View {
    fn new(player: &World) -> Self {
        Self {
            time: Milliseconds(0),
            samples: ViewSamples::default(),
            points: ViewSamples::default(),
            previous: player.clone(),
            latest: player.clone(),
            prior_camera: player.camera(),
            camera: player.camera(),
        }
    }

    fn sample(&self, prior: Offset, current: Offset) -> Offset {
        self.samples.sample(self.time, prior, current)
    }
}

/// Retain short presses between updates per game/scripts/frame2.js:38282–38288,42091–42095.
#[derive(Default)]
struct BladeButton {
    held: bool,
    pending: bool,
}

impl BladeButton {
    fn set(&mut self, pressed: bool) {
        self.pending |= pressed;
        self.held = pressed;
    }

    fn sample(&mut self) -> bool {
        std::mem::take(&mut self.pending) || self.held
    }
}

fn with_draw<Output>(
    mut advance: impl FnMut(Option<f64>) -> Result<Output, DrawError>,
) -> Result<Output, String> {
    let result = match advance(None) {
        Err(DrawError::Missing) => {
            let draw =
                f64::from(getrandom::u32().map_err(|error| error.to_string())?) / RANDOM_RANGE;
            advance(Some(draw))
        }
        other => other,
    };
    result.map_err(|error| format!("{error:?}"))
}

/// `flash/pb2_re34_fla/MainTimeline.as:14340,14576–14587`.
/// game/scripts/frame2.js:13190–13203,13436–13455.
const EDGE: f64 = 16.;
/// `flash/pb2_re34_fla/MainTimeline.as:14340,14576–14587`.
/// game/scripts/frame2.js:13450.
const GRASS_OFFSET: f64 = 23.;

/// `flash/pb2_re34_fla/MainTimeline.as:12508–12526,14340,14576–14587`.
/// Bitmap fills from game/scripts/frame2.js:10891–10904,13190–13203,13436–13455.
fn draw_surface(
    frame: &mut Pixmap,
    bounds: Rectangle,
    texture: Option<&Pixmap>,
    camera: Offset,
    dark: bool,
) -> Result<(), String> {
    const AMBIENT: f32 = 0.15;
    let left = (bounds.left + camera.horizontal)
        .round()
        .to_f32()
        .ok_or(SCENE_ERROR)?;
    let top = (bounds.top + camera.vertical)
        .round()
        .to_f32()
        .ok_or(SCENE_ERROR)?;
    let rect = Rect::from_xywh(
        left,
        top,
        bounds.width.to_f32().ok_or(SCENE_ERROR)?,
        bounds.height.to_f32().ok_or(SCENE_ERROR)?,
    )
    .ok_or(SCENE_ERROR)?;
    let mut paint = Paint::default();
    if let Some(tile) = texture {
        let opacity = if dark {
            AMBIENT
        } else {
            1.
        };
        let mapping =
            Transform::from_translate(camera.horizontal.round().to_f32().ok_or(SCENE_ERROR)?, top);
        paint.shader = Pattern::new(
            tile.as_ref(),
            SpreadMode::Repeat,
            FilterQuality::Nearest,
            opacity,
            mapping,
        );
    }
    frame.fill_rect(rect, &paint, Transform::identity(), None);
    Ok(())
}

struct Scene {
    stage: Stage,
    view: View,
    assets: Assets,
    cache: preview::Cache,
    frame: Pixmap,
    player: World,
    controls: MovementInput,
    blade: BladeButton,
    cursor: Option<Offset>,
    audio: Option<Audio>,
}

impl Scene {
    fn title(&self) -> String {
        if self.stage.omissions.is_empty() {
            return TITLE.into();
        }
        format!(
            "{} | Simulation omits {}",
            crate::desktop::settings::CAMPAIGN_SCENE,
            self.stage.omissions
        )
    }

    fn capture(&mut self, directory: &Path) -> Result<(), String> {
        const UPDATES: usize = 61;

        if !directory.is_absolute() {
            return Err("Absolute capture directory required".into());
        }
        self.cursor = Some(Offset {
            horizontal: CENTER.horizontal,
            vertical: 220.,
        });
        let schedule = std::fs::read_to_string(directory.join("elapsed.txt"))
            .map_err(|error| error.to_string())?;
        if schedule.lines().count() != UPDATES {
            return Err("Expected 61 source ticks".into());
        }
        for entry in schedule.lines() {
            let delta = entry.parse::<u32>().map_err(|error| error.to_string())?;
            self.step(
                Milliseconds(self.view.time.0.saturating_add(delta)),
                Milliseconds(delta),
            )?;
        }
        self.draw()?;
        eprintln!(
            "feet {:?}, camera {:?}",
            self.player.position(),
            self.view.camera
        );
        self.frame
            .save_png(directory.join("rust.png"))
            .map_err(|error| error.to_string())
    }

    fn reset(&mut self) {
        self.player = self
            .stage
            .initial
            .clone()
            .with_physics(self.player.physics());
        self.view = View::new(&self.player);
    }

    fn toggle_physics(&mut self) {
        let quality = match self.player.physics() {
            PhysicsQuality::Full => PhysicsQuality::Lite,
            PhysicsQuality::Lite => PhysicsQuality::Full,
        };
        self.player = self.stage.initial.clone().with_physics(quality);
        self.view = View::new(&self.player);
    }

    fn step(&mut self, now: Milliseconds, elapsed: Milliseconds) -> Result<(), String> {
        self.view.time = now;
        self.view.prior_camera = self.view.camera;
        self.player.controls(self.controls);
        let (horizontal, vertical) = self.controls.sample();
        let held = self.blade.sample();
        self.player.attack(held);
        let swing = with_draw(|draw| self.player.swing_sound(draw))?;
        let step = with_draw(|draw| {
            self.player.local_step(
                elapsed,
                horizontal,
                vertical,
                self.cursor.unwrap_or(CENTER),
                draw,
            )
        })?;
        if let Some(audio) = &mut self.audio {
            if let Some(name) = swing {
                audio.play(name);
            }
            if let Some(event) = step {
                audio.play(event.sound);
            }
        }
        if self.player.position().1 > self.stage.bottom {
            self.reset();
            return Ok(());
        }
        self.view.camera = self.player.camera();
        self.view.samples.record(self.view.time);
        if self.player.records_atoms() {
            self.view.previous = self.view.latest.clone();
            self.view.latest = self.player.clone();
            self.view.points.record(now);
        }
        if self.view.time.0 == u32::MAX {
            self.view.samples = ViewSamples::default();
            self.view.points = ViewSamples::default();
        }
        Ok(())
    }

    fn draw(&mut self) -> Result<(), String> {
        let (horizontal, vertical) = self.player.position();
        let camera = self.view.sample(self.view.prior_camera, self.view.camera);
        let previous = &self.view.previous;
        let latest = if self.view.points.ready() {
            &self.view.latest
        } else {
            &self.player
        };
        let blend = |old: pb2_sim::Atom, current: pb2_sim::Atom| {
            self.view
                .points
                .sample(self.view.time, old.position, current.position)
        };
        let [old_toe, old_torso, _, old_end] = previous.body();
        let [first_leg, second_leg] = latest.legs();
        let [old_first_leg, old_second_leg] = previous.legs();
        let [front, back] = latest.hands();
        let [old_front, old_back] = previous.hands();
        let feet = Offset {
            horizontal,
            vertical,
        };
        let [toe, torso, _, end] = latest.body();
        let pose = SpawnPose::from_atoms(
            SKIN,
            feet,
            blend(old_toe, toe),
            blend(old_torso, torso),
            blend(old_end, end),
            [
                blend(old_first_leg, first_leg),
                blend(old_second_leg, second_leg),
            ],
            [blend(old_front, front), blend(old_back, back)],
        )
        .ok_or(SCENE_ERROR)?;
        let paint = PixmapPaint::default();
        self.frame.draw_pixmap(
            0,
            0,
            self.assets.sky.as_ref(),
            &paint,
            Transform::identity(),
            None,
        );
        if self.stage.campaign {
            self.frame.fill(tiny_skia::Color::BLACK);
        }
        let mut list = Vec::new();
        for (bounds, slider) in &self.stage.backgrounds {
            let texture = match slider {
                true => &self.assets.slider,
                false => &self.assets.panel,
            };
            list.push((*bounds, Some(texture)));
        }
        for wall in &self.stage.walls {
            list.push((*wall, None));
            if self.stage.edges.is_empty() {
                list.push((
                    Rectangle {
                        top: wall.top - GRASS_OFFSET,
                        height: f64::from(self.assets.grass.height()),
                        ..*wall
                    },
                    Some(&self.assets.grass),
                ));
            }
        }
        for (wall, lower) in &self.stage.edges {
            match (*lower, self.stage.campaign) {
                (true, true) => list.push((
                    Rectangle {
                        top: wall.top + wall.height - EDGE,
                        height: EDGE,
                        ..*wall
                    },
                    Some(&self.assets.bottom),
                )),
                (false, true) => list.push((
                    Rectangle {
                        height: EDGE,
                        ..*wall
                    },
                    Some(&self.assets.top),
                )),
                (false, false) => list.push((
                    Rectangle {
                        top: wall.top - GRASS_OFFSET,
                        height: f64::from(self.assets.grass.height()),
                        ..*wall
                    },
                    Some(&self.assets.grass),
                )),
                (true, false) => {}
            }
        }
        for (bounds, texture) in list {
            draw_surface(
                &mut self.frame,
                bounds,
                texture,
                camera,
                self.stage.campaign,
            )?;
        }
        let origin = Transform::from_translate(
            (horizontal + camera.horizontal)
                .to_f32()
                .ok_or(SCENE_ERROR)?,
            (vertical + camera.vertical).to_f32().ok_or(SCENE_ERROR)?,
        );
        preview::paint(
            &self.assets.atlas,
            &pose,
            Equipment::EmptyHands,
            &mut self.frame,
            origin,
            &mut self.cache,
            self.player.side().to_f32().ok_or(SCENE_ERROR)?,
        )
    }
}

struct Display {
    window: Arc<Window>,
    pixels: Pixels<'static>,
    previous: Instant,
    rate: Rate,
    schedule: Schedule,
    presented: bool,
}

impl Display {
    fn new(events: &ActiveEventLoop, title: &str, settings: &Settings) -> Result<Self, String> {
        let attributes = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(
                settings.profile.window[0],
                settings.profile.window[1],
            ));
        let window = Arc::new(
            events
                .create_window(attributes)
                .map_err(|error| error.to_string())?,
        );
        let size = window.inner_size();
        let surface = SurfaceTexture::new(size.width, size.height, window.clone());
        let pixels = Pixels::new(WIDTH, HEIGHT, surface).map_err(|error| error.to_string())?;
        window.request_redraw();
        Ok(Self {
            window,
            pixels,
            previous: Instant::now(),
            rate: settings.profile.rate,
            schedule: Schedule::default(),
            presented: false,
        })
    }
}

struct Game {
    #[cfg(feature = "debug-views")]
    debug: Option<crate::desktop::debug::DebugView>,
    settings: Settings,
    display: Option<Display>,
    scene: Scene,
    error: Option<String>,
    focused: bool,
}

impl Game {
    fn handle(&mut self, events: &ActiveEventLoop, event: WindowEvent) -> Result<(), String> {
        let Some(display) = &mut self.display else {
            return Ok(());
        };
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.scene.controls = MovementInput::default();
                self.scene.blade = BladeButton::default();
                display.previous = Instant::now();
                display.schedule = Schedule::default();
                self.scene.view.samples = ViewSamples::default();
                self.scene.view.points = ViewSamples::default();
                if focused {
                    display.window.request_redraw();
                }
            }
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                display
                    .pixels
                    .resize_surface(size.width, size.height)
                    .map_err(|error| error.to_string())?;
                display.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let physical = (
                    position.x.to_f32().ok_or(SCENE_ERROR)?,
                    position.y.to_f32().ok_or(SCENE_ERROR)?,
                );
                let (across, down) = display
                    .pixels
                    .window_pos_to_pixel(physical)
                    .unwrap_or_else(|outside| display.pixels.clamp_pixel_pos(outside));
                self.scene.cursor = Some(Offset {
                    horizontal: across.to_f64().ok_or(SCENE_ERROR)?,
                    vertical: down.to_f64().ok_or(SCENE_ERROR)?,
                });
            }
            WindowEvent::MouseInput { state, button, .. }
                if self.focused && button == self.settings.profile.bindings.blade =>
            {
                self.scene.blade.set(state == ElementState::Pressed);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    self.settings.profile.bindings.update(
                        key,
                        event.state == ElementState::Pressed,
                        &mut self.scene.controls,
                    );
                    self.scene.player.controls(self.scene.controls);
                    if event.state == ElementState::Pressed && !event.repeat {
                        match key {
                            KeyCode::Escape => events.exit(),
                            code if code == self.settings.profile.bindings.restart => {
                                self.scene.reset();
                                #[cfg(feature = "debug-views")]
                                if let Some(debug) = &mut self.debug {
                                    debug.reset();
                                    display.window.request_redraw();
                                }
                            }
                            #[cfg(feature = "debug-views")]
                            KeyCode::F5 => {
                                if let Some(debug) = &mut self.debug {
                                    debug.paused = !debug.paused;
                                    display.window.request_redraw();
                                }
                            }
                            #[cfg(feature = "debug-views")]
                            KeyCode::F6 => {
                                if let Some(debug) = &mut self.debug {
                                    debug.paused = true;
                                    debug.single = true;
                                }
                            }
                            #[cfg(feature = "debug-views")]
                            _ if self
                                .debug
                                .as_ref()
                                .is_some_and(|debug| debug.replay.is_some()) => {}
                            KeyCode::F1 => display.rate = Rate::Twenty,
                            KeyCode::F2 => display.rate = Rate::Thirty,
                            KeyCode::F3 => display.rate = Rate::Sixty,
                            KeyCode::F4 => self.scene.toggle_physics(),
                            _ => {}
                        }
                        display.window.set_title(&format!(
                            "{}  |  {:?}  {:?}",
                            self.scene.title(),
                            display.rate,
                            self.scene.player.physics()
                        ));
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                #[cfg(feature = "debug-views")]
                let active = self.focused
                    && self
                        .debug
                        .as_ref()
                        .is_none_or(|debug| debug.replay.is_none());
                #[cfg(not(feature = "debug-views"))]
                let active = self.focused;
                if active {
                    let elapsed = display.previous.elapsed().as_millis();
                    let now = Milliseconds(u32::try_from(elapsed).unwrap_or(u32::MAX));
                    #[cfg(feature = "debug-views")]
                    if !self.debug.as_ref().is_some_and(|debug| debug.paused) {
                        self.scene.view.time = now;
                    }
                    #[cfg(not(feature = "debug-views"))]
                    {
                        self.scene.view.time = now;
                    }
                    if let Some(delta) = display.schedule.poll(now, display.rate) {
                        #[cfg(feature = "debug-views")]
                        if let Some(debug) = &mut self.debug {
                            debug.update(&mut self.scene, now, delta, display.rate)?;
                        } else {
                            self.scene.step(now, delta)?;
                        }
                        #[cfg(not(feature = "debug-views"))]
                        self.scene.step(now, delta)?;
                    }
                    if now.0 == u32::MAX {
                        display.previous = Instant::now();
                        display.schedule = Schedule::default();
                    }
                }
                self.scene.draw()?;
                if !self.scene.stage.omissions.is_empty() {
                    const BASELINE: usize = 390;
                    overlay::label(
                        &mut self.scene.frame,
                        &format!("Omitted: {}", self.scene.stage.omissions),
                        BASELINE,
                        false,
                    );
                }
                #[cfg(feature = "debug-views")]
                if let Some(debug) = &self.debug {
                    debug.draw(&mut self.scene)?;
                }
                display
                    .pixels
                    .frame_mut()
                    .copy_from_slice(self.scene.frame.data());
                display.window.pre_present_notify();
                display.pixels.render().map_err(|error| error.to_string())?;
                if !display.presented {
                    eprintln!("Movement window ready");
                    display.presented = true;
                }
                if active {
                    display.window.request_redraw();
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl ApplicationHandler for Game {
    #[cfg(feature = "debug-views")]
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        use std::time::Duration;
        use winit::event_loop::ControlFlow;
        const POLL: Duration = Duration::from_millis(4);
        let (Some(debug), Some(display)) = (&mut self.debug, &mut self.display) else {
            return;
        };
        if debug.replay.is_none() || !display.presented {
            return;
        }
        if debug.paused && !debug.single {
            events.set_control_flow(ControlFlow::Wait);
            return;
        }
        let now =
            Milliseconds(u32::try_from(display.previous.elapsed().as_millis()).unwrap_or(u32::MAX));
        if let Some(delta) = display.schedule.poll(now, display.rate) {
            if let Err(error) = debug.update(&mut self.scene, now, delta, display.rate) {
                self.error = Some(error);
                events.exit();
                return;
            }
            display.window.request_redraw();
        }
        events.set_control_flow(ControlFlow::WaitUntil(Instant::now() + POLL));
    }

    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.display.is_none() {
            match Display::new(events, &self.scene.title(), &self.settings) {
                Ok(display) => self.display = Some(display),
                Err(error) => {
                    self.error = Some(error);
                    events.exit();
                }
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

/// The window on the translated game.
#[cfg(feature = "game")]
fn run_game(settings: &Settings) -> Result<(), String> {
    crate::desktop::game::run(settings)
}

/// Without the `game` feature there is no translated game to run.
#[cfg(not(feature = "game"))]
fn run_game(_settings: &Settings) -> Result<(), String> {
    Err("The translated game requires the game feature".into())
}

pub(super) fn run() -> Result<(), String> {
    let settings = Settings::load()?;
    if cfg!(feature = "game") {
        return run_game(&settings);
    }
    let root = &settings.assets;
    let assets = Assets::load(root)?;
    let audio = match &settings.frame {
        Some(_) => None,
        None => Audio::new(root)
            .map_err(|error| eprintln!("Audio unavailable — {error}"))
            .ok(),
    };
    #[cfg(feature = "debug-views")]
    let replay_requested = settings.replay.is_some();
    #[cfg(all(feature = "play", not(feature = "debug-views")))]
    let replay_requested = false;
    #[cfg(feature = "play")]
    let stage = if replay_requested {
        Stage::demo()?
    } else {
        Stage::load(&settings.scene)?
    };
    #[cfg(not(feature = "play"))]
    let stage = Stage::demo()?;
    #[cfg(feature = "debug-views")]
    let (stage, debug) = {
        let mut selected = stage;
        let debug = crate::desktop::debug::DebugView::load(&settings, &mut selected)?;
        (selected, debug)
    };
    let player = stage.initial.clone().with_physics(settings.profile.physics);
    let mut scene = Scene {
        stage,
        assets,
        audio,
        player: player.clone(),
        view: crate::desktop::View::new(&player),
        controls: MovementInput::default(),
        blade: BladeButton::default(),
        cursor: None,
        frame: Pixmap::new(WIDTH, HEIGHT).ok_or(SCENE_ERROR)?,
        cache: preview::Cache::default(),
    };
    if let Some(directory) = &settings.frame {
        return scene.capture(directory);
    }
    let mut game = Game {
        #[cfg(feature = "debug-views")]
        debug,
        settings,
        scene,
        display: None,
        error: None,
        focused: true,
    };
    let events = EventLoop::new().map_err(|error| error.to_string())?;
    events
        .run_app(&mut game)
        .map_err(|error| error.to_string())?;
    game.error.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests;
