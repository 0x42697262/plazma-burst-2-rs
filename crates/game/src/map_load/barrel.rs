//! A barrel's clip and `create_barrel`, which makes its four atoms and
//! six constraints.
use crate::atom::{Barrel, BarrelClip, World, slot};
use crate::constraint::{Link, connect};
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::{BarrelRecord, Level};
use crate::projectile::{PointShape, create_point, put};
use alloc::string::String;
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
/// Original: block in `AssembleBarrelMovieClip`, game/scripts/spritesheets.js:1820–1829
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

/// The halves `b1` and `b2` of a new barrel clip: a new clip at its
/// parent's origin, unturned and opaque (game/scripts/flash.js:686–695),
/// hidden by the assembly (game/scripts/spritesheets.js:1839–1840).
/// `gotoAndStop(2)` (frame2.js:15130) shows none of them: the assembly's
/// only frame callback is frame 5's (spritesheets.js:1843–1853).
const HIDDEN_PART: BarrelClip = BarrelClip {
    position_horizontal: 0.0,
    position_vertical: 0.0,
    rotation: 0.0,
    alpha: 1.0,
    visible: false,
};

/// The debris clips `g0` to `g9` of a new barrel clip: placed at the
/// glass offsets the assembly drew (spritesheets.js:1823–1824) and hidden
/// (1828), otherwise as [`HIDDEN_PART`].
fn debris_clips(glass: &[(f64, f64)]) -> [BarrelClip; 10] {
    let mut clips = [HIDDEN_PART; 10];
    for (clip, (horizontal, vertical)) in clips.iter_mut().zip(glass) {
        clip.position_horizontal = *horizontal;
        clip.position_vertical = *vertical;
    }
    clips
}

/// Make a barrel's atoms and constraints and count it. `place` holds the
/// clip's `x`, `y`, `tox` and `toy`; `model` is `mdl` (frame2.js:11340),
/// `master` is -1 (11345) and `rotation` and `visible` are a new clip's
/// (game/scripts/flash.js:666, 692). The atoms `b_left1`, `b_left2`,
/// `b_right1`, `b_right2`, `b_g0` to `b_g9` and the broken barrel's
/// constraints are `undefined` until it breaks (17583–17620).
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
    model: String,
    place: [f64; 4],
    glass: &[(f64, f64)],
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
    if model == "bar_blue" {
        dist *= 1.5;
    }
    if model == "bar_red" {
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
        b_right_top: right_top,
        b_left1: f64::NAN,
        b_left2: f64::NAN,
        rotation: 0.0,
        visible: true,
        master: -1.0,
        dist,
        mdl: model,
        ch_left,
        ch_right,
        ch_cross1,
        ch_cross2,
        broken_chains: [f64::NAN; 6],
        b1: HIDDEN_PART,
        b2: HIDDEN_PART,
        debris: debris_clips(glass),
        debris_atoms: [None; 10],
    };
    let record = BarrelRecord {
        tox,
        toy,
        ch_top,
        ch_bottom,
        frame: 2.0,
    };
    put(&mut world.barrels, at, Barrel::default(), barrel)
        .ok_or(LoadError::Unrepresentable(15129))?;
    put(&mut level.barrels, at, BarrelRecord::default(), record)
        .ok_or(LoadError::Unrepresentable(15129))?;
    state.barrelstotal += 1.0;
    Ok(())
}
