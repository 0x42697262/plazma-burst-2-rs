//! A barrel's clip and `create_barrel`, which makes its four atoms and
//! six constraints.
use crate::atom::{Barrel, BarrelClip, World, slot};
use crate::constraint::{Link, connect};
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::{BarrelRecord, Level};
use crate::projectile::{PointShape, create_point};
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_sqrt;

/// Glass pieces of a barrel clip.
const GLASS_PIECES: u32 = 10;

/// The glass pieces of a barrel clip, placed when the clip is made: each
/// piece draws its horizontal, then its vertical offset. The rest of the
/// assembly picks sprite parts and hides them; it is shown by the event and
/// draws nothing.
///
/// # Errors
/// [`LoadError::Unrepresentable`] when the random draws run out.
pub(crate) fn make_barrel_clip(
    state: &mut State,
    index: f64,
    events: &mut Vec<MapEvent>,
) -> Result<Vec<(f64, f64)>, LoadError> {
    let mut offsets = Vec::new();
    for _ in 0..GLASS_PIECES {
        let horizontal_draw = state
            .random()
            .ok_or(LoadError::Unrepresentable(Site::MakeBarrelClip1))?;
        let horizontal = -9.25 + horizontal_draw * (17.7 - 2.0 * 2.0) + 2.0;
        let vertical_draw = state
            .random()
            .ok_or(LoadError::Unrepresentable(Site::MakeBarrelClip2))?;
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
/// parent's origin, unturned and opaque, hidden by the assembly.
/// `gotoAndStop(2)` shows none of them: the assembly's only frame
/// callback is frame 5's.
const HIDDEN_PART: BarrelClip = BarrelClip {
    position_horizontal: 0.0,
    position_vertical: 0.0,
    rotation: 0.0,
    alpha: 1.0,
    visible: false,
};

/// The debris clips `g0` to `g9` of a new barrel clip: placed at the
/// glass offsets the assembly drew and hidden, otherwise as
/// [`HIDDEN_PART`].
fn debris_clips(glass: &[(f64, f64)]) -> [BarrelClip; 10] {
    let mut clips = [HIDDEN_PART; 10];
    for (clip, (horizontal, vertical)) in clips.iter_mut().zip(glass) {
        clip.position_horizontal = *horizontal;
        clip.position_vertical = *vertical;
    }
    clips
}

/// A new barrel clip of `model` at `place` (its `x`, `y`, `tox` and
/// `toy`), driven by nobody (`master` -1), made a barrel
/// ([`make_barrel`] on it).
///
/// # Errors
/// [`LoadError::Unrepresentable`] where an atom or constraint cannot be
/// made.
pub(crate) fn create_barrel(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    model: String,
    place: [f64; 4],
    glass: &[(f64, f64)],
) -> Result<(), LoadError> {
    let [horizontal, vertical, tox, toy] = place;
    let at = slot(state.barrelstotal).ok_or(LoadError::Unrepresentable(Site::CreateBarrel1))?;
    put_new_clip(world, level, at, glass);
    let missing = LoadError::Unrepresentable(Site::CreateBarrel1);
    let barrel = world.barrels.get_mut(at).ok_or(missing)?;
    barrel.mdl = model;
    barrel.position_horizontal = horizontal;
    barrel.position_vertical = vertical;
    let record = level.barrels.get_mut(at).ok_or(missing)?;
    record.tox = tox;
    record.toy = toy;
    make_barrel(state, world, level, at)
}

/// A new barrel clip (`new bar_orange()` and its kin) added to the game
/// layer, held by element `at` until `create_barrel` takes it there: shown,
/// unturned, driven by nobody, its parts a new clip's with the debris at
/// `glass`; the atoms `b_left1`, `b_left2`, `b_right1`, `b_right2`, `b_g0`
/// to `b_g9` and the broken barrel's constraints are `undefined` until it
/// breaks.
pub(crate) fn put_new_clip(world: &mut World, level: &mut Level, at: usize, glass: &[(f64, f64)]) {
    world.barrels.put(at, new_clip(glass));
    level.barrels.put(at, BarrelRecord::default());
}

/// A new barrel clip's world part, its debris at `glass`.
fn new_clip(glass: &[(f64, f64)]) -> Barrel {
    Barrel {
        b_right1: f64::NAN,
        b_right2: f64::NAN,
        b_left1: f64::NAN,
        b_left2: f64::NAN,
        rotation: 0.0,
        visible: true,
        in_game: true,
        master: -1.0,
        broken_chains: [f64::NAN; 6],
        b1: HIDDEN_PART,
        b2: HIDDEN_PART,
        debris: debris_clips(glass),
        debris_atoms: [None; 10],
        ..Barrel::default()
    }
}

/// A new barrel clip as [`put_new_clip`] makes it, which no element of
/// `barrels` holds until `create_barrel` takes it: returns its object.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where the barrels' two lists are not in
/// step.
pub(crate) fn make_new_clip(
    world: &mut World,
    level: &mut Level,
    glass: &[(f64, f64)],
) -> Result<usize, LoadError> {
    let object = world.barrels.make(new_clip(glass));
    let record = level.barrels.make(BarrelRecord::default());
    if object != record {
        return Err(LoadError::Unrepresentable(Site::CreateBarrel1));
    }
    Ok(object)
}

/// `create_barrel(mc)` of the clip object `object` (one that a barrel
/// holds or a clip made and not yet held): the element `barrelstotal`
/// holds it, and it is made a barrel ([`make_barrel`]).
///
/// # Errors
/// [`LoadError::Unrepresentable`] where no object has that number, or an
/// atom or constraint cannot be made.
pub(crate) fn create_barrel_from_object(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    object: usize,
) -> Result<(), LoadError> {
    let at = slot(state.barrelstotal).ok_or(LoadError::Unrepresentable(Site::CreateBarrel1))?;
    world
        .barrels
        .share_object(at, object)
        .ok_or(LoadError::Unrepresentable(Site::CreateBarrel1))?;
    level
        .barrels
        .share_object(at, object)
        .ok_or(LoadError::Unrepresentable(Site::CreateBarrel1))?;
    make_barrel(state, world, level, at)
}

/// `create_barrel(mc)` of the clip barrel `clip` holds, which a new round
/// and the action that copies a barrel to a region give again: the
/// element `barrelstotal` holds that same object, which is made a barrel
/// anew ([`make_barrel`]), keeping what the function does not write
/// (`rotation`, `visible`, its parts, a break's atoms and constraints).
///
/// # Errors
/// [`LoadError::Unrepresentable`] where element `clip` holds no barrel, or
/// an atom or constraint cannot be made.
pub(crate) fn create_barrel_from_clip(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    clip: usize,
) -> Result<(), LoadError> {
    let at = slot(state.barrelstotal).ok_or(LoadError::Unrepresentable(Site::CreateBarrel1))?;
    world
        .barrels
        .share(at, clip)
        .ok_or(LoadError::Unrepresentable(Site::CreateBarrel1))?;
    level
        .barrels
        .share(at, clip)
        .ok_or(LoadError::Unrepresentable(Site::CreateBarrel1))?;
    make_barrel(state, world, level, at)
}

/// `create_barrel` of the clip element `at` holds (`barrels[barrelstotal]`
/// already): it goes to frame 2 with 15 health, gets its four atoms at its
/// corners moving at its `tox` and `toy` and its six constraints, its size
/// factor `dist` by its model, and is counted.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where an atom or constraint cannot be
/// made, or the element holds no barrel.
fn make_barrel(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    at: usize,
) -> Result<(), LoadError> {
    let missing = LoadError::Unrepresentable(Site::CreateBarrel1);
    level.barrels.get_mut(at).ok_or(missing)?.frame = 2.0;
    let barrel = world.barrels.get_mut(at).ok_or(missing)?;
    barrel.hea = 15.0;
    barrel.dist = 2.6;
    let (horizontal, vertical) = (barrel.position_horizontal, barrel.position_vertical);
    let record = level.barrels.get(at).ok_or(missing)?;
    let (tox, toy) = (record.tox, record.toy);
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
            .ok_or(LoadError::Unrepresentable(Site::CreateBarrel2))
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
        .ok_or(LoadError::Unrepresentable(Site::CreateBarrel3))
    };
    let ch_top = link(state, world, left_top, right_top, 10.0)?;
    let ch_left = link(state, world, left_top, left_bottom, 26.0)?;
    let ch_right = link(state, world, right_top, right_bottom, 26.0)?;
    let ch_bottom = link(state, world, right_bottom, left_bottom, 10.0)?;
    let diagonal = js_sqrt(100.0 + 676.0);
    let ch_cross1 = link(state, world, left_top, right_bottom, diagonal)?;
    let ch_cross2 = link(state, world, right_top, left_bottom, diagonal)?;
    let barrel = world.barrels.get_mut(at).ok_or(missing)?;
    barrel.b_left_top = left_top;
    barrel.b_right_top = right_top;
    barrel.b_right_bottom = right_bottom;
    barrel.b_left_bottom = left_bottom;
    barrel.ch_left = ch_left;
    barrel.ch_right = ch_right;
    barrel.ch_cross1 = ch_cross1;
    barrel.ch_cross2 = ch_cross2;
    if barrel.mdl == "bar_blue" {
        barrel.dist *= 1.5;
    }
    if barrel.mdl == "bar_red" {
        barrel.dist *= 2.0;
    }
    let record = level.barrels.get_mut(at).ok_or(missing)?;
    record.ch_top = ch_top;
    record.ch_bottom = ch_bottom;
    state.barrelstotal += 1.0;
    Ok(())
}
