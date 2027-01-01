//! The textures of the HTML5 build the window draws with, decoded by
//! libjpeg-turbo for JPEG and `ffmpeg` for other images.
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

/// Decode JPEG in RGB using the integer slow transform and fancy chroma
/// upsampling. The binary PPM produced by `djpeg` has three header lines
/// followed by exactly one RGB triplet per pixel.
fn decode_jpeg(file: &Path) -> Result<Pixmap, String> {
    const HEADER_AND_PIXELS: usize = 4;
    const RGB_CHANNELS: usize = 3;
    const FORMAT: &[u8] = b"P6";
    const MAXIMUM: &[u8] = b"255";
    let decoded = Command::new("djpeg")
        .args(["-dct", "int", "-rgb", "-ppm"])
        .arg(file)
        .output()
        .map_err(|error| format!("djpeg {error}"))?;
    let invalid = || format!("Could not decode {}", file.display());
    if !decoded.status.success() {
        return Err(invalid());
    }
    let mut fields = decoded
        .stdout
        .splitn(HEADER_AND_PIXELS, |byte| *byte == b'\n');
    if fields.next() != Some(FORMAT) {
        return Err(invalid());
    }
    let dimensions =
        std::str::from_utf8(fields.next().ok_or_else(invalid)?).map_err(|_| invalid())?;
    let (width, height) = dimensions.split_once(' ').ok_or_else(invalid)?;
    let width = width.parse::<u32>().map_err(|_| invalid())?;
    let height = height.parse::<u32>().map_err(|_| invalid())?;
    if fields.next() != Some(MAXIMUM) {
        return Err(invalid());
    }
    let pixels = fields.next().ok_or_else(invalid)?;
    let mut image = Pixmap::new(width, height).ok_or_else(invalid)?;
    if image.pixels().len().checked_mul(RGB_CHANNELS) != Some(pixels.len()) {
        return Err(invalid());
    }
    for (pixel, &[red, green, blue]) in image.pixels_mut().iter_mut().zip(pixels.as_chunks().0) {
        *pixel = tiny_skia::PremultipliedColorU8::from_rgba(red, green, blue, u8::MAX)
            .ok_or_else(invalid)?;
    }
    Ok(image)
}

/// The first frame of image file `file`, decoded into
/// premultiplied pixels.
///
/// # Errors
/// Where the decoder does not run or the file does not decode.
pub(crate) fn decode_image(file: &Path) -> Result<Pixmap, String> {
    if let Some(extension) = file.extension()
        && (extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg"))
    {
        return decode_jpeg(file);
    }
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
