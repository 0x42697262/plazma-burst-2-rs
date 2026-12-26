//! The attachments `attachments`, into
//! [`pb2_game::map_load::level::Level::attachments`]. A sample copies
//! each object an attachment names (its parent door and its child), so an
//! attachment's parent and child are found again by value among the
//! recorded doors, regions, region switches, decorations and water clips:
//! exactly one must match. A background's sprite is in no other global,
//! so the `n`th attachment of `type` 1 names sprite `n`. After the frame,
//! each object is read back from the dumped globals, and a background's
//! sprite takes the place the frame's last
//! [`BulletEvent::AttachmentClipFollows`] of it gave.
use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, field, hex, number, object};
use pb2_game::bullet_logic::events::BulletEvent;
use pb2_game::contact::{Event, Events};
use pb2_game::map_load::level::{
    Attachment, AttachmentChild, AttachmentResolved, ClipRef, MapText,
};
use serde_json::{Map, Value};

/// The global.
pub(crate) const ATTACHMENTS: &str = "attachments";

/// `type` of a background sprite.
const BACKGROUND_TYPE: f64 = 1.0;

/// `type` of a pusher.
const PUSHER_TYPE: f64 = 3.0;

/// The place in the recorded list `key` of the one element equal to
/// `wanted`.
fn position_of(
    input: &Map<String, Value>,
    key: &str,
    wanted: &Value,
) -> ReplayResult<Option<usize>> {
    let Some(elements) = input.get(key).and_then(Value::as_array) else {
        return Ok(None);
    };
    let found: Vec<usize> = elements
        .iter()
        .enumerate()
        .filter(|(_, element)| *element == wanted)
        .map(|(position, _)| position)
        .collect();
    match found.as_slice() {
        [] => Ok(None),
        [position] => Ok(Some(*position)),
        _ => Err(format!("{} elements of {key} are equal", found.len()).into()),
    }
}

/// The region whose switch clip `mc` equals `wanted`.
fn switch_of(input: &Map<String, Value>, wanted: &Value) -> Option<usize> {
    input
        .get("regions")?
        .as_array()?
        .iter()
        .position(|region| region.get("mc") == Some(wanted))
}

/// The object a recorded child is.
fn child_of(
    input: &Map<String, Value>,
    kind: f64,
    recorded: &Value,
    backgrounds: &mut usize,
) -> ReplayResult<AttachmentChild> {
    let child = field(recorded, "child")?;
    if kind == PUSHER_TYPE {
        return Ok(AttachmentChild::Pusher(number(child)?));
    }
    if kind == BACKGROUND_TYPE {
        let sprite = *backgrounds;
        *backgrounds += 1;
        return Ok(AttachmentChild::Clip(ClipRef::BackgroundSprite(sprite)));
    }
    Ok(AttachmentChild::Clip(clip_of(input, child)?))
}

/// The recorded object `child` is: a door, a decoration, a region, a
/// water clip or a region's switch clip, tried in that order.
fn clip_of(input: &Map<String, Value>, child: &Value) -> ReplayResult<ClipRef> {
    if let Some(door) = position_of(input, "doors", child)? {
        return Ok(ClipRef::Door(door));
    }
    if let Some(decor) = position_of(input, "decors", child)? {
        return Ok(ClipRef::Decor(decor));
    }
    if let Some(region) = position_of(input, "regions", child)? {
        return Ok(ClipRef::Region(region));
    }
    if let Some(clip) = position_of(input, "water_clips", child)? {
        return Ok(ClipRef::WaterClip(clip));
    }
    let region = switch_of(input, child).ok_or("an attachment's child is no recorded object")?;
    Ok(ClipRef::Switch(region))
}

/// A recorded number of an attachment, `None` where it has none.
fn optional_number(recorded: &Value, key: &str) -> ReplayResult<Option<f64>> {
    recorded.get(key).map(number).transpose()
}

