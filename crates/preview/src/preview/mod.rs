mod constants;
mod keys;
use crate::text;
use num_traits::ToPrimitive;
use pb2_asset_import::Atlas;
use pb2_sim::{Clip, Equipment, Offset, SpawnPose, Transform};
use tiny_skia::{BlendMode, FilterQuality, Pixmap, PixmapPaint};

fn scalar(value: f64) -> Result<f32, String> {
    value.to_f32().ok_or_else(|| text::MISSING.into())
}

fn place(parent: tiny_skia::Transform, local: Transform) -> Result<tiny_skia::Transform, String> {
    Ok(parent
        .pre_translate(scalar(local.horizontal)?, scalar(local.vertical)?)
        .pre_rotate(scalar(local.rotation)?))
}

/// Decoded sprite cache for one atlas.
#[derive(Default, Debug)]
pub struct Cache(std::collections::HashMap<(&'static str, usize), Pixmap>);

struct Preview<'sheet> {
    side: f32,
    cache: &'sheet mut Cache,
    atlas: &'sheet Atlas,
    output: &'sheet mut Pixmap,
    body: usize,
    equipment: Equipment,
}

impl Preview<'_> {
    /// Apply source offsets and respect blank timeline frames.
    /// Port of game/scripts/spritesheets.js:357–390,1566–1567.
    fn draw(
        &mut self,
        symbol: &'static str,
        number: usize,
        placement: tiny_skia::Transform,
    ) -> Result<(), String> {
        let frame = self.atlas.frame(symbol, number).ok_or(text::MISSING)?;
        let image = match self.cache.0.entry((symbol, number)) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let Some(bytes) = self
                    .atlas
                    .extract(frame)
                    .map_err(|error| format!("{error:?}"))?
                else {
                    return Ok(());
                };
                let image = Pixmap::decode_png(&bytes).map_err(|error| error.to_string())?;
                entry.insert(image)
            }
        };
        let blend_mode = if symbol == keys::GLOW {
            BlendMode::Plus
        } else {
            BlendMode::SourceOver
        };
        let paint = PixmapPaint {
            quality: FilterQuality::Bilinear,
            blend_mode,
            ..PixmapPaint::default()
        };
        let matrix = placement
            .pre_scale(1. / constants::SCALE, 1. / constants::SCALE)
            .pre_translate(
                -scalar(frame.registration_horizontal)?,
                -scalar(frame.registration_vertical)?,
            );
        self.output
            .draw_pixmap(0, 0, image.as_ref(), &paint, matrix, None);
        Ok(())
    }

    /// Port of game/scripts/spritesheets.js:1523–1537,1550–1567 and
    /// game/scripts/frame2.js:19690–19709 for a healthy local player with PSI enabled.
    fn limb(&mut self, origin: tiny_skia::Transform, clip: Clip) -> Result<(), String> {
        let joint = place(origin, clip.transform)?.pre_scale(self.side, 1.);
        let limb = clip.limb.ok_or(text::MISSING)?;
        let upper = joint.pre_rotate(scalar(limb.upper_rotation)?);
        let lower = place(joint, limb.lower)?;
        if let Some(middle) = limb.middle {
            self.draw(keys::THIGH, self.body, upper)?;
            self.draw(keys::FOOT, self.body, lower)?;
            self.draw(keys::SHIN, self.body, place(joint, middle)?)?;
        } else {
            self.draw(keys::ARM, self.body, upper)?;
            self.draw(keys::FOREARM, self.body, lower)?;
            if self.equipment == Equipment::EmptyHands {
                self.draw(keys::GLOW, self.body, lower)?;
            }
        }
        Ok(())
    }
}

/// Composite the intact player at native atlas resolution.
/// Port of game/scripts/spritesheets.js:1523–1567 and game/scripts/frame2.js:24222–24265.
/// Render a pose into a PNG.
///
/// # Errors
/// Returns an error for invalid input or unavailable sprite data.
pub fn render(atlas: &Atlas, pose: &SpawnPose, equipment: Equipment) -> Result<Vec<u8>, String> {
    let mut output = Pixmap::new(constants::WIDTH, constants::HEIGHT).ok_or(text::LIMIT)?;
    let origin = tiny_skia::Transform::from_translate(constants::ORIGIN.0, constants::ORIGIN.1)
        .pre_scale(constants::SCALE, constants::SCALE);
    paint(
        atlas,
        pose,
        equipment,
        &mut output,
        origin,
        &mut Cache::default(),
        1.,
    )?;
    output.encode_png().map_err(|error| error.to_string())
}

