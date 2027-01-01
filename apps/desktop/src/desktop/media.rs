//! Decode the desktop textures in process. The sprite sheets, skies and
//! library images use PNG and JPEG. Both readers produce one frame of
//! premultiplied RGBA without an intermediate image encoding.
use png::{BitDepth, ColorType, Transformations};
use std::io::Cursor;
use std::path::Path;
use tiny_skia::{ColorU8, Pixmap};

/// JPEG's start of image marker.
const JPEG_START: [u8; 2] = [0xff, 0xd8];

/// The first progressive scan Blink's progress monitor rejects.
const REJECTED_SCAN: u32 = 100;

/// Bound the output allocation before accepting a local image's dimensions.
/// The largest shipped sprite sheet is 8192 square.
const MAX_PIXELS: u64 = 8192 * 8192;

/// A canvas for one decoded image, including the size check for a cache entry.
fn canvas(width: u32, height: u32) -> Result<Pixmap, String> {
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(format!("Image too large: {width} by {height}"));
    }
    Pixmap::new(width, height).ok_or_else(|| format!("Invalid image size: {width} by {height}"))
}

/// Decode into the destination's RGBA storage. A fresh decompressor uses
/// the accurate integer transform (`FASTDCT` off, `JDCT_ISLOW`); keep
/// fancy chroma upsampling on. The alpha byte is always opaque.
fn decode_jpeg(bytes: &[u8]) -> Result<Pixmap, String> {
    use turbojpeg::{Decompressor, Image, PixelFormat};
    let invalid = |error: turbojpeg::Error| error.to_string();
    let mut decoder = Decompressor::new().map_err(invalid)?;
    decoder.set_fast_upsample(false).map_err(invalid)?;
    decoder.set_scan_limit(REJECTED_SCAN - 1).map_err(invalid)?;
    let header = decoder.read_header(bytes).map_err(invalid)?;
    let width = u32::try_from(header.width).map_err(|error| error.to_string())?;
    let height = u32::try_from(header.height).map_err(|error| error.to_string())?;
    let mut image = canvas(width, height)?;
    let format = PixelFormat::RGBA;
    let output = Image {
        pixels: image.data_mut(),
        width: header.width,
        height: header.height,
        pitch: header.width * format.size(),
        format,
    };
    decoder.decompress(bytes, output).map_err(invalid)?;
    Ok(image)
}

/// The PNG reader expands transparency and low-bit grayscale samples and
/// strips the low byte of 16-bit gray. Indexed data stays packed for the
/// palette lookup; 16-bit RGB stays intact until the swizzle to RGBA8.
fn transformations(info: &png::Info<'_>) -> Transformations {
    let mut result = match info.color_type {
        ColorType::Rgb | ColorType::Grayscale => Transformations::EXPAND,
        ColorType::Indexed | ColorType::Rgba | ColorType::GrayscaleAlpha => {
            Transformations::IDENTITY
        }
    };
    if info.bit_depth == BitDepth::Sixteen
        && matches!(
            info.color_type,
            ColorType::Grayscale | ColorType::GrayscaleAlpha
        )
    {
        result |= Transformations::STRIP_16;
    }
    result
}

/// A palette index packed high bits first. Each row starts on a fresh byte.
fn indexed_color(info: &png::Info<'_>, row: &[u8], column: usize) -> Option<ColorU8> {
    let bits = match info.bit_depth {
        BitDepth::One => 1,
        BitDepth::Two => 2,
        BitDepth::Four => 4,
        BitDepth::Eight => 8,
        BitDepth::Sixteen => return None,
    };
    let byte_bits = usize::try_from(u8::BITS).ok()?;
    let offset = column * bits;
    let byte = row.get(offset / byte_bits)?;
    let mask = u8::MAX >> (byte_bits - bits);
    let index = usize::from((byte >> (byte_bits - offset % byte_bits - bits)) & mask);
    let &[red, green, blue] = info.palette.as_deref()?.as_chunks().0.get(index)?;
    let alpha = info.trns.as_deref().and_then(|values| values.get(index));
    Some(ColorU8::from_rgba(
        red,
        green,
        blue,
        alpha.copied().unwrap_or(u8::MAX),
    ))
}

/// The swizzler's high bytes of the color channels for a non-indexed row.
fn direct_color(color: ColorType, sample: &[u8]) -> Option<ColorU8> {
    match (color, sample) {
        (ColorType::Rgb, [red, green, blue] | [red, _, green, _, blue, _]) => {
            Some(ColorU8::from_rgba(*red, *green, *blue, u8::MAX))
        }
        (ColorType::Rgba, [red, green, blue, alpha] | [red, _, green, _, blue, _, alpha, _]) => {
            Some(ColorU8::from_rgba(*red, *green, *blue, *alpha))
        }
        (ColorType::Grayscale, [gray]) => Some(ColorU8::from_rgba(*gray, *gray, *gray, u8::MAX)),
        (ColorType::GrayscaleAlpha, [gray, alpha]) => {
            Some(ColorU8::from_rgba(*gray, *gray, *gray, *alpha))
        }
        _ => None,
    }
}

