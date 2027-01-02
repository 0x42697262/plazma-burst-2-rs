//! The window's side of the page ([`pb2_game::page::PageHost`]): the
//! clock, the random draws, a copy of the game before each frame handler
//! (to say where a tick stopped), the moment the page last asked to draw,
//! and the interpolation samples of the `game` clip, which the frame
//! handler sends as events.
use crate::desktop::game::display::backgrounds::BackgroundPlaces;
use crate::desktop::game::display::characters::CharacterLook;
use crate::desktop::game::display::decors::DecorLook;
use crate::desktop::game::display::lights::LightMapLook;
use crate::desktop::game::display::sky::SkyLook;
use crate::desktop::game::draws::Draws;
use pb2_game::contact::{Event, Events, State};
use pb2_game::page::{Game, PageHost};
use pb2_game::sound_library::SoundLibrary;

/// The `game` clip's last two samples: its position and the tick's time.
#[derive(Debug, Clone, Default)]
pub(crate) struct Layers {
    samples: Vec<(f64, f64, f64)>,
}

/// Samples the `game` clip keeps.
const LAYER_SAMPLES: usize = 2;

/// The interpolation's largest step past the last sample.
const MAX_MORPH: f64 = 2.0;

impl Layers {
    /// Follow the frame handler's events: a sample of the clip at each
    /// placing, none after a clear.
    fn follow(&mut self, events: &Events) {
        for event in &events.0 {
            match event {
                Event::PlaceLayers(horizontal, vertical, time) => {
                    self.samples.insert(0, (*horizontal, *vertical, *time));
                    self.samples.truncate(LAYER_SAMPLES);
                }
                Event::ClearInterpolatedClips => self.samples.clear(),
                _ => {}
            }
        }
    }

    /// The clip's position drawn at `time`: between its last two samples
    /// while the refresh rate is unlimited and the game runs, as the
    /// page's interpolated clips are; else where the game put it.
    pub(crate) fn position(&self, state: &State, time: f64) -> (f64, f64) {
        let placed = (state.game_horizontal, state.game_vertical);
        let (Some(last), Some(previous)) = (self.samples.first(), self.samples.get(1)) else {
            return placed;
        };
        if !state.unlimited_screen_refresh_rate || !state.system_non_stop {
            return placed;
        }
        let mut morph = (time - last.2) / (last.2 - previous.2);
        if morph > MAX_MORPH {
            morph = MAX_MORPH;
        }
        let morph_inv = 1.0 - morph;
        (
            last.0 * morph + previous.0 * morph_inv,
            last.1 * morph + previous.1 * morph_inv,
        )
    }
}

/// The window's host of the page.
pub(crate) struct Host<Clock: FnMut() -> f64> {
    clock: Clock,
    draws: Draws,
    /// The game before the running frame handler, and the clock values it
    /// read.
    pub(crate) frame: Option<(Box<Game>, Vec<f64>)>,
    /// `fps_now` when the running frame handler started: the frame's
    /// simulation, which sends the health bars' events, runs before its
    /// `get_fps` takes a new one.
    frame_fps_now: f64,
    /// The moment the page last asked to draw, until the window draws it.
    pub(crate) drawn_at: Option<f64>,
    /// `Date.now()` when the page last asked to draw, which the drawing's
    /// cache of filtered images reads.
    pub(crate) drawn_clock: f64,
    /// The `game` clip's samples.
    pub(crate) layers: Layers,
    /// The sky clip's color transform and visibility.
    pub(crate) sky: SkyLook,
    /// The places of the background sprites that follow doors.
    pub(crate) backgrounds: BackgroundPlaces,
    /// The light map and `shadowbmp`.
    pub(crate) lights: LightMapLook,
    /// The decorations' clips and sprites.
    pub(crate) decors: DecorLook,
    /// The characters' clips.
    pub(crate) characters: CharacterLook,
    /// The HUD's bars.
    pub(crate) hud: crate::desktop::game::display::hud::HudLook,
    /// Visual and interaction state of the menu screens.
    pub(crate) menu_screen: crate::desktop::game::display::screens::MenuScreenState,
    /// Effects the frame handler made.
    pub(crate) effects: usize,
    /// Frame handler runs that finished.
    pub(crate) frames: u32,
    /// The game asked to be saved.
    pub(crate) wants_save: bool,
    /// The loading of the sound library this window's assets give.
    sounds: SoundLibrary,
}

