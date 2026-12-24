//! The doors and regions of the whole frame. A door is one object of the
//! original that this crate keeps twice: its trace numbers in
//! [`State::doors`] and its clip's properties in [`Level::doors`]
//! (frame2.js:11122–11183). One recorded door loads into both copies, and
//! after the frame the two must agree on what they share. A region loads
//! into [`World::regions`] and its loader record into [`Level::regions`]
//! (frame2.js:11184–11264).

use crate::whole_frame::Game;
use crate::whole_frame::objects::{dump_elements, load_elements};
use crate::whole_frame::values::{ReplayResult, Slot, field, hex, is_undefined, number};
use pb2_game::contact::{Event, Events};
use pb2_game::map_load::level::{DoorClip, RegionRecord, SwitchClip};
use pb2_game::region::Region;
use pb2_game::spatial::Door;
use pb2_game::trigger::events::TriggerEvent;
use serde_json::{Map, Value, json};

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

/// `$plс1Ac`: the state the switch clip's redraw received.
const SWITCH_STATE: &str = "$plс1Ac";

/// A region's recorded switch clip `mc` (frame2.js:11210–11230), whose
/// library symbol follows the region's `use_on` at the load: 1, 9 or 10.
fn load_switch(region: &Value) -> ReplayResult<Option<SwitchClip>> {
    let Some(clip) = region
        .get("mc")
        .filter(|clip| !clip.is_null() && !is_undefined(clip))
    else {
        return Ok(None);
    };
    Ok(Some(SwitchClip {
        use_on: number(field(region, "use_on")?)?,
        position_horizontal: number(field(clip, "position_horizontal")?)?,
        position_vertical: number(field(clip, "position_vertical")?)?,
        float_frame: number(field(clip, "float_frame")?)?,
        switch_state: number(field(clip, SWITCH_STATE)?)?,
        frame: number(field(clip, "current_frame")?)?,
    }))
}

/// The recorded regions, with their switch clips.
pub(crate) fn load_regions(game: &mut Game, value: &Value) -> ReplayResult<()> {
    let recorded = value.as_array().ok_or("regions")?;
    let switches = recorded
        .iter()
        .map(load_switch)
        .collect::<ReplayResult<Vec<_>>>()?;
    let mut regions = load_elements(value, region_slot)?;
    for (region, switch) in regions.iter_mut().zip(&switches) {
        region.has_button = switch.is_some();
    }
    game.level.regions = regions
        .iter()
        .zip(switches)
        .map(|(region, switch)| RegionRecord {
            use_target: region.use_target.clone(),
            switch,
        })
        .collect();
    game.world.regions = regions;
    Ok(())
}

/// The regions after the frame, each switch clip's modeled fields read
/// back from [`Level::regions`], then the frame's button animation
/// ([`Event::AnimateRegionButton`]) applied to the recorded clips.
pub(crate) fn dump_regions(
    game: &mut Game,
    before: &Value,
    after: &Value,
    events: &Events,
) -> ReplayResult<Value> {
    let mut dumped = dump_elements(&mut game.world.regions, before, after, region_slot)?;
    let regions = dumped.as_array_mut().ok_or("regions")?;
    for (region, record) in regions.iter_mut().zip(&game.level.regions) {
        let Some(switch) = &record.switch else {
            continue;
        };
        let Some(clip) = region.get_mut("mc").and_then(Value::as_object_mut) else {
            continue;
        };
        clip.insert(
            "position_horizontal".to_owned(),
            hex(switch.position_horizontal),
        );
        clip.insert(
            "position_vertical".to_owned(),
            hex(switch.position_vertical),
        );
        clip.insert("float_frame".to_owned(), hex(switch.float_frame));
        clip.insert(SWITCH_STATE.to_owned(), hex(switch.switch_state));
        clip.insert("current_frame".to_owned(), hex(switch.frame));
    }
    for event in &events.0 {
        let (index, step) = match event {
            Event::AnimateRegionButton(index, speed) => (index, ButtonStep::Animate(*speed)),
            Event::RegionButton(index, switch_state)
            | Event::Trigger(TriggerEvent::RegionButton(index, switch_state)) => {
                (index, ButtonStep::Restart(*switch_state))
            }
            _ => continue,
        };
        let at = pb2_game::atom::slot(*index).ok_or("a button index")?;
        let clip = regions
            .get_mut(at)
            .and_then(|region| region.get_mut("mc"))
            .and_then(Value::as_object_mut)
            .ok_or("a button event without a clip")?;
        match step {
            ButtonStep::Animate(speed) => animate_button(clip, speed)?,
            ButtonStep::Restart(switch_state) => restart_button(clip, switch_state)?,
        }
    }
    Ok(dumped)
}

