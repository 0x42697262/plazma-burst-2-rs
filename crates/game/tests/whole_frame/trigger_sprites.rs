//! The sprites triggers make by name, `trigger_sprites`, and the one the
//! drawing cases draw into, `overlay_sprite_made`
//! ([`pb2_game::map_load::level::Level::sprites`]): each sprite's place,
//! turn, scales and opacity; the rest of a sprite object is display and
//! keeps its recorded value. A sample copies each object, which drops
//! that `overlay_sprite_made` is one of `trigger_sprites`;
//! `replay-values.ts` adds `overlay_sprite_alias`, the first key in text
//! order of the sprite it is. Where case 383 made a sprite the object's
//! prototype, the sampler lists that sprite's properties (and its class's
//! methods) among the object's: its kept fields load the prototype sprite,
//! and the keys whose value is no sprite are not keys of the object.
use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, hex, is_undefined, number, object};
use pb2_game::map_load::level::TriggerSprite;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The table `replay-values.ts` renames every recorded object key by:
/// the identifiers of the game to their Rust names.
const NAMES_TABLE: &str = "names/map.jsonl";

/// The keys `replay-values.ts` renames besides its table
/// (`contactNames`) that a map could give a sprite.
const CONTACT_NAMES: [(&str, &str); 4] = [
    ("u", "horizontal_contact"),
    ("v", "vertical_contact"),
    ("x", "position_horizontal"),
    ("y", "position_vertical"),
];

/// The recorded key of each own key of `trigger_sprites` that
/// `replay-values.ts` renames, read once.
fn renamed_keys() -> &'static BTreeMap<String, String> {
    static TABLE: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(NAMES_TABLE);
        let mut table: BTreeMap<String, String> = std::fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .filter_map(|row| serde_json::from_str::<Value>(row).ok())
            .filter_map(|row| {
                let key = row.get("obfuscated")?.as_str()?.to_owned();
                let name = row.get("rust")?.as_str()?.to_owned();
                Some((key, name))
            })
            .collect();
        for (key, name) in CONTACT_NAMES {
            table.insert(key.to_owned(), name.to_owned());
        }
        table
    })
}

/// The key a sample records for the own key `key`.
pub(crate) fn recorded_key(key: &str) -> String {
    renamed_keys()
        .get(key)
        .cloned()
        .unwrap_or_else(|| key.to_owned())
}

/// The own key a sample recorded as `recorded`: the first plain key (no
/// obfuscated `$` identifier, which no map names) the table renames to it,
/// else itself.
pub(crate) fn own_key(recorded: &str) -> String {
    renamed_keys()
        .iter()
        .find(|(key, name)| *name == recorded && !key.starts_with('$'))
        .map_or_else(|| recorded.to_owned(), |(key, _)| key.clone())
}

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

/// The keys the trigger scope's sampler skips on a display object
/// (tools/oracle/physics-scope.ts `displaySkipped`), which
/// `trigger_sprites` is once its prototype is a sprite.
const DISPLAY_SKIPPED: [&str; 17] = [
    "parent",
    "children",
    "graphics",
    "draw_operations",
    "bounds",
    "bitmap",
    "bitmapData",
    "bitmap_data",
    "contentLoaderInfo",
    "transform",
    "colorTransform",
    "matrix",
    "filters",
    "soundTransform",
    "blending",
    "_onEndReached",
    "onEndReached",
];

/// The accessor the sampler reads as the field `_visible` it returns.
const VISIBLE: &str = "visible";

/// The field the accessor [`VISIBLE`] reads.
const VISIBLE_FIELD: &str = "_visible";

/// Whether a recorded value is a sprite: an object with its kept fields.
fn is_sprite(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|found| found.contains_key(FIELDS[0]))
}

