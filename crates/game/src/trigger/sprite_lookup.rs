//! What `trigger_sprites[key]` reads and what a store of a new sprite
//! under `key` does, where case 383 may have made a sprite the object's
//! prototype (`__proto__`): a name the object does not own then reads the
//! prototype sprite's own properties and its class's members, and the
//! class's accessors (`visible`, `onFrameChanged`, `onEndReached`,
//! `currentFrameLabel`, `currentLabel`) run with the object as `this`.
use crate::level_variables::{PROTOTYPE_KEY, is_inherited_name};
use crate::map_load::level::{Level, TriggerSprite};
use crate::number_text::number_to_string;
use crate::site::Site;
use crate::trigger::events::SpriteLayer;
use crate::trigger::{Game, Stop};
use alloc::string::String;
use alloc::vec::Vec;

/// What `trigger_sprites[key]` gives, as the sprite cases use it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpriteLookup {
    /// A sprite of [`Level::sprites`]: one the object owns, or its
    /// prototype, which `__proto__` reads.
    Sprite(usize),
    /// A value that has no `graphics` and takes a property without effect
    /// on anything the game reads: a number or a boolean (whose wrapper
    /// takes it and is dropped), a method, the own plain object of
    /// [`Level::trigger_sprites_labels`] (no key a property case writes is
    /// a key the frame label getter reads), or an object the prototype
    /// sprite holds (its `graphics`, `transform`, `children`, `listeners`
    /// or `filters`, none of whose properties of those names any code
    /// reads).
    Inert,
    /// A text the frame label getter gives: a property's name.
    Label,
    /// `undefined` or `null`: reading or writing a property of it throws.
    Missing,
    /// The prototype sprite's `parent`, the layer case 383 added it to,
    /// whose `graphics` is `null`.
    Layer(SpriteLayer),
    /// `Object.prototype`, which `__proto__` reads before case 383 made a
    /// prototype sprite.
    ObjectPrototype,
}

/// What the frame label getter gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameLabel {
    /// A sprite the object owns under `currentFrameLabel`, which the
    /// getter `currentLabel` reads.
    Sprite(usize),
    /// A property's name from the labels object.
    Label,
    /// `undefined`: no label of the frame.
    Missing,
}

/// The own properties a new sprite has, whose value is `null` until a
/// script sets it: a script reading them through `trigger_sprites` finds
/// `null`. No trigger sprite is interpolated, so `interpolation_data`
/// stays `null`.
const NULL_PROPERTIES: [&str; 16] = [
    "creation_callstack",
    "assumed_name",
    "context2d_prerender_callback",
    "label_to_frame",
    "frame_to_label",
    "interpolation_data",
    "interpolation_data_undo_data",
    "onUpdateHTMLElements",
    "_onFrameChanged",
    "_onEndReached",
    "onRemove",
    "onFocus",
    "onChildDetach",
    "onAddedAsChild",
    "onOcclusionTest",
    "userData",
];

/// The other own properties of a new sprite but `parent`, each a number,
/// a boolean or an object of its own, and the methods of its class and of
/// the display class it extends.
const INERT_MEMBERS: [&str; 56] = [
    "_visible",
    "blending",
    "_last_draw_index",
    "children",
    "numChildren",
    "currentFrame",
    "totalFrames",
    "graphics",
    "transform",
    "listeners",
    "filters",
    "scaleX",
    "scaleY",
    "x",
    "y",
    "rotation",
    "round_position_on_render",
    "alpha",
    "debug_on_render",
    "hit_test_area_grow",
    "last_occlusion_result",
    "isScrollContainer",
    "isRemoved",
    "addChild",
    "addChildAt",
    "addEventListener",
    "clearMCInterpolationData",
    "click",
    "contains",
    "detach",
    "detachChildAt",
    "forEachChild",
    "GetInheritedVisibility",
    "getListenersByEventType",
    "getMergedCSSFilter",
    "gotoAndPlay",
    "gotoAndStop",
    "hitTestPoint",
    "localPointToScenePoint",
    "MoveTo",
    "nextFrame",
    "onNextMouseRelease",
    "remove",
    "removeAllChildrenGraphicsAndResetTransform",
    "removeChild",
    "removeChildAt",
    "removeEventListener",
    "renderRecursively",
    "runEvents",
    "runOwnEvents",
    "scenePointToLocalPoint",
    "SetEnabledInterpolatedPosition",
    "setEventListener",
    "SetFiltersRecursively",
    "SetMCInterpolationData",
    "SetMCInterpolationDataRecursively",
];

