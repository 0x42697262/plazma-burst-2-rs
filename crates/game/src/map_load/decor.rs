//! The second pass's `decor` element, and the frame label test it calls;
//! `find_custom_image_object` is shared with the first pass, in
//! [`crate::map_load::first_pass::custom_image`].
//!
//! A decoration clip is assembled by `AssembleDecorMovieClip`: its
//! frame change logic, the enter-frame animations it installs and the
//! `on_move` method some frames define only move and show sprites, so
//! they are [`MapEvent`]s here. Its frame labels are the table of
//! [`DECOR_LABELS`].
#![expect(
    clippy::collapsible_if,
    reason = "Keep the original's nested tests as written"
)]
use crate::atom::slot;
use crate::map_load::LoadError;
use crate::map_load::attributes::Attributes;
use crate::map_load::events::MapEvent;
use crate::map_load::first_pass::custom_image::find_custom_image_object;
use crate::map_load::first_pass::push_synonym;
use crate::map_load::level::{
    Attachment, AttachmentChild, AttachmentResolved, ClipRef, Level, MapText,
};
use crate::map_load::stop_address;
use crate::projectile::put;
use crate::script_text::{after_first_unit, parse_int, starts_with_unit, utf16_length};
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;

/// What the loader writes on a decoration clip, `decors[index]`.
#[derive(Debug, Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "One field per property of the original clip"
)]
pub struct DecorRecord {
    /// `depth`: 0 behind the map, 1 in front of it, 2 in front of the
    /// characters (`graphics_3d_front`).
    pub depth: f64,
    /// `custom_bitmap.x`.
    pub bitmap_horizontal: f64,
    /// `custom_bitmap.y`.
    pub bitmap_vertical: f64,
    /// `custom_bitmap.visible`.
    pub bitmap_visible: bool,
    /// The custom image whose bitmap the clip shows, `None` for a
    /// decoration of the library.
    pub custom_image: Option<f64>,
    /// `mouseEnabled` and `mouseChildren`, false after `no_mouse`.
    pub mouse_enabled: bool,
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// `rotation`, a data property of the clip: a number from the loader,
    /// whatever a trigger copies into it otherwise (cases 252 and 300),
    /// which only the display reads.
    pub rotation: crate::level_variables::VariableValue,
    /// `scaleX`, a data property of the clip: a number from the loader,
    /// whatever variable case 234 copies into it otherwise (`undefined`, a
    /// text or an array), which the display and case 300's `Math.abs`
    /// read.
    pub scale_x: crate::level_variables::VariableValue,
    /// `scaleY`, as [`DecorRecord::scale_x`].
    pub scale_y: crate::level_variables::VariableValue,
    /// The frame label `gotoAndStop` went to: the model, or `null` for a
    /// custom image.
    pub label: String,
    /// `txt.text` of a text decoration, decoded: `_text` behind the
    /// accessor, `None` while `undefined`.
    pub text: Option<String>,
    /// The clip has a text field `txt`: the frame logic of the frames in
    /// [`TEXT_FRAMES`] makes a new one each time the clip goes to one of
    /// them, and the property stays after the clip leaves it.
    pub has_text_field: bool,
    /// `txt.textColor`, the text field's `color`.
    pub text_color: String,
    /// How many times the text field's `text` or `textColor` setter found
    /// a new value and ran `UpdateGraphics`, which clears its graphics and
    /// leaves its bounds unrounded until the next drawing. Display only.
    pub field_updates: u32,
    /// `alpha`, 1 for a new clip.
    pub alpha: f64,
    /// `visible`, the clip's `_visible` behind the accessor, true for a new
    /// clip.
    pub visible: bool,
    /// `on_move` is a function, which the frame logic of
    /// [`ON_MOVE_FRAMES`] defines; otherwise `null`, which the logic sets
    /// before every frame change.
    pub on_move: bool,
    /// `moved_from_x` and `moved_from_y`, the position the `on_move`
    /// of frame 76 (`hakase`) copies; `None` while `undefined`.
    pub moved_position: Option<(f64, f64)>,
    /// `custom_bitmap.userData.custom_image_id`: the custom image a
    /// trigger put on the bitmap; `None` while `userData` is `null` (the
    /// loader leaves it so) or holds no image.
    pub bitmap_image: Option<f64>,
    /// `blendMode`, which case 478 sets; `None` while the clip does not
    /// have it.
    pub blend_mode: Option<String>,
    /// The frame logic's frame listener listens (`props.listening`): the
    /// frames of [`crate::decor_listeners::LISTENING_FRAMES`] add it, a
    /// frame change removes it.
    pub listening: bool,
    /// `mc.spin`, the turn counter of frame 76's animation; `None`
    /// while `undefined`.
    pub spin: Option<f64>,
    /// The animation's count of turns seen on the screen, a variable of
    /// the clip's frame logic.
    pub flips_on_screen: f64,
    /// `props.ship_exploded` of frame 15, `None` until that frame first
    /// shows.
    pub ship_exploded: Option<bool>,
    /// The frame counters of frame 15's two sprites (the falkok ship and
    /// the explosion), each `None` while `undefined`; `None` while the
    /// clip has no such sprites.
    pub ship_sprites: Option<[Option<f64>; 2]>,
}

