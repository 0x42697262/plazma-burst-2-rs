//! `update_lightmap`, which draws the lamps' sprites into the light map,
//! and the end of `LoadMap`'s light block that makes `shadowbmp` and shows
//! it (frame2.js:14201–14241). The pixels are screen output,
//! [`LightEvent`]s; the globals the update writes (`i4`, `optimalupd`,
//! the cache and `lamps_sprites`) are kept, and so are its clock reads and
//! deadline checks.
use crate::atom::slot;
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::Level;
use crate::map_load::lighting::{LightEvent, ShadowBitmap};
use crate::map_load::prologue::check_deadline;
use crate::map_load::stop_address;
use crate::projectile::put;
use alloc::string::String;
use alloc::vec::Vec;

/// The milliseconds an update may take for later updates to run, in
/// multiplayer and in single player.
///
/// Original: literals in `$IpорHр`, game/scripts/frame2.js:10212–10212
const FAST_UPDATE: (f64, f64) = (50.0, 250.0);

/// A light map step from which the shadows are hidden.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:14227–14227
const HIDDEN_STEP: f64 = 1000.0;

/// `$eOо1О`, the first parameter of `update_lightmap`: the loader forces
/// the update; other callers update only while updates are fast.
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
///
/// Original: `$ееААT`, game/scripts/frame2.js:14201–14241
pub(crate) fn show_light_map(
    state: &mut State,
    level: &mut Level,
    (deadline, date_now): (f64, &mut dyn FnMut() -> f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    level.lighting.shadow_bitmap = Some(ShadowBitmap {
        smoothing: false,
        shown: false,
        visible: true,
        position_horizontal: 0.0,
        position_vertical: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        updated: false,
    });
    stop_address::set(&mut level.stop_address, 1334.0);
    stop_address::note("L-map 1334");
    let map_text = level.map_text.clone();
    update_lightmap(
        state,
        level,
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
    let shadow = level
        .lighting
        .shadow_bitmap
        .as_mut()
        .ok_or(LoadError::Thrown(14220))?;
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

/// Redraw the light map with high quality graphics when forced or while
/// updates are fast: from the cached light map when `cache_key` is the
/// map text it was made for, otherwise from `$lорМ1` with each lamp's
/// sprite whose `lamps_power2` is not 0 (calling the deadline check
/// before each), cached for `cache_key`. An update that is not forced and
/// took too long, or any with low physics, stops later updates and drops
/// the sprites. The local `a` is `undefined`, held as NaN, after a cached
/// redraw.
///
/// # Errors
/// [`LoadError::Thrown`] where the deadline check throws, `$lорМ1`,
/// `$lAрНрH` or `shadowbmp` does not exist, or a lamp's sprite does not
/// (`draw` reads its `x`, 10183); [`LoadError::Unrepresentable`] where a
/// lamp index is not one.
///
/// Original: `$IpорHр`, game/scripts/frame2.js:10155–10231
/// Flash: `UpdateLightmap`, `flash/pb2_re34_fla/MainTimeline.as:11998`
pub(crate) fn update_lightmap(
    state: &mut State,
    level: &mut Level,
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
    let lighting = &level.lighting;
    let is_cached = cache_key == lighting.lightmap_cache_key.as_ref()
        && lighting.lightmap_cache
        && cache_key.is_some_and(|key| !key.is_empty());
    let mut started = f64::NAN;
    if is_cached {
        if !level.lighting.light_bitmap {
            return Err(LoadError::Thrown(10208));
        }
        events.push(MapEvent::Light(LightEvent::LightMapRestored));
    } else {
        level.lighting.lightmap_cache = false;
        started = date_now();
        if !level.lighting.light_base {
            return Err(LoadError::Thrown(10168));
        }
        level.lighting.light_bitmap = true;
        events.push(MapEvent::Light(LightEvent::LightMapCleared));
        draw_lamps(state, level, deadline, &mut *date_now, events)?;
        events.push(MapEvent::Light(LightEvent::LightMapShown));
        let shadow = level
            .lighting
            .shadow_bitmap
            .as_mut()
            .ok_or(LoadError::Thrown(10189))?;
        shadow.updated = true;
        shadow.smoothing = true;
        if let Some(key) = cache_key {
            level.lighting.lightmap_cache = true;
            level.lighting.lightmap_cache_key = Some(key.clone());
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
        state.i4 = 0.0;
        while state.i4 < state.lampstotal {
            let at = slot(state.i4).ok_or(LoadError::Unrepresentable(10226))?;
            put(&mut level.lighting.lamps_sprites, at, None, None)
                .ok_or(LoadError::Unrepresentable(10226))?;
            state.i4 += 1.0;
        }
        level.lighting.lamps_sprites = Vec::new();
    }
    Ok(())
}

/// Whether an update that took `elapsed` milliseconds lets later ones
/// run.
///
/// Original: `$IpорHр`, game/scripts/frame2.js:10212–10212
fn is_fast(elapsed: f64, is_multiplayer: bool) -> bool {
    let (multiplayer, single_player) = FAST_UPDATE;
    if is_multiplayer {
        elapsed < multiplayer
    } else {
        elapsed < single_player
    }
}

/// Each lamp whose `lamps_power2` is not 0 (`undefined` included) has its
/// sprite drawn, after the deadline check when there is one; `i4` is the
/// loop variable. `drawWithQuality` (flash.js:2437) only calls `draw`, so
/// the `catch` that calls `draw` again (10181–10184) throws the same
/// error.
///
/// Original: `$IpорHр`, game/scripts/frame2.js:10169–10185
fn draw_lamps(
    state: &mut State,
    level: &Level,
    deadline: Option<f64>,
    date_now: &mut dyn FnMut() -> f64,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    state.i4 = 0.0;
    while state.i4 < state.lampstotal {
        let at = slot(state.i4).ok_or(LoadError::Unrepresentable(10170))?;
        let power2 = state
            .lamps_power2
            .get(at)
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        if power2 != 0.0 {
            if let Some(time) = deadline {
                check_deadline(state, time, date_now, events)?;
            }
            let has_sprite = level
                .lighting
                .lamps_sprites
                .get(at)
                .is_some_and(Option::is_some);
            if !has_sprite {
                return Err(LoadError::Thrown(10183));
            }
            events.push(MapEvent::Light(LightEvent::LampDrawn(state.i4)));
        }
        state.i4 += 1.0;
    }
    Ok(())
}