/// Decode the first PNG frame. Ignore text metadata, keeping the reader's
/// normal checksum policy and allocation limits. Round the product of
/// each channel and alpha divided by 255 exactly once.
fn decode_png(bytes: &[u8]) -> Result<Pixmap, String> {
    let invalid = |error: png::DecodingError| error.to_string();
    let mut options = png::DecodeOptions::default();
    options.set_ignore_text_chunk(true);
    let mut decoder = png::Decoder::new_with_options(Cursor::new(bytes), options);
    let header = decoder.read_header_info().map_err(invalid)?;
    let mut image = canvas(header.width, header.height)?;
    let transform = transformations(header);
    decoder.set_transformations(transform);
    let mut reader = decoder.read_info().map_err(invalid)?;
    let size = reader
        .output_buffer_size()
        .ok_or("Invalid PNG buffer size")?;
    let mut data = vec![0; size];
    let output = reader.next_frame(&mut data).map_err(invalid)?;
    let width = usize::try_from(image.width()).map_err(|error| error.to_string())?;
    let sample_size =
        output.color_type.samples() * (1 + usize::from(output.bit_depth == BitDepth::Sixteen));
    for (row, pixels) in data
        .chunks_exact(output.line_size)
        .zip(image.pixels_mut().chunks_exact_mut(width))
    {
        for (column, pixel) in pixels.iter_mut().enumerate() {
            let color = if output.color_type == ColorType::Indexed {
                indexed_color(reader.info(), row, column)
            } else {
                let start = column * sample_size;
                row.get(start..start + sample_size)
                    .and_then(|value| direct_color(output.color_type, value))
            };
            *pixel = color.ok_or("Invalid PNG pixel")?.premultiply();
        }
    }
    Ok(image)
}

/// Decode one image's first frame from `bytes` (labeled by `label` on
/// error). Sniff the bytes, not the suffix: a cached bitmap can have a
/// numeric name.
///
/// # Errors
/// The data is unsupported or cannot be decoded.
pub(crate) fn decode_bytes(bytes: &[u8], label: &str) -> Result<Pixmap, String> {
    let decoded = if bytes.starts_with(&JPEG_START) {
        decode_jpeg(bytes)
    } else {
        decode_png(bytes)
    };
    decoded.map_err(|error| format!("{label}: {error}"))
}

/// The first frame of `file`. Sniff the bytes, not the suffix: a cached
/// bitmap can have a numeric name.
///
/// # Errors
/// The file cannot be read, has unsupported data or cannot be decoded.
pub(crate) fn decode_image(file: &Path) -> Result<Pixmap, String> {
    let bytes = std::fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
    decode_bytes(&bytes, &file.display().to_string())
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
        assert_eq!((panel.width(), panel.height()), (120, 120));
        assert!(panel.pixels().iter().all(|pixel| pixel.alpha() == u8::MAX));
        Ok(())
    }

    /// PNG color types with and without transparency take the same
    /// rounded premultiplication, including a partial row of indices.
    #[test]
    fn png_swizzles_to_premultiplied_pixels() -> Result<(), String> {
        use png::{BitDepth, ColorType, Encoder};
        let cases = [
            (ColorType::Rgba, BitDepth::Eight, &[255, 130, 1, 128][..]),
            (
                ColorType::Rgba,
                BitDepth::Sixteen,
                &[255, 0, 130, 255, 1, 0, 128, 255][..],
            ),
            (ColorType::Indexed, BitDepth::One, &[128][..]),
        ];
        for (color, depth, data) in cases {
            let mut bytes = Vec::new();
            let mut encoder = Encoder::new(&mut bytes, 1, 1);
            encoder.set_color(color);
            encoder.set_depth(depth);
            if color == ColorType::Indexed {
                encoder.set_palette(vec![0, 0, 0, 255, 130, 1]);
                encoder.set_trns(vec![255, 128]);
            }
            let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
            writer
                .write_image_data(data)
                .map_err(|error| error.to_string())?;
            writer.finish().map_err(|error| error.to_string())?;
            let result = crate::desktop::media::decode_png(&bytes)?;
            assert_eq!(result.data(), &[128, 65, 1, 128]);
        }
        Ok(())
    }

    /// Bad files and oversize dimensions fail before allocating their output.
    #[test]
    fn invalid_textures_fail() {
        assert!(crate::desktop::media::canvas(u32::MAX, u32::MAX).is_err());
        assert!(crate::desktop::media::decode_png(&[]).is_err());
        assert!(crate::desktop::media::decode_jpeg(&[]).is_err());
    }
}
