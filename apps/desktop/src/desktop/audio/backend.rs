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
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The two ears of the original stereo panner.
pub(crate) const OUTPUT_CHANNELS: ChannelCount = match ChannelCount::new(2) {
    Some(value) => value,
    None => NonZero::<u16>::MIN,
};

/// The desktop output's sample rate.
pub(crate) const OUTPUT_SAMPLE_RATE: SampleRate = match SampleRate::new(44_100) {
    Some(value) => value,
    None => NonZero::<u32>::MIN,
};

/// The time the page-visibility gain takes to reach its new value.
const VISIBILITY_RAMP: Duration = Duration::from_secs(2);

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
#[derive(Debug, Clone, Copy, Default)]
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

/// Lock a shared mix or volume, recovering its value after a panic.
fn lock<Value>(mutex: &Mutex<Value>) -> MutexGuard<'_, Value> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A source that routes its first channel to the left ear and its second
/// channel to the right ear, duplicating a mono source as the original
/// channel splitter does.
#[derive(Debug)]
pub(crate) struct StereoGain<Input> {
    input: Input,
    mix: Arc<Mutex<ChannelMix>>,
    input_channels: usize,
    pending_right: Option<f32>,
}

impl<Input: Source> StereoGain<Input> {
    /// Route `input` through the live `mix`.
    pub(crate) fn new(input: Input, mix: Arc<Mutex<ChannelMix>>) -> Self {
        let input_channels = usize::from(input.channels().get());
        Self {
            input,
            mix,
            input_channels,
            pending_right: None,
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
        let mix = lock(&self.mix);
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

/// The current and target values of the page-visibility master gain.
#[derive(Debug)]
struct GlobalVolume {
    from: f32,
    target: f32,
    started: Instant,
}

impl GlobalVolume {
    /// The gain starts silent and rises when the output is initialized.
    fn new() -> Self {
        Self {
            from: 0.0,
            target: 0.0,
            started: Instant::now(),
        }
    }

    /// Ramp from the value at `now` to the visible or hidden gain.
    fn set_visible(&mut self, is_visible: bool) {
        let now = Instant::now();
        self.from = self.gain(now);
        let target = if is_visible {
            1.0
        } else {
            HIDDEN_GAIN
        };
        self.target = target;
        self.started = now;
    }

    /// The linearly interpolated gain at `now`.
    fn gain(&self, now: Instant) -> f32 {
        let elapsed = now.saturating_duration_since(self.started);
        let total = VISIBILITY_RAMP.as_secs_f32();
        let progress = if total > 0.0 {
            (elapsed.as_secs_f32() / total).min(1.0)
        } else {
            1.0
        };
        self.from + (self.target - self.from) * progress
    }
}

/// A source that applies the page-visibility master gain to the mixer.
#[derive(Debug)]
struct GlobalGain<Input> {
    input: Input,
    volume: Arc<Mutex<GlobalVolume>>,
}

impl<Input> GlobalGain<Input> {
    /// Apply the shared `volume` to `input`.
    fn new(input: Input, volume: Arc<Mutex<GlobalVolume>>) -> Self {
        Self { input, volume }
    }
}

impl<Input: Source> Iterator for GlobalGain<Input> {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let gain = lock(&self.volume).gain(Instant::now());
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
pub(crate) struct Channel {
    player: Player,
    mix: Arc<Mutex<ChannelMix>>,
}

impl Channel {
    /// Replace the live gains of this channel.
    pub(crate) fn set_transform(&self, transform: SoundTransform) {
        *lock(&self.mix) = ChannelMix::from_transform(transform);
    }

    /// Stop this channel.
    pub(crate) fn stop(self) {
        self.player.stop();
    }
}

impl std::fmt::Debug for Channel {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Channel")
            .field("position", &self.player.get_pos())
            .field("mix", &self.mix)
            .finish_non_exhaustive()
    }
}

/// The open audio device and the mixer all game sounds share.
pub(crate) struct Playback {
    _sink: MixerDeviceSink,
    mixer: Mixer,
    global_volume: Arc<Mutex<GlobalVolume>>,
}

impl std::fmt::Debug for Playback {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Playback")
            .field("global_target", &lock(&self.global_volume).target)
            .finish_non_exhaustive()
    }
}

impl Playback {
    /// Open the default output and start the visibility gain's initial ramp.
    pub(crate) fn new() -> Result<Self, String> {
        let mut sink = DeviceSinkBuilder::open_default_sink().map_err(|error| error.to_string())?;
        sink.log_on_drop(false);
        let (mixer, source) = rodio::mixer::mixer(OUTPUT_CHANNELS, OUTPUT_SAMPLE_RATE);
        mixer.add(Zero::new(OUTPUT_CHANNELS, OUTPUT_SAMPLE_RATE));
        let global_volume = Arc::new(Mutex::new(GlobalVolume::new()));
        let output = GlobalGain::new(source, global_volume.clone());
        sink.mixer().add(output);
        lock(&global_volume).set_visible(true);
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
        let mix = Arc::new(Mutex::new(ChannelMix::from_transform(transform)));
        let source: Box<dyn Source<Item = f32> + Send> = if is_looping {
            Box::new(StereoGain::new(sound.repeat_infinite(), mix.clone()))
        } else {
            Box::new(StereoGain::new(sound, mix.clone()))
        };
        let player = Player::connect_new(&self.mixer);
        player.append(source);
        Channel { player, mix }
    }

    /// Change the master gain for page visibility.
    pub(crate) fn set_visible(&self, is_visible: bool) {
        lock(&self.global_volume).set_visible(is_visible);
    }
}
