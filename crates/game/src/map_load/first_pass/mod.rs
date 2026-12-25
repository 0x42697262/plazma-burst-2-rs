//! The first pass over the map's elements: boxes, custom images,
//! backgrounds, pushers, water, doors, regions, triggers, timers, barrels
//! and vehicles. Custom images are in [`custom_image`]; vehicles in
//! [`crate::map_load::vehicle::element`].
pub mod custom_image;
pub mod skin_properties;
#[cfg(test)]
mod tests;

use crate::atom::{World, slot};
use crate::contact::{State, js_max, js_min};
use crate::map_load::attributes::Attributes;
use crate::map_load::barrel::{create_barrel, make_barrel_clip};
use crate::map_load::events::MapEvent;
use crate::map_load::first_pass::custom_image::{add_image, background_custom_image};
use crate::map_load::level::{
    ActionTarget, Attachment, AttachmentChild, AttachmentResolved, Background, ClipRef, DoorClip,
    Level, MapText, RegionRecord, StartBarrel, SwitchClip, TimerRecord, TriggerRecord,
};
use crate::map_load::prologue::check_deadline;
use crate::map_load::vehicle::element::add_vehicle;
use crate::map_load::{LoadError, LoadInput};
use crate::map_xml::XmlElement;
use crate::projectile::put;
use crate::region::{Region, Timer, Trigger, UseTarget};
use crate::script_text::utf16_length;
use crate::script_value::ScriptValue;
use crate::spatial::Door;
use alloc::format;
use alloc::vec::Vec;

/// The line that calls an element's `name` method.
///
/// Original: `$ееААT`, game/scripts/frame2.js:10722–10722
pub const ELEMENT_NAME_LINE: u32 = 10722;

/// The line that calls an element's `attributes` method.
///
/// Original: `$ееААT`, game/scripts/frame2.js:10727–10727
const ATTRIBUTES_LINE: u32 = 10727;

/// Highest action number of a trigger, `$lcMА0Т`.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:11284–11284
const TRIGGER_ACTIONS: u32 = 100;

/// Materials of a background with a library tile, `"0"` to `"16"`
/// (frame2.js:10891–10940).
const LIBRARY_MATERIALS: [&str; 17] = [
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
];

/// Name the background check compares the player's name with.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:11058–11058
const AUTHOR_NAME: &str = ".:Eric Gurt:.";

/// The loop over the elements: the deadline, the element's name and
/// attributes, then one block per element kind, each of which cites its
/// own lines.
///
/// # Errors
/// What the blocks return: [`LoadError::Thrown`] where the original
/// throws, [`LoadError::Untranslated`] where a barrel or vehicle with an
/// unknown model reuses an earlier clip, [`LoadError::Unrepresentable`]
/// where a value cannot be stored.
///
/// Original: `$ееААT`, game/scripts/frame2.js:10718–10736
#[expect(
    clippy::too_many_arguments,
    reason = "The loop reads the loader's own inputs"
)]
pub(crate) fn first_pass(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    elements: &[XmlElement],
    deadline: f64,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    for element in elements {
        check_deadline(state, deadline, date_now, events)?;
        let name = element
            .name()
            .map_err(|_| LoadError::Thrown(ELEMENT_NAME_LINE))?;
        let mut attributes = Attributes::of(element, ATTRIBUTES_LINE)?;
        if name == "box" {
            add_box(state, level, &attributes, events)?;
        }
        if name == "image" {
            add_image(level, &attributes, events)?;
        }
        if name == "bg" {
            add_background(state, level, input, &mut attributes, events)?;
        }
        if name == "pushf" {
            add_pusher(state, world, level, &attributes)?;
        }
        if name == "water" {
            add_water(state, world, level, &attributes)?;
        }
        if name == "door" {
            add_door(state, level, &attributes, events)?;
        }
        if name == "region" {
            add_region(state, world, level, input, &attributes, events)?;
        }
        if name == "trigger" {
            add_trigger(world, level, &attributes)?;
        }
        if name == "timer" {
            add_timer(state, world, level, &attributes)?;
        }
        if name == "barrel" {
            add_barrel(state, world, level, &attributes, events)?;
        }
        if name == "vehicle" {
            add_vehicle(state, world, level, &attributes, events)?;
        }
    }
    Ok(())
}

