use crate::{constants, keys};

/// Failures while reading the pinned export format.
#[derive(Debug, PartialEq, Eq)]
pub enum ImportError {
    /// Invalid declaration or numeric frame array.
    Metadata,
    /// Requested sheet name and declared image differ.
    WrongImage,
    /// No recognized frame declarations were present.
    Empty,
    /// More than one definition for a symbol.
    Duplicate,
    /// Encoded or decoded data exceeded a conversion limit.
    Limit,
    /// Invalid or unsupported PNG representation.
    Image,
    /// Frame rotation is unsupported or bounds exceed the sheet.
    Frame,
}

/// Atlas pixels and fractional origin, without rounding to display coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Source pixel column.
    pub left: u32,
    /// Source pixel row.
    pub top: u32,
    /// Pixel extent. Blank frames retain their timeline position.
    pub width: u32,
    /// Vertical pixel extent.
    pub height: u32,
    /// Horizontal registration in source pixels.
    pub registration_horizontal: f64,
    /// Vertical registration in source pixels.
    pub registration_vertical: f64,
}

/// Exact exported symbol and its ordered timeline.
#[derive(Debug)]
pub struct Part {
    /// Symbol spelling before the sprite sheet assignment.
    pub symbol: String,
    /// Original order including repeats and blank frames.
    pub frames: Vec<Frame>,
}

/// Validated RGBA8 sheet. Conversion holds no paths or script objects.
#[derive(Debug)]
pub struct Atlas {
    parts: Vec<Part>,
    pixels: Vec<u8>,
    width: u32,
    height: u32,
}

type Record = (u32, u32, u32, u32, u32, f64, f64);

/// One symbol of a sheet file: its name and frame records.
fn symbol_of(entry: &serde_json::Value) -> Result<(&str, Vec<Record>), ImportError> {
    let symbol = entry
        .get(keys::SYMBOL)
        .and_then(serde_json::Value::as_str)
        .ok_or(ImportError::Metadata)?;
    let frames = entry.get(keys::FRAMES).ok_or(ImportError::Metadata)?;
    let records: Vec<Record> =
        serde_json::from_value(frames.clone()).map_err(|_| ImportError::Metadata)?;
    Ok((symbol, records))
}

/// Read the frame data of a sheet file of `assets/sheets`, retaining the
/// original registration precision: its picture and, per symbol in
/// declaration order, its frame records.
fn declarations(
    metadata: &str,
    image_name: &str,
    width: u32,
    height: u32,
) -> Result<Vec<Part>, ImportError> {
    if metadata.len() > constants::MAX_METADATA {
        return Err(ImportError::Limit);
    }
    let sheet: serde_json::Value =
        serde_json::from_str(metadata).map_err(|_| ImportError::Metadata)?;
    let image = sheet
        .get(keys::IMAGE)
        .and_then(serde_json::Value::as_str)
        .ok_or(ImportError::Metadata)?;
    if image != image_name {
        return Err(ImportError::WrongImage);
    }
    let entries = sheet
        .get(keys::PARTS)
        .and_then(serde_json::Value::as_array)
        .ok_or(ImportError::Metadata)?;
    let mut parts = Vec::new();
    let mut total = 0usize;
    for entry in entries {
        let (symbol, records) = symbol_of(entry)?;
        if symbol.is_empty()
            || !symbol
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || keys::NAME_BYTES.contains(&byte))
        {
            return Err(ImportError::Metadata);
        }
        if parts.len() >= constants::MAX_PARTS {
            return Err(ImportError::Limit);
        }
        if parts.iter().any(|part: &Part| part.symbol == symbol) {
            return Err(ImportError::Duplicate);
        }
        if records.is_empty() {
            return Err(ImportError::Empty);
        }
        total = total.saturating_add(records.len());
        if total > constants::MAX_FRAMES {
            return Err(ImportError::Limit);
        }
        let mut frames = Vec::with_capacity(records.len());
        for (left, top, across, down, rotation, registration_horizontal, registration_vertical) in
            records
        {
            if rotation != 0
                || left.checked_add(across).is_none_or(|edge| edge > width)
                || top.checked_add(down).is_none_or(|edge| edge > height)
            {
                return Err(ImportError::Frame);
            }
            frames.push(Frame {
                left,
                top,
                width: across,
                height: down,
                registration_horizontal,
                registration_vertical,
            });
        }
        parts.push(Part {
            symbol: symbol.to_owned(),
            frames,
        });
    }
    if parts.is_empty() {
        return Err(ImportError::Empty);
    }
    Ok(parts)
}

