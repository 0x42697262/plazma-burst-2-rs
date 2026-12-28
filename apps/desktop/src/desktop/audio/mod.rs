//! The desktop side of the game's sound events: local asset lookup, the
//! original positional stereo mix, looping music and ambience, voice lines,
//! and the channels the game stops or replaces.
mod backend;
mod library;
#[cfg(test)]
mod tests;

use crate::desktop::audio::backend::{Channel, Playback};
use num_traits::ToPrimitive;
use pb2_game::contact::{Event, Events, Sound, State, VoiceList};
use pb2_game::gravitator_sound::{LoopSound, LoopSoundAction, SoundTransform};
use pb2_game::hurt_feedback::HpBeep;
use pb2_game::main_timeline::FrameLabel;
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::page::Game;
use pb2_game::sound_library::{is_library_sound, is_prototype_member};
use pb2_game::trigger::events::TriggerEvent;
use rodio::Source;
use rodio::buffer::SamplesBuffer;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The number of ordinary sound channels.
const SLOT_COUNT: usize = 22;
/// The horizontal middle of the screen.
const SCREEN_MIDDLE: f64 = 400.0;
/// The distance of each ear from the screen's middle.
const EAR_OFFSET: f64 = 300.0;
/// The height of the ears on the screen.
const EAR_HEIGHT: f64 = 200.0;
/// The extra gain applied to character voice lines.
const VOICE_GAIN: f64 = 1.5;
/// Regeneration delay below which the low-health beep repeats.
const BEEP_REGEN_DELAY: f64 = 10.0;

/// A gun sound changed by a trigger, rather than by its gun class.
#[derive(Debug, Clone)]
enum GunSoundOverride {
    /// The trigger set the sound to `null`.
    Silent,
    /// The trigger set a newly defined sound source.
    Named(String),
}

/// A sound waiting for its delayed playback or completion callback.
#[derive(Debug, Clone, Copy)]
enum PendingSound {
    /// A full sound scheduled by the game.
    Full(Sound),
    /// The low-health beep's completion callback.
    LowHealthBeep,
}

/// The state the low-health beep reads when its sound completes.
#[derive(Debug, Clone, Copy, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent conditions of the original beep callback"
)]
struct LowHealthState {
    is_gaming: bool,
    system_non_stop: bool,
    hpwarning: bool,
    is_dead: bool,
    health: f64,
    maximum_health: f64,
    hp_warn_max: f64,
    is_spectator: bool,
    global_regen_speed: f64,
    global_regen_delay: f64,
}

impl LowHealthState {
    /// Read the current low-health warning state.
    fn from_game(game: &Game) -> Self {
        let state = &game.state;
        let player =
            pb2_game::atom::slot(state.mp_myid).and_then(|index| game.world.mens.get(index));
        let Some(player) = player else {
            return Self::default();
        };
        Self {
            is_gaming: FrameLabel::from_frame(state.main_timeline_frame)
                == Some(FrameLabel::Gaming),
            system_non_stop: state.system_non_stop,
            hpwarning: state.hurt_feedback.hpwarning,
            is_dead: player.dead,
            health: player.hea,
            maximum_health: player.hmax,
            hp_warn_max: state.hurt_feedback.hp_warn_max,
            is_spectator: state.mp_spectator,
            global_regen_speed: state.global_regen_speed,
            global_regen_delay: state.global_regen_delay,
        }
    }

    /// Whether the completed beep starts another one.
    fn should_repeat(self) -> bool {
        self.is_gaming
            && self.system_non_stop
            && self.hpwarning
            && !self.is_dead
            && self.health / self.maximum_health < self.hp_warn_max
            && !self.is_spectator
            && self.global_regen_speed != 0.0
            && self.global_regen_delay < BEEP_REGEN_DELAY
    }
}

/// The view and volume values a positioned sound reads.
#[derive(Debug, Clone, Copy)]
struct MixView {
    horizontal: f64,
    vertical: f64,
    scale: f64,
    distance: f64,
    master_volume: f64,
    effects_volume: f64,
}

impl MixView {
    /// Read the values before a frame starts.
    fn from_state(state: &State) -> Self {
        Self {
            horizontal: state.game_horizontal,
            vertical: state.game_vertical,
            scale: state.game_scale,
            distance: state.dist_to_face,
            master_volume: state.sound_mix.master_volume,
            effects_volume: state.sound_mix.fx_volume,
        }
    }

