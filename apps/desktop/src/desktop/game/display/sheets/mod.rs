//! The sprite sheets as the page loads them into
//! `SpriteSheets.recognized_parts`: each sheet's picture, made at scale 4,
//! is drawn smoothed into a drawable at the sheets' resolution 2 (a
//! canvas of its size times 2 over 4, rounded), and each symbol of its
//! data becomes a part named by the symbol with its underscores turned
//! into spaces and cut before ` instance `, its frames' numbers times
//! 2 over 4, at scale 2. The first sheet, `skins`, gives only the parts
//! the page recognizes; the others give every part. A part met again
//! takes more frames, its picture staying the first.
//!
//! A sheet is loaded the first time one of its parts is asked for, not
//! all at the page's start: what a part draws does not depend on when.
use crate::desktop::game::display::sheet::{Frame, Part, SHEET_RESOLUTION};
use num_traits::ToPrimitive;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

/// The sheets in the order the page loads them.
pub(crate) const SHEETS: [&str; 11] = [
    "skins",
    "decorations",
    "decorations_animations",
    "falkok_ship",
    "effects",
    "guns",
    "projectiles",
    "cursor_and_barrels",
    "vehicles",
    "icons",
    "fanart_guns",
];

/// The sheet that gives only the recognized parts.
const SKINS_SHEET: &str = "skins";

/// The scale the sheets' pictures were made at.
const SHEET_SCALE: f64 = 4.0;

/// The parts the page recognizes before the sheets load. The names of
/// the gun classes it adds after them name no part of `skins`.
const RECOGNIZED_PARTS: [&str; 48] = [
    "FootLeg",
    "LowerLeg",
    "Toe copy 2",
    "Toe copy",
    "UpperLeg",
    "body",
    "head",
    "lowrerarm copy 2",
    "lowrerarm copy",
    "upperarm",
    "decor copy",
    "Symbol 67",
    "Symbol 72",
    "rays",
    "rays2",
    "blood bkp",
    "blood metal",
    "blood sprite",
    "bubble",
    "cinetic",
    "firespark",
    "iskra",
    "shieldy",
    "splash",
    "teleport",
    "wood debris",
    "rail",
    "rail copy",
    "rail2",
    "rail3",
    "rail4",
    "rail5",
    "rail6",
    "sky",
    "Railgun",
    "defibrillator",
    "ray",
    "riflestatus",
    "curr",
    "myCursor",
    "barrel",
    "barrel2",
    "barrel3",
    "partofbarrel",
    "partofbarrel copy",
    "partofbarrel copy 2",
    "glass part",
    "g3",
];

/// What separates a symbol's name from its instance.
const INSTANCE_MARK: &str = " instance ";

/// A sheet's data: its picture and each symbol's frames
/// `[left, top, width, height, rotation, registration x, registration y]`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SheetData {
    /// The picture's file name.
    pub(crate) image: String,
    /// Each symbol and its frames, in declaration order.
    pub(crate) parts: Vec<(String, Vec<[f64; 7]>)>,
}

/// The part name of a symbol: underscores become spaces, and the name
/// ends before ` instance `.
pub(crate) fn part_name(symbol: &str) -> String {
    let spaced = symbol.split('_').collect::<Vec<_>>().join(" ");
    match spaced.find(INSTANCE_MARK) {
        Some(end) => spaced.get(..end).unwrap_or_default().to_owned(),
        None => spaced,
    }
}

/// Read `sheets/<name>.json` under `root`.
///
/// # Errors
/// Where the file does not read or is not sheet data.
pub(crate) fn read_sheet(root: &Path, name: &str) -> Result<SheetData, String> {
    let file = root.join("sheets").join(format!("{name}.json"));
    let text = std::fs::read_to_string(&file).map_err(|error| error.to_string())?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let image = value
        .get("image")
        .and_then(serde_json::Value::as_str)
        .ok_or("sheet without image")?
        .to_owned();
    let mut parts = Vec::new();
    for part in value
        .get("parts")
        .and_then(serde_json::Value::as_array)
        .ok_or("sheet without parts")?
    {
        let symbol = part
            .get("symbol")
            .and_then(serde_json::Value::as_str)
            .ok_or("part without symbol")?;
        let mut frames = Vec::new();
        for frame in part
            .get("frames")
            .and_then(serde_json::Value::as_array)
            .ok_or("part without frames")?
        {
            let numbers = frame.as_array().ok_or("frame not an array")?;
            let mut read = [0.0; 7];
            for (slot, number) in read.iter_mut().zip(numbers) {
                *slot = number.as_f64().ok_or("frame value not a number")?;
            }
            frames.push(read);
        }
        parts.push((symbol.to_owned(), frames));
    }
    Ok(SheetData { image, parts })
}