/// Load the recorded attachments; their doors, regions, decorations and
/// water clips are loaded first.
pub(crate) fn load(game: &mut Game, input: &Map<String, Value>) -> ReplayResult<()> {
    let Some(recorded) = input.get(ATTACHMENTS) else {
        return Ok(());
    };
    let mut backgrounds = 0;
    let mut attachments = Vec::new();
    for element in recorded.as_array().ok_or(ATTACHMENTS)? {
        let kind = number(field(element, "type")?)?;
        let parent = position_of(input, "doors", field(element, "parent")?)?
            .ok_or("an attachment's parent is no recorded door")?;
        attachments.push(Attachment {
            parent: MapText::Undefined,
            child: child_of(input, kind, element, &mut backgrounds)?,
            kind,
            id: optional_number(element, "id")?,
            foreground: element.get("foreground").and_then(Value::as_bool),
            resolved: AttachmentResolved {
                parent: Some(ClipRef::Door(parent)),
                dx: optional_number(element, "dx")?,
                dy: optional_number(element, "dy")?,
                width_offset: optional_number(element, "right_offset")?,
                height_offset: optional_number(element, "bottom_offset")?,
            },
        });
    }
    game.level.attachments = attachments;
    Ok(())
}

/// The dumped element `position` of the global `key`.
fn dumped(actual: &Map<String, Value>, key: &str, position: usize) -> ReplayResult<Value> {
    actual
        .get(key)
        .and_then(Value::as_array)
        .and_then(|elements| elements.get(position))
        .cloned()
        .ok_or_else(|| format!("no dumped {key}[{position}]").into())
}

/// The place the frame's last follow of attachment `index` gave.
fn followed(events: &Events, index: usize) -> Option<(f64, f64)> {
    events.0.iter().rev().find_map(|event| match event {
        Event::Bullet(BulletEvent::AttachmentClipFollows(at, horizontal, vertical, _))
            if pb2_game::atom::slot(*at) == Some(index) =>
        {
            Some((*horizontal, *vertical))
        }
        _ => None,
    })
}

/// The attachments after the frame, from the other dumped globals.
pub(crate) fn dump(
    game: &Game,
    input: &Map<String, Value>,
    events: &Events,
    actual: &mut Map<String, Value>,
) -> ReplayResult<()> {
    let Some(recorded) = input.get(ATTACHMENTS).and_then(Value::as_array) else {
        return Ok(());
    };
    let mut elements = Vec::new();
    for (index, (attachment, earlier)) in game.level.attachments.iter().zip(recorded).enumerate() {
        let mut fields = object(earlier)?.clone();
        if let Some(ClipRef::Door(door)) = attachment.resolved.parent {
            fields.insert("parent".to_owned(), dumped(actual, "doors", door)?);
        }
        let child = match &attachment.child {
            AttachmentChild::Pusher(_) => None,
            AttachmentChild::Clip(ClipRef::Door(door)) => Some(dumped(actual, "doors", *door)?),
            AttachmentChild::Clip(ClipRef::Decor(decor)) => Some(dumped(actual, "decors", *decor)?),
            AttachmentChild::Clip(ClipRef::Region(region)) => {
                Some(dumped(actual, "regions", *region)?)
            }
            AttachmentChild::Clip(ClipRef::WaterClip(clip)) => {
                Some(dumped(actual, "water_clips", *clip)?)
            }
            AttachmentChild::Clip(ClipRef::Switch(region)) => {
                Some(field(&dumped(actual, "regions", *region)?, "mc")?.clone())
            }
            AttachmentChild::Clip(ClipRef::BackgroundSprite(_)) => {
                let mut sprite = object(field(earlier, "child")?)?.clone();
                if let Some((horizontal, vertical)) = followed(events, index) {
                    sprite.insert("position_horizontal".to_owned(), hex(horizontal));
                    sprite.insert("position_vertical".to_owned(), hex(vertical));
                }
                Some(Value::Object(sprite))
            }
            AttachmentChild::Clip(_) => return Err("an attachment's child is not modeled".into()),
        };
        if let Some(child) = child {
            fields.insert("child".to_owned(), child);
        }
        elements.push(Value::Object(fields));
    }
    actual.insert(ATTACHMENTS.to_owned(), Value::Array(elements));
    Ok(())
}