    /// The transform of a sound at a world position.
    fn positioned(self, horizontal: f64, vertical: f64, volume: f64) -> SoundTransform {
        let screen_horizontal = horizontal * self.scale + self.horizontal;
        let screen_vertical = vertical * self.scale + self.vertical - EAR_HEIGHT;
        let right = self.distance
            / pb2_game::explosion::dist3_dm(
                screen_horizontal - SCREEN_MIDDLE - EAR_OFFSET,
                screen_vertical,
                self.distance,
            );
        let left = self.distance
            / pb2_game::explosion::dist3_dm(
                screen_horizontal - SCREEN_MIDDLE + EAR_OFFSET,
                screen_vertical,
                self.distance,
            );
        SoundTransform {
            volume,
            left_to_left: left,
            left_to_right: 0.0,
            right_to_right: right,
            right_to_left: 0.0,
        }
    }
}

/// The desktop audio adapter.
#[derive(Debug)]
pub(crate) struct Audio {
    playback: Playback,
    root: PathBuf,
    decoded: BTreeMap<String, Option<SamplesBuffer>>,
    slots: Vec<Option<Channel>>,
    next_slot: usize,
    loops: Vec<(LoopSound, Channel)>,
    doors: BTreeMap<usize, Channel>,
    voices: BTreeMap<usize, Channel>,
    gun_sounds: BTreeMap<usize, GunSoundOverride>,
    beep: Option<Channel>,
    talker: Option<Channel>,
    pending: Vec<(Instant, PendingSound)>,
    low_health: LowHealthState,
    master_volume: f64,
    is_visible: bool,
}

impl Audio {
    /// Open the output and create the sound channel ring.
    pub(crate) fn new(root: PathBuf) -> Result<Self, String> {
        let playback = Playback::new()?;
        let slots = (0..SLOT_COUNT).map(|_| None).collect();
        Ok(Self {
            playback,
            root,
            decoded: BTreeMap::new(),
            slots,
            next_slot: 0,
            loops: Vec::new(),
            doors: BTreeMap::new(),
            voices: BTreeMap::new(),
            gun_sounds: BTreeMap::new(),
            beep: None,
            talker: None,
            pending: Vec::new(),
            low_health: LowHealthState::default(),
            master_volume: 0.5,
            is_visible: true,
        })
    }

    /// Change the master gain for page visibility.
    pub(crate) fn set_visible(&mut self, is_visible: bool) {
        self.is_visible = is_visible;
        self.playback.set_visible(is_visible);
    }

    /// Play delayed sounds whose time has come.
    pub(crate) fn update(&mut self) {
        let now = Instant::now();
        let mut due = Vec::new();
        self.pending.retain(|(at, sound)| {
            let is_due = *at <= now;
            if is_due {
                due.push(*sound);
            }
            !is_due
        });
        for sound in due {
            match sound {
                PendingSound::Full(sound) => self.play_full(sound),
                PendingSound::LowHealthBeep => {
                    if self.low_health.should_repeat() {
                        self.play_beep(HpBeep::LowHealth);
                    }
                }
            }
        }
    }

