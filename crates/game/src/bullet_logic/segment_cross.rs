//! Whether a projectile's step touches the limb between two atoms of a
//! character, both moving during the tick: `$0ОНHMе` and its solver
//! (frame2.js:18153–18334).
use crate::atom::{AtomPosition, ElementKey, World, slot};
use crate::barrel::number_at;
use crate::bullet_logic::globals::{BulletGlobals, ScratchVector};
use crate::contact::{State, js_max, js_min};
use crate::projectile::projectile;

/// `globalThis.$НHНlcH`: a debug switch no script writes, so it reads
/// `undefined` and the retry of a missed crossing never runs.
///
/// Original: `$НHНlcH`, game/scripts/frame2.js:18192–18192
const RETRIES_MISSED_CROSSING: bool = false;

/// Bias per unit of the step that makes the search prefer the earliest
/// of equally close times.
///
/// Original: literal in `$oОMOО0`, game/scripts/frame2.js:18303–18303
const EARLY_BIAS: f64 = 0.0001;

/// Width of the time interval at which the search stops.
///
/// Original: literal in `$oОMOО0`, game/scripts/frame2.js:18310–18310
const SEARCH_PRECISION: f64 = 0.001;

/// The search cuts the interval into thirds.
///
/// Original: literals in `$oОMOО0`, game/scripts/frame2.js:18314–18315
const THIRDS: f64 = 3.0;

/// How far beyond the radius squared the found distance squared may be.
///
/// Original: literal in `$oОMOО0`, game/scripts/frame2.js:18330–18330
const TOUCH_TOLERANCE: f64 = 0.001;

/// A point moving straight during the tick, from its position before
/// the tick to its position after it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Path {
    /// Position before the tick, `lx, ly`.
    from: (f64, f64),
    /// Position after the tick, `x, y` (`nx, ny` for a projectile).
    to: (f64, f64),
}

impl Path {
    /// The path of an `atom_pos_buffer` entry.
    fn of_atom(position: &AtomPosition) -> Self {
        Self {
            from: (position.lx, position.ly),
            to: (position.position_horizontal, position.position_vertical),
        }
    }
}

/// Whether projectile `bullet` crosses the segment between atoms `first`
/// and `second`, thickened by the smaller of their radii, each moving
/// from its last position to its current one in `atom_pos_buffer`. On a
/// hit the fraction of the step where it touches is kept in
/// [`crate::bullet_logic::globals::BulletGlobals::hit_fraction`]. An atom
/// without a buffered position is never hit. `None` where the
/// projectile is missing, on which the original throws.
///
/// The statement `8;` of the retry (frame2.js:18196) does nothing.
///
/// Original: `$0ОНHMе`, game/scripts/frame2.js:18153–18218
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn bullet_hits_segment(
    state: &mut State,
    world: &mut World,
    bullet: f64,
    first: impl ElementKey,
    second: impl ElementKey,
) -> Option<bool> {
    let Some(first_position) = buffered(world, first) else {
        return Some(false);
    };
    let Some(second_position) = buffered(world, second) else {
        return Some(false);
    };
    let radius = js_min(
        number_at(&world.atoms.arad, first),
        number_at(&world.atoms.arad, second),
    );
    let current = projectile(world, bullet)?;
    let last_horizontal = current.flight.lx.to_number();
    let last_vertical = current.flight.ly.to_number();
    let next_horizontal = current.nx;
    let next_vertical = current.ny;
    let position_horizontal = current.position_horizontal;
    let lowest_horizontal = lowest(
        first_position.lx,
        second_position.lx,
        first_position.position_horizontal,
        second_position.position_horizontal,
    );
    let highest_horizontal = highest(
        first_position.lx,
        second_position.lx,
        first_position.position_horizontal,
        second_position.position_horizontal,
    );
    let lowest_vertical = lowest(
        first_position.ly,
        second_position.ly,
        first_position.position_vertical,
        second_position.position_vertical,
    );
    let highest_vertical = highest(
        first_position.ly,
        second_position.ly,
        first_position.position_vertical,
        second_position.position_vertical,
    );
    if js_max(last_horizontal, next_horizontal) >= lowest_horizontal - radius {
        if js_min(last_horizontal, next_horizontal) <= highest_horizontal + radius {
            if js_max(last_vertical, next_vertical) >= lowest_vertical - radius {
                if js_min(last_vertical, next_vertical) <= highest_vertical + radius {
                    let step = Path {
                        from: (last_horizontal, last_vertical),
                        to: (next_horizontal, next_vertical),
                    };
                    let first_path = Path::of_atom(&first_position);
                    let second_path = Path::of_atom(&second_position);
                    let touch = earliest_touch(
                        &mut state.bullet_logic,
                        step,
                        radius,
                        first_path,
                        second_path,
                    );
                    match touch {
                        None => {
                            if RETRIES_MISSED_CROSSING {
                                if last_horizontal < lowest_horizontal {
                                    if position_horizontal > highest_horizontal {
                                        let _ = earliest_touch(
                                            &mut state.bullet_logic,
                                            step,
                                            radius,
                                            first_path,
                                            second_path,
                                        );
                                    }
                                }
                            }
                            return Some(false);
                        }
                        Some(fraction) => {
                            state.bullet_logic.hit_fraction = fraction;
                            return Some(true);
                        }
                    }
                }
            }
        }
    }
    Some(false)
}

/// `atom_pos_buffer[atom]`; `None` where it reads `undefined`, also for
/// an atom number that names no array element.
fn buffered(world: &World, atom: impl ElementKey) -> Option<AtomPosition> {
    let index = slot(atom)?;
    world.atom_pos_buffer.get(index)?.clone()
}

