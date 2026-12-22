//! A barrel's clip and `create_barrel`, which makes its four atoms and
//! six constraints.
use crate::atom::{Barrel, World, slot};
use crate::constraint::{Link, connect};
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::{BarrelRecord, Level, MapText};
use crate::projectile::{PointShape, create_point, put};
use alloc::vec::Vec;
use pb2_js_number::js_sqrt;

/// Glass pieces of a barrel clip.
///
/// Original: literal in `AssembleBarrelMovieClip`, game/scripts/spritesheets.js:1820–1820
const GLASS_PIECES: u32 = 10;

/// The glass pieces of a barrel clip, placed when the clip is made
/// (game/scripts/flash.js:206–210): each piece draws its horizontal, then
/// its vertical offset. The rest of the assembly (spritesheets.js:1794–1819,
/// 1830–1842) picks sprite parts and hides them; it is shown by the event
/// and draws nothing.
///
/// # Errors
/// [`LoadError::Unrepresentable`] when the random draws run out.
///
/// Original: `AssembleBarrelMovieClip`, game/scripts/spritesheets.js:1820–1829
pub(crate) fn make_barrel_clip(
    state: &mut State,
    index: f64,
    events: &mut Vec<MapEvent>,
) -> Result<Vec<(f64, f64)>, LoadError> {
    let mut offsets = Vec::new();
    for _ in 0..GLASS_PIECES {
        let horizontal_draw = state.random().ok_or(LoadError::Unrepresentable(1823))?;
        let horizontal = -9.25 + horizontal_draw * (17.7 - 2.0 * 2.0) + 2.0;
        let vertical_draw = state.random().ok_or(LoadError::Unrepresentable(1824))?;
        let vertical = -6.2 + vertical_draw * (14.2 - 2.5 * 2.0) + 2.5;
        offsets.push((horizontal, vertical));
    }
    events.push(MapEvent::BarrelGlass {
        barrel: index,
        offsets: offsets.clone(),
    });
    Ok(offsets)
}

/// Make a barrel's atoms and constraints and count it. `place` holds the
/// clip's `x`, `y`, `tox` and `toy`.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where an atom or constraint cannot be
/// made.
///
/// Original: `$oМТHТ`, game/scripts/frame2.js:15127–15157
/// Flash: `create_barrel`, `flash/pb2_re34_fla/MainTimeline.as:15658`
pub(crate) fn create_barrel(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    model: MapText,
    place: [f64; 4],
    glass: Vec<(f64, f64)>,
) -> Result<(), LoadError> {
    let [horizontal, vertical, tox, toy] = place;
    let at = slot(state.barrelstotal).ok_or(LoadError::Unrepresentable(15129))?;
    let owner = state.owner_base_barrels + state.barrelstotal;
    let shape = PointShape {
        speed_horizontal: tox,
        speed_vertical: toy,
        radius: 7.0,
        round: false,
        material: 3.0,
        owner,
    };
    let point = |state: &mut State, world: &mut World, horizontal: f64, vertical: f64| {
        create_point(state, world, horizontal, vertical, shape)
            .ok_or(LoadError::Unrepresentable(15138))
    };
    let left_top = point(state, world, horizontal - 5.0, vertical - 13.0)?;
    let right_top = point(state, world, horizontal + 5.0, vertical - 13.0)?;
    let right_bottom = point(state, world, horizontal + 5.0, vertical + 13.0)?;
    let left_bottom = point(state, world, horizontal - 5.0, vertical + 13.0)?;
    let link = |state: &mut State, world: &mut World, first: f64, second: f64, length: f64| {
        connect(
            state,
            world,
            first,
            second,
            Link {
                kind: 0.0,
                length,
                stiffness: -1.0,
            },
        )
        .ok_or(LoadError::Unrepresentable(15143))
    };
    let ch_top = link(state, world, left_top, right_top, 10.0)?;
    let ch_left = link(state, world, left_top, left_bottom, 26.0)?;
    let ch_right = link(state, world, right_top, right_bottom, 26.0)?;
    let ch_bottom = link(state, world, right_bottom, left_bottom, 10.0)?;
    let diagonal = js_sqrt(100.0 + 676.0);
    let ch_cross1 = link(state, world, left_top, right_bottom, diagonal)?;
    let ch_cross2 = link(state, world, right_top, left_bottom, diagonal)?;
    let mut dist = 2.6;
    if model.is("bar_blue") {
        dist *= 1.5;
    }
    if model.is("bar_red") {
        dist *= 2.0;
    }
    let barrel = Barrel {
        hea: 15.0,
        position_horizontal: horizontal,
        position_vertical: vertical,
        b_left_top: left_top,
        b_right_bottom: right_bottom,
        b_left_bottom: left_bottom,
        b_right1: f64::NAN,
        b_right2: f64::NAN,
    };
    let record = BarrelRecord {
        mdl: model,
        tox,
        toy,
        master: -1.0,
        dist,
        b_right_top: right_top,
        ch_top,
        ch_left,
        ch_right,
        ch_bottom,
        ch_cross1,
        ch_cross2,
        frame: 2.0,
        glass,
    };
    put(&mut world.barrels, at, Barrel::default(), barrel)
        .ok_or(LoadError::Unrepresentable(15129))?;
    put(&mut level.barrels, at, BarrelRecord::default(), record)
        .ok_or(LoadError::Unrepresentable(15129))?;
    state.barrelstotal += 1.0;
    Ok(())
}