/// `list[index]=value`, growing the list with holes as an array does.
fn store(list: &mut Vec<f64>, index: f64, value: f64, line: u32) -> Result<(), LoadError> {
    let at = slot(index).ok_or(LoadError::Unrepresentable(line))?;
    put(list, at, f64::NAN, value).ok_or(LoadError::Unrepresentable(line))
}

/// `push_synonym(uid, id)`: a `#` name is kept with its index.
///
/// Original: `$рlТеlO`, game/scripts/frame2.js:10413–10420
pub(crate) fn push_synonym(level: &mut Level, uid: &MapText, id: f64) -> Result<(), LoadError> {
    if *uid != MapText::Undefined && uid.starts_with('#', 10415)? {
        if let MapText::Text(text) = uid {
            level.synonym_uid.push(text.clone());
        }
        level.synonym_id.push(id);
    }
    Ok(())
}

/// A box: its edges and material, and the bounds of all boxes; a box
/// with a value that is not a number is reported and not counted.
///
/// Original: `$ееААT`, game/scripts/frame2.js:10737–10779
fn add_box(
    state: &mut State,
    level: &mut Level,
    attributes: &Attributes,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let index = state.boxestotal;
    let horizontal = attributes.float("x");
    let vertical = attributes.float("y");
    let width = attributes.float("w");
    let height = attributes.float("h");
    let material = if attributes.is("m", "true") || attributes.is("m", "false") {
        0.0
    } else {
        attributes.int("m")
    };
    let spatial = &mut state.spatial;
    store(&mut spatial.boxx, index, horizontal, 10739)?;
    store(&mut spatial.boxy, index, vertical, 10740)?;
    store(&mut spatial.boxw, index, width, 10741)?;
    store(&mut spatial.boxh, index, height, 10742)?;
    store(&mut level.boxmat, index, material, 10743)?;
    let is_valid = !horizontal.is_nan()
        && !vertical.is_nan()
        && !width.is_nan()
        && !height.is_nan()
        && !material.is_nan();
    if is_valid {
        if index == 0.0 {
            spatial.near_box_bsp_left = horizontal;
            spatial.near_box_bsp_top = vertical;
            level.near_box_bsp_right = horizontal + width;
            level.near_box_bsp_bottom = vertical + height;
        } else {
            spatial.near_box_bsp_left = js_min(spatial.near_box_bsp_left, horizontal);
            spatial.near_box_bsp_top = js_min(spatial.near_box_bsp_top, vertical);
            level.near_box_bsp_right = js_max(level.near_box_bsp_right, horizontal + width);
            level.near_box_bsp_bottom = js_max(level.near_box_bsp_bottom, vertical + height);
        }
        state.boxestotal += 1.0;
    } else {
        events.push(MapEvent::WallError {
            index,
            values: [horizontal, vertical, width, height],
        });
    }
    Ok(())
}