/// Horizontal root scales from game/scripts/frame2.js:7920–7929,7962–8027.
/// Display order from game/scripts/spritesheets.js:1523–1567.
/// Paint a pose onto a supplied surface.
///
/// # Errors
/// Returns an error for invalid input or unavailable sprite data.
pub fn paint(
    atlas: &Atlas,
    pose: &SpawnPose,
    equipment: Equipment,
    output: &mut Pixmap,
    origin: tiny_skia::Transform,
    cache: &mut Cache,
    side: f32,
) -> Result<(), String> {
    let [rear_arm, rear_leg, hip, torso, head, front_leg, front_arm] = pose.clips;
    let mut preview = Preview {
        atlas,
        body: usize::from(pose.body),
        equipment,
        output,
        cache,
        side,
    };
    preview.limb(origin, rear_arm)?;
    preview.limb(origin, rear_leg)?;
    preview.draw(
        keys::HIP,
        preview.body,
        place(origin, hip.transform)?.pre_scale(side, 1.),
    )?;
    preview.draw(
        keys::BODY,
        preview.body,
        place(origin, torso.transform)?.pre_scale(side, 1.),
    )?;
    preview.draw(
        keys::HEAD,
        usize::from(pose.head),
        place(origin, head.transform)?.pre_scale(side, 1.),
    )?;
    preview.limb(origin, front_leg)?;
    preview.limb(origin, front_arm)?;
    Ok(())
}

/// Read feet, toe, legs, hands, torso and head end from one bounded line.
/// Atom order follows game/scripts/frame2.js:7785–7802, excluding the unused head base.
/// Decode a recorded pose.
///
/// # Errors
/// Returns an error for invalid input or unavailable sprite data.
pub fn read_pose(skin: u16, input: impl std::io::BufRead) -> Result<SpawnPose, String> {
    use std::io::BufRead;
    const MAX_LINE: u64 = 1024;
    const INVALID: &str = "Expected eight finite coordinate pairs for feet, toe, both legs, both hands, torso and head end";
    let mut line = String::new();
    let size = input
        .take(MAX_LINE)
        .read_line(&mut line)
        .map_err(|error| error.to_string())?;
    if u64::try_from(size) == Ok(MAX_LINE) {
        return Err(INVALID.into());
    }
    let mut fields = line.split_ascii_whitespace();
    let mut scalar = || {
        fields
            .next()
            .and_then(|word| word.parse::<f64>().ok())
            .filter(|number| number.is_finite())
            .ok_or(INVALID)
    };
    let mut point = || -> Result<Offset, &str> {
        Ok(Offset {
            horizontal: scalar()?,
            vertical: scalar()?,
        })
    };
    let feet = point()?;
    let toe = point()?;
    let legs = [point()?, point()?];
    let hands = [point()?, point()?];
    let torso = point()?;
    let end = point()?;
    if fields.next().is_some() {
        return Err(INVALID.into());
    }
    SpawnPose::from_atoms(skin, feet, toe, torso, end, legs, hands)
        .ok_or_else(|| text::MISSING.into())
}

#[cfg(test)]
mod tests {
    use crate::preview::read_pose;
    const SAMPLE: &[u8] = b"500 301 501 266 492 289 512 283 483 251 524 260 505 245 508 229";
    #[test]
    fn accepts_complete_pose_only() {
        assert!(read_pose(1, SAMPLE).is_ok());
        assert!(read_pose(0, SAMPLE).is_err());
        assert!(read_pose(1, &b"500 301"[..]).is_err());
        assert!(
            read_pose(
                1,
                &b"500 301 501 266 492 289 512 283 483 251 524 260 505 245 508 NaN"[..]
            )
            .is_err()
        );
        assert!(
            read_pose(
                1,
                &b"500 301 501 266 492 289 512 283 483 251 524 260 505 245 508 229 1"[..]
            )
            .is_err()
        );
    }
}