/// What a decoration's `on_move` reads of its clip when it runs: the
/// sprites it moves take their place, turn and scale from these, and
/// keep them until it runs again. Display only.
#[derive(Debug, Clone, PartialEq)]
pub struct DecorPlacement {
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// `rotation` as `+` reads it: a number, `undefined`, or the text an
    /// array, a plain object or a text gives (`ToPrimitive`).
    pub rotation: crate::level_variables::VariableValue,
    /// `scaleX` as `*` reads it (`ToNumber`).
    pub scale_x: f64,
    /// `scaleY` as `*` reads it.
    pub scale_y: f64,
}

impl DecorPlacement {
    /// The placement of `record` now, its values read through `arrays`.
    #[must_use]
    pub fn of(record: &DecorRecord, arrays: &[crate::level_variables::ScriptArray]) -> Self {
        use crate::level_variables::VariableValue;
        let rotation = match &record.rotation {
            VariableValue::Undefined => VariableValue::Undefined,
            VariableValue::Number(number) => VariableValue::Number(*number),
            VariableValue::Text(_)
            | VariableValue::Array(_)
            | VariableValue::Object(_)
            | VariableValue::Inherited(_) => VariableValue::Text(record.rotation.to_text(arrays)),
        };
        Self {
            position_horizontal: record.position_horizontal,
            position_vertical: record.position_vertical,
            rotation,
            scale_x: record.scale_x.to_number(arrays),
            scale_y: record.scale_y.to_number(arrays),
        }
    }
}

/// Frames whose frame logic makes a text field `txt` (`text`, `text2`
/// and `text3`).
pub const TEXT_FRAMES: [usize; 3] = [41, 42, 43];

/// The color of a new text field.
pub const TEXT_FIELD_COLOR: &str = "#ffffff";

/// A clip's `alpha` when it is made.
pub const NEW_CLIP_ALPHA: f64 = 1.0;

/// The frame logic of `frame`, where it is a text frame, made a new text
/// field: its text `undefined` and its color white.
pub(crate) fn make_text_field(record: &mut DecorRecord, frame: Option<usize>) {
    if frame.is_some_and(|number| TEXT_FRAMES.contains(&number)) {
        record.has_text_field = true;
        record.text = None;
        record.text_color = String::from(TEXT_FIELD_COLOR);
    }
}

/// `txt.text = text` of `record`'s field: `UpdateGraphics` runs where the
/// text differs (`_text !== v`).
pub(crate) fn set_field_text(record: &mut DecorRecord, text: Option<String>) {
    if record.text != text {
        record.text = text;
        record.field_updates = record.field_updates.wrapping_add(1);
    }
}

/// `txt.textColor = color` of `record`'s field: `UpdateGraphics` runs
/// where the color differs.
pub(crate) fn set_field_color(record: &mut DecorRecord, color: String) {
    if record.text_color != color {
        record.text_color = color;
        record.field_updates = record.field_updates.wrapping_add(1);
    }
}