    /// Follow one ordered event batch. `before` is the state at the start of
    /// the frame, so view moves in the batch keep each sound's positional
    /// volume at the place where the original played it.
    pub(crate) fn follow(&mut self, before: &Game, game: &Game, events: &Events) {
        self.update();
        self.master_volume = game.state.sound_mix.master_volume;
        self.low_health = LowHealthState::from_game(game);
        let mut view = MixView::from_state(&before.state);
        for event in &events.0 {
            match event {
                Event::LoadMap(_) | Event::Screen(ScreenEvent::CreateGameHud) => {
                    self.gun_sounds.clear();
                }
                Event::Screen(ScreenEvent::UpdateGlobalVolume) => {
                    self.playback.set_visible(self.is_visible);
                }
                Event::Screen(ScreenEvent::InfoActSound) => {
                    self.play_named_full("s_info_act", library::custom_volume("s_info_act"));
                }
                Event::ScaleLayers(scale) => view.scale = *scale,
                Event::PlaceLayers(horizontal, vertical, _)
                | Event::ShakeView(horizontal, vertical)
                | Event::MoveView(horizontal, vertical) => {
                    view.horizontal = *horizontal;
                    view.vertical = *vertical;
                }
                Event::PlaySound(sound, horizontal, vertical) => {
                    let name = library::sound_name(*sound);
                    self.play_positioned(
                        name,
                        library::custom_volume(name),
                        view,
                        *horizontal,
                        *vertical,
                    );
                }
                Event::PlaySoundFull(sound) => self.play_full(*sound),
                Event::PlaySoundFullLater(sound, delay) => {
                    let milliseconds = delay.to_u64().unwrap_or(0);
                    self.pending.push((
                        Instant::now() + Duration::from_millis(milliseconds),
                        PendingSound::Full(*sound),
                    ));
                }
                Event::Say(index, list, line, (horizontal, vertical), _)
                | Event::SayAlways(index, list, line, (horizontal, vertical), _) => {
                    self.play_voice(game, *index, *list, *line, view, *horizontal, *vertical);
                }
                Event::PlayGunSound(index, horizontal, vertical) => {
                    if let Some((name, volume)) = self.gun_sound(game, *index) {
                        self.play_positioned(&name, volume, view, *horizontal, *vertical);
                    }
                }
                Event::PlayVehicleSound(sound, horizontal, vertical) => {
                    let name = library::vehicle_sound_name(*sound);
                    self.play_positioned(
                        name,
                        library::custom_volume(name),
                        view,
                        *horizontal,
                        *vertical,
                    );
                }
                Event::DoorStopSound(index, horizontal, vertical) => {
                    self.play_door(*index, "t_door1_stop", view, *horizontal, *vertical);
                }
                Event::Trigger(TriggerEvent::DoorStartSound(index, horizontal, vertical)) => {
                    self.play_door(*index, "t_door1_start", view, *horizontal, *vertical);
                }
                Event::Trigger(TriggerEvent::NamedSound(Some(name), horizontal, vertical)) => {
                    self.play_positioned(name, 1.0, view, *horizontal, *vertical);
                }
                Event::Trigger(TriggerEvent::GunSound(index, name)) => {
                    if let Some(index) = pb2_game::atom::slot(*index) {
                        let overridden = match name {
                            Some(name) => GunSoundOverride::Named(name.clone()),
                            None => GunSoundOverride::Silent,
                        };
                        self.gun_sounds.insert(index, overridden);
                    }
                }
                Event::Trigger(TriggerEvent::Voice(name)) => self.play_talker(name),
                Event::HpBeep(action) => self.play_beep(*action),
                Event::TimeshiftEnd => {
                    self.play_named_full("slow_up", library::custom_volume("slow_up"));
                }
                Event::StopTalker => {
                    if let Some(channel) = self.talker.take() {
                        channel.stop();
                    }
                }
                Event::LoopSound(sound, action) => self.play_loop(*sound, *action),
                _ => {}
            }
        }
    }

    /// Decode a named sound once and keep its buffer.
    fn decoded(&mut self, name: &str) -> Option<SamplesBuffer> {
        if !self.decoded.contains_key(name) {
            let decoded = backend::load(&library::sound_path(&self.root, name));
            self.decoded.insert(name.to_owned(), decoded);
        }
        self.decoded.get(name)?.clone()
    }

    /// Play on the original ring of twenty-two sound channels.
    fn play_slot(&mut self, name: &str, transform: SoundTransform) {
        let Some(sound) = self.decoded(name) else {
            return;
        };
        let slot = self.next_slot;
        if let Some(previous) = self.slots.get_mut(slot).and_then(Option::take) {
            previous.stop();
        }
        let channel = self.playback.start(sound, false, transform);
        if let Some(destination) = self.slots.get_mut(slot) {
            *destination = Some(channel);
        }
        if self.next_slot >= self.slots.len().saturating_sub(1) {
            self.next_slot = 0;
        } else {
            self.next_slot += 1;
        }
    }

    /// Play a sound heard everywhere.
    fn play_full(&mut self, sound: Sound) {
        let name = library::sound_name(sound);
        let transform = SoundTransform::new(self.master_volume * library::custom_volume(name));
        self.play_slot(name, transform);
    }

    /// Play a named sound heard everywhere.
    fn play_named_full(&mut self, name: &str, custom_volume: f64) {
        let transform = SoundTransform::new(self.master_volume * custom_volume);
        self.play_slot(name, transform);
    }

    /// Play a sound at a world position.
    fn play_positioned(
        &mut self,
        name: &str,
        custom_volume: f64,
        view: MixView,
        horizontal: f64,
        vertical: f64,
    ) {
        let transform = view.positioned(horizontal, vertical, view.master_volume * custom_volume);
        self.play_slot(name, transform);
    }