/// `Math.min` of four numbers.
fn lowest(first: f64, second: f64, third: f64, fourth: f64) -> f64 {
    js_min(js_min(js_min(first, second), third), fourth)
}

/// `Math.max` of four numbers.
fn highest(first: f64, second: f64, third: f64, fourth: f64) -> f64 {
    js_max(js_max(js_max(first, second), third), fourth)
}

/// The squared distance from `P` to the segment from `A` to `B`, the
/// globals [`BulletGlobals::segment_point`],
/// [`BulletGlobals::segment_start`] and [`BulletGlobals::segment_end`];
/// the closest point goes into the global `$АеAОIО`
/// ([`BulletGlobals::segment_closest`]) through `Set` and the copy
/// method `$MIОеТM` of `$AlIНlТ` (frame2.js:18226–18236).
///
/// Original: `$ТMTOM`, game/scripts/frame2.js:18242–18269
fn distance2_to_segment(globals: &mut BulletGlobals) -> f64 {
    let point = globals.segment_point;
    let start = globals.segment_start;
    let end = globals.segment_end;
    let mut horizontal = start.position_horizontal - end.position_horizontal;
    let mut vertical = start.position_vertical - end.position_vertical;
    let length2 = horizontal * horizontal + vertical * vertical;
    if length2 == 0.0 {
        globals.segment_closest = start;
        horizontal = point.position_horizontal - start.position_horizontal;
        vertical = point.position_vertical - start.position_vertical;
        return horizontal * horizontal + vertical * vertical;
    }
    let along = ((point.position_horizontal - start.position_horizontal)
        * (end.position_horizontal - start.position_horizontal)
        + (point.position_vertical - start.position_vertical)
            * (end.position_vertical - start.position_vertical))
        / length2;
    if along < 0.0 {
        globals.segment_closest = start;
    } else if along > 1.0 {
        globals.segment_closest = end;
    } else {
        globals.segment_closest = ScratchVector {
            position_horizontal: start.position_horizontal
                + along * (end.position_horizontal - start.position_horizontal),
            position_vertical: start.position_vertical
                + along * (end.position_vertical - start.position_vertical),
        };
    }
    let closest = globals.segment_closest;
    horizontal = point.position_horizontal - closest.position_horizontal;
    vertical = point.position_vertical - closest.position_vertical;
    horizontal * horizontal + vertical * vertical
}

/// A point's position before the tick and its move during it: the
/// constants `$Оllрро` to `$осТМIМ` of `$oОMOО0` (frame2.js:18275–18280)
/// with the start they are added to.
#[derive(Debug, Clone, Copy)]
struct Motion {
    /// Position before the tick.
    from: (f64, f64),
    /// Move during the tick.
    delta: (f64, f64),
}

impl Motion {
    /// The position at `time`, a fraction of the tick.
    fn at(self, time: f64) -> ScratchVector {
        ScratchVector {
            position_horizontal: self.from.0 + self.delta.0 * time,
            position_vertical: self.from.1 + self.delta.1 * time,
        }
    }
}

/// The closure `$МlТp01(t, biased)` of `$oОMOО0` (frame2.js:18281–18307):
/// it places `A`, `B` and `P` at time `time`, in that order, and returns
/// the squared distance from `P` to the segment, at least the radius
/// squared, plus a small bias toward early times when `is_biased`.
fn distance2_at(
    globals: &mut BulletGlobals,
    motions: (Motion, Motion, Motion),
    radius2: f64,
    time: f64,
    is_biased: bool,
) -> f64 {
    let (first, second, step) = motions;
    globals.segment_start = first.at(time);
    globals.segment_end = second.at(time);
    globals.segment_point = step.at(time);
    let mut distance2 = distance2_to_segment(globals);
    if distance2 < radius2 {
        distance2 = radius2;
    }
    if is_biased {
        distance2 += time * EARLY_BIAS;
    }
    distance2
}

/// The fraction of the tick, 0 to 1, at which the moving point `step`
/// comes within `radius` of the segment between the moving points
/// `first` and `second`, found by a ternary search on the distance
/// clamped below at the radius; `None` (`null`) when it never comes
/// that close. `(left+right)/2` is [`f64::midpoint`], which divides the
/// sum by two for these values.
///
/// Original: `$oОMOО0`, game/scripts/frame2.js:18270–18334
fn earliest_touch(
    globals: &mut BulletGlobals,
    step: Path,
    radius: f64,
    first: Path,
    second: Path,
) -> Option<f64> {
    let radius2 = radius * radius;
    let first_motion = Motion {
        from: first.from,
        delta: (first.to.0 - first.from.0, first.to.1 - first.from.1),
    };
    let second_motion = Motion {
        from: second.from,
        delta: (second.to.0 - second.from.0, second.to.1 - second.from.1),
    };
    let step_motion = Motion {
        from: step.from,
        delta: (step.to.0 - step.from.0, step.to.1 - step.from.1),
    };
    let motions = (first_motion, second_motion, step_motion);
    let mut left = 0.0;
    let mut right = 1.0;
    let precision = SEARCH_PRECISION;
    while (right - left) > precision {
        let first_third = left + (right - left) / THIRDS;
        let second_third = right - (right - left) / THIRDS;
        let first_distance2 = distance2_at(globals, motions, radius2, first_third, true);
        let second_distance2 = distance2_at(globals, motions, radius2, second_third, true);
        if first_distance2 < second_distance2 {
            right = second_third;
        } else {
            left = first_third;
        }
    }
    let middle = f64::midpoint(left, right);
    if distance2_at(globals, motions, radius2, middle, false) <= radius2 + TOUCH_TOLERANCE {
        return Some(middle);
    }
    None
}
