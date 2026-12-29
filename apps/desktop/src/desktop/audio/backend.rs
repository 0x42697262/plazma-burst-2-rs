//! The desktop audio output: decoded local sounds, stereo gains, looping
//! channels and the page-visibility master gain.
use num_traits::ToPrimitive;
use pb2_game::gravitator_sound::SoundTransform;
use rodio::buffer::SamplesBuffer;
use rodio::mixer::Mixer;
use rodio::source::{SeekError, Source, Zero};
use rodio::{ChannelCount, Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, SampleRate};
use std::fs::File;
use std::io::BufReader;
use std::num::NonZero;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// The two ears of the original stereo panner.
pub(crate) const OUTPUT_CHANNELS: ChannelCount = match ChannelCount::new(2) {
    Some(value) => value,
    None => NonZero::<u16>::MIN,
};

/// The time the page-visibility gain takes to reach its new value.
const VISIBILITY_RAMP: Duration = Duration::from_secs(2);

/// The time a changed channel mix takes to reach its new value.
const MIX_RAMP: Duration = Duration::from_millis(10);

/// The master gain while the page is hidden.
const HIDDEN_GAIN: f32 = 0.1;

/// Decode one local audio asset into a shareable sample buffer.
pub(crate) fn load(path: &Path) -> Option<SamplesBuffer> {
    let file = File::open(path).ok()?;
    let decoder = Decoder::try_from(BufReader::new(file)).ok()?;
    let channels = decoder.channels();
    let sample_rate = decoder.sample_rate();
    let samples = decoder.collect::<Vec<_>>();
    Some(SamplesBuffer::new(channels, sample_rate, samples))
}

/// The live gains of one playing channel.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct ChannelMix {
    /// Master volume.
    pub(crate) volume: f32,
    /// Gain of the source's first channel into the left ear.
    pub(crate) left: f32,
    /// Gain of the source's second channel into the right ear.
    pub(crate) right: f32,
}

impl ChannelMix {
    /// Read the three gains the original update callback writes.
    pub(crate) fn from_transform(transform: SoundTransform) -> Self {
        Self {
            volume: transform.volume.to_f32().unwrap_or(0.0),
            left: transform.left_to_left.to_f32().unwrap_or(0.0),
            right: transform.right_to_right.to_f32().unwrap_or(0.0),
        }
    }
}

/// The lock-free target gains shared by the game and audio threads.
#[derive(Debug)]
pub(crate) struct SharedMix {
    volume: AtomicU32,
    left: AtomicU32,
    right: AtomicU32,
}

impl SharedMix {
    /// Start with the gains the source was created with.
    pub(crate) fn new(mix: ChannelMix) -> Self {
        Self {
            volume: AtomicU32::new(mix.volume.to_bits()),
            left: AtomicU32::new(mix.left.to_bits()),
            right: AtomicU32::new(mix.right.to_bits()),
        }
    }

    /// Read the latest target gains.
    pub(crate) fn load(&self) -> ChannelMix {
        ChannelMix {
            volume: f32::from_bits(self.volume.load(Ordering::Acquire)),
            left: f32::from_bits(self.left.load(Ordering::Acquire)),
            right: f32::from_bits(self.right.load(Ordering::Acquire)),
        }
    }

    /// Publish a new target mix to the audio thread.
    pub(crate) fn store(&self, mix: ChannelMix) {
        self.volume.store(mix.volume.to_bits(), Ordering::Release);
        self.left.store(mix.left.to_bits(), Ordering::Release);
        self.right.store(mix.right.to_bits(), Ordering::Release);
    }
}

/// A linear ramp whose step is computed only when its target changes.
#[derive(Debug, Clone, Copy)]
struct MixRamp {
    current: ChannelMix,
    target: ChannelMix,
    step: ChannelMix,
    remaining: usize,
}

impl MixRamp {
    /// Start at `initial` with no change pending.
    fn new(initial: ChannelMix) -> Self {
        Self {
            current: initial,
            target: initial,
            step: ChannelMix::default(),
            remaining: 0,
        }
    }