/// Own data properties (including `null`) and inherited methods shared
/// with a character clip. A setter without a getter reads `undefined`.
pub(crate) fn has_display_member(key: &str) -> bool {
    NULL_PROPERTIES.contains(&key)
        || INERT_MEMBERS.contains(&key)
        || key == PARENT
        || key == VISIBLE
}

/// The own property of a sprite that holds the layer it was added to.
const PARENT: &str = "parent";

/// The accessor of the display class whose getter reads `_visible` and
/// whose setter writes it.
const VISIBLE: &str = "visible";

/// The data property the accessor [`VISIBLE`] keeps.
const VISIBLE_FIELD: &str = "_visible";

/// A setter without getter that keeps its value in
/// [`FRAME_CHANGED_FIELD`] and calls it.
const ON_FRAME_CHANGED: &str = "onFrameChanged";

/// The data property [`ON_FRAME_CHANGED`] writes.
const FRAME_CHANGED_FIELD: &str = "_onFrameChanged";

/// A setter without getter that keeps its value in
/// [`END_REACHED_FIELD`].
const ON_END_REACHED: &str = "onEndReached";

/// The data property [`ON_END_REACHED`] writes.
const END_REACHED_FIELD: &str = "_onEndReached";

/// A getter without setter: the label of the current frame.
const CURRENT_FRAME_LABEL: &str = "currentFrameLabel";

/// A getter without setter that reads [`CURRENT_FRAME_LABEL`].
const CURRENT_LABEL: &str = "currentLabel";

/// The data property the frame label getter builds its labels into.
pub(crate) const FRAME_TO_LABEL: &str = "frame_to_label";

/// The data property the frame label getter builds the labels from.
const LABEL_TO_FRAME: &str = "label_to_frame";

/// The data property the frame label getter looks the label up by.
const CURRENT_FRAME: &str = "currentFrame";

/// `currentFrame` of a new sprite; no case changes a trigger sprite's.
const FIRST_FRAME: f64 = 1.0;

/// The method whose own replacement by a sprite makes case 383's test
/// throw.
pub(crate) const HAS_OWN_PROPERTY: &str = "hasOwnProperty";

/// `String(null)`.
const NULL_TEXT: &str = "null";

/// `String(true)`.
const TRUE_TEXT: &str = "true";

/// `String(false)`.
const FALSE_TEXT: &str = "false";

/// `String` of an empty array.
const EMPTY_TEXT: &str = "";

/// `String` of an object through the game's `toString`, which calls the
/// one it replaced.
const OBJECT_TEXT: &str = "[object Object]";

/// `String(1)`, a new sprite's `blending` (`Blending.NORMAL`) and
/// `currentFrame`.
const ONE_TEXT: &str = "1";

/// `String(0)`, a new sprite's `numChildren` and `hit_test_area_grow`.
const ZERO_TEXT: &str = "0";

/// `String(30)`, a new sprite's `totalFrames`.
const TOTAL_FRAMES_TEXT: &str = "30";

/// The text of a sprite's own property's value as the frame label getter
/// keys it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PropertyText {
    /// A value no case changes on a trigger sprite.
    Fixed(&'static str),
    /// `x`.
    Horizontal,
    /// `y`.
    Vertical,
    /// `rotation`.
    Rotation,
    /// `scaleX`.
    ScaleHorizontal,
    /// `scaleY`.
    ScaleVertical,
    /// `alpha`.
    Opacity,
    /// `parent`: a layer, or `null`.
    Parent,
    /// `_last_draw_index`, the counter the display gives each clip it
    /// draws.
    DrawIndex,
}

