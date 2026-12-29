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
    ActionTarget, Attachment, AttachmentChild, AttachmentResolved, Background, BackgroundFill,
    BackgroundImage, ClipRef, DoorClip, Level, MapText, RegionRecord, StartBarrel, SwitchClip,
    TimerRecord, TriggerRecord,
};
use crate::map_load::prologue::check_deadline;
use crate::map_load::vehicle::element::add_vehicle;
use crate::map_load::{LoadError, LoadInput};
use crate::map_xml::XmlElement;
use crate::projectile::put;
use crate::region::{Region, Timer, Trigger, UseTarget};
use crate::script_text::utf16_length;
use crate::script_value::ScriptValue;
use crate::site::Site;
use crate::spatial::Door;
use alloc::format;
use alloc::vec::Vec;

/// The line that calls an element's `name` method.
pub const ELEMENT_NAME_LINE: Site = Site::ElementName1;

/// The line that calls an element's `attributes` method.
pub(crate) const ATTRIBUTES_LINE: Site = Site::Attributes1;

/// Highest action number of a trigger, `trigger_actions`.
const TRIGGER_ACTIONS: u32 = 100;

/// Materials of a background with a library tile, `"0"` to
/// `"16"`, and the library bitmap each tiles.
const LIBRARY_MATERIALS: [(&str, &str); 17] = [
    ("0", "panel_tile"),
    ("1", "ground_tile"),
    ("2", "panel2_tile"),
    ("3", "white"),
    ("4", "slider_tile"),
    ("5", "panel3_tile"),
    ("6", "red"),
    ("7", "green"),
    ("8", "blue"),
    ("9", "panel4_tile"),
    ("10", "panel5_tile"),
    ("11", "panel6_tile"),
    ("12", "panel7_tile"),
    ("13", "panel8_tile"),
    ("14", "pixel_wall"),
    ("15", "pixel_bg"),
    ("16", "pixel_open_door"),
];

/// The length of a color text a background is tinted by: `#` and six
/// hexadecimal digits.
const TINT_LENGTH: usize = 7;

/// The channel shifts of a color number, red, green and blue.
const TINT_SHIFTS: [i32; 3] = [16, 8, 0];

/// One channel of a color number.
const CHANNEL_MASK: i32 = 0xFF;

/// A channel's largest value and the multiplier it gives at it.
const CHANNEL_SCALE: (f64, f64) = (255.0, 2.0);

/// The multipliers a library background's bitmap is drawn through, from
/// its color `""+b.c`: where the text is not `"undefined"` and has seven
/// code units, `parseInt(text.substr(1),16)` (NaN giving 0) gives each
/// channel `c` the multiplier `c/255*2`. A method's text is never seven
/// units long.
fn tint_of(color: &MapText) -> Option<[f64; 3]> {
    let MapText::Text(text) = color else {
        return None;
    };
    if utf16_length(text) != TINT_LENGTH {
        return None;
    }
    let digits =
        crate::script_text::parse_int_hexadecimal(&crate::script_text::after_first_unit(text));
    let whole = pb2_js_number::to_int32(digits);
    Some(TINT_SHIFTS.map(|shift| {
        let channel = f64::from((whole >> shift) & CHANNEL_MASK);
        channel / CHANNEL_SCALE.0 * CHANNEL_SCALE.1
    }))
}

/// Name the background check compares the player's name with.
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
fn store(list: &mut Vec<f64>, index: f64, value: f64, line: Site) -> Result<(), LoadError> {
    let at = slot(index).ok_or(LoadError::Unrepresentable(line))?;
    put(list, at, f64::NAN, value).ok_or(LoadError::Unrepresentable(line))
}

/// `push_synonym(uid, id)`: a `#` name is kept with its index.
pub(crate) fn push_synonym(level: &mut Level, uid: &MapText, id: f64) -> Result<(), LoadError> {
    if *uid != MapText::Undefined && uid.starts_with('#', Site::PushSynonym)? {
        if let MapText::Text(text) = uid {
            level.synonym_uid.push(text.clone());
        }
        level.synonym_id.push(id);
    }
    Ok(())
}