/// A recorded sprite's kept fields; the sampler does not record its
/// layer (`parent`).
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
        parent: None,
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
    level.trigger_sprites_prototype = None;
    level.trigger_sprites_labels = None;
    if let Some(recorded) = input.get(SPRITES) {
        let fields = object(recorded)?;
        let has_prototype = fields
            .get(FIELDS[0])
            .is_some_and(crate::whole_frame::values::is_number);
        for (name, sprite) in fields {
            let is_read_through_getter =
                has_prototype && name == VISIBLE && fields.get(VISIBLE_FIELD) == Some(sprite);
            if !is_sprite(sprite) || is_read_through_getter {
                continue;
            }
            level.sprites.push(load_sprite(sprite)?);
            let at = level.sprites.len() - 1;
            level.trigger_sprites.push((own_key(name), at));
        }
        if has_prototype {
            level.sprites.push(load_sprite(recorded)?);
            level.trigger_sprites_prototype = Some(level.sprites.len() - 1);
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

/// The keys the sampler read through the prototype sprite of
/// `trigger_sprites` (it lists the data properties of an object's
/// prototypes too): the kept fields from the prototype sprite, `visible`
/// as the own `_visible` its getter reads, the rest (display and the
/// class's methods, never a sprite) as recorded.
fn inherited_keys(
    prototype: &TriggerSprite,
    expected: &Map<String, Value>,
    sprites: &mut Map<String, Value>,
) {
    let Some(recorded) = expected.get(SPRITES).and_then(Value::as_object) else {
        return;
    };
    let kept = dump_sprite(prototype, None);
    if !sprites.contains_key(VISIBLE)
        && let Some(own) = sprites.get(VISIBLE_FIELD).cloned()
    {
        sprites.insert(VISIBLE.to_owned(), own);
    }
    for (key, value) in recorded {
        if sprites.contains_key(key) || is_sprite(value) {
            continue;
        }
        let read = kept.get(key).cloned().unwrap_or_else(|| value.clone());
        sprites.insert(key.clone(), read);
    }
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
        let is_display = level.trigger_sprites_prototype.is_some();
        for (name, at) in &level.trigger_sprites {
            if is_display && DISPLAY_SKIPPED.contains(&name.as_str()) {
                continue;
            }
            if let Some(sprite) = level.sprites.get(*at) {
                let key = recorded_key(name);
                let recorded = recorded_of(SPRITES, Some(&key));
                sprites.insert(key, dump_sprite(sprite, recorded.as_ref()));
            }
        }
        if let Some(prototype) = level
            .trigger_sprites_prototype
            .and_then(|at| level.sprites.get(at))
        {
            inherited_keys(prototype, expected, &mut sprites);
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

/// The own keys a call added to `trigger_sprites`: the sampler lists
/// every own key of that object on every object it records
/// (`ownKeysOf`), so at the call's exit it records these keys of other
/// objects too, which their recorded input lacks. Each object of
/// `actual` but `trigger_sprites` takes the recorded value of such a key
/// where it has none: it is display or a value the replay loaded without.
pub(crate) fn apply_keys_listed_at_exit(
    input: &Map<String, Value>,
    wanted: &Value,
    actual: &mut Value,
) {
    let before = input.get(SPRITES).and_then(Value::as_object);
    let Some(after) = wanted.get(SPRITES).and_then(Value::as_object) else {
        return;
    };
    let added: Vec<&String> = after
        .keys()
        .filter(|key| !before.is_some_and(|found| found.contains_key(*key)))
        .collect();
    if added.is_empty() {
        return;
    }
    let Some(globals) = actual.as_object_mut() else {
        return;
    };
    for (name, value) in globals.iter_mut() {
        if name == SPRITES {
            continue;
        }
        if let Some(recorded) = wanted.get(name) {
            copy_listed_keys(&added, recorded, value);
        }
    }
}

/// [`apply_keys_listed_at_exit`] in one recorded value and its replay.
fn copy_listed_keys(added: &[&String], recorded: &Value, value: &mut Value) {
    match (recorded, value) {
        (Value::Object(wanted), Value::Object(produced)) => {
            for key in added {
                if let Some(found) = wanted.get(key.as_str())
                    && !produced.contains_key(key.as_str())
                {
                    produced.insert((*key).clone(), found.clone());
                }
            }
            for (key, child) in produced.iter_mut() {
                if let Some(found) = wanted.get(key) {
                    copy_listed_keys(added, found, child);
                }
            }
        }
        (Value::Array(wanted), Value::Array(produced)) => {
            for (found, child) in wanted.iter().zip(produced.iter_mut()) {
                copy_listed_keys(added, found, child);
            }
        }
        _ => {}
    }
}
