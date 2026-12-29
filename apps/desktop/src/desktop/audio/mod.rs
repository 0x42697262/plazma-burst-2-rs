//! The desktop side of the game's sound events: preloaded local assets,
//! the original channel ring, looping music and ambience, voice lines and
//! the channels the game stops or replaces.
mod backend;
mod library;
#[cfg(test)]
mod tests;

use crate::desktop::audio::backend::{Channel, Playback};
use num_traits::ToPrimitive;
use pb2_game::contact::{Event, Events, Sound, VoiceList};
use pb2_game::gravitator_sound::{LoopSound, LoopSoundAction, SoundTransform};
use pb2_game::hurt_feedback::HpBeep;
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::page::Game;
use pb2_game::positioned_sound::full_sound_is_heard;
use pb2_game::sound_library::LIBRARY_SOUNDS;
use pb2_game::trigger::events::TriggerEvent;
use rodio::Source;
use rodio::buffer::SamplesBuffer;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant};

/// The number of ordinary sound channels.
const SLOT_COUNT: usize = 22;

/// The extra gain applied to character voice lines.
const VOICE_GAIN: f64 = 1.5;

/// A sound waiting for its delayed playback or completion callback.
#[derive(Debug, Clone, Copy)]
enum PendingSound {
    /// A full sound scheduled by the game.
    Full(Sound),
    /// The low-health beep's completion callback.
    LowHealthBeep,
}

/// Apply the voice line's gain, including the original's doubled custom
/// volume.
fn voice_transform(mut transform: SoundTransform, volume: f64) -> SoundTransform {
    transform.volume *= volume * VOICE_GAIN * volume;
    transform
}

/// Apply a library source's custom volume, but leave a trigger-defined
/// source at the volume the transform already carries.
fn source_transform(
    name: &str,
    mut transform: SoundTransform,
    is_library_source: bool,
) -> SoundTransform {
    if is_library_source {
        transform.volume *= library::custom_volume(name);
    }
    transform
}

/// The desktop audio adapter.
#[derive(Debug)]
pub(crate) struct Audio {
    playback: Playback,
    decoded: BTreeMap<String, Option<SamplesBuffer>>,
    slots: Vec<Option<Channel>>,
    next_slot: usize,
    loops: Vec<(LoopSound, Channel)>,
    doors: BTreeMap<usize, Channel>,
    voices: BTreeMap<usize, Channel>,
    beep: Option<Channel>,
    talker: Option<Channel>,
    pending: Vec<(Instant, PendingSound)>,
    is_visible: bool,
}

impl Audio {
    /// Open the output, decode the sound library and create the channel ring.
    pub(crate) fn new(root: &Path) -> Result<Self, String> {
        let playback = Playback::new()?;
        let slots = (0..SLOT_COUNT).map(|_| None).collect();
        let mut names = BTreeSet::new();
        for name in LIBRARY_SOUNDS {
            names.insert((*name).to_owned());
        }
        for voice in library::VOICES {
            for lines in [
                voice.death,
                voice.enemy_down,
                voice.enemy_spotted,
                voice.hurt,
                voice.dying,
            ] {
                for (name, _) in lines {
                    names.insert((*name).to_owned());
                }
            }
        }
        let decoded = names
            .into_iter()
            .map(|name| {
                let buffer = backend::load(&library::sound_path(root, &name));
                (name, buffer)
            })
            .collect();
        Ok(Self {
            playback,
            decoded,
            slots,
            next_slot: 0,
            loops: Vec::new(),
            doors: BTreeMap::new(),
            voices: BTreeMap::new(),
            beep: None,
            talker: None,
            pending: Vec::new(),
            is_visible: true,
        })
    }

    /// Change the master gain for page visibility.
    pub(crate) fn set_visible(&mut self, is_visible: bool) {
        self.is_visible = is_visible;
        self.playback.set_visible(is_visible);
    }

    /// Play delayed sounds whose time has come. Returns whether the
    /// low-health beep ended and its game callback must run.
    pub(crate) fn update(&mut self, game: &Game) -> bool {
        let now = Instant::now();
        let mut due = Vec::new();
        self.pending.retain(|(at, sound)| {
            let is_due = *at <= now;
            if is_due {
                due.push(*sound);
            }
            !is_due
        });
        let mut beep_ended = false;
        for sound in due {
            match sound {
                PendingSound::Full(sound) => {
                    if full_sound_is_heard(&game.state) {
                        self.play_full(sound, game.state.sound_mix.master_volume);
                    }
                }
                PendingSound::LowHealthBeep => {
                    if let Some(previous) = self.beep.take() {
                        previous.stop();
                    }
                    beep_ended = true;
                }
            }
        }
        beep_ended
    }