/// A background: its sprite, its tile and its drawing, then its place in
/// `bgx`, `bgy`, `bgw`, `bgh` and `bg_cast`. A background with a value
/// that is not a number is skipped. A material naming a custom image
/// draws the missing image's bitmap until the image loads
/// ([`background_custom_image`]); `BitmapData` holds it, so the tint of
/// 10997–11017 is skipped. The material text is never a method, because
/// only the keys `name` and `attributes` of an element hold one; that
/// branch stops at 10943.
///
/// # Errors
/// [`LoadError::Thrown`] where a custom image is not found;
/// [`LoadError::Untranslated`] for a method as material.
///
/// Original: `$ееААT`, game/scripts/frame2.js:10787–10946
/// Original: `$ееААT`, game/scripts/frame2.js:10947–10987
/// Original: `$ееААT`, game/scripts/frame2.js:10988–11073
fn add_background(
    state: &mut State,
    level: &mut Level,
    input: &LoadInput,
    attributes: &mut Attributes,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let horizontal = attributes.float("x");
    let vertical = attributes.float("y");
    let width = attributes.float("w");
    let height = attributes.float("h");
    if horizontal.is_nan() || vertical.is_nan() || width.is_nan() || height.is_nan() {
        return Ok(());
    }
    let foreground = attributes.is("f", "1") || attributes.is("f", "true");
    let mut offset_horizontal = 0.0;
    let mut offset_vertical = 0.0;
    let mut is_far = false;
    if attributes.has("u") {
        offset_horizontal = attributes.float("u");
    }
    if attributes.has("v") {
        offset_vertical = attributes.float("v");
    }
    if offset_horizontal.abs() >= 10000.0 || offset_vertical.abs() >= 10000.0 {
        offset_horizontal = 0.0;
        offset_vertical = 0.0;
        is_far = true;
    }
    let mut sprite: Option<ClipRef> = None;
    let mut has_own_sprite = false;
    if attributes.names_parent("a") {
        has_own_sprite = true;
        let made = ClipRef::BackgroundSprite(level.background_sprites.len());
        level.background_sprites.push(true);
        sprite = Some(made);
        events.push(MapEvent::ClipMade(made));
        level.attachments.push(Attachment {
            parent: attributes.get("a"),
            resolved: AttachmentResolved::default(),
            child: AttachmentChild::Clip(made),
            kind: 1.0,
            id: None,
            foreground: Some(foreground),
        });
    }
    if is_far && !has_own_sprite {
        let made = ClipRef::BackgroundSprite(level.background_sprites.len());
        level.background_sprites.push(true);
        sprite = Some(made);
        events.push(MapEvent::ClipMade(made));
    }
    let material = attributes.get("m");
    let is_library = LIBRARY_MATERIALS.iter().any(|known| material.is(known));
    let mut is_drawn = is_library;
    if !is_library {
        let text = match &material {
            MapText::Text(text) => text.clone(),
            MapText::Undefined => alloc::string::String::from("undefined"),
            MapText::Method => return Err(LoadError::Untranslated(10943)),
        };
        attributes.set("m", MapText::Text(text.clone()));
        is_drawn = false;
        if utf16_length(&text) > 1 && attributes.get("m").starts_with('c', 10946)? {
            background_custom_image(
                level,
                &text,
                &attributes.get("c"),
                level.backgrounds_total,
                events,
            )?;
            is_drawn = true;
        }
    }
    if is_drawn {
        events.push(MapEvent::Background {
            index: level.backgrounds_total,
            foreground,
            sprite,
            offset: (offset_horizontal, offset_vertical),
        });
    }
    if input.background_check {
        let draw = state.random().ok_or(LoadError::Unrepresentable(11058))?;
        let counts = draw > 0.2 && input.nickname != AUTHOR_NAME;
        if counts {
            state.doorstotal += 1.0;
        }
    }
    let index = slot(level.backgrounds_total).ok_or(LoadError::Unrepresentable(11064))?;
    let background = Background {
        horizontal,
        vertical,
        width,
        height,
        cast: !attributes.is("s", "false"),
    };
    put(
        &mut level.backgrounds,
        index,
        Background {
            horizontal: f64::NAN,
            vertical: f64::NAN,
            width: f64::NAN,
            height: f64::NAN,
            cast: false,
        },
        background,
    )
    .ok_or(LoadError::Unrepresentable(11064))?;
    level.backgrounds_total += 1.0;
    Ok(())
}

/// A pusher: its rectangle as left, top, right and bottom, its push,
/// stability loss and damage, its name and its attachment.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11074–11095
fn add_pusher(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    attributes: &Attributes,
) -> Result<(), LoadError> {
    let index = state.pushstotal;
    let pushers = &mut world.pushers;
    let left = attributes.float("x");
    let top = attributes.float("y");
    store(&mut pushers.pushx, index, left, 11076)?;
    store(&mut pushers.pushy, index, top, 11077)?;
    store(
        &mut pushers.pushw,
        index,
        attributes.float("w") + left,
        11078,
    )?;
    store(
        &mut pushers.pushh,
        index,
        attributes.float("h") + top,
        11079,
    )?;
    store(&mut pushers.pushtox, index, attributes.float("tox"), 11081)?;
    store(&mut pushers.pushtoy, index, attributes.float("toy"), 11082)?;
    store(
        &mut pushers.pushstab,
        index,
        attributes.float("stab"),
        11084,
    )?;
    store(
        &mut pushers.pushdamage,
        index,
        attributes.float("damage"),
        11085,
    )?;
    push_synonym(level, &attributes.get("uid"), index)?;
    if attributes.names_parent("attach") {
        level.attachments.push(Attachment {
            parent: attributes.get("attach"),
            resolved: AttachmentResolved::default(),
            child: AttachmentChild::Pusher(index),
            kind: 3.0,
            id: None,
            foreground: None,
        });
    }
    state.pushstotal += 1.0;
    Ok(())
}

