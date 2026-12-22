//! The frame counts of the sprite sheets: what a clip's `totalFrames` is
//! once its frame logic is installed. The page loads each sheet of
//! `game/flash_export` into `SpriteSheets.recognized_parts` before a level
//! starts (`$HHНTH1`, game/scripts/spritesheets.js:2141); the counts are
//! read from the same files by `tools/oracle/sprite-frames.ts`, which
//! writes [`frames`] and checks it against the files.
mod frames;

use crate::sprite_sheet::frames::{PART_FRAMES, RESOURCE_PARTS};

/// `SpriteSheets.recognized_parts[name].frames.length`: `None` where the
/// part is `null` or not listed, on which reading its frames throws.
pub(crate) fn part_frames(name: &str) -> Option<f64> {
    PART_FRAMES
        .iter()
        .find(|(part, _)| *part == name)
        .map(|(_, frames)| *frames)
}

/// `SpriteSheets.$АllеIH[resource]`: the part a resource's clip shows;
/// `None` where it is `undefined`.
pub(crate) fn resource_part(resource: &str) -> Option<&'static str> {
    RESOURCE_PARTS
        .iter()
        .find(|(name, _)| *name == resource)
        .map(|(_, part)| *part)
}

/// `totalFrames` of a new `MovieClip` (game/scripts/flash.js:677), which
/// a clip keeps until its frame logic sets its own.
///
/// Original: literal in `MovieClip`, game/scripts/flash.js:677–677
pub(crate) const DEFAULT_TOTAL_FRAMES: f64 = 30.0;
