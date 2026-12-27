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

/// The first frame of image file `file`, decoded by `ffmpeg` into
/// premultiplied pixels.
///
/// # Errors
/// Where `ffmpeg` does not run or the file does not decode.
pub(crate) fn decode_image(file: &Path) -> Result<Pixmap, String> {
    let bytes = decode(
        file,
        &["-frames:v", "1", "-f", "image2pipe", "-vcodec", "png"],
    )?;
    Pixmap::decode_png(&bytes).map_err(|error| error.to_string())
}

/// The textures the window draws with.
pub(super) struct Assets {
    /// The stage's display list and its textures.
    pub(super) stage: crate::desktop::game::display::stage::Stage,
}

impl Assets {
    /// Decode the textures of `root`, the `assets/` directory.
    pub(super) fn load(root: &Path) -> Result<Self, String> {
        Ok(Self {
            stage: crate::desktop::game::display::stage::Stage::new(root)
                .ok_or("no game canvas")?,
        })
    }
}

#[cfg(test)]
mod tests {
    /// A wall texture decodes from `assets/`, at its size.
    #[test]
    fn a_texture_loads_from_assets() -> Result<(), String> {
        let root = crate::desktop::settings::default_assets();
        let panel =
            crate::desktop::media::decode_image(&root.join("images").join("panel_tile.jpg"))?;
        assert!(panel.width() > 0 && panel.height() > 0);
        Ok(())
    }
}
