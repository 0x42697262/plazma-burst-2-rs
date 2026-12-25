//! Actions that move water: its rectangle in `wax` and `way`
//! ([`crate::integration::Water`]) and its clip
//! ([`crate::map_load::level::Level::water_clips`]).
use crate::site::Site;
use crate::trigger::target::TargetValue;
use crate::trigger::{Game, Stop};
use alloc::vec::Vec;
use pb2_js_number::js_floor;

/// `list[at]=value` of an array of numbers: the element past the last
/// one is added; an index further out, which would leave holes, is not
/// kept and stops at `line`.
fn store(list: &mut Vec<f64>, at: usize, value: f64, line: Site) -> Result<(), Stop> {
    if at == list.len() {
        list.push(value);
        return Ok(());
    }
    *list.get_mut(at).ok_or(Stop::Untranslated(line))? = value;
    Ok(())
}

/// Case 392: water `Math.floor(A)` moves to the corner of region
/// `Math.floor(B)`: `wax` and `way` take the region's `x` and `y`, then
/// its clip `water_clips[A]` does. The runner's locals A and B are floored
/// in place. A region that does not exist throws where its `x` is read; a
/// water whose clip does not exist throws at the clip, after `wax` and
/// `way` were written. A water that is no array index (NaN or below 0)
/// names a property of `wax` that is no element, which is not kept: it
/// stops.
pub(crate) fn move_to_region(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let water = js_floor(first.to_number());
    let region = js_floor(second.to_number());
    let corner = crate::atom::slot(region)
        .and_then(|at| game.world.regions.get(at))
        .map(|found| (found.position_horizontal, found.position_vertical))
        .ok_or(Stop::Thrown(Site::MoveToRegion23))?;
    let at = crate::atom::slot(water).ok_or(Stop::Untranslated(Site::MoveToRegion23))?;
    store(
        &mut game.world.water.wax,
        at,
        corner.0,
        Site::MoveToRegion23,
    )?;
    store(
        &mut game.world.water.way,
        at,
        corner.1,
        Site::MoveToRegion24,
    )?;
    let clip = game
        .level
        .water_clips
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::MoveToRegion25))?;
    clip.position_horizontal = corner.0;
    clip.position_vertical = corner.1;
    Ok(())
}