    /// Advance to `target` over `frames`, reusing the computed step.
    fn next(&mut self, target: ChannelMix, frames: usize) -> ChannelMix {
        if target != self.target {
            self.target = target;
            self.remaining = frames.saturating_sub(1);
            let divisor = self.remaining.to_f32().unwrap_or(1.0).max(1.0);
            self.step = ChannelMix {
                volume: (target.volume - self.current.volume) / divisor,
                left: (target.left - self.current.left) / divisor,
                right: (target.right - self.current.right) / divisor,
            };
        }
        if self.remaining > 0 {
            self.current.volume += self.step.volume;
            self.current.left += self.step.left;
            self.current.right += self.step.right;
            self.remaining -= 1;
        }
        self.current
    }
}

/// The number of sample frames in a duration at `sample_rate`.
fn ramp_frames(duration: Duration, sample_rate: SampleRate) -> usize {
    let frames = duration.as_secs_f32() * sample_rate.get().to_f32().unwrap_or(0.0);
    frames.to_usize().unwrap_or(1).max(1)
}

/// A source that routes its first channel to the left ear and its second
/// channel to the right ear, duplicating a mono source as the original
/// channel splitter does.
#[derive(Debug)]
pub(crate) struct StereoGain<Input> {
    input: Input,
    mix: Arc<SharedMix>,
    input_channels: usize,
    pending_right: Option<f32>,
    ramp: MixRamp,
    ramp_frames: usize,
}

impl<Input: Source> StereoGain<Input> {
    /// Route `input` through the live `mix`.
    pub(crate) fn new(input: Input, mix: Arc<SharedMix>) -> Self {
        let input_channels = usize::from(input.channels().get());
        let ramp_frames = ramp_frames(MIX_RAMP, input.sample_rate());
        let ramp = MixRamp::new(mix.load());
        Self {
            input,
            mix,
            input_channels,
            pending_right: None,
            ramp,
            ramp_frames,
        }
    }
}

impl<Input: Source> Iterator for StereoGain<Input> {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(right) = self.pending_right.take() {
            return Some(right);
        }
        let right_channel = usize::from(self.input_channels > 1);
        let mut left = 0.0;
        let mut right = 0.0;
        for channel in 0..self.input_channels {
            let sample = self.input.next()?;
            if channel == 0 {
                left = sample;
            }
            if channel == right_channel {
                right = sample;
            }
        }
        let mix = self.ramp.next(self.mix.load(), self.ramp_frames);
        let left = left * mix.volume * mix.left;
        let right = right * mix.volume * mix.right;
        self.pending_right = Some(right);
        Some(left)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, None)
    }
}

impl<Input: Source> Source for StereoGain<Input> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        OUTPUT_CHANNELS
    }

    fn sample_rate(&self) -> SampleRate {
        self.input.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.input.total_duration()
    }

    fn try_seek(&mut self, position: Duration) -> Result<(), SeekError> {
        self.pending_right = None;
        self.input.try_seek(position)
    }
}

/// The target page-visibility master gain shared with the audio thread.
#[derive(Debug)]
pub(crate) struct GlobalVolume {
    target: AtomicU32,
}