impl Atlas {
    /// Decode one supplied sheet. The metadata cannot select an image path.
    ///
    /// # Errors
    /// Returns an import error for malformed metadata, out-of-bounds frames,
    /// unsupported pixel formats or oversized inputs.
    pub fn decode(metadata: &str, image_name: &str, image: &[u8]) -> Result<Self, ImportError> {
        if image.len() > constants::MAX_PIXELS {
            return Err(ImportError::Limit);
        }
        let mut decoder = png::Decoder::new(image);
        decoder.set_limits(png::Limits {
            bytes: constants::MAX_PIXELS,
        });
        let mut reader = decoder.read_info().map_err(|_| ImportError::Image)?;
        let (width, height) = reader.info().size();
        if width > constants::MAX_SIDE || height > constants::MAX_SIDE {
            return Err(ImportError::Limit);
        }
        if reader.output_color_type() != (png::ColorType::Rgba, png::BitDepth::Eight)
            || reader.info().animation_control.is_some()
        {
            return Err(ImportError::Image);
        }
        let parts = declarations(metadata, image_name, width, height)?;
        let mut pixels = vec![0; reader.output_buffer_size()];
        reader
            .next_frame(&mut pixels)
            .map_err(|_| ImportError::Image)?;
        reader.finish().map_err(|_| ImportError::Image)?;
        Ok(Self {
            parts,
            pixels,
            width,
            height,
        })
    }

    /// Timelines in declaration order.
    #[must_use]
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// Original sheet dimensions in pixels.
    #[must_use]
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Resolve the one-based currentFrame used by the original player.
    /// Port of `assembled_total_frames`.
    #[must_use]
    pub fn frame(&self, symbol: &str, current: usize) -> Option<Frame> {
        self.parts
            .iter()
            .find(|part| part.symbol == symbol)?
            .frames
            .get(current.checked_sub(1)?)
            .copied()
    }

    /// Extract unmodified source pixels for a visible timeline frame. Port
    /// of `change_frame`, source rectangle only.
    ///
    /// # Errors
    /// Returns an error if the frame is outside this atlas or encoding fails.
    pub fn extract(&self, frame: Frame) -> Result<Option<Vec<u8>>, ImportError> {
        if frame.width == 0 || frame.height == 0 {
            return Ok(None);
        }
        if frame
            .left
            .checked_add(frame.width)
            .is_none_or(|edge| edge > self.width)
            || frame
                .top
                .checked_add(frame.height)
                .is_none_or(|edge| edge > self.height)
        {
            return Err(ImportError::Frame);
        }
        let bytes = |extent: u32| {
            usize::try_from(extent)
                .ok()?
                .checked_mul(constants::CHANNELS)
        };
        let stride = bytes(self.width).ok_or(ImportError::Limit)?;
        let start = bytes(frame.left).ok_or(ImportError::Limit)?;
        let end = start
            .checked_add(bytes(frame.width).ok_or(ImportError::Limit)?)
            .ok_or(ImportError::Limit)?;
        let mut rgba = Vec::new();
        for row in self
            .pixels
            .chunks_exact(stride)
            .skip(usize::try_from(frame.top).map_err(|_| ImportError::Limit)?)
            .take(usize::try_from(frame.height).map_err(|_| ImportError::Limit)?)
        {
            rgba.extend_from_slice(row.get(start..end).ok_or(ImportError::Frame)?);
        }
        let mut output = Vec::new();
        let mut encoder = png::Encoder::new(&mut output, frame.width, frame.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        {
            let mut writer = encoder.write_header().map_err(|_| ImportError::Image)?;
            writer
                .write_image_data(&rgba)
                .map_err(|_| ImportError::Image)?;
            writer.finish().map_err(|_| ImportError::Image)?;
        }
        Ok(Some(output))
    }
}