/// A water area: its clip, attachment, rectangle, damage and friction;
/// with reduced health the damage is scaled from 800 to 130.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11096–11121
fn add_water(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    attributes: &Attributes,
) -> Result<(), LoadError> {
    let index = state.watertotal;
    let clip = slot(index).ok_or(LoadError::Unrepresentable(11098))?;
    if clip > level.water_clips.len() {
        return Err(LoadError::Unrepresentable(11098));
    }
    put(
        &mut level.water_clips,
        clip,
        crate::map_load::level::WaterClipState::default(),
        crate::map_load::level::WaterClipState::default(),
    )
    .ok_or(LoadError::Unrepresentable(11098))?;
    if attributes.names_parent("attach") {
        level.attachments.push(Attachment {
            parent: attributes.get("attach"),
            resolved: AttachmentResolved::default(),
            child: AttachmentChild::Clip(ClipRef::WaterClip(clip)),
            kind: 5.0,
            id: Some(index),
            foreground: None,
        });
    }
    let water = &mut world.water;
    store(&mut water.wax, index, attributes.float("x"), 11107)?;
    store(&mut water.way, index, attributes.float("y"), 11108)?;
    store(&mut water.waw, index, attributes.float("w"), 11109)?;
    store(&mut water.wah, index, attributes.float("h"), 11110)?;
    store(
        &mut water.wadamage,
        index,
        attributes.float("damage"),
        11111,
    )?;
    let has_friction = !attributes.is("friction", "0") && !attributes.is("friction", "false");
    put(
        &mut water.wa_friction,
        clip,
        ScriptValue::Undefined,
        ScriptValue::Boolean(has_friction),
    )
    .ok_or(LoadError::Unrepresentable(11113))?;
    if !state.force_custom_map && !state.mp_mode && state.low_hps {
        let damage = water
            .wadamage
            .get(clip)
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        store(&mut water.wadamage, index, damage / 800.0 * 130.0, 11117)?;
    }
    state.watertotal += 1.0;
    Ok(())
}

/// A door: its clip, position, size, movement, target, speed, name,
/// sounds and attachment.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11122–11183
fn add_door(
    state: &mut State,
    level: &mut Level,
    attributes: &Attributes,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let index = state.doorstotal;
    let at = slot(index).ok_or(LoadError::Unrepresentable(11143))?;
    let made = ClipRef::Door(at);
    state.mc = made;
    events.push(MapEvent::ClipMade(made));
    let horizontal = attributes.float("x");
    let vertical = attributes.float("y");
    let moving = attributes.is("moving", "true");
    let target_horizontal = attributes.float("tarx");
    let target_vertical = attributes.float("tary");
    let maxspeed = attributes.float("maxspeed");
    let is_muted =
        attributes.has("mute") && (attributes.is("mute", "true") || attributes.is("mute", "1"));
    let clip = DoorClip {
        visible: false,
        mouse_enabled: false,
        vis: attributes.is("vis", "true"),
        position_horizontal: horizontal,
        position_vertical: vertical,
        start_horizontal: horizontal,
        start_vertical: vertical,
        scale_x: attributes.float("w") / 100.0,
        scale_y: attributes.float("h") / 100.0,
        width: attributes.float("w"),
        height: attributes.float("h"),
        tox: 0.0,
        toy: 0.0,
        moving,
        start_moving: moving,
        tarx: target_horizontal,
        tary: target_vertical,
        start_tarx: target_horizontal,
        start_tary: target_vertical,
        use_target: -1.0,
        use_on: 0.0,
        maxspeed,
        start_maxspeed: maxspeed,
        onshot: -1.0,
        playsounds: !is_muted,
    };
    put(&mut level.doors, at, DoorClip::default(), clip.clone())
        .ok_or(LoadError::Unrepresentable(11143))?;
    put(
        &mut state.doors,
        at,
        Door::default(),
        Door {
            position_horizontal: horizontal,
            position_vertical: vertical,
            width: clip.width,
            height: clip.height,
            tox: 0.0,
            toy: 0.0,
            moving,
        },
    )
    .ok_or(LoadError::Unrepresentable(11143))?;
    push_synonym(level, &attributes.get("uid"), index)?;
    if attributes.names_parent("attach") {
        level.attachments.push(Attachment {
            parent: attributes.get("attach"),
            resolved: AttachmentResolved::default(),
            child: AttachmentChild::Clip(made),
            kind: 0.0,
            id: None,
            foreground: None,
        });
    }
    state.doorstotal += 1.0;
    Ok(())
}

