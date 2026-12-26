//! The effect slots `ef` of the whole frame: each slot is `null` or a
//! clip, loaded into [`EffectClip`] with the numbers `effect` sets and the
//! effect loop reads, and dumped back over the recorded clip. A slot the
//! frame fills anew ([`Event::EffectPlaced`]) takes the properties this crate
//! does not model from the clip recorded after the frame, any other from
//! the clip recorded before it. A clip whose `effect` threw before its
//! kind was set ([`Event::EffectPlaced`] alone) has no kind, `life` or
//! rate, and cannot be loaded: its class is known only from its kind.

use crate::whole_frame::values::{ReplayResult, field, flag, hex, number};
use pb2_game::contact::{Event, Events};
use pb2_game::effect::{EffectClass, EffectClip};
use serde_json::{Map, Value};

/// The class of an effect clip by its kind.
fn effect_class(kind: f64) -> ReplayResult<EffectClass> {
    let classes = [
        EffectClass::Blood,
        EffectClass::Spark,
        EffectClass::Bubble,
        EffectClass::Splash,
        EffectClass::FireExplosion,
        EffectClass::Rail,
        EffectClass::RailTarget,
        EffectClass::FireSpark,
        EffectClass::Metal,
        EffectClass::Metal,
        EffectClass::BloodSprite,
        EffectClass::BfgExplosion,
        EffectClass::BfgExplosion,
        EffectClass::Cinetic,
        EffectClass::Teleport,
        EffectClass::UnderwaterExplosion,
        EffectClass::PlasmaExplosion,
        EffectClass::Rail2,
        EffectClass::PlasmaBarExplosion,
        EffectClass::AltBlood,
        EffectClass::SpawnText,
        EffectClass::Rail3,
        EffectClass::Rail4,
        EffectClass::Rail5,
        EffectClass::Rail6,
    ];
    let position = pb2_game::atom::slot(kind).ok_or("effect kind")?;
    Ok(*classes.get(position).ok_or("effect kind")?)
}

/// Properties of a recorded clip this loader does not read yet: a color
/// transform and the child `expl`. A clip that has one fails to load
/// rather than lose it.
const NOT_LOADED: [&str; 2] = ["transform", "expl"];

/// A spawn text's text clip, of which its text `_htmlText` and its
/// `alpha` are loaded.
const TEXT_CLIP: &str = "msgtext";

/// The text and alpha of a spawn text's text clip, `None` and 1 where
/// the clip has none.
fn text_clip(recorded: &Value) -> ReplayResult<(Option<String>, f64)> {
    let Some(text_clip) = recorded.get(TEXT_CLIP) else {
        return Ok((None, 1.0));
    };
    let text = text_clip
        .get("_htmlText")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let alpha = number(field(text_clip, "alpha")?)?;
    Ok((text, alpha))
}

/// An optional number property of a recorded clip.
fn clip_number(recorded: &Value, key: &str) -> ReplayResult<Option<f64>> {
    recorded.get(key).map(number).transpose()
}

/// A recorded effect slot: `null`, or a clip.
pub(crate) fn load_clip(recorded: &Value) -> ReplayResult<Option<EffectClip>> {
    if recorded.is_null() {
        return Ok(None);
    }
    for key in NOT_LOADED {
        if recorded.get(key).is_some() {
            return Err(format!("effect clip property {key} is not loaded yet").into());
        }
    }
    let kind = clip_number(recorded, "@kind")?;
    let class = effect_class(kind.ok_or("a half-made effect clip records no kind, so no class")?)?;
    let total_frames = number(field(recorded, "total_frames")?)?;
    let assembled = pb2_game::effect::assembled_total_frames(class).ok_or("part not loaded")?;
    if class != EffectClass::SpawnText && total_frames.to_bits() != assembled.to_bits() {
        return Err(
            format!("{class:?} records {total_frames} frames, its part has {assembled}").into(),
        );
    }
    let (text, text_alpha) = text_clip(recorded)?;
    Ok(Some(EffectClip {
        class,
        typ: number(field(recorded, "typ")?)?,
        float_frame: clip_number(recorded, "float_frame")?,
        rotation: number(field(recorded, "rotation")?)?,
        scale_x: number(field(recorded, "scale_x")?)?,
        scale_y: number(field(recorded, "scale_y")?)?,
        alpha: number(field(recorded, "alpha")?)?,
        blending: clip_number(recorded, "blending")?.unwrap_or(NORMAL_BLENDING),
        tint: None,
        start: None,
        framespeed: clip_number(recorded, "framespeed")?,
        life: clip_number(recorded, "life")?,
        position_horizontal: number(field(recorded, "position_horizontal")?)?,
        position_vertical: number(field(recorded, "position_vertical")?)?,
        kind,
        frame_rate: clip_number(recorded, "@frame_rate")?,
        tox: clip_number(recorded, "tox")?,
        toy: clip_number(recorded, "toy")?,
        toang: clip_number(recorded, "toang")?,
        total_frames,
        attached: clip_number(recorded, "attached")?,
        text,
        text_alpha,
        visible: flag(field(recorded, "visible")?)?,
        current_frame: number(field(recorded, "current_frame")?)?,
        has_expl: false,
    }))
}

