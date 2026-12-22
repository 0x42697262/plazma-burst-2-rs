//! The display writes of the frame that this crate sends as events: a
//! recorded display field may change only where an event of the frame
//! writes it, and it is checked against that event where the event
//! carries the value.

use pb2_game::contact::{Event, Events};
use pb2_game::effect::EffectClass;
use serde_json::{Map, Value};

/// The parts of a character's clip that the redraw (`RedrawCharacter`)
/// and the skin animation (`AnimateSkin`) place: the gui, limb and body
/// clips and the skin's parts, time and flag; display only.
const CHARACTER_PARTS: [&str; 11] = [
    "gui",
    "arm1",
    "arm2",
    "leg1",
    "leg2",
    "toe",
    "body",
    "head",
    "$еТMТН",
    "$оНeMТ",
    "$рAТTе",
];

/// Take the expected value of every display field an event of the frame
/// writes: the layers' position from [`Event::PlaceLayers`], a clip's
/// `interpolation_data` whose newest sample has the time of an
/// interpolation event, and a character's parts after its redraw.
pub(crate) fn apply_display(
    events: &Events,
    input: &Map<String, Value>,
    actual: &mut Value,
    expected: &Value,
) {
    count_children(events, input, actual);
    let mut times = Vec::new();
    let mut redrawn = Vec::new();
    for event in &events.0 {
        match *event {
            Event::PlaceLayers(horizontal, vertical, time) => {
                times.push(time);
                for layer in ["graphics_3d", "graphics_3d_front"] {
                    if let Some(fields) = actual.get_mut(layer).and_then(Value::as_object_mut) {
                        fields.insert("position_horizontal".to_owned(), hex(horizontal));
                        fields.insert("position_vertical".to_owned(), hex(vertical));
                    }
                }
            }
            Event::InterpolateTriggerClips(time)
            | Event::FlareInterpolation(_, time)
            | Event::InterpolateEffect(_, time) => {
                times.push(time);
            }
            Event::RedrawCharacter(character, time) => {
                times.push(time);
                redrawn.push(character);
            }
            Event::AnimateSkin(character, _) => redrawn.push(character),
            _ => {}
        }
    }
    take_interpolation(actual, expected, &times);
    let (Some(characters), Some(wanted)) = (
        actual.get_mut("mens").and_then(Value::as_array_mut),
        expected.get("mens").and_then(Value::as_array),
    ) else {
        return;
    };
    for (slot, (character, after)) in characters.iter_mut().zip(wanted).enumerate() {
        let is_redrawn = redrawn
            .iter()
            .any(|found| found.to_bits() == index_bits(slot));
        let (Some(fields), Some(after)) = (character.as_object_mut(), after.as_object()) else {
            continue;
        };
        if !is_redrawn {
            continue;
        }
        for part in CHARACTER_PARTS {
            if let Some(found) = after.get(part) {
                fields.insert(part.to_owned(), found.clone());
            }
        }
    }
}

/// The bits of an index as a number.
fn index_bits(slot: usize) -> u64 {
    u32::try_from(slot).map_or(u64::MAX, |found| f64::from(found).to_bits())
}

fn hex(value: f64) -> Value {
    Value::String(format!("{:016x}", value.to_bits()))
}

/// Every `interpolation_data` that differs and whose newest sample has
/// the time of one of `times` takes its expected value.
fn take_interpolation(actual: &mut Value, expected: &Value, times: &[f64]) {
    match (actual, expected) {
        (Value::Object(produced), Value::Object(wanted)) => {
            for (key, wanted) in wanted {
                let Some(produced) = produced.get_mut(key) else {
                    continue;
                };
                if key == "interpolation_data" && produced != wanted {
                    let newest = wanted
                        .get(0)
                        .and_then(|sample| sample.get("t"))
                        .and_then(Value::as_str);
                    let is_written = times
                        .iter()
                        .any(|time| newest == Some(format!("{:016x}", time.to_bits()).as_str()));
                    if is_written {
                        *produced = wanted.clone();
                    }
                    continue;
                }
                take_interpolation(produced, wanted, times);
            }
        }
        (Value::Array(produced), Value::Array(wanted)) => {
            for (produced, wanted) in produced.iter_mut().zip(wanted) {
                take_interpolation(produced, wanted, times);
            }
        }
        _ => {}
    }
}