/// Frames whose frame logic defines `on_move`: the ray frames through
/// `draw_ray`, `draw_ray_still` and `draw_ray_turned`, and frame 76.
pub const ON_MOVE_FRAMES: [usize; 13] = [5, 6, 7, 8, 9, 10, 11, 17, 33, 34, 71, 74, 76];

/// The frame whose `on_move` copies the clip's position.
const COPYING_FRAME: usize = 76;

/// The frame labels of a decoration clip in frame order, frame 1 first,
/// which `label_to_frame` maps to their frames.
pub const DECOR_LABELS: [&str; 88] = [
    "",
    "stone",
    "stone2",
    "ship",
    "antigravity",
    "teleport",
    "teleport2",
    "ray_left",
    "ray_right",
    "ray_ceil",
    "ray_floor",
    "null",
    "0",
    "antigravity0",
    "ship_noir",
    "final_place",
    "final_place2",
    "teleport_x",
    "teleport2_x",
    "pixel_door",
    "wall_lamp_right",
    "wall_lamp_left",
    "wall_lamp_up",
    "wall_lamp_down",
    "back_lamp_vertical",
    "back_lamp_horizontal",
    "wall_lamp_right_on",
    "wall_lamp_left_on",
    "wall_lamp_up_on",
    "wall_lamp_down_on",
    "back_lamp_vertical_on",
    "back_lamp_horizontal_on",
    "antigravity_right",
    "antigravity_left",
    "column_red",
    "column_green",
    "column_blue",
    "mined_barrel",
    "darkstar_device",
    "darkstar_device_destroyed",
    "text",
    "text2",
    "text3",
    "pixel_door2",
    "pixel_teleport",
    "darkstar_camera_left",
    "darkstar_camera_right",
    "ditzy_flag_blue",
    "ditzy_flag_red",
    "ditzy_flag_dark",
    "ditzy_flag_empty",
    "darkstar_healing_kit",
    "darkstar_holo_on",
    "darkstar_holo_on_red",
    "darkstar_holo_off",
    "darkstar_holo_earth",
    "darkstar_holo_c9",
    "static_barrel1",
    "static_barrel2",
    "static_barrel3",
    "fttp_vehicle",
    "fttp_vehicle2",
    "fttp_wheel",
    "fttp_drone",
    "doomwrath_rapier_idle",
    "doomwrath_rapier_active",
    "doomwrath_rapier_idle2",
    "doomwrath_rapier_active2",
    "falkok_ship1",
    "falkok_ship2",
    "falkok_ship3",
    "falkok_ship4",
    "falkok_ship5",
    "falkok_ship6",
    "darkstar_crate",
    "hakase",
    "darkstar_weapon_crate",
    "darkstar_portable_fission",
    "darkstar_portable_fission_brk",
    "darkstar_ceiling_camera",
    "doomzerker_locker",
    "doomzerker_locker2",
    "doomzerker_locker3",
    "darkstar_tree1",
    "darkstar_tree2",
    "darkstar_pot",
    "darkstar_pot_tree1",
    "darkstar_pot_tree2",
];

/// The models drawn behind the map when the element gives no depth.
const BACK_MODELS: [&str; 26] = [
    "back_lamp_vertical",
    "back_lamp_horizontal",
    "back_lamp_vertical_on",
    "back_lamp_horizontal_on",
    "text",
    "text2",
    "text3",
    "pixel_teleport",
    "ditzy_flag_blue",
    "ditzy_flag_red",
    "ditzy_flag_dark",
    "ditzy_flag_empty",
    "darkstar_healing_kit",
    "darkstar_holo_on",
    "darkstar_holo_on_red",
    "darkstar_holo_off",
    "darkstar_holo_earth",
    "darkstar_holo_c9",
    "doomzerker_locker",
    "doomzerker_locker2",
    "doomzerker_locker3",
    "darkstar_tree1",
    "darkstar_tree2",
    "darkstar_pot",
    "darkstar_pot_tree1",
    "darkstar_pot_tree2",
];

/// The first character of a custom image's model, `c`.
pub(crate) const CUSTOM_PREFIX: char = 'c';