impl GlobalVolume {
    /// The gain starts silent and rises when the output is initialized.
    pub(crate) fn new() -> Self {
        Self {
            target: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    /// Set the visible or hidden target gain.
    pub(crate) fn set_visible(&self, is_visible: bool) {
        let target = if is_visible {
            1.0
        } else {
            HIDDEN_GAIN
        };
        self.target.store(target.to_bits(), Ordering::Release);
    }

    /// Read the latest target gain.
    pub(crate) fn target(&self) -> f32 {
        f32::from_bits(self.target.load(Ordering::Acquire))
    }
}

impl Default for GlobalVolume {
    fn default() -> Self {
        Self::new()
    }
}

/// A source that applies the page-visibility master gain to the mixer.
#[derive(Debug)]
struct GlobalGain<Input> {
    input: Input,
    volume: Arc<GlobalVolume>,
    current: f32,
    target: f32,
    step: f32,
    remaining: usize,
    ramp_frames: usize,
}

impl<Input: Source> GlobalGain<Input> {
    /// Apply the shared `volume` to `input`.
    fn new(input: Input, volume: Arc<GlobalVolume>) -> Self {
        let ramp_frames = ramp_frames(VISIBILITY_RAMP, input.sample_rate());
        Self {
            input,
            volume,
            current: 0.0,
            target: 0.0,
            step: 0.0,
            remaining: 0,
            ramp_frames,
        }
    }

    /// Advance the master ramp, computing a new step only when it changes.
    fn next_gain(&mut self) -> f32 {
        let target = self.volume.target();
        if target.to_bits() != self.target.to_bits() {
            self.target = target;
            self.remaining = self.ramp_frames.saturating_sub(1);
            let divisor = self.remaining.to_f32().unwrap_or(1.0).max(1.0);
            self.step = (target - self.current) / divisor;
        }
        if self.remaining > 0 {
            self.current += self.step;
            self.remaining -= 1;
        }
        self.current
    }
}

impl<Input: Source> Iterator for GlobalGain<Input> {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let gain = self.next_gain();
        self.input.next().map(|sample| sample * gain)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.input.size_hint()
    }
}

impl<Input: Source> Source for GlobalGain<Input> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        self.input.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.input.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }

    fn try_seek(&mut self, _position: Duration) -> Result<(), SeekError> {
        Err(SeekError::NotSupported {
            underlying_source: std::any::type_name::<Self>(),
        })
    }
}

/// A playing sound whose gain can be changed and which can be stopped.
#[derive(Clone)]
pub(crate) struct Channel {
    player: Arc<Player>,
    mix: Arc<SharedMix>,
}

impl Channel {
    /// Replace the live gains of this channel.
    pub(crate) fn set_transform(&self, transform: SoundTransform) {
        self.mix.store(ChannelMix::from_transform(transform));
    }

    /// Stop this channel.
    pub(crate) fn stop(&self) {
        self.player.stop();
    }

    /// Whether two handles refer to the same playing channel.
    pub(crate) fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.player, &other.player)
    }
}

impl std::fmt::Debug for Channel {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Channel")
            .field("position", &self.player.get_pos())
            .field("mix", &self.mix.load())
            .finish_non_exhaustive()
    }
}

/// The open audio device and the mixer all game sounds share.
pub(crate) struct Playback {
    _sink: MixerDeviceSink,
    mixer: Mixer,
    global_volume: Arc<GlobalVolume>,
}

impl std::fmt::Debug for Playback {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Playback")
            .field("global_target", &self.global_volume.target())
            .finish_non_exhaustive()
    }
}

impl Playback {
    /// Open the default output and start the visibility gain's initial ramp.
    pub(crate) fn new() -> Result<Self, String> {
        let mut sink = DeviceSinkBuilder::open_default_sink().map_err(|error| error.to_string())?;
        sink.log_on_drop(false);
        let sample_rate = sink.config().sample_rate();
        let (mixer, source) = rodio::mixer::mixer(OUTPUT_CHANNELS, sample_rate);
        mixer.add(Zero::new(OUTPUT_CHANNELS, sample_rate));
        let global_volume = Arc::new(GlobalVolume::new());
        let output = GlobalGain::new(source, global_volume.clone());
        sink.mixer().add(output);
        global_volume.set_visible(true);
        Ok(Self {
            _sink: sink,
            mixer,
            global_volume,
        })
    }

    /// Play one decoded sound, looping it when asked.
    pub(crate) fn start(
        &self,
        sound: SamplesBuffer,
        is_looping: bool,
        transform: SoundTransform,
    ) -> Channel {
        let mix = Arc::new(SharedMix::new(ChannelMix::from_transform(transform)));
        let source: Box<dyn Source<Item = f32> + Send> = if is_looping {
            Box::new(StereoGain::new(sound.repeat_infinite(), mix.clone()))
        } else {
            Box::new(StereoGain::new(sound, mix.clone()))
        };
        let player = Player::connect_new(&self.mixer);
        player.append(source);
        Channel {
            player: Arc::new(player),
            mix,
        }
    }

    /// Change the master gain for page visibility.
    pub(crate) fn set_visible(&self, is_visible: bool) {
        self.global_volume.set_visible(is_visible);
    }
}