/// A sprite's own properties in the order the display class's
/// constructor adds them, which `for in` gives.
const SPRITE_PROPERTIES: [(&str, PropertyText); 40] = [
    ("creation_callstack", PropertyText::Fixed(NULL_TEXT)),
    ("assumed_name", PropertyText::Fixed(NULL_TEXT)),
    ("_visible", PropertyText::Fixed(TRUE_TEXT)),
    ("blending", PropertyText::Fixed(ONE_TEXT)),
    ("_last_draw_index", PropertyText::DrawIndex),
    ("children", PropertyText::Fixed(EMPTY_TEXT)),
    ("numChildren", PropertyText::Fixed(ZERO_TEXT)),
    ("parent", PropertyText::Parent),
    ("currentFrame", PropertyText::Fixed(ONE_TEXT)),
    ("totalFrames", PropertyText::Fixed(TOTAL_FRAMES_TEXT)),
    ("graphics", PropertyText::Fixed(OBJECT_TEXT)),
    (
        "context2d_prerender_callback",
        PropertyText::Fixed(NULL_TEXT),
    ),
    ("transform", PropertyText::Fixed(OBJECT_TEXT)),
    ("listeners", PropertyText::Fixed(OBJECT_TEXT)),
    ("filters", PropertyText::Fixed(EMPTY_TEXT)),
    ("scaleX", PropertyText::ScaleHorizontal),
    ("scaleY", PropertyText::ScaleVertical),
    ("x", PropertyText::Horizontal),
    ("y", PropertyText::Vertical),
    ("rotation", PropertyText::Rotation),
    ("round_position_on_render", PropertyText::Fixed(FALSE_TEXT)),
    ("alpha", PropertyText::Opacity),
    ("debug_on_render", PropertyText::Fixed(FALSE_TEXT)),
    ("hit_test_area_grow", PropertyText::Fixed(ZERO_TEXT)),
    ("label_to_frame", PropertyText::Fixed(NULL_TEXT)),
    ("frame_to_label", PropertyText::Fixed(NULL_TEXT)),
    ("interpolation_data", PropertyText::Fixed(NULL_TEXT)),
    (
        "interpolation_data_undo_data",
        PropertyText::Fixed(NULL_TEXT),
    ),
    ("onUpdateHTMLElements", PropertyText::Fixed(NULL_TEXT)),
    ("_onFrameChanged", PropertyText::Fixed(NULL_TEXT)),
    ("_onEndReached", PropertyText::Fixed(NULL_TEXT)),
    ("onRemove", PropertyText::Fixed(NULL_TEXT)),
    ("onFocus", PropertyText::Fixed(NULL_TEXT)),
    ("onChildDetach", PropertyText::Fixed(NULL_TEXT)),
    ("onAddedAsChild", PropertyText::Fixed(NULL_TEXT)),
    ("onOcclusionTest", PropertyText::Fixed(NULL_TEXT)),
    ("last_occlusion_result", PropertyText::Fixed(TRUE_TEXT)),
    ("userData", PropertyText::Fixed(NULL_TEXT)),
    ("isScrollContainer", PropertyText::Fixed(FALSE_TEXT)),
    ("isRemoved", PropertyText::Fixed(FALSE_TEXT)),
];

/// The sprite `trigger_sprites` owns under `key`.
pub(crate) fn own_sprite(level: &Level, key: &str) -> Option<usize> {
    level
        .trigger_sprites
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, sprite)| *sprite)
}

/// Whether `trigger_sprites` owns `key`: a sprite, or the labels object
/// under `frame_to_label`.
pub(crate) fn owns(level: &Level, key: &str) -> bool {
    own_sprite(level, key).is_some()
        || (key == FRAME_TO_LABEL && level.trigger_sprites_labels.is_some())
}

/// `trigger_sprites[key]=sprite` as a data property: it replaces the
/// value under `key` (the labels object too) or is added last.
fn store_own(level: &mut Level, key: &str, sprite: usize) {
    if key == FRAME_TO_LABEL {
        level.trigger_sprites_labels = None;
    }
    match level
        .trigger_sprites
        .iter_mut()
        .find(|(name, _)| name == key)
    {
        Some(entry) => entry.1 = sprite,
        None => level.trigger_sprites.push((String::from(key), sprite)),
    }
}