/// The label a decoration showing a custom image goes to.
const NULL_LABEL: &str = "null";

/// The prefix of a text decoration's model.
const TEXT_PREFIX: &str = "text";

/// The line of the throw of a missing decoration.
const MISSING_LINE: Site = Site::Missing;

/// The line where the decoration is stored.
const STORE_LINE: Site = Site::Store;

/// The entities of a decoration's text and the characters they stand
/// for, in the order `unescape` replaces them.
const TEXT_ENTITIES: [(&str, &str); 3] = [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\"")];

/// A `decor` element, after the stop address 4001.
///
/// # Errors
/// [`LoadError::Thrown`] where the original throws: a custom image that
/// does not exist, or a model that is not a frame label;
/// [`LoadError::Unrepresentable`] for a method where the original reads
/// its source text; as `push_synonym`.
pub(crate) fn add_decor(
    state: &mut crate::contact::State,
    level: &mut Level,
    attributes: &Attributes,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    stop_address::set(&mut level.stop_address, 4001.0);
    let model = concatenated(&attributes.get("model"), Site::AddDecor1)?;
    let custom_image = custom_image(level, &model, events)?;
    let depth = decor_depth(attributes, &model, custom_image);
    let index = level.decorstotal;
    events.push(MapEvent::DecorMade { index, depth });
    let mut record = DecorRecord {
        depth,
        custom_image,
        alpha: NEW_CLIP_ALPHA,
        visible: true,
        ..DecorRecord::default()
    };
    if attributes.has("u") {
        record.bitmap_horizontal = attributes.float("u");
    }
    if attributes.has("v") {
        record.bitmap_vertical = attributes.float("v");
    }
    record.mouse_enabled = false;
    record.position_horizontal = attributes.float("x");
    record.position_vertical = attributes.float("y");
    record.rotation = crate::level_variables::VariableValue::Number(or_zero(attributes.float("r")));
    record.scale_x = crate::level_variables::VariableValue::Number(scale(attributes, "sx"));
    record.scale_y = crate::level_variables::VariableValue::Number(scale(attributes, "sy"));
    if custom_image.is_none() {
        if !has_frame_label(&model) {
            return Err(LoadError::Thrown(MISSING_LINE));
        }
        record.label.clone_from(&model);
        record.bitmap_visible = false;
    } else {
        record.label = String::from(NULL_LABEL);
        record.bitmap_visible = true;
    }
    events.push(MapEvent::DecorFrame {
        index,
        label: record.label.clone(),
        placement: DecorPlacement::of(&record, &[]),
    });
    let frame = frame_of(&record.label);
    make_text_field(&mut record, frame);
    record.on_move = frame.is_some_and(|number| ON_MOVE_FRAMES.contains(&number));
    if record.on_move {
        move_decor(&mut record, frame);
    }
    let at = slot(index).ok_or(LoadError::Unrepresentable(STORE_LINE))?;
    put(
        &mut level.decors,
        at,
        DecorRecord::default(),
        record.clone(),
    )
    .ok_or(LoadError::Unrepresentable(STORE_LINE))?;
    crate::gravitator_sound::follow_gravitator_frame(level, at);
    let mut called = crate::contact::Events::default();
    crate::decor_listeners::change_frame(state, level, &mut called, (at, frame))
        .map_err(LoadError::Thrown)?;
    events.extend(called.0.into_iter().map(MapEvent::Simulation));
    if record.on_move {
        if let Some(stored) = level.decors.get_mut(at) {
            move_decor(stored, frame);
        }
        events.push(MapEvent::DecorMoved(
            index,
            DecorPlacement::of(&record, &[]),
        ));
    }
    push_synonym(level, &attributes.get("uid"), index)?;
    if attributes.names_parent("attach") {
        level.attachments.push(Attachment {
            parent: attributes.get("attach"),
            resolved: AttachmentResolved::default(),
            child: AttachmentChild::Clip(ClipRef::Decor(at)),
            kind: 2.0,
            id: None,
            foreground: None,
        });
    }
    if model.starts_with(TEXT_PREFIX) {
        if attributes.has("text") {
            let text = decoded_text(&concatenated(&attributes.get("text"), Site::AddDecor2)?);
            if let Some(record) = level.decors.get_mut(at) {
                set_field_text(record, Some(text));
            }
        }
    }
    level.decorstotal += 1.0;
    Ok(())
}

