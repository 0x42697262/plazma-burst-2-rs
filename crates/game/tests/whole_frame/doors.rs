//! The doors and regions of the whole frame. A door is one object of the
//! original that this crate keeps twice: its trace numbers in
//! [`State::doors`] and its clip's properties in [`Level::doors`]
//! (frame2.js:11122–11183). One recorded door loads into both copies, and
//! after the frame the two must agree on what they share. A region loads
//! into [`World::regions`] and its loader record into [`Level::regions`]
//! (frame2.js:11184–11264).

use crate::whole_frame::Game;
use crate::whole_frame::objects::{dump_elements, load_elements};
use crate::whole_frame::values::{ReplayResult, Slot, is_undefined};
use pb2_game::map_load::level::{DoorClip, RegionRecord};
use pb2_game::region::Region;
use pb2_game::spatial::Door;
use serde_json::Value;

/// One door: its trace numbers and its clip.
#[derive(Debug, Default)]
struct DoorPair {
    trace: Door,
    clip: DoorClip,
}

/// The modeled properties of a door, by recorded name. A property both
/// copies hold reads and writes the trace copy; [`share`] copies it to
/// the clip after loading and [`check_shared`] compares the two after the
/// frame. The obfuscated names are the starting values `LoadMap` keeps
/// for a reset (frame2.js:11136–11165).
fn door_slot<'target>(door: &'target mut DoorPair, key: &str) -> Option<Slot<'target>> {
    let DoorPair { trace, clip } = door;
    Some(match key {
        "w" => Slot::Number(&mut trace.width),
        "h" => Slot::Number(&mut trace.height),
        "moving" => Slot::Flag(&mut trace.moving),
        "position_horizontal" => Slot::Number(&mut trace.position_horizontal),
        "position_vertical" => Slot::Number(&mut trace.position_vertical),
        "tox" => Slot::Number(&mut trace.tox),
        "toy" => Slot::Number(&mut trace.toy),
        "visible" => Slot::Flag(&mut clip.visible),
        "mouse_enabled" => Slot::Flag(&mut clip.mouse_enabled),
        "vis" => Slot::Flag(&mut clip.vis),
        "scale_x" => Slot::Number(&mut clip.scale_x),
        "scale_y" => Slot::Number(&mut clip.scale_y),
        "tarx" => Slot::Number(&mut clip.tarx),
        "tary" => Slot::Number(&mut clip.tary),
        "use_target" => Slot::Number(&mut clip.use_target),
        "use_on" => Slot::Number(&mut clip.use_on),
        "maxspeed" => Slot::Number(&mut clip.maxspeed),
        "onshot" => Slot::Number(&mut clip.onshot),
        "playsounds" => Slot::Flag(&mut clip.playsounds),
        "$MМАНcН" => Slot::Number(&mut clip.start_horizontal),
        "$pIАlМ" => Slot::Number(&mut clip.start_vertical),
        "$1НOМAM" => Slot::Flag(&mut clip.start_moving),
        "$IlHlH" => Slot::Number(&mut clip.start_tarx),
        "$еТрcО" => Slot::Number(&mut clip.start_tary),
        "$0еТНl1" => Slot::Number(&mut clip.start_maxspeed),
        _ => return None,
    })
}

/// Copy what both copies of a door hold from the trace to the clip.
fn share(door: &mut DoorPair) {
    let DoorPair { trace, clip } = door;
    clip.width = trace.width;
    clip.height = trace.height;
    clip.moving = trace.moving;
    clip.position_horizontal = trace.position_horizontal;
    clip.position_vertical = trace.position_vertical;
    clip.tox = trace.tox;
    clip.toy = trace.toy;
}

/// The two copies of a door after the frame, which must agree on what
/// both hold: a write to one copy only is an error of the translation.
fn check_shared(index: usize, trace: &Door, clip: &DoorClip) -> ReplayResult<()> {
    let numbers = [
        ("w", trace.width, clip.width),
        ("h", trace.height, clip.height),
        ("x", trace.position_horizontal, clip.position_horizontal),
        ("y", trace.position_vertical, clip.position_vertical),
        ("tox", trace.tox, clip.tox),
        ("toy", trace.toy, clip.toy),
    ];
    for (name, traced, clipped) in numbers {
        if traced.to_bits() != clipped.to_bits() {
            return Err(format!(
                "door {index}: {name} is {traced} in the trace, {clipped} in the clip"
            )
            .into());
        }
    }
    if trace.moving != clip.moving {
        return Err(format!("door {index}: moving differs between its copies").into());
    }
    Ok(())
}

/// The recorded doors into both copies.
pub(crate) fn load_doors(game: &mut Game, value: &Value) -> ReplayResult<()> {
    let mut doors = load_elements(value, door_slot)?;
    doors.iter_mut().for_each(share);
    let (traces, clips) = doors
        .into_iter()
        .map(|door| (door.trace, door.clip))
        .unzip();
    game.state.doors = traces;
    game.level.doors = clips;
    Ok(())
}

/// The doors after the frame, read back from both copies.
pub(crate) fn dump_doors(game: &mut Game, before: &Value, after: &Value) -> ReplayResult<Value> {
    if game.state.doors.len() != game.level.doors.len() {
        return Err("the two copies of the doors differ in length".into());
    }
    let mut doors = Vec::new();
    for (index, (trace, clip)) in game.state.doors.iter().zip(&game.level.doors).enumerate() {
        check_shared(index, trace, clip)?;
        doors.push(DoorPair {
            trace: trace.clone(),
            clip: clip.clone(),
        });
    }
    dump_elements(&mut doors, before, after, door_slot)
}

/// The modeled properties of a region.
fn region_slot<'target>(region: &'target mut Region, key: &str) -> Option<Slot<'target>> {
    Some(match key {
        "position_horizontal" => Slot::Number(&mut region.position_horizontal),
        "position_vertical" => Slot::Number(&mut region.position_vertical),
        "w" => Slot::Number(&mut region.width),
        "h" => Slot::Number(&mut region.height),
        "use_on" => Slot::Number(&mut region.use_on),
        "use_target" => Slot::Target(&mut region.use_target),
        "play_sound" => Slot::Flag(&mut region.play_sound),
        "uses_timer" => Slot::Flag(&mut region.uses_timer),
        _ => return None,
    })
}

/// The recorded regions. A region's switch clip `mc` (frame2.js:11210–11230)
/// is not loaded yet: a region that has one is an error.
pub(crate) fn load_regions(game: &mut Game, value: &Value) -> ReplayResult<()> {
    let recorded = value.as_array().ok_or("regions")?;
    for region in recorded {
        let has_switch = region
            .get("mc")
            .is_some_and(|clip| !clip.is_null() && !is_undefined(clip));
        if has_switch {
            return Err("a region's switch clip is not loaded yet".into());
        }
    }
    let regions = load_elements(value, region_slot)?;
    game.level.regions = regions
        .iter()
        .map(|region| RegionRecord {
            use_target: region.use_target.clone(),
            switch: None,
        })
        .collect();
    game.world.regions = regions;
    Ok(())
}

/// The regions after the frame.
pub(crate) fn dump_regions(game: &mut Game, before: &Value, after: &Value) -> ReplayResult<Value> {
    dump_elements(&mut game.world.regions, before, after, region_slot)
}