/// The extensions of a sound file of `assets/sounds`.
const SOUND_EXTENSIONS: [&str; 2] = ["mp3", "ogg"];

/// The loading of the sound library the window's assets give: the list is
/// read (it is the library's own), and a sound's data is there where
/// `assets/sounds` holds its file, which the window reads at once; a
/// sound without a file never decodes.
fn asset_sounds() -> SoundLibrary {
    let folder = crate::desktop::settings::default_assets().join("sounds");
    let pending = pb2_game::sound_library::LIBRARY_SOUNDS
        .iter()
        .filter(|name| {
            !SOUND_EXTENSIONS
                .iter()
                .any(|extension| folder.join(format!("{name}.{extension}")).is_file())
        })
        .map(|name| (*name).to_owned())
        .collect();
    SoundLibrary {
        structure_loaded: true,
        pending,
    }
}

impl<Clock: FnMut() -> f64> Host<Clock> {
    /// A host on `clock` with the random values of `draws`.
    pub(crate) fn new(clock: Clock, draws: Draws) -> Self {
        Self {
            clock,
            draws,
            frame: None,
            frame_fps_now: 0.0,
            drawn_at: None,
            drawn_clock: 0.0,
            layers: Layers::default(),
            sky: SkyLook::default(),
            backgrounds: BackgroundPlaces::default(),
            lights: LightMapLook::default(),
            decors: DecorLook::default(),
            characters: CharacterLook::default(),
            hud: crate::desktop::game::display::hud::HudLook::default(),
            menu_screen: crate::desktop::game::display::screens::MenuScreenState::default(),
            effects: 0,
            frames: 0,
            wants_save: false,
            sounds: asset_sounds(),
        }
    }

    /// Enable remote custom-image cache fills on cache miss.
    pub(crate) const fn enable_custom_image_network(&mut self) {
        self.decors.enable_custom_image_network();
    }
}

impl<Clock: FnMut() -> f64> PageHost for Host<Clock> {
    fn date_now(&mut self) -> f64 {
        let value = (self.clock)();
        if let Some((_, reads)) = &mut self.frame {
            reads.push(value);
        }
        value
    }

    fn timer_now(&mut self) -> f64 {
        (self.clock)()
    }

    fn supply(&mut self, state: &mut State) {
        self.draws.fill(state);
        state.sound_library.clone_from(&self.sounds);
    }

    fn frame_handler_starts(&mut self, game: &Game) {
        self.decors.read_effect_samples(game);
        self.decors.read_projectile_samples(game);
        self.decors.read_world_samples(game);
        self.frame_fps_now = game.state.fps_now;
        self.frame = Some((Box::new(game.clone()), Vec::new()));
    }

    fn frame_handler_ended(&mut self, events: Events) {
        self.frame = None;
        self.frames += 1;
        self.layers.follow(&events);
        self.sky.follow(&events);
        self.backgrounds.follow(&events);
        self.lights.follow(&events);
        self.decors.follow_at(&events, self.frame_fps_now);
        self.characters.follow_at(&events, self.frame_fps_now);
        self.hud.follow(&events);
        for event in &events.0 {
            match event {
                Event::Effect(..) => self.effects += 1,
                Event::SaveGame => self.wants_save = true,
                _ => {}
            }
        }
    }

    fn moving_objects_placed(&mut self, events: Events) {
        self.characters.follow(&events);
    }

    fn draw(&mut self, game: &Game, time: f64) {
        self.characters.take_nicks(game);
        self.hud.sync_game(game);
        self.decors.poll_custom_images();
        self.decors.read_effect_samples(game);
        self.decors.read_projectile_samples(game);
        self.decors.read_world_samples(game);
        self.drawn_at = Some(time);
        self.drawn_clock = (self.clock)();
    }

    fn frame_change_ended(&mut self, events: Events) {
        self.layers.follow(&events);
        self.sky.follow(&events);
        self.backgrounds.follow(&events);
        self.lights.follow(&events);
        self.decors.follow(&events);
        self.characters.follow(&events);
        self.hud.follow(&events);
    }

    fn timeout_ended(&mut self, events: Events) {
        for event in &events.0 {
            if matches!(event, Event::SaveGame) {
                self.wants_save = true;
            }
        }
        self.frame_change_ended(events);
    }

    fn display_frame_listeners(&mut self, game: &Game) {
        self.characters.take_nicks(game);
        self.hud.sync_game(game);
        self.decors.animate(game);
    }
}
