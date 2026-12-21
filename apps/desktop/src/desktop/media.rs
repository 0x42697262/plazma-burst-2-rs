use kira::{
    AudioManager, AudioManagerSettings, DefaultBackend, Frame, sound::static_sound::StaticSoundData,
};
use pb2_asset_import::Atlas;
use pb2_preview::read;
use std::{collections::HashMap, path::Path, process::Command};
use tiny_skia::Pixmap;

const RATE: u32 = 44100;
const SKY: &str = "frame0001.jpg";

/// Port of game/scripts/sounds.js:51–54.
const STEPS: [&str; 4] = ["step1", "step2", "step3", "step4"];

fn decode(file: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let result = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(file)
        .args(args)
        .arg("pipe:1")
        .output()
        .map_err(|error| format!("ffmpeg {error}"))?;
    if !result.status.success() {
        return Err(format!("Could not decode {}", file.display()));
    }
    Ok(result.stdout)
}

pub(super) struct Audio {
    manager: AudioManager<DefaultBackend>,
    clips: HashMap<&'static str, StaticSoundData>,
}

impl Audio {
    pub(super) fn new(root: &Path) -> Result<Self, String> {
        let manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default())
            .map_err(|error| error.to_string())?;
        let mut clips = HashMap::new();
        for name in STEPS.into_iter().chain(pb2_sim::SWINGS) {
            let file = root.join("sounds").join(name).with_extension("mp3");
            let data = decode(
                &file,
                &["-ac", "1", "-ar", &RATE.to_string(), "-f", "f32le"],
            )?;
            let frames = data
                .as_chunks::<4>()
                .0
                .iter()
                .map(|bytes| Frame::from_mono(f32::from_le_bytes(*bytes)))
                .collect();
            clips.insert(
                name,
                StaticSoundData {
                    sample_rate: RATE,
                    frames,
                    settings: StaticSoundSettings::default(),
                    slice: None,
                },
            );
        }
        Ok(Self { manager, clips })
    }
    pub(super) fn play(&mut self, name: &str) {
        if let Some(sound) = self.clips.get(name) {
            let _handle = self.manager.play(sound.clone());
        }
    }
}

use kira::sound::static_sound::StaticSoundSettings;

pub(super) struct Assets {
    pub(super) atlas: Atlas,
    pub(super) sky: Pixmap,
    pub(super) panel: Pixmap,
    pub(super) slider: Pixmap,
    pub(super) top: Pixmap,
    pub(super) bottom: Pixmap,
    pub(super) grass: Pixmap,
}

impl Assets {
    pub(super) fn load(root: &Path) -> Result<Self, String> {
        let base = root.join(pb2_preview::SKINS);
        let metadata = read(
            &base.with_extension(pb2_preview::METADATA),
            pb2_preview::MAX_METADATA,
        )?;
        let png = read(
            &base.with_extension(pb2_preview::IMAGE),
            pb2_preview::MAX_IMAGE,
        )?;
        let atlas = Atlas::decode(
            std::str::from_utf8(&metadata).map_err(|error| error.to_string())?,
            "skins.png",
            &png,
        )
        .map_err(|error| format!("{error:?}"))?;
        let bytes = decode(
            &root.join("sky").join(SKY),
            &["-frames:v", "1", "-f", "image2pipe", "-vcodec", "png"],
        )?;
        let sky = Pixmap::decode_png(&bytes).map_err(|error| error.to_string())?;
        let texture = |name: &str| {
            let bytes = decode(
                &root.join("images").join(name),
                &["-frames:v", "1", "-f", "image2pipe", "-vcodec", "png"],
            )?;
            Pixmap::decode_png(&bytes).map_err(|error| error.to_string())
        };
        Ok(Self {
            atlas,
            sky,
            panel: texture("panel_tile.jpg")?,
            slider: texture("slider_tile.jpg")?,
            top: texture("panel_top.jpg")?,
            bottom: texture("panel_bottom.jpg")?,
            grass: texture("panel_top2.png")?,
        })
    }
}
