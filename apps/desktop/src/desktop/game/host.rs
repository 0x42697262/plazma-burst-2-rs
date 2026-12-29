//! The window's side of the page ([`pb2_game::page::PageHost`]): the
//! clock, the random draws, a copy of the game before each frame handler
//! (to say where a tick stopped), the moment the page last asked to draw,
//! and the interpolation samples of the `game` clip, which the frame
//! handler sends as events.
#[cfg(feature = "audio")]
use crate::desktop::audio::Audio;
use crate::desktop::game::display::sky::SkyLook;
use crate::desktop::game::draws::Draws;
use pb2_game::contact::{Event, Events, State};
use pb2_game::page::{Game, PageHost};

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
        if !state.unlimited_screen_refresh_rate {
            return placed;
        }
        let last_time = if state.system_non_stop {
            last.2
        } else {
            time
        };
        let mut morph = (time - last_time) / (last_time - previous.2);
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
    #[cfg(feature = "audio")]
    audio: Option<Audio>,
    /// The game before the running frame handler, and the clock values it
    /// read.
    pub(crate) frame: Option<(Box<Game>, Vec<f64>)>,
    /// The moment the page last asked to draw, until the window draws it.
    pub(crate) drawn_at: Option<f64>,
    /// The `game` clip's samples.
    pub(crate) layers: Layers,
    /// The sky clip's color transform and visibility.
    pub(crate) sky: SkyLook,
    /// Effects the frame handler made.
    pub(crate) effects: usize,
    /// Frame handler runs that finished.
    pub(crate) frames: u32,
    /// The game asked to be saved.
    pub(crate) wants_save: bool,
}

impl<Clock: FnMut() -> f64> Host<Clock> {
    /// A host on `clock` with the random values of `draws`.
    pub(crate) fn new(clock: Clock, draws: Draws) -> Self {
        Self {
            clock,
            draws,
            #[cfg(feature = "audio")]
            audio: None,
            frame: None,
            drawn_at: None,
            layers: Layers::default(),
            sky: SkyLook::default(),
            effects: 0,
            frames: 0,
            wants_save: false,
        }
    }

    /// Send the game's sound events to `audio`.
    #[cfg(feature = "audio")]
    pub(crate) fn set_audio(&mut self, audio: Audio) {
        self.audio = Some(audio);
    }

    /// Change the audio output's page-visibility gain.
    #[cfg(feature = "audio")]
    pub(crate) fn set_visibility(&mut self, is_visible: bool) {
        if let Some(audio) = &mut self.audio {
            audio.set_visible(is_visible);
        }
    }

    /// Play delayed sounds whose time has come and run a finished beep's
    /// game callback.
    #[cfg(feature = "audio")]
    pub(crate) fn update_audio(&mut self, game: &mut Game) {
        if let Some(audio) = &mut self.audio
            && audio.update(game)
        {
            let mut events = Events::default();
            if pb2_game::hurt_feedback::handle_hp_beep(&mut game.state, &game.world, &mut events)
                .is_none()
                && let Some(exception) = pb2_game::thrown::catch(&mut game.state)
            {
                eprintln!("{exception:?}");
            }
            audio.follow(game, &events);
        }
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
    }

    fn frame_handler_starts(&mut self, game: &Game) {
        self.frame = Some((Box::new(game.clone()), Vec::new()));
    }

    fn frame_handler_ended(&mut self, events: Events) {
        self.frame = None;
        self.frames += 1;
        self.layers.follow(&events);
        self.sky.follow(&events);
        for event in &events.0 {
            match event {
                Event::Effect(..) => self.effects += 1,
                Event::SaveGame => self.wants_save = true,
                _ => {}
            }
        }
    }

    fn events(&mut self, game: &Game, events: &Events) {
        #[cfg(feature = "audio")]
        if let Some(audio) = &mut self.audio {
            audio.follow(game, events);
        }
        #[cfg(not(feature = "audio"))]
        let _ = (game, events);
    }

    fn draw(&mut self, _game: &Game, time: f64) {
        self.drawn_at = Some(time);
    }
}