/// `trigger_sprites[key]`: the sprite the object owns under `key`; for
/// `__proto__` its prototype, the sprite case 383 made under that key
/// last, or `Object.prototype` before any; through that sprite, its own
/// properties and its class's members, the getters run with the object as
/// `this` (`visible` reads `_visible`, the frame label getters
/// [`frame_label`]) and the setters without getter read `undefined`; a
/// method of `Object.prototype` or a number a sprite case gave it; else
/// `undefined`.
///
/// # Errors
/// The frame label getter throws ([`frame_label`]).
pub(crate) fn resolve(game: &mut Game, key: &str) -> Result<SpriteLookup, Stop> {
    let level = &game.level;
    if let Some(sprite) = own_sprite(level, key) {
        return Ok(SpriteLookup::Sprite(sprite));
    }
    if key == FRAME_TO_LABEL && level.trigger_sprites_labels.is_some() {
        return Ok(SpriteLookup::Inert);
    }
    if key == PROTOTYPE_KEY {
        return Ok(level
            .trigger_sprites_prototype
            .map_or(SpriteLookup::ObjectPrototype, SpriteLookup::Sprite));
    }
    if let Some(prototype) = level.trigger_sprites_prototype {
        if key == VISIBLE {
            return Ok(
                own_sprite(level, VISIBLE_FIELD).map_or(SpriteLookup::Inert, SpriteLookup::Sprite)
            );
        }
        if key == CURRENT_FRAME_LABEL || key == CURRENT_LABEL {
            return Ok(match label_getter(game, key)? {
                FrameLabel::Sprite(sprite) => SpriteLookup::Sprite(sprite),
                FrameLabel::Label => SpriteLookup::Label,
                FrameLabel::Missing => SpriteLookup::Missing,
            });
        }
        if key == ON_FRAME_CHANGED || key == ON_END_REACHED || NULL_PROPERTIES.contains(&key) {
            return Ok(SpriteLookup::Missing);
        }
        if key == PARENT {
            return Ok(level
                .sprites
                .get(prototype)
                .and_then(|sprite| sprite.parent)
                .map_or(SpriteLookup::Missing, SpriteLayer::into_lookup));
        }
        if INERT_MEMBERS.contains(&key) {
            return Ok(SpriteLookup::Inert);
        }
    }
    let is_added = game
        .state
        .level_variables
        .object_prototype
        .iter()
        .any(|(name, _)| name == key);
    if is_inherited_name(key) || is_added {
        return Ok(SpriteLookup::Inert);
    }
    Ok(SpriteLookup::Missing)
}

impl SpriteLayer {
    /// The layer as what `parent` reads.
    fn into_lookup(self) -> SpriteLookup {
        SpriteLookup::Layer(self)
    }
}

/// The getter `key` (`currentFrameLabel` or `currentLabel`) read on
/// `trigger_sprites`: `currentLabel` reads `currentFrameLabel`, which the
/// object may own (a sprite), else [`frame_label`] runs.
fn label_getter(game: &mut Game, key: &str) -> Result<FrameLabel, Stop> {
    if key == CURRENT_LABEL
        && let Some(sprite) = own_sprite(game.level, CURRENT_FRAME_LABEL)
    {
        return Ok(FrameLabel::Sprite(sprite));
    }
    frame_label(game.level)
}

/// The getter `currentFrameLabel` with `trigger_sprites` as `this`, whose
/// prototype sprite has `frame_to_label` and `label_to_frame` `null` and
/// `currentFrame` 1: where the object owns no `frame_to_label` but owns a
/// sprite `label_to_frame`, it adds the own plain object
/// `frame_to_label` that maps the text of each of that sprite's values to
/// its property's name ([`build_labels`]); it then reads
/// `frame_to_label[currentFrame]`, the frame's text `"1"` (or the object
/// text of a sprite the object owns under `currentFrame`), which a sprite
/// does not have.
///
/// # Errors
/// With neither, `frame_to_label` stays `null` and reading its property
/// throws.
///
/// # Quirk
/// The game's `toString` throws instead of giving the object text where
/// its multiplayer flag is set, as it does for every plain object; the
/// plain objects of the level variables do not model it either.
pub(crate) fn frame_label(level: &mut Level) -> Result<FrameLabel, Stop> {
    let owned_labels = own_sprite(level, FRAME_TO_LABEL);
    let is_null = owned_labels.is_none() && level.trigger_sprites_labels.is_none();
    if is_null && let Some(source) = own_sprite(level, LABEL_TO_FRAME) {
        let sprite = level
            .sprites
            .get(source)
            .ok_or(Stop::Untranslated(Site::FrameLabelRead))?;
        level.trigger_sprites_labels = Some(build_labels(sprite));
    }
    let frame = if own_sprite(level, CURRENT_FRAME).is_some() {
        String::from(OBJECT_TEXT)
    } else {
        number_to_string(FIRST_FRAME)
    };
    if owned_labels.is_some() {
        return Ok(FrameLabel::Missing);
    }
    let labels = level
        .trigger_sprites_labels
        .as_ref()
        .ok_or(Stop::Thrown(Site::FrameLabelRead))?;
    if labels.iter().any(|(text, _)| *text == frame) {
        return Ok(FrameLabel::Label);
    }
    Ok(FrameLabel::Missing)
}