/// The frame a label names, frame 1 first; `None` for a label the clip
/// does not have.
#[must_use]
pub fn frame_of(label: &str) -> Option<usize> {
    DECOR_LABELS
        .iter()
        .position(|known| *known == label)
        .map(|position| position + 1)
}

/// `mc.on_move()`, run by the frame logic after the frame change and by
/// the loader: frame 76's copies the position; the others move display
/// sprites, which [`MapEvent::DecorMoved`] reports.
pub(crate) fn move_decor(record: &mut DecorRecord, frame: Option<usize>) {
    if frame == Some(COPYING_FRAME) {
        record.moved_position = Some((record.position_horizontal, record.position_vertical));
    }
}

/// `"" + value`.
fn concatenated(value: &MapText, line: Site) -> Result<String, LoadError> {
    match value {
        MapText::Text(text) => Ok(text.clone()),
        MapText::Undefined => Ok(String::from("undefined")),
        MapText::Method => Err(LoadError::Unrepresentable(line)),
    }
}

/// The custom image a model `c` and digits names, whose bitmap is made
/// and filled once the image is loaded.
///
/// # Errors
/// As [`find_custom_image_object`](crate::map_load::first_pass::custom_image::find_custom_image_object).
fn custom_image(
    level: &Level,
    model: &str,
    events: &mut Vec<MapEvent>,
) -> Result<Option<f64>, LoadError> {
    let mut image = None;
    if utf16_length(model) > 1 {
        if starts_with_unit(model, CUSTOM_PREFIX) {
            let rest = after_first_unit(model);
            if has_decimal_digit(&rest) {
                let id = parse_int(&rest);
                let found = find_custom_image_object(level, id)?;
                events.push(MapEvent::DecorBitmap(found));
                image = Some(found);
            }
        }
    }
    Ok(image)
}

/// `!isNaN(parseInt(text, 10))`: a decimal digit after the white space
/// and an optional sign. The original's branch for NaN is empty.
fn has_decimal_digit(text: &str) -> bool {
    let trimmed = text.trim_start_matches(crate::script_text::is_string_space);
    let unsigned = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    unsigned.starts_with(|character: char| character.is_ascii_digit())
}

/// `depth`: the element's `f` where it has one or shows a custom
/// image, otherwise 0 for the models of [`BACK_MODELS`] and 1 for the
/// rest.
fn decor_depth(attributes: &Attributes, model: &str, custom_image: Option<f64>) -> f64 {
    let front = attributes.get("f");
    if custom_image.is_some() || front != MapText::Undefined {
        if front.is("1") || front.is("true") {
            return 1.0;
        }
        if front.is("0") || front.is("false") || front == MapText::Undefined {
            return 0.0;
        }
        return 2.0;
    }
    let is_back = BACK_MODELS.contains(&model);
    if is_back {
        0.0
    } else {
        1.0
    }
}

/// `value || 0`.
fn or_zero(value: f64) -> f64 {
    let is_falsy = value.is_nan() || value == 0.0;
    if is_falsy {
        0.0
    } else {
        value
    }
}

/// `(b[key]!==undefined) ? parseFloat(b[key]) : 1`.
fn scale(attributes: &Attributes, key: &str) -> f64 {
    if attributes.has(key) {
        attributes.float(key)
    } else {
        1.0
    }
}

/// `typeof mc.label_to_frame[label] === "number"`: the label is one of
/// the decoration clip's frame labels.
pub(crate) fn has_frame_label(label: &str) -> bool {
    DECOR_LABELS.contains(&label)
}

/// `unescape(text)`: the entities `&lt;`, `&gt;` and `&quot;`
/// replaced.
pub(crate) fn decoded_text(text: &str) -> String {
    let mut decoded = String::from(text);
    for (entity, character) in TEXT_ENTITIES {
        decoded = decoded.split(entity).collect::<Vec<_>>().join(character);
    }
    decoded
}