/// A box: its edges and material, and the bounds of all boxes; a box
/// with a value that is not a number is reported and not counted.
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
    store(&mut spatial.boxx, index, horizontal, Site::AddBox1)?;
    store(&mut spatial.boxy, index, vertical, Site::AddBox2)?;
    store(&mut spatial.boxw, index, width, Site::AddBox3)?;
    store(&mut spatial.boxh, index, height, Site::AddBox4)?;
    store(&mut level.boxmat, index, material, Site::AddBox5)?;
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

/// The backgrounds drawn after the last
/// [`MapEvent::BackgroundShapesMade`], in order.
pub(crate) fn background_fills(events: &[MapEvent]) -> Vec<BackgroundFill> {
    let first = events
        .iter()
        .rposition(|event| matches!(event, MapEvent::BackgroundShapesMade))
        .map_or(0, |found| found + 1);
    events
        .get(first..)
        .unwrap_or_default()
        .iter()
        .filter_map(|event| {
            let MapEvent::Background {
                index,
                foreground,
                sprite,
                offset,
                image,
                tint,
                rectangle,
                is_far,
            } = event
            else {
                return None;
            };
            Some(BackgroundFill {
                index: *index,
                foreground: *foreground,
                sprite: *sprite,
                offset: *offset,
                image: *image,
                tint: *tint,
                rectangle: *rectangle,
                is_far: *is_far,
            })
        })
        .collect()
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
    let library = LIBRARY_MATERIALS
        .iter()
        .find(|(known, _)| material.is(known))
        .map(|(_, image)| *image);
    let is_library = library.is_some();
    let mut is_drawn = is_library;
    if !is_library {
        let text = match &material {
            MapText::Text(text) => text.clone(),
            MapText::Undefined => alloc::string::String::from("undefined"),
            MapText::Method => return Err(LoadError::Untranslated(Site::AddBackground1)),
        };
        attributes.set("m", MapText::Text(text.clone()));
        is_drawn = false;
        if utf16_length(&text) > 1 && attributes.get("m").starts_with('c', Site::AddBackground2)? {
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
        let image = library.map_or(BackgroundImage::Missing, BackgroundImage::Library);
        let tint = match image {
            BackgroundImage::Library(_) => tint_of(&attributes.get("c")),
            BackgroundImage::Missing => None,
        };
        events.push(MapEvent::Background {
            index: level.backgrounds_total,
            foreground,
            sprite,
            offset: (offset_horizontal, offset_vertical),
            image,
            tint,
            rectangle: (horizontal, vertical, width, height),
            is_far,
        });
    }
    if input.background_check {
        let draw = state
            .random()
            .ok_or(LoadError::Unrepresentable(Site::AddBackground3))?;
        let counts = draw > 0.2 && input.nickname != AUTHOR_NAME;
        if counts {
            state.doorstotal += 1.0;
        }
    }
    let index =
        slot(level.backgrounds_total).ok_or(LoadError::Unrepresentable(Site::AddBackground4))?;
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
    .ok_or(LoadError::Unrepresentable(Site::AddBackground4))?;
    level.backgrounds_total += 1.0;
    Ok(())
}

/// A pusher: its rectangle as left, top, right and bottom, its push,
/// stability loss and damage, its name and its attachment.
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
    store(&mut pushers.pushx, index, left, Site::AddPusher1)?;
    store(&mut pushers.pushy, index, top, Site::AddPusher2)?;
    store(
        &mut pushers.pushw,
        index,
        attributes.float("w") + left,
        Site::AddPusher3,
    )?;
    store(
        &mut pushers.pushh,
        index,
        attributes.float("h") + top,
        Site::AddPusher4,
    )?;
    store(
        &mut pushers.pushtox,
        index,
        attributes.float("tox"),
        Site::AddPusher5,
    )?;
    store(
        &mut pushers.pushtoy,
        index,
        attributes.float("toy"),
        Site::AddPusher6,
    )?;
    store(
        &mut pushers.pushstab,
        index,
        attributes.float("stab"),
        Site::AddPusher7,
    )?;
    store(
        &mut pushers.pushdamage,
        index,
        attributes.float("damage"),
        Site::AddPusher8,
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
fn add_water(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    attributes: &Attributes,
) -> Result<(), LoadError> {
    let index = state.watertotal;
    let clip = slot(index).ok_or(LoadError::Unrepresentable(Site::AddWater1))?;
    if clip > level.water_clips.len() {
        return Err(LoadError::Unrepresentable(Site::AddWater1));
    }
    put(
        &mut level.water_clips,
        clip,
        crate::map_load::level::WaterClipState::default(),
        crate::map_load::level::WaterClipState::default(),
    )
    .ok_or(LoadError::Unrepresentable(Site::AddWater1))?;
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
    store(
        &mut water.wax,
        index,
        attributes.float("x"),
        Site::AddWater2,
    )?;
    store(
        &mut water.way,
        index,
        attributes.float("y"),
        Site::AddWater3,
    )?;
    store(
        &mut water.waw,
        index,
        attributes.float("w"),
        Site::AddWater4,
    )?;
    store(
        &mut water.wah,
        index,
        attributes.float("h"),
        Site::AddWater5,
    )?;
    store(
        &mut water.wadamage,
        index,
        attributes.float("damage"),
        Site::AddWater6,
    )?;
    let has_friction = !attributes.is("friction", "0") && !attributes.is("friction", "false");
    put(
        &mut water.wa_friction,
        clip,
        ScriptValue::Undefined,
        ScriptValue::Boolean(has_friction),
    )
    .ok_or(LoadError::Unrepresentable(Site::AddWater7))?;
    if !state.force_custom_map && !state.mp_mode && state.low_hps {
        let damage = water
            .wadamage
            .get(clip)
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        store(
            &mut water.wadamage,
            index,
            damage / 800.0 * 130.0,
            Site::AddWater8,
        )?;
    }
    state.watertotal += 1.0;
    Ok(())
}

/// A door: its clip, position, size, movement, target, speed, name,
/// sounds and attachment.
fn add_door(
    state: &mut State,
    level: &mut Level,
    attributes: &Attributes,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let index = state.doorstotal;
    let at = slot(index).ok_or(LoadError::Unrepresentable(Site::AddDoor))?;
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
        .ok_or(LoadError::Unrepresentable(Site::AddDoor))?;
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
    .ok_or(LoadError::Unrepresentable(Site::AddDoor))?;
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
    let at = slot(index).ok_or(LoadError::Unrepresentable(Site::AddRegion1))?;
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
    let use_target = if target.starts_with('#', Site::AddRegion2)? {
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
        .ok_or(LoadError::Unrepresentable(Site::AddRegion1))?;
    put(&mut level.regions, at, RegionRecord::default(), record)
        .ok_or(LoadError::Unrepresentable(Site::AddRegion1))?;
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
fn add_trigger(
    world: &mut World,
    level: &mut Level,
    attributes: &Attributes,
) -> Result<(), LoadError> {
    let index = level.triggerstotal;
    let at = slot(index).ok_or(LoadError::Unrepresentable(Site::AddTrigger))?;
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
        .ok_or(LoadError::Unrepresentable(Site::AddTrigger))?;
    put(
        &mut world.triggers,
        at,
        None,
        Some(Trigger {
            enabledd,
            maxcalls,
            region_call_flag: None,
        }),
    )
    .ok_or(LoadError::Unrepresentable(Site::AddTrigger))?;
    push_synonym(level, &attributes.get("uid"), index)?;
    level.triggerstotal += 1.0;
    Ok(())
}

/// A timer: its switch, calls, target and delay, and its name.
fn add_timer(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    attributes: &Attributes,
) -> Result<(), LoadError> {
    let index = state.timerstotal;
    let at = slot(index).ok_or(LoadError::Unrepresentable(Site::AddTimer1))?;
    let enabledd = attributes.is("enabled", "true");
    let maxcalls = attributes.int("maxcalls");
    let target = attributes.get("target");
    let actions_target = if target.starts_with('#', Site::AddTimer2)? {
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
    put(&mut level.timers, at, None, Some(record))
        .ok_or(LoadError::Unrepresentable(Site::AddTimer1))?;
    put(&mut world.timers, at, None, Some(timer))
        .ok_or(LoadError::Unrepresentable(Site::AddTimer1))?;
    push_synonym(level, &attributes.get("uid"), index)?;
    state.timerstotal += 1.0;
    Ok(())
}

/// A barrel: in single player its clip, position, speed and name, then
/// `create_barrel`; in multiplayer it is kept for the server's start.
///
/// # Errors
/// [`LoadError::Thrown`] where the model is none of the three barrels
/// and `mc` is still `undefined` or `null` (`no_mouse`);
/// [`LoadError::Unrepresentable`] where a slot, an atom or a constraint
/// cannot be made.
///
/// A model that is none of the three barrels keeps the previous `mc`
/// ([`add_barrel_on_clip`]).
///
/// # Incomplete
/// Where that `mc` is a door, switch or vehicle clip, the clip would get
/// the barrel's properties and be `barrels[barrelstotal]` too: one object
/// in two lists of different kinds, which [`World`] and [`Level`] cannot
/// hold. That case stops with [`LoadError::Untranslated`] at 11339.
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
            return add_barrel_on_clip(state, world, level, attributes);
        }
    };
    let index = state.barrelstotal;
    let glass = make_barrel_clip(state, index, events)?;
    let at = slot(index).ok_or(LoadError::Unrepresentable(Site::CreateBarrel1))?;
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

/// A barrel of a model no class names: the global `mc` keeps the clip an
/// earlier element left there, which takes the element's model, place and
/// speed, driven by nobody, and is made a barrel again
/// ([`crate::map_load::barrel::create_barrel_from_clip`]): a barrel clip
/// an earlier barrel made is then the same object in two elements of
/// `barrels`.
///
/// # Errors
/// [`LoadError::Thrown`] at `no_mouse` where `mc` holds no clip
/// (`undefined` or `null`); [`LoadError::Untranslated`] where `mc` holds
/// a clip that is no barrel, which the barrels' list does not hold, or
/// the model is no text.
fn add_barrel_on_clip(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    attributes: &Attributes,
) -> Result<(), LoadError> {
    let from = match state.mc {
        ClipRef::Undefined | ClipRef::Null => return Err(LoadError::Thrown(Site::AddBarrel1)),
        ClipRef::Barrel(from) => from,
        ClipRef::Character(_)
        | ClipRef::Door(_)
        | ClipRef::Switch(_)
        | ClipRef::BackgroundSprite(_)
        | ClipRef::Region(_)
        | ClipRef::WaterClip(_)
        | ClipRef::Vehicle(_)
        | ClipRef::Gun(_)
        | ClipRef::Decor(_)
        | ClipRef::Flare(_)
        | ClipRef::FormerGun
        | ClipRef::UnlistedGun => return Err(LoadError::Untranslated(Site::AddBarrel2)),
    };
    let MapText::Text(model) = attributes.get("model") else {
        return Err(LoadError::Untranslated(Site::AddBarrel2));
    };
    let missing = LoadError::Untranslated(Site::AddBarrel2);
    let barrel = world.barrels.get_mut(from).ok_or(missing)?;
    barrel.mdl = model;
    barrel.position_horizontal = attributes.float("x");
    barrel.position_vertical = attributes.float("y");
    let record = level.barrels.get_mut(from).ok_or(missing)?;
    record.tox = attributes.float("tox");
    record.toy = attributes.float("toy");
    world.barrels.get_mut(from).ok_or(missing)?.master = -1.0;
    push_synonym(level, &attributes.get("uid"), state.barrelstotal)?;
    crate::map_load::barrel::create_barrel_from_clip(state, world, level, from)
}