/// `Blending.NORMAL`, a clip's blend mode when the sampler records
/// none.
const NORMAL_BLENDING: f64 = 1.0;

/// The modeled properties of a clip by recorded name; `None` for a
/// property `effect` leaves `undefined`.
fn modeled(clip: &EffectClip) -> Vec<(&'static str, Option<Value>)> {
    let optional = |value: Option<f64>| value.map(hex);
    vec![
        ("@kind", optional(clip.kind)),
        ("typ", Some(hex(clip.typ))),
        ("float_frame", optional(clip.float_frame)),
        ("rotation", Some(hex(clip.rotation))),
        ("scale_x", Some(hex(clip.scale_x))),
        ("scale_y", Some(hex(clip.scale_y))),
        ("alpha", Some(hex(clip.alpha))),
        ("framespeed", optional(clip.framespeed)),
        ("life", optional(clip.life)),
        ("position_horizontal", Some(hex(clip.position_horizontal))),
        ("position_vertical", Some(hex(clip.position_vertical))),
        ("@frame_rate", optional(clip.frame_rate)),
        ("tox", optional(clip.tox)),
        ("toy", optional(clip.toy)),
        ("toang", optional(clip.toang)),
        ("total_frames", Some(hex(clip.total_frames))),
        ("attached", optional(clip.attached)),
        ("visible", Some(Value::Bool(clip.visible))),
        ("_visible", Some(Value::Bool(clip.visible))),
        ("current_frame", Some(hex(clip.current_frame))),
    ]
}

/// A clip after the frame: its modeled properties over `base`, the
/// recorded clip its other properties come from.
fn clip_json(clip: &EffectClip, base: Option<&Value>) -> Value {
    let mut fields = base
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_else(Map::new);
    for (key, value) in modeled(clip) {
        match value {
            Some(found) => {
                fields.insert(key.to_owned(), found);
            }
            None => {
                fields.remove(key);
            }
        }
    }
    if let Some(text_clip) = fields.get_mut(TEXT_CLIP).and_then(Value::as_object_mut) {
        text_clip.insert("alpha".to_owned(), hex(clip.text_alpha));
        if let Some(text) = &clip.text {
            text_clip.insert("_htmlText".to_owned(), Value::String(text.clone()));
        }
    }
    Value::Object(fields)
}

/// The slots `ef` after the frame.
pub(crate) fn dump_clips(
    slots: &[Option<EffectClip>],
    before: &Value,
    after: &Value,
    events: &Events,
) -> ReplayResult<Value> {
    let before = before.as_array().ok_or("ef before")?;
    let after = after.as_array().ok_or("ef after")?;
    let mut dumped = Vec::new();
    for (position, found) in slots.iter().enumerate() {
        let Some(clip) = found else {
            dumped.push(Value::Null);
            continue;
        };
        let is_new = events.0.iter().any(|event| match event {
            Event::EffectPlaced(index, _) => pb2_game::atom::slot(*index) == Some(position),
            _ => false,
        });
        let base = if is_new {
            after.get(position)
        } else {
            before.get(position)
        };
        dumped.push(clip_json(clip, base));
    }
    Ok(Value::Array(dumped))
}