/// `for(let i in label_to_frame) frame_to_label[label_to_frame[i]]=i`
/// over a trigger sprite: each own property in order, keyed by the text
/// of its value, a later property of the same text replacing the name.
///
/// `_last_draw_index`, a counter the display sets as it draws, is not
/// kept and adds no key: the getter only reads the key of the frame, `"1"`
/// or the object text, which `currentFrame` (always 1) and `listeners`
/// (an object), both later, set again.
fn build_labels(sprite: &TriggerSprite) -> Vec<(String, String)> {
    let mut labels: Vec<(String, String)> = Vec::new();
    for (name, source) in SPRITE_PROPERTIES {
        let text = match source {
            PropertyText::Fixed(text) => String::from(text),
            PropertyText::Horizontal => number_to_string(sprite.position_horizontal),
            PropertyText::Vertical => number_to_string(sprite.position_vertical),
            PropertyText::Rotation => number_to_string(sprite.rotation),
            PropertyText::ScaleHorizontal => number_to_string(sprite.scale_x),
            PropertyText::ScaleVertical => number_to_string(sprite.scale_y),
            PropertyText::Opacity => number_to_string(sprite.alpha),
            PropertyText::Parent => parent_text(sprite),
            PropertyText::DrawIndex => continue,
        };
        match labels.iter_mut().find(|(key, _)| *key == text) {
            Some(entry) => entry.1 = String::from(name),
            None => labels.push((text, String::from(name))),
        }
    }
    labels
}

/// `String(parent)`: a layer's object text, or `"null"`.
fn parent_text(sprite: &TriggerSprite) -> String {
    match sprite.parent {
        Some(_) => String::from(OBJECT_TEXT),
        None => String::from(NULL_TEXT),
    }
}

/// What case 383 reads back after its store, to add to a layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stored {
    /// A sprite.
    Sprite(usize),
    /// A text, which is no clip: adding it throws.
    Label,
    /// `undefined`: adding it only traces.
    Missing,
}

/// `trigger_sprites[key]=new Sprite()` then `trigger_sprites[key]` read
/// back: `__proto__` makes the sprite the prototype; through a prototype
/// sprite, where the object does not own `key`, `visible` keeps it in
/// `_visible` (which the getter reads), `onFrameChanged` keeps it in
/// `_onFrameChanged` and calls it, `onEndReached` keeps it in
/// `_onEndReached` and reads `undefined`, and the getters without setter
/// drop it and run; any other key takes it as data.
///
/// # Errors
/// `onFrameChanged` calls the sprite, which is no function; the frame
/// label getter throws ([`frame_label`]).
pub(crate) fn store_new_sprite(game: &mut Game, key: &str) -> Result<Stored, Stop> {
    let is_accessor = game.level.trigger_sprites_prototype.is_some() && !owns(game.level, key);
    if is_accessor && (key == CURRENT_FRAME_LABEL || key == CURRENT_LABEL) {
        return Ok(match label_getter(game, key)? {
            FrameLabel::Sprite(sprite) => Stored::Sprite(sprite),
            FrameLabel::Label => Stored::Label,
            FrameLabel::Missing => Stored::Missing,
        });
    }
    let level = &mut *game.level;
    level.sprites.push(TriggerSprite::default());
    let sprite = level.sprites.len().saturating_sub(1);
    if key == PROTOTYPE_KEY {
        level.trigger_sprites_prototype = Some(sprite);
        return Ok(Stored::Sprite(sprite));
    }
    if is_accessor && key == VISIBLE {
        store_own(level, VISIBLE_FIELD, sprite);
        return Ok(Stored::Sprite(sprite));
    }
    if is_accessor && key == ON_FRAME_CHANGED {
        store_own(level, FRAME_CHANGED_FIELD, sprite);
        return Err(Stop::Thrown(Site::FrameChangedCall));
    }
    if is_accessor && key == ON_END_REACHED {
        store_own(level, END_REACHED_FIELD, sprite);
        return Ok(Stored::Missing);
    }
    store_own(level, key, sprite);
    Ok(Stored::Sprite(sprite))
}
