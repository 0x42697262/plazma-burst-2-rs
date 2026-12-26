//! The sprites triggers make by name, `trigger_sprites`, and the one the
//! drawing cases draw into, `overlay_sprite_made`
//! ([`pb2_game::map_load::level::Level::sprites`]): each sprite's place,
//! turn, scales and opacity; the rest of a sprite object is display and
//! keeps its recorded value. A sample copies each object, which drops
//! that `overlay_sprite_made` is one of `trigger_sprites`;
//! `replay-values.ts` adds `overlay_sprite_alias`, the first key in text
//! order of the sprite it is.
use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, hex, is_undefined, number, object};
use pb2_game::map_load::level::TriggerSprite;
use serde_json::{Map, Value, json};

/// The sprites by name.
const SPRITES: &str = "@trigger_sprites";

/// The sprite the drawing cases draw into.
const OVERLAY: &str = "@overlay_sprite_made";

/// The key of `trigger_sprites` whose sprite `overlay_sprite_made` is.
const ALIAS: &str = "overlay_sprite_alias";

/// The kept fields of a sprite, by their recorded names.
const FIELDS: [&str; 6] = [
    "position_horizontal",
    "position_vertical",
    "rotation",
    "scale_x",
    "scale_y",
    "alpha",
];

/// A recorded sprite's kept fields.
fn load_sprite(value: &Value) -> ReplayResult<TriggerSprite> {
    let fields = object(value)?;
    let read = |key: &str| -> ReplayResult<f64> {
        number(
            fields
                .get(key)
                .ok_or_else(|| format!("a sprite with no {key}"))?,
        )
    };
    Ok(TriggerSprite {
        position_horizontal: read("position_horizontal")?,
        position_vertical: read("position_vertical")?,
        rotation: read("rotation")?,
        scale_x: read("scale_x")?,
        scale_y: read("scale_y")?,
        alpha: read("alpha")?,
    })
}

/// The sprite `overlay_sprite_made` is: the one of `trigger_sprites` the
/// alias names, else a sprite of its own.
fn overlay_sprite(
    level: &mut pb2_game::map_load::level::Level,
    recorded: &Value,
    alias: Option<&str>,
) -> ReplayResult<Option<usize>> {
    if let Some(name) = alias {
        return Ok(level
            .trigger_sprites
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, at)| *at));
    }
    level.sprites.push(load_sprite(recorded)?);
    Ok(Some(level.sprites.len() - 1))
}

/// Load both globals from the sample's `input` where `key` is one of
/// them; `false` for another key.
pub(crate) fn load(game: &mut Game, key: &str, input: &Map<String, Value>) -> ReplayResult<bool> {
    if key != SPRITES && key != OVERLAY && key != ALIAS {
        return Ok(false);
    }
    let level = &mut game.level;
    level.sprites = Vec::new();
    level.trigger_sprites = Vec::new();
    if let Some(recorded) = input.get(SPRITES) {
        for (name, sprite) in object(recorded)? {
            level.sprites.push(load_sprite(sprite)?);
            let at = level.sprites.len() - 1;
            level.trigger_sprites.push((name.clone(), at));
        }
    }
    let alias = input.get(ALIAS).and_then(Value::as_str);
    level.overlay_sprite_made = match input.get(OVERLAY) {
        None => None,
        Some(recorded) if is_undefined(recorded) => None,
        Some(recorded) => overlay_sprite(level, recorded, alias)?,
    };
    Ok(true)
}

/// A sprite over its recorded object `recorded`: the kept fields read
/// back.
fn dump_sprite(sprite: &TriggerSprite, recorded: Option<&Value>) -> Value {
    let mut fields = recorded
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let values = [
        sprite.position_horizontal,
        sprite.position_vertical,
        sprite.rotation,
        sprite.scale_x,
        sprite.scale_y,
        sprite.alpha,
    ];
    for (name, value) in FIELDS.iter().zip(values) {
        fields.insert((*name).to_owned(), hex(value));
    }
    Value::Object(fields)
}

/// Both globals after the call over the recorded ones `before` and
/// `after` (each sprite's display fields as the call left them), and the
/// alias.
pub(crate) fn dump(
    game: &Game,
    input: &Map<String, Value>,
    expected: &Map<String, Value>,
    actual: &mut Map<String, Value>,
) {
    if !input.contains_key(SPRITES) && !input.contains_key(OVERLAY) {
        return;
    }
    let level = &game.level;
    let recorded_of = |global: &str, name: Option<&str>| {
        let pick = |map: &Map<String, Value>| {
            let found = map.get(global)?;
            match name {
                Some(name) => found.get(name).cloned(),
                None => Some(found.clone()),
            }
        };
        pick(expected).or_else(|| pick(input))
    };
    if input.contains_key(SPRITES) {
        let mut sprites = Map::new();
        for (name, at) in &level.trigger_sprites {
            if let Some(sprite) = level.sprites.get(*at) {
                let recorded = recorded_of(SPRITES, Some(name));
                sprites.insert(name.clone(), dump_sprite(sprite, recorded.as_ref()));
            }
        }
        actual.insert(SPRITES.to_owned(), Value::Object(sprites));
    }
    let overlay = level
        .overlay_sprite_made
        .and_then(|at| level.sprites.get(at));
    let dumped = match overlay {
        Some(sprite) => dump_sprite(sprite, recorded_of(OVERLAY, None).as_ref()),
        None => json!(["undefined"]),
    };
    actual.insert(OVERLAY.to_owned(), dumped);
    let mut names: Vec<&str> = level
        .trigger_sprites
        .iter()
        .filter(|(_, at)| Some(*at) == level.overlay_sprite_made)
        .map(|(name, _)| name.as_str())
        .collect();
    names.sort_unstable();
    match names.first() {
        Some(name) => {
            actual.insert(ALIAS.to_owned(), json!(name));
        }
        None => {
            actual.remove(ALIAS);
        }
    }
}
