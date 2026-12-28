//! `update_lightmap`, which draws the lamps' sprites into the light map,
//! and the end of `LoadMap`'s light block that makes `shadowbmp` and shows
//! it. The pixels are screen output, [`LightEvent`]s; the globals the
//! update writes (`i4`, `optimalupd`, the cache and `lamps_sprites`) are
//! kept, and so are its clock reads and deadline checks.
use crate::atom::slot;
use crate::contact::{State, js_max, js_min};
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::Level;
use crate::map_load::lighting::{LampSprite, LightEvent, ShadowBitmap};
use crate::map_load::prologue::check_deadline;
use crate::map_load::stop_address;
use crate::projectile::put;
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;

/// The milliseconds an update may take for later updates to run, in
/// multiplayer and in single player.
const FAST_UPDATE: (f64, f64) = (50.0, 250.0);

/// A light map step from which the shadows are hidden.
const HIDDEN_STEP: f64 = 1000.0;

/// `force_redraw`, the first parameter of `update_lightmap`: the loader
/// forces the update; other callers update only while updates are fast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightmapUpdate {
    /// `true`.
    Forced,
    /// `false`.
    WhileFast,
}

/// `shadowbmp` is made for the light map, the light map is updated for
/// the map text with the deadline check, `doorstotal` restored from `i7`,
/// and `shadowbmp` shown at the light map's place and scale, hidden when
/// the step is [`HIDDEN_STEP`] or more.
///
/// # Errors
/// As [`update_lightmap`].
pub(crate) fn show_light_map(
    state: &mut State,
    level: &mut Level,
    (deadline, date_now): (f64, &mut dyn FnMut() -> f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    state.light_map.shadow_bitmap = Some(ShadowBitmap {
        smoothing: false,
        shown: false,
        visible: true,
        position_horizontal: 0.0,
        position_vertical: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        updated: false,
    });
    events.push(MapEvent::Light(LightEvent::ShadowBitmapMade));
    stop_address::set(&mut level.stop_address, 1334.0);
    stop_address::note("L-map 1334");
    let map_text = level.map_text.clone();
    update_lightmap(
        state,
        (LightmapUpdate::Forced, Some(&map_text)),
        (Some(deadline), date_now),
        events,
    )?;
    stop_address::set(&mut level.stop_address, 1335.0);
    stop_address::note("L-map 1335");
    state.doorstotal = state.i7;
    stop_address::set(&mut level.stop_address, 1336.0);
    stop_address::note("L-map 1336");
    let step = level.step_size;
    let shadow = state
        .light_map
        .shadow_bitmap
        .as_mut()
        .ok_or(LoadError::Thrown(Site::ShowLightMap))?;
    shadow.smoothing = true;
    stop_address::set(&mut level.stop_address, 1337.0);
    stop_address::note("L-map 1337");
    shadow.shown = true;
    if step >= HIDDEN_STEP {
        shadow.visible = false;
    }
    stop_address::set(&mut level.stop_address, 1338.0);
    stop_address::note("L-map 1338");
    shadow.position_horizontal = state.g_minx;
    shadow.position_vertical = state.g_miny;
    shadow.scale_x = step;
    shadow.scale_y = step;
    stop_address::set(&mut level.stop_address, 1339.0);
    stop_address::note("L-map 1339");
    shadow.smoothing = true;
    events.push(MapEvent::Light(LightEvent::ShadowBitmapShown(*shadow)));
    Ok(())
}

/// `update_lightmap(force_redraw, cache_key, deadline_check)`: redraw the
/// light map with high quality graphics when forced or while updates are
/// fast: from the cached light map when `cache_key` is the map text it was
/// made for, otherwise from a clone of `light_base` with each lamp's sprite
/// whose `lamps_power2` is not 0 (calling the deadline check before each,
/// where there is one), cached for `cache_key`. An update that is not
/// forced and took too long, or any with low physics, stops later updates,
/// disposes of `light_base` (its canvas goes, so a later clone throws) and
/// drops the sprites. The local `a` is `undefined`, held as NaN, after a
/// cached redraw. The loader forces it with the map text and its deadline;
/// a lamp switched on or off asks for it with neither (`null`), so the
/// cache is never used.
///
/// # Errors
/// [`LoadError::Thrown`] where the deadline check throws, `light_bitmap`,
/// `shadowbmp` or the canvas of `light_base` does not exist, or a lamp's
/// sprite does not (`draw` reads its `x`) or its gradient cannot be made;
/// [`LoadError::Unrepresentable`]
/// where a lamp index is not one.
pub(crate) fn update_lightmap(
    state: &mut State,
    (update, cache_key): (LightmapUpdate, Option<&String>),
    (deadline, date_now): (Option<f64>, &mut dyn FnMut() -> f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let is_forced = update == LightmapUpdate::Forced;
    if !(is_forced || state.optimalupd) {
        return Ok(());
    }
    if !state.hq {
        return Ok(());
    }
    let is_cached = cache_key == state.light_map.lightmap_cache_key.as_ref()
        && state.lightmap_cache
        && cache_key.is_some_and(|key| !key.is_empty());
    let mut started = f64::NAN;
    if is_cached {
        if !state.light_map.light_bitmap {
            return Err(LoadError::Thrown(Site::UpdateLightmap1));
        }
        events.push(MapEvent::Light(LightEvent::LightMapRestored));
    } else {
        state.lightmap_cache = false;
        started = date_now();
        if !state.light_map.light_base {
            return Err(LoadError::Thrown(Site::UpdateLightmap2));
        }
        state.light_map.light_bitmap = true;
        events.push(MapEvent::Light(LightEvent::LightMapCleared));
        draw_lamps(state, deadline, &mut *date_now, events)?;
        events.push(MapEvent::Light(LightEvent::LightMapShown));
        let shadow = state
            .light_map
            .shadow_bitmap
            .as_mut()
            .ok_or(LoadError::Thrown(Site::UpdateLightmap3))?;
        shadow.updated = true;
        shadow.smoothing = true;
        if let Some(key) = cache_key {
            state.lightmap_cache = true;
            state.light_map.lightmap_cache_key = Some(key.clone());
            events.push(MapEvent::Light(LightEvent::LightMapCached));
        }
    }
    let is_optimal = if is_forced {
        true
    } else {
        is_fast(date_now() - started, state.mp_mode)
    };
    state.optimalupd = is_optimal;
    if state.lite_phys {
        state.optimalupd = false;
    }
    if !state.optimalupd {
        let took = date_now() - started;
        events.push(MapEvent::Light(LightEvent::LightMapAbandoned(took)));
        state.light_map.light_base = false;
        state.i4 = 0.0;
        while state.i4 < state.lampstotal {
            let at = slot(state.i4).ok_or(LoadError::Unrepresentable(Site::UpdateLightmap4))?;
            put(&mut state.light_map.lamps_sprites, at, None, None)
                .ok_or(LoadError::Unrepresentable(Site::UpdateLightmap4))?;
            state.i4 += 1.0;
        }
        state.light_map.lamps_sprites = Vec::new();
    }
    Ok(())
}

/// Whether an update that took `elapsed` milliseconds lets later ones
/// run.
fn is_fast(elapsed: f64, is_multiplayer: bool) -> bool {
    let (multiplayer, single_player) = FAST_UPDATE;
    if is_multiplayer {
        elapsed < multiplayer
    } else {
        elapsed < single_player
    }
}

/// Whether a lamp sprite's graphics draw: their bounds, grown from the
/// origin by `Math.min` and `Math.max` over the outline's points (`NaN`
/// once a point is), are not a point.
#[expect(clippy::float_cmp, reason = "The graphics compare exactly")]
fn draws_outline(sprite: &LampSprite) -> bool {
    let (left, top, right, bottom) = sprite.outline.iter().fold(
        (0.0, 0.0, 0.0, 0.0),
        |(left, top, right, bottom), (horizontal, vertical)| {
            (
                js_min(left, *horizontal),
                js_min(top, *vertical),
                js_max(right, *horizontal),
                js_max(bottom, *vertical),
            )
        },
    );
    !(left == right && top == bottom)
}

/// Whether `createRadialGradient` takes the sprite's gradient: its center
/// and radius finite numbers, the radius not negative.
fn has_gradient_arguments(sprite: &LampSprite) -> bool {
    let (horizontal, vertical) = sprite.center;
    horizontal.is_finite()
        && vertical.is_finite()
        && sprite.radius.is_finite()
        && sprite.radius >= 0.0
}

/// Each lamp whose `lamps_power2` is not 0 (`undefined` included) has its
/// sprite drawn, after the deadline check when there is one; `i4` is the
/// loop variable. `drawWithQuality` only calls `draw`, so the `catch`
/// that calls `draw` again throws the same error: a sprite whose graphics
/// draw with a center or radius `createRadialGradient` refuses (a lamp of
/// no `power`, `NaN`, or a negative one) throws there.
fn draw_lamps(
    state: &mut State,
    deadline: Option<f64>,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    state.i4 = 0.0;
    while state.i4 < state.lampstotal {
        let at = slot(state.i4).ok_or(LoadError::Unrepresentable(Site::DrawLamps1))?;
        let power2 = state
            .lamps_power2
            .get(at)
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        if power2 != 0.0 {
            if let Some(time) = deadline {
                check_deadline(state, time, date_now, events)?;
            }
            let Some(Some(sprite)) = state.light_map.lamps_sprites.get(at) else {
                return Err(LoadError::Thrown(Site::DrawLamps2));
            };
            if draws_outline(sprite) && !has_gradient_arguments(sprite) {
                return Err(LoadError::Thrown(Site::LampGradientArguments));
            }
            events.push(MapEvent::Light(LightEvent::LampDrawn(
                state.i4,
                sprite.clone(),
            )));
        }
        state.i4 += 1.0;
    }
    Ok(())
}
