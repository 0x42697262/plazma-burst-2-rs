//! The attachments of a moving door other than doors (inside
//! [`crate::bullet_logic::attachments::move_attachments`]): background
//! sprites, clips, regions, pushers and waters.
use crate::atom::{World, slot};
use crate::bullet_logic::attachments::{AttachedChild, ResolvedAttachment, parent_position};
use crate::bullet_logic::events::{BulletEvent, ProtectedArray};
use crate::contact::{Event, Events, State};
use crate::map_load::decor::{frame_of, move_decor};
use crate::map_load::level::Level;

/// A background sprite, clip or region takes the parent's position plus
/// the offset. A region is a plain object without
/// `clearMCInterpolationData` or `SetMCInterpolationData`, so only its
/// position changes; a clip's move, its sprites' `on_move` and its
/// interpolation are the page's ([`BulletEvent::AttachmentClipFollows`]),
/// a switch clip's position is also kept in [`Level::regions`], and a
/// decoration's in [`Level::decors`], whose `on_move` (a function only
/// on the frames that define it) runs on it ([`move_decor`]).
pub(crate) fn follow(
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    attachment: &ResolvedAttachment,
    at: f64,
    place: (f64, f64),
    time: f64,
) -> Option<()> {
    let (horizontal, vertical) = (place.0 + attachment.dx, place.1 + attachment.dy);
    match attachment.child {
        AttachedChild::Region(region) => {
            let moved = world.regions.get_mut(region)?;
            moved.position_horizontal = horizontal;
            moved.position_vertical = vertical;
        }
        AttachedChild::Switch(region) => {
            let switch = level.regions.get_mut(region)?.switch.as_mut()?;
            switch.position_horizontal = horizontal;
            switch.position_vertical = vertical;
            events.push(Event::Bullet(BulletEvent::AttachmentClipFollows(
                at, horizontal, vertical, time,
            )));
        }
        AttachedChild::Decoration(decor) => {
            let record = level.decors.get_mut(decor)?;
            record.position_horizontal = horizontal;
            record.position_vertical = vertical;
            if record.on_move {
                let frame = frame_of(&record.label);
                move_decor(record, frame);
            }
            events.push(Event::Bullet(BulletEvent::AttachmentClipFollows(
                at, horizontal, vertical, time,
            )));
        }
        AttachedChild::BackgroundSprite => {
            events.push(Event::Bullet(BulletEvent::AttachmentClipFollows(
                at, horizontal, vertical, time,
            )));
        }
        AttachedChild::Door(_) | AttachedChild::Pusher { .. } | AttachedChild::Water { .. } => {
            return None;
        }
    }
    Some(())
}

/// The pusher takes the parent's position plus the offsets, and each of
/// its four numbers is copied for the integrity check.
pub(crate) fn move_pusher(
    state: &State,
    world: &mut World,
    events: &mut Events,
    attachment: &ResolvedAttachment,
    door: f64,
) -> Option<()> {
    let AttachedChild::Pusher {
        index: id,
        right_offset,
        bottom_offset,
    } = attachment.child
    else {
        return None;
    };
    let (horizontal, vertical) = parent_position(state, door)?;
    let pusher = slot(id)?;
    *world.pushers.pushx.get_mut(pusher)? = horizontal + attachment.dx;
    *world.pushers.pushy.get_mut(pusher)? = vertical + attachment.dy;
    *world.pushers.pushw.get_mut(pusher)? = horizontal + right_offset;
    *world.pushers.pushh.get_mut(pusher)? = vertical + bottom_offset;
    let copy = |array| Event::Bullet(BulletEvent::ProtectedArrayCopy(array, id));
    events.push(copy(ProtectedArray::Pushx));
    events.push(copy(ProtectedArray::Pushy));
    events.push(copy(ProtectedArray::Pushw));
    events.push(copy(ProtectedArray::Pushh));
    Some(())
}

/// The water clip and the water's `wax`, `way` take the parent's
/// position plus the offset, and both numbers are copied for the
/// integrity check. The clip's place is kept in [`Level::water_clips`]
/// and shown by the page ([`BulletEvent::AttachmentClipPlaced`]).
pub(crate) fn move_water(
    state: &State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    attachment: &ResolvedAttachment,
    at: f64,
    door: f64,
) -> Option<()> {
    let AttachedChild::Water { id, clip } = attachment.child else {
        return None;
    };
    let water = slot(id)?;
    let (horizontal, _) = parent_position(state, door)?;
    let placed = level.water_clips.get_mut(clip)?;
    placed.position_horizontal = horizontal + attachment.dx;
    *world.water.wax.get_mut(water)? = placed.position_horizontal;
    let (_, vertical) = parent_position(state, door)?;
    placed.position_vertical = vertical + attachment.dy;
    *world.water.way.get_mut(water)? = placed.position_vertical;
    events.push(Event::Bullet(BulletEvent::AttachmentClipPlaced(
        at,
        placed.position_horizontal,
        placed.position_vertical,
    )));
    events.push(Event::Bullet(BulletEvent::ProtectedArrayCopy(
        ProtectedArray::Wax,
        id,
    )));
    events.push(Event::Bullet(BulletEvent::ProtectedArrayCopy(
        ProtectedArray::Way,
        id,
    )));
    Some(())
}