/// A region: its rectangle, timer switch, target and use rule; rules 1,
/// 9 and 10 get a switch clip; the rules 8, 11, 12 and 15 are mapped to
/// 1, 9, 10 and a silent 1; then its name and attachments.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11184–11264
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn add_region(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    attributes: &Attributes,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let index = state.regionstotal;
    let at = slot(index).ok_or(LoadError::Unrepresentable(11186))?;
    let mut region = Region {
        position_horizontal: attributes.float("x"),
        position_vertical: attributes.float("y"),
        width: attributes.float("w"),
        height: attributes.float("h"),
        uses_timer: attributes.is("uses_timer", "true") || attributes.is("uses_timer", "1"),
        ..Region::default()
    };
    if input.nan_tracking {
        events.push(MapEvent::NanTracking(index));
    }
    let target = attributes.get("use_target");
    let use_target = if target.starts_with('#', 11201)? {
        match &target {
            MapText::Text(text) => UseTarget::Name(text.clone()),
            MapText::Undefined | MapText::Method => UseTarget::Index(f64::NAN),
        }
    } else {
        UseTarget::Index(target.parse_int())
    };
    region.use_target = use_target;
    region.use_on = attributes.int("use_on");
    region.play_sound = true;
    let mut record = RegionRecord {
        use_target: region.use_target.clone(),
        switch: None,
    };
    if region.use_on == 1.0 || region.use_on == 9.0 || region.use_on == 10.0 {
        let made = ClipRef::Switch(at);
        state.mc = made;
        events.push(MapEvent::ClipMade(made));
        record.switch = Some(SwitchClip {
            use_on: region.use_on,
            position_horizontal: region.position_horizontal + region.width / 2.0,
            position_vertical: region.position_vertical + region.height / 2.0,
            float_frame: 0.0,
            switch_state: 1.0,
            frame: 1.0,
        });
        region.has_button = true;
    }
    if region.use_on == 8.0 {
        region.use_on = 1.0;
    }
    if region.use_on == 11.0 {
        region.use_on = 9.0;
    }
    if region.use_on == 12.0 {
        region.use_on = 10.0;
    }
    if region.use_on == 15.0 {
        region.play_sound = false;
        region.use_on = 1.0;
    }
    let has_switch = record.switch.is_some();
    put(&mut world.regions, at, Region::default(), region)
        .ok_or(LoadError::Unrepresentable(11186))?;
    put(&mut level.regions, at, RegionRecord::default(), record)
        .ok_or(LoadError::Unrepresentable(11186))?;
    push_synonym(level, &attributes.get("uid"), index)?;
    if attributes.names_parent("attach") {
        level.attachments.push(Attachment {
            parent: attributes.get("attach"),
            resolved: AttachmentResolved::default(),
            child: AttachmentChild::Clip(ClipRef::Region(at)),
            kind: 4.0,
            id: None,
            foreground: None,
        });
        if has_switch {
            level.attachments.push(Attachment {
                parent: attributes.get("attach"),
                resolved: AttachmentResolved::default(),
                child: AttachmentChild::Clip(ClipRef::Switch(at)),
                kind: 2.0,
                id: None,
                foreground: None,
            });
        }
    }
    state.regionstotal += 1.0;
    Ok(())
}

/// The trigger action setter: append one action to a trigger.
///
/// Original: `$HpAlоН`, game/scripts/frame2.js:14734–14740
fn add_trigger_action(
    record: &mut TriggerRecord,
    target_a: MapText,
    target_b: MapText,
    kind: &MapText,
) {
    record.actions_target_a.push(ActionTarget::Text(target_a));
    record.actions_target_b.push(ActionTarget::Text(target_b));
    record.actions_type.push(kind.parse_int());
    record.actions_total += 1.0;
}