/// What a button event does to the recorded clip.
enum ButtonStep {
    /// One step of the animation, [`Event::AnimateRegionButton`].
    Animate(f64),
    /// The redraw in a new state, [`Event::RegionButton`] or
    /// [`TriggerEvent::RegionButton`].
    Restart(f64),
}

/// Frame a button shows in its first state.
const FIRST_STATE_FRAME: f64 = 1.0;

/// Frame a button shows in any other state.
const OTHER_STATE_FRAME: f64 = 31.0;

/// `$OcОAp(region, state)`: the clip's fraction starts over, it keeps the
/// state, and goes to frame 1 in state 1, else to frame 31.
///
/// Original: `$OcОAp`, game/scripts/frame2.js:37847–37858
#[expect(clippy::float_cmp, reason = "The original compares with `===`")]
fn restart_button(clip: &mut Map<String, Value>, switch_state: f64) -> ReplayResult<()> {
    clip.insert("float_frame".to_owned(), hex(0.0));
    clip.insert(SWITCH_STATE.to_owned(), hex(switch_state));
    let frame = if switch_state == 1.0 {
        FIRST_STATE_FRAME
    } else {
        OTHER_STATE_FRAME
    };
    let current = number(clip.get("current_frame").ok_or("current_frame")?)?;
    if current != frame {
        clip.insert("current_frame".to_owned(), hex(frame));
        forget_occlusion_radius(clip);
    }
    Ok(())
}

/// Frames a pressed button's clip loops through.
const PRESSED_FRAMES: f64 = 30.0;

/// Frames a released button's clip plays before it stops.
const RELEASED_FRAMES: f64 = 40.0;

/// One step of a button clip's animation, as the display applies
/// [`Event::AnimateRegionButton`]: the fraction advances by the speed;
/// past one, the clip goes to its next frame, which wraps after 30 for a
/// pressed button and stops after 40 for a released one, where the clip's
/// last occlusion test showed it.
///
/// Original: `$оll0рА`, game/scripts/frame2.js:28281–28302
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn animate_button(clip: &mut Map<String, Value>, speed: f64) -> ReplayResult<()> {
    let mut fraction = number(clip.get("float_frame").ok_or("float_frame")?)?;
    fraction += speed;
    clip.insert("float_frame".to_owned(), hex(fraction));
    if fraction <= 1.0 {
        return Ok(());
    }
    clip.insert("float_frame".to_owned(), hex(fraction - 1.0));
    let current = number(clip.get("current_frame").ok_or("current_frame")?)?;
    let mut next = current + 1.0;
    let state = number(clip.get(SWITCH_STATE).ok_or(SWITCH_STATE)?)?;
    if state == 1.0 {
        if next > PRESSED_FRAMES {
            next = 1.0;
        }
    } else if next > RELEASED_FRAMES {
        return Ok(());
    }
    let is_shown = clip
        .get("last_occlusion_result")
        .is_some_and(|shown| shown == &Value::Bool(true));
    if is_shown && current != next {
        clip.insert("current_frame".to_owned(), hex(next));
        forget_occlusion_radius(clip);
    }
    Ok(())
}

/// The cached occlusion radius of a clip whose frame changed, which
/// `SpriteSheets.$сOАMe` (spritesheets.js:435–455, from the frame change
/// logic at 431) sets back to `undefined` where it is set; the clip's
/// parents and children are not in the samples.
pub(crate) fn forget_occlusion_radius(clip: &mut Map<String, Value>) {
    let Some(cache) = clip.get_mut("userData").and_then(Value::as_object_mut) else {
        return;
    };
    for key in ["radius", "$сpOp1р"] {
        if cache.get(key).is_some_and(|found| !is_undefined(found)) {
            cache.insert(key.to_owned(), json!(["undefined"]));
        }
    }
}