    /// Follow one ordered event batch.
    pub(crate) fn follow(&mut self, game: &Game, events: &Events) {
        for event in &events.0 {
            match event {
                Event::Screen(ScreenEvent::UpdateGlobalVolume) => {
                    self.playback.set_visible(self.is_visible);
                }
                Event::Screen(ScreenEvent::InfoActSound) => {
                    self.play_named_full(
                        "s_info_act",
                        library::custom_volume("s_info_act"),
                        game.state.sound_mix.master_volume,
                    );
                }
                Event::PlaySound(sound, _, _, transform) => {
                    self.play_positioned(library::sound_name(*sound), *transform);
                }
                Event::PlaySoundFull(sound, volume) => self.play_full(*sound, *volume),
                Event::PlaySoundFullLater(sound, delay) => {
                    let milliseconds = delay.to_u64().unwrap_or(0);
                    self.pending.push((
                        Instant::now() + Duration::from_millis(milliseconds),
                        PendingSound::Full(*sound),
                    ));
                }
                Event::Say(index, list, line, _, _, transform)
                | Event::SayAlways(index, list, line, _, _, transform) => {
                    self.play_voice(game, *index, *list, *line, *transform);
                }
                Event::PlayGunSound(name, is_library_source, _, _, transform) => {
                    let transform = source_transform(name, *transform, *is_library_source);
                    self.play_slot(name, transform);
                }
                Event::Trigger(TriggerEvent::NamedSound(Some(name), _, _, transform)) => {
                    self.play_slot(name, *transform);
                }
                Event::PlayVehicleSound(sound, _, _, transform) => {
                    self.play_positioned(library::vehicle_sound_name(*sound), *transform);
                }
                Event::DoorStopSound(index, _, _, transform) => {
                    self.play_door(*index, "t_door1_stop", *transform);
                }
                Event::Trigger(TriggerEvent::DoorStartSound(index, _, _, transform)) => {
                    self.play_door(*index, "t_door1_start", *transform);
                }
                Event::Trigger(TriggerEvent::Voice(name)) => {
                    self.play_talker(name, game.state.sound_mix.master_volume);
                }
                Event::Trigger(TriggerEvent::VoiceError(name)) => eprintln!("{name}"),
                Event::HpBeep(action) => {
                    self.play_beep(*action, game.state.sound_mix.master_volume);
                }
                Event::TimeshiftEnd => {
                    self.play_named_full(
                        "slow_up",
                        library::custom_volume("slow_up"),
                        game.state.sound_mix.master_volume,
                    );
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

    /// Take one predecoded sound buffer.
    fn decoded(&self, name: &str) -> Option<SamplesBuffer> {
        self.decoded.get(name)?.clone()
    }

    /// Play on the original ring of twenty-two sound channels, returning
    /// the channel handle so a door can keep the same slot.
    fn play_slot(&mut self, name: &str, transform: SoundTransform) -> Option<Channel> {
        let slot = self.next_slot;
        if let Some(previous) = self.slots.get_mut(slot).and_then(Option::take) {
            self.doors.retain(|_, door| !door.is_same(&previous));
            previous.stop();
        }
        let channel = self
            .decoded(name)
            .map(|sound| self.playback.start(sound, false, transform));
        if let Some(destination) = self.slots.get_mut(slot) {
            destination.clone_from(&channel);
        }
        if self.next_slot >= self.slots.len().saturating_sub(1) {
            self.next_slot = 0;
        } else {
            self.next_slot += 1;
        }
        channel
    }

    /// Play a sound heard everywhere.
    fn play_full(&mut self, sound: Sound, master_volume: f64) {
        let name = library::sound_name(sound);
        let transform = SoundTransform::new(master_volume * library::custom_volume(name));
        self.play_slot(name, transform);
    }

    /// Play a named sound heard everywhere.
    fn play_named_full(&mut self, name: &str, custom_volume: f64, master_volume: f64) {
        let transform = SoundTransform::new(master_volume * custom_volume);
        self.play_slot(name, transform);
    }

    /// Play a sound with the transform the simulation computed.
    fn play_positioned(&mut self, name: &str, transform: SoundTransform) {
        let transform = source_transform(name, transform, true);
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

    /// Replace the sound kept on a door, using the ordinary channel ring.
    fn play_door(&mut self, index: f64, name: &str, transform: SoundTransform) {
        let Some(index) = pb2_game::atom::slot(index) else {
            return;
        };
        let transform = source_transform(name, transform, true);
        if let Some(channel) = self.play_slot(name, transform) {
            if let Some(previous) = self.doors.remove(&index) {
                previous.stop();
            }
            self.doors.insert(index, channel);
        }
    }

    /// Replace one character's voice channel with the requested line.
    ///
    /// # Quirk
    /// The original includes the voice table's volume in the transform and
    /// then multiplies by it again in `DefineSoundSource::play`.
    fn play_voice(
        &mut self,
        game: &Game,
        index: f64,
        list: VoiceList,
        line: f64,
        transform: SoundTransform,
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
        let transform = voice_transform(transform, *volume);
        if let Some(buffer) = self.decoded(name) {
            let channel = self.playback.start(buffer, false, transform);
            self.voices.insert(index, channel);
        }
    }

    /// Stop the previous dialog line and play its replacement.
    fn play_talker(&mut self, name: &str, master_volume: f64) {
        if let Some(previous) = self.talker.take() {
            previous.stop();
        }
        let transform = SoundTransform::new(master_volume);
        if let Some(buffer) = self.decoded(name) {
            let channel = self.playback.start(buffer, false, transform);
            self.talker = Some(channel);
        }
    }

    /// Stop or replace the low-health warning channel.
    fn play_beep(&mut self, action: HpBeep, master_volume: f64) {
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
        let transform = SoundTransform::new(master_volume * library::custom_volume(name));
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