/// A trigger: its switches, calls, up to 100 actions and its name.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11265–11295
fn add_trigger(
    world: &mut World,
    level: &mut Level,
    attributes: &Attributes,
) -> Result<(), LoadError> {
    let index = level.triggerstotal;
    let at = slot(index).ok_or(LoadError::Unrepresentable(11267))?;
    let enabledd = attributes.is("enabled", "true");
    let maxcalls = attributes.int("maxcalls");
    let mut record = TriggerRecord {
        execute: attributes.is("execute", "true"),
        s_enabledd: enabledd,
        start_maxcalls: maxcalls,
        uid: attributes.get("uid"),
        ..TriggerRecord::default()
    };
    for action in 1..=TRIGGER_ACTIONS {
        let kind = attributes.get(&format!("actions_{action}_type"));
        if kind != MapText::Undefined && !kind.is("-1") {
            add_trigger_action(
                &mut record,
                attributes.get(&format!("actions_{action}_targetA")),
                attributes.get(&format!("actions_{action}_targetB")),
                &kind,
            );
        }
    }
    put(&mut level.triggers, at, TriggerRecord::default(), record)
        .ok_or(LoadError::Unrepresentable(11267))?;
    put(
        &mut world.triggers,
        at,
        None,
        Some(Trigger { enabledd, maxcalls }),
    )
    .ok_or(LoadError::Unrepresentable(11267))?;
    push_synonym(level, &attributes.get("uid"), index)?;
    level.triggerstotal += 1.0;
    Ok(())
}

/// A timer: its switch, calls, target and delay, and its name.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11296–11322
fn add_timer(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    attributes: &Attributes,
) -> Result<(), LoadError> {
    let index = state.timerstotal;
    let at = slot(index).ok_or(LoadError::Unrepresentable(11298))?;
    let enabledd = attributes.is("enabled", "true");
    let maxcalls = attributes.int("maxcalls");
    let target = attributes.get("target");
    let actions_target = if target.starts_with('#', 11310)? {
        match &target {
            MapText::Text(text) => UseTarget::Name(text.clone()),
            MapText::Undefined | MapText::Method => UseTarget::Index(f64::NAN),
        }
    } else {
        UseTarget::Index(target.parse_int())
    };
    let delay = attributes.int("delay");
    let record = TimerRecord {
        s_enabledd: enabledd,
        start_maxcalls: maxcalls,
        start_delay: delay,
    };
    let timer = Timer {
        enabledd,
        maxcalls,
        ticknew: 0.0,
        ddelay: delay,
        actions_target,
    };
    put(&mut level.timers, at, None, Some(record)).ok_or(LoadError::Unrepresentable(11298))?;
    put(&mut world.timers, at, None, Some(timer)).ok_or(LoadError::Unrepresentable(11298))?;
    push_synonym(level, &attributes.get("uid"), index)?;
    state.timerstotal += 1.0;
    Ok(())
}

/// A barrel: in single player its clip, position, speed and name, then
/// `create_barrel`; in multiplayer it is kept for the server's start.
///
/// # Errors
/// [`LoadError::Thrown`] where the model is none of the three barrels
/// and `mc` is still `undefined` or `null` (`no_mouse`, frame2.js:3787);
/// [`LoadError::Unrepresentable`] where a slot, an atom or a constraint
/// cannot be made.
///
/// # Incomplete
/// A model that is none of the three barrels keeps the previous `mc`, a
/// door, switch, barrel or vehicle clip, which then gets the barrel's
/// properties and becomes `barrels[barrelstotal]` too (11339–11349): one
/// object in two arrays, which the per-kind vectors of [`World`] and
/// [`Level`] cannot hold. That case stops with
/// [`LoadError::Untranslated`] at 11339.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11325–11355
fn add_barrel(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    attributes: &Attributes,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    if state.mp_mode {
        level.mp_startbarrels.push(StartBarrel {
            position_horizontal: attributes.float("x"),
            position_vertical: attributes.float("y"),
            tox: attributes.float("tox"),
            toy: attributes.float("toy"),
            mdl: attributes.get("model"),
        });
        return Ok(());
    }
    let model = match attributes.get("model") {
        MapText::Text(text) if text == "bar_orange" || text == "bar_blue" || text == "bar_red" => {
            text
        }
        MapText::Text(_) | MapText::Undefined | MapText::Method => {
            if state.mc == ClipRef::Undefined || state.mc == ClipRef::Null {
                return Err(LoadError::Thrown(3787));
            }
            return Err(LoadError::Untranslated(11339));
        }
    };
    let index = state.barrelstotal;
    let glass = make_barrel_clip(state, index, events)?;
    let at = slot(index).ok_or(LoadError::Unrepresentable(15129))?;
    state.mc = ClipRef::Barrel(at);
    let horizontal = attributes.float("x");
    let vertical = attributes.float("y");
    let tox = attributes.float("tox");
    let toy = attributes.float("toy");
    push_synonym(level, &attributes.get("uid"), index)?;
    create_barrel(
        state,
        world,
        level,
        model,
        [horizontal, vertical, tox, toy],
        &glass,
    )
}
