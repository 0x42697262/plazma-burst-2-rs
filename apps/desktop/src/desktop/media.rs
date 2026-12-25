//! The textures of the HTML5 build the window draws with, decoded by
//! `ffmpeg`.
use std::{path::Path, process::Command};
use tiny_skia::Pixmap;

/// One image file decoded by `ffmpeg` with `args`.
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

/// The textures the window draws with.
pub(super) struct Assets {
    /// The walls' texture.
    pub(super) panel: Pixmap,
    /// The doors' texture.
    pub(super) slider: Pixmap,
}

impl Assets {
    /// Decode the textures of `root`, the `assets/` directory.
    pub(super) fn load(root: &Path) -> Result<Self, String> {
        let texture = |name: &str| {
            let bytes = decode(
                &root.join("images").join(name),
                &["-frames:v", "1", "-f", "image2pipe", "-vcodec", "png"],
            )?;
            Pixmap::decode_png(&bytes).map_err(|error| error.to_string())
        };
        Ok(Self {
            panel: texture("panel_tile.jpg")?,
            slider: texture("slider_tile.jpg")?,
        })
    }
}

#[cfg(test)]
mod tests {
    /// The wall and door textures decode from `assets/`, at their sizes.
    #[test]
    fn the_textures_load_from_assets() -> Result<(), String> {
        let assets =
            crate::desktop::media::Assets::load(&crate::desktop::settings::default_assets())?;
        assert!(assets.panel.width() > 0 && assets.panel.height() > 0);
        assert!(assets.slider.width() > 0 && assets.slider.height() > 0);
        Ok(())
    }
}