/// A sheet's picture in a drawable at the sheets' resolution: a canvas
/// of `round(width * 2 / 4)` by `round(height * 2 / 4)` the picture is
/// drawn into, smoothed. `None` where the canvas cannot be made.
pub(crate) fn sheet_drawable(picture: &Pixmap) -> Option<Pixmap> {
    let ratio = SHEET_RESOLUTION / SHEET_SCALE;
    let width = (f64::from(picture.width()) * ratio).round().to_u32()?;
    let height = (f64::from(picture.height()) * ratio).round().to_u32()?;
    let mut drawable = Pixmap::new(width, height)?;
    let transform = Transform::from_scale(
        (f64::from(width) / f64::from(picture.width())).to_f32()?,
        (f64::from(height) / f64::from(picture.height())).to_f32()?,
    );
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    drawable.draw_pixmap(0, 0, picture.as_ref(), &paint, transform, None);
    Some(drawable)
}

/// The frames of a symbol in a drawable at texture `texture`: each
/// number times 2 over 4.
pub(crate) fn frames_of(frames: &[[f64; 7]], texture: usize) -> Vec<Frame> {
    let ratio = SHEET_RESOLUTION / SHEET_SCALE;
    frames
        .iter()
        .map(
            |[left, top, width, height, _, registration_x, registration_y]| Frame {
                texture,
                left: left * ratio,
                top: top * ratio,
                width: width * ratio,
                height: height * ratio,
                registration_x: registration_x * ratio,
                registration_y: registration_y * ratio,
            },
        )
        .collect()
}

/// Whether sheet `sheet` gives the part `name`.
fn gives(sheet: &str, name: &str) -> bool {
    sheet != SKINS_SHEET || RECOGNIZED_PARTS.contains(&name)
}

/// The sprite sheets' parts, each sheet loaded once as its first part is
/// asked for.
pub(crate) struct SpriteSheets {
    /// `assets/`.
    root: PathBuf,
    /// The sheet of each part name.
    index: BTreeMap<String, &'static str>,
    /// The loaded parts.
    parts: BTreeMap<String, Part>,
    /// The sheets tried, loaded or not.
    tried: Vec<&'static str>,
}

impl std::fmt::Debug for SpriteSheets {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SpriteSheets")
    }
}

impl SpriteSheets {
    /// The sheets under `root`, `assets/`, indexed by the parts their data
    /// names; a sheet whose data does not read gives no part.
    pub(crate) fn new(root: &Path) -> Self {
        let mut index = BTreeMap::new();
        for sheet in SHEETS {
            let Ok(data) = read_sheet(root, sheet) else {
                continue;
            };
            for (symbol, _) in &data.parts {
                let name = part_name(symbol);
                if gives(sheet, &name) {
                    index.entry(name).or_insert(sheet);
                }
            }
        }
        Self {
            root: root.to_path_buf(),
            index,
            parts: BTreeMap::new(),
            tried: Vec::new(),
        }
    }

    /// The part `name`, its sheet loaded first where it was not: its
    /// drawable added to `textures`. `None` for a part no sheet gives or
    /// whose sheet does not load.
    pub(crate) fn part(&mut self, name: &str, textures: &mut Vec<Option<Pixmap>>) -> Option<&Part> {
        let sheet = *self.index.get(name)?;
        if !self.tried.contains(&sheet) {
            self.tried.push(sheet);
            self.load(sheet, textures);
        }
        self.parts.get(name)
    }

    /// The part `name` where its sheet is loaded.
    pub(crate) fn loaded(&self, name: &str) -> Option<&Part> {
        self.parts.get(name)
    }

    /// Load sheet `sheet`: its drawable and its parts.
    fn load(&mut self, sheet: &str, textures: &mut Vec<Option<Pixmap>>) {
        let Ok(data) = read_sheet(&self.root, sheet) else {
            return;
        };
        let picture = crate::desktop::media::decode_image(&self.root.join(&data.image)).ok();
        let Some(drawable) = picture.as_ref().and_then(sheet_drawable) else {
            return;
        };
        textures.push(Some(drawable));
        let texture = textures.len() - 1;
        for (symbol, frames) in &data.parts {
            let name = part_name(symbol);
            if !gives(sheet, &name) {
                continue;
            }
            match self.parts.get_mut(&name) {
                Some(part) => {
                    let first = part.frames.first().map_or(texture, |frame| frame.texture);
                    part.frames.extend(frames_of(frames, first));
                }
                None => {
                    self.parts.insert(
                        name,
                        Part {
                            frames: frames_of(frames, texture),
                            scale: SHEET_RESOLUTION,
                        },
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