/// The display layers that hold the clips of the frame's effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// `game`.
    Game,
    /// `graphics_3d_front`.
    Front,
}

impl Layer {
    /// The recorded name of the layer.
    fn name(self) -> &'static str {
        match self {
            Self::Game => "game",
            Self::Front => "graphics_3d_front",
        }
    }
}

/// Effect kinds whose clip `effect` adds to `game` (frame2.js:6146–6597):
/// blood 0, bubble 2, splash 3, blood sprite 10 and the spawn text 20;
/// every other kind goes to `graphics_3d_front`.
const GAME_EFFECT_KINDS: [f64; 5] = [0.0, 2.0, 3.0, 10.0, 20.0];

/// The layer of an effect clip by its class.
fn class_layer(class: EffectClass) -> Layer {
    match class {
        EffectClass::Blood
        | EffectClass::Bubble
        | EffectClass::Splash
        | EffectClass::BloodSprite
        | EffectClass::SpawnText => Layer::Game,
        EffectClass::Spark
        | EffectClass::FireExplosion
        | EffectClass::Rail
        | EffectClass::RailTarget
        | EffectClass::FireSpark
        | EffectClass::Metal
        | EffectClass::BfgExplosion
        | EffectClass::Cinetic
        | EffectClass::Teleport
        | EffectClass::UnderwaterExplosion
        | EffectClass::PlasmaExplosion
        | EffectClass::Rail2
        | EffectClass::PlasmaBarExplosion
        | EffectClass::AltBlood
        | EffectClass::Rail3
        | EffectClass::Rail4
        | EffectClass::Rail5
        | EffectClass::Rail6 => Layer::Front,
    }
}

/// The layer of an effect clip by the bits of its kind.
fn kind_layer(bits: u64) -> Layer {
    let is_game = GAME_EFFECT_KINDS
        .iter()
        .any(|found| found.to_bits() == bits);
    if is_game {
        return Layer::Game;
    }
    Layer::Front
}

/// The layer of each effect slot recorded before the frame.
fn recorded_effect_layers(input: &Map<String, Value>) -> Vec<Option<Layer>> {
    let Some(slots) = input.get("ef").and_then(Value::as_array) else {
        return Vec::new();
    };
    slots
        .iter()
        .map(|slot| {
            let kind = slot.get("$1еp1А").and_then(Value::as_str)?;
            let bits = u64::from_str_radix(kind, 16).ok()?;
            Some(kind_layer(bits))
        })
        .collect()
}

/// `numChildren` of `game` and `graphics_3d_front` after the clips the
/// frame's events add and remove: [`Event::Effect`] adds its clip to the
/// layer of its class, [`Event::RemoveEffect`] removes the clip of its
/// slot from that clip's layer.
fn count_children(events: &Events, input: &Map<String, Value>, actual: &mut Value) {
    let mut slots = recorded_effect_layers(input);
    let mut changes = [0_i32; 2];
    let mut change = |layer: Layer, step: i32| {
        let position = match layer {
            Layer::Game => 0,
            Layer::Front => 1,
        };
        if let Some(count) = changes.get_mut(position) {
            *count += step;
        }
    };
    for event in &events.0 {
        match event {
            Event::Effect(index, clip) => {
                let layer = class_layer(clip.class);
                change(layer, 1);
                if let Some(position) = pb2_game::atom::slot(*index) {
                    if slots.len() <= position {
                        slots.resize(position + 1, None);
                    }
                    if let Some(found) = slots.get_mut(position) {
                        *found = Some(layer);
                    }
                }
            }
            Event::RemoveEffect(index) => {
                let removed = pb2_game::atom::slot(*index)
                    .and_then(|position| slots.get_mut(position))
                    .and_then(Option::take);
                if let Some(layer) = removed {
                    change(layer, -1);
                }
            }
            _ => {}
        }
    }
    for (layer, step) in [(Layer::Game, changes[0]), (Layer::Front, changes[1])] {
        if step == 0 {
            continue;
        }
        let count = actual
            .get_mut(layer.name())
            .and_then(Value::as_object_mut)
            .and_then(|fields| fields.get_mut("num_children"));
        if let Some(count) = count {
            let before = count
                .as_str()
                .and_then(|text| u64::from_str_radix(text, 16).ok())
                .map(f64::from_bits);
            if let Some(before) = before {
                *count = hex(before + f64::from(step));
            }
        }
    }
}
