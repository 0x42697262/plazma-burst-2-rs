//! The light map's globals ([`pb2_game::contact::State::light_map`]):
//! `light_base` and `light_bitmap`, bitmaps the sampler records by their
//! methods alone, held as there or not; `shadowbmp` with its place,
//! scale, visibility and smoothing; `lamps_sprites`, sprites whose
//! drawing is not modeled, held as there or not; and the cache key.
use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, number, object};
use pb2_game::map_load::lighting::{LampSprite, ShadowBitmap};
use serde_json::{Value, json};

/// The base the light map starts from.
const LIGHT_BASE: &str = "@light_base";

/// The light map being drawn.
const LIGHT_BITMAP: &str = "@light_bitmap";

/// The lamps' light sprites.
const LAMPS_SPRITES: &str = "lamps_sprites";

/// The bitmap that shows the light map.
const SHADOW_BITMAP: &str = "shadowbmp";

/// The map text the cached light map belongs to.
const CACHE_KEY: &str = "@lightmap_cache_key";

/// A sprite that is there: its gradient and outline are display, which
/// the update only draws.
fn recorded_sprite() -> LampSprite {
    LampSprite {
        center: (0.0, 0.0),
        radius: 0.0,
        ratios: Vec::new(),
        alphas: Vec::new(),
        outline: Vec::new(),
    }
}

/// `shadowbmp` as recorded; `None` where it is not an object.
fn load_shadow(value: &Value) -> ReplayResult<Option<ShadowBitmap>> {
    if !value.is_object() {
        return Ok(None);
    }
    let fields = object(value)?;
    let read = |key: &str| -> ReplayResult<f64> {
        number(
            fields
                .get(key)
                .ok_or_else(|| format!("shadowbmp with no {key}"))?,
        )
    };
    let flag = |key: &str| fields.get(key).and_then(Value::as_bool).unwrap_or(false);
    Ok(Some(ShadowBitmap {
        smoothing: flag("smoothing"),
        shown: true,
        visible: flag("visible"),
        position_horizontal: read("position_horizontal")?,
        position_vertical: read("position_vertical")?,
        scale_x: read("scale_x")?,
        scale_y: read("scale_y")?,
        updated: false,
    }))
}

/// Load global `key` where it is one of the light map's; `false` for
/// another key.
pub(crate) fn load(game: &mut Game, key: &str, value: &Value) -> ReplayResult<bool> {
    let light_map = &mut game.state.light_map;
    match key {
        LIGHT_BASE => light_map.light_base = value.is_object(),
        LIGHT_BITMAP => light_map.light_bitmap = value.is_object(),
        LAMPS_SPRITES => {
            light_map.lamps_sprites = value
                .as_array()
                .ok_or("lamps_sprites")?
                .iter()
                .map(|sprite| sprite.is_object().then(recorded_sprite))
                .collect();
        }
        SHADOW_BITMAP => light_map.shadow_bitmap = load_shadow(value)?,
        CACHE_KEY => {
            light_map.lightmap_cache_key = value.as_str().map(str::to_owned);
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// Global `key` after the call where it is one of the light map's: the
/// bitmaps as recorded (a disposed bitmap keeps its methods), the sprites
/// as recorded or, once dropped, an empty array, `shadowbmp` with its
/// smoothing read back, and the cache key.
pub(crate) fn dump(game: &Game, key: &str, before: &Value) -> Option<Value> {
    let light_map = &game.state.light_map;
    match key {
        LIGHT_BASE | LIGHT_BITMAP => Some(before.clone()),
        LAMPS_SPRITES => Some(dumped_sprites(light_map.lamps_sprites.is_empty(), before)),
        SHADOW_BITMAP => {
            let mut shadow = before.clone();
            if let (Some(fields), Some(made)) =
                (shadow.as_object_mut(), light_map.shadow_bitmap.as_ref())
            {
                fields.insert("smoothing".to_owned(), json!(made.smoothing));
            }
            Some(shadow)
        }
        CACHE_KEY => Some(
            light_map
                .lightmap_cache_key
                .as_ref()
                .map_or(Value::Null, |text| json!(text)),
        ),
        _ => None,
    }
}

/// The sprites as recorded, or an empty array once they were dropped.
fn dumped_sprites(is_dropped: bool, before: &Value) -> Value {
    if is_dropped {
        json!([])
    } else {
        before.clone()
    }
}