    /// Start, stop or remix one looping sound.
    fn play_loop(&mut self, sound: LoopSound, action: LoopSoundAction) {
        match action {
            LoopSoundAction::Stop => {
                if let Some(index) = self
                    .loops
                    .iter()
                    .position(|(candidate, _)| *candidate == sound)
                {
                    let (_, channel) = self.loops.remove(index);
                    channel.stop();
                }
            }
            LoopSoundAction::Play(transform) => {
                if let Some(index) = self
                    .loops
                    .iter()
                    .position(|(candidate, _)| *candidate == sound)
                {
                    let (_, previous) = self.loops.remove(index);
                    previous.stop();
                }
                let name = library::loop_sound_name(sound);
                if let Some(buffer) = self.decoded(name) {
                    let channel = self.playback.start(buffer, true, transform);
                    self.loops.push((sound, channel));
                }
            }
            LoopSoundAction::Mix(transform) => {
                if let Some((_, channel)) =
                    self.loops.iter().find(|(candidate, _)| *candidate == sound)
                {
                    channel.set_transform(transform);
                }
            }
        }
    }

    /// Replace the sound kept on a door.
    fn play_door(&mut self, index: f64, name: &str, view: MixView, horizontal: f64, vertical: f64) {
        let Some(index) = pb2_game::atom::slot(index) else {
            return;
        };
        if let Some(previous) = self.doors.remove(&index) {
            previous.stop();
        }
        let transform = view.positioned(
            horizontal,
            vertical,
            view.master_volume * library::custom_volume(name),
        );
        if let Some(buffer) = self.decoded(name) {
            let channel = self.playback.start(buffer, false, transform);
            self.doors.insert(index, channel);
        }
    }

    /// Replace one character's voice channel with the requested line.
    fn play_voice(
        &mut self,
        game: &Game,
        index: f64,
        list: VoiceList,
        line: f64,
        view: MixView,
        horizontal: f64,
        vertical: f64,
    ) {
        let Some(index) = pb2_game::atom::slot(index) else {
            return;
        };
        let Some(record) = game.level.characters.get(index) else {
            return;
        };
        let Some(voice) = library::voice(record.voice) else {
            return;
        };
        let Some(line) = pb2_game::atom::slot(line) else {
            return;
        };
        let Some((name, volume)) = voice.lines(list).get(line) else {
            return;
        };
        if let Some(previous) = self.voices.remove(&index) {
            previous.stop();
        }
        let transform = view.positioned(
            horizontal,
            vertical,
            view.effects_volume * volume * VOICE_GAIN,
        );
        if let Some(buffer) = self.decoded(name) {
            let channel = self.playback.start(buffer, false, transform);
            self.voices.insert(index, channel);
        }
    }

    /// The sound a gun currently plays, with the volume of its source.
    fn gun_sound(&self, game: &Game, index: f64) -> Option<(String, f64)> {
        let index = pb2_game::atom::slot(index)?;
        if let Some(overridden) = self.gun_sounds.get(&index) {
            return match overridden {
                GunSoundOverride::Silent => None,
                GunSoundOverride::Named(name) => Some((name.clone(), 1.0)),
            };
        }
        let record = game.level.guns.get(index)?;
        Some((record.sou.to_owned(), library::custom_volume(record.sou)))
    }

    /// Stop the previous dialog line and play its replacement.
    fn play_talker(&mut self, name: &str) {
        if let Some(previous) = self.talker.take() {
            previous.stop();
        }
        let valid = is_library_sound(name) && !is_prototype_member(name);
        let name = if valid {
            name
        } else {
            "t_switch_denied"
        };
        let transform = SoundTransform::new(self.master_volume);
        if let Some(buffer) = self.decoded(name) {
            let channel = self.playback.start(buffer, false, transform);
            self.talker = Some(channel);
        }
    }

    /// Stop or replace the low-health warning channel.
    fn play_beep(&mut self, action: HpBeep) {
        self.pending
            .retain(|(_, sound)| !matches!(sound, PendingSound::LowHealthBeep));
        if action == HpBeep::Stop {
            if let Some(previous) = self.beep.take() {
                previous.stop();
            }
            return;
        }
        if let Some(previous) = self.beep.take() {
            previous.stop();
        }
        let name = match action {
            HpBeep::Stop => return,
            HpBeep::Death => "hp_dead",
            HpBeep::LowHealth => "hp_warn",
        };
        let transform = SoundTransform::new(self.master_volume * library::custom_volume(name));
        if let Some(buffer) = self.decoded(name) {
            let duration = buffer.total_duration().unwrap_or_default();
            let channel = self.playback.start(buffer, false, transform);
            self.beep = Some(channel);
            if action == HpBeep::LowHealth {
                self.pending
                    .push((Instant::now() + duration, PendingSound::LowHealthBeep));
            }
        }
    }
}
