//! Whether a projectile's last step crosses an atom or a polygon of atoms:
//! `$0cc1АA` and `$ТОрoMO` with the swept circle test of the global
//! object `pb2_bullet` (`$TeMpeI`, frame2.js:17956–18017), and `$ААHМpc`.
//!
//! `pb2_bullet` keeps its properties between calls:
//! [`crate::bullet_logic::globals::Pb2Bullet`], with `$ОTАpА`, which the
//! characters' block reads later, as
//! [`crate::bullet_logic::globals::BulletGlobals::hit_fraction`].
use crate::atom::{ElementKey, World, slot};
use crate::barrel::number_at;
use crate::bullet_logic::globals::Pb2Bullet;
use crate::contact::{State, js_max, js_min};
use crate::projectile::projectile;
use crate::trace::check_cross;

/// `pb2_bullet.$TeeАTе`: where along the atom's last step its position
/// is taken, 0 for its previous position; never written again.
///
/// Original: `$TeMpeI`, game/scripts/frame2.js:17957–17957
const ATOM_START_SHARE: f64 = 0.0;

/// `pb2_bullet.$TAecМО`: share of the atom's last step it moves during
/// the projectile's step; never written again.
///
/// Original: `$TeMpeI`, game/scripts/frame2.js:17958–17958
const ATOM_STEP_SHARE: f64 = 1.0;

/// The factor 2 of the derivative of the squared distance, which finds
/// the time of the closest approach.
///
/// Original: literals in `$TeMpeI.$АMMeео`, game/scripts/frame2.js:17992–17992
const DERIVATIVE_FACTOR: f64 = 2.0;

/// `pb2_bullet.$Tо00pр(t)`: the squared distance between the projectile
/// and the atom at time `time` of the step, 0 at its start and 1 at its
/// end. A property not written yet reads NaN, as `undefined` does.
///
/// Original: `$TeMpeI.$Tо00pр`, game/scripts/frame2.js:17963–17968
fn distance_squared_at(sweep: &Pb2Bullet, time: f64) -> f64 {
    let horizontal =
        number(sweep.relative_horizontal) + number(sweep.relative_step_horizontal) * time;
    let vertical = number(sweep.relative_vertical) + number(sweep.relative_step_vertical) * time;
    horizontal * horizontal + vertical * vertical
}

/// `Number(value)` of a property that is `undefined` until written.
fn number(value: Option<f64>) -> f64 {
    value.unwrap_or(crate::script_value::UNDEFINED_NUMBER)
}

/// `pb2_bullet.$АMMeео(x, y, lx, ly, radius)`: whether the projectile's
/// step passes within `radius` of the atom moving from (`last_horizontal`,
/// `last_vertical`) to (`horizontal`, `vertical`): the closest of the
/// start, the end and the closest approach inside the step. Its writes
/// to `pb2_bullet` stay there, as in the original.
///
/// Original: `$TeMpeI.$АMMeео`, game/scripts/frame2.js:17970–18007
fn hits(state: &mut State, atom_now: (f64, f64), atom_last: (f64, f64), radius: f64) -> bool {
    let (horizontal, vertical) = atom_now;
    let (last_horizontal, last_vertical) = atom_last;
    let sweep = &mut state.bullet_logic.pb2_bullet;
    sweep.radius_squared = Some(radius * radius);
    sweep.atom_start_horizontal =
        Some(last_horizontal + (horizontal - last_horizontal) * ATOM_START_SHARE);
    sweep.atom_start_vertical = Some(last_vertical + (vertical - last_vertical) * ATOM_START_SHARE);
    sweep.atom_step_horizontal = Some((horizontal - last_horizontal) * ATOM_STEP_SHARE);
    sweep.atom_step_vertical = Some((vertical - last_vertical) * ATOM_STEP_SHARE);
    sweep.relative_horizontal =
        Some(number(sweep.start_horizontal) - number(sweep.atom_start_horizontal));
    sweep.relative_vertical =
        Some(number(sweep.start_vertical) - number(sweep.atom_start_vertical));
    sweep.relative_step_horizontal =
        Some(number(sweep.step_horizontal) - number(sweep.atom_step_horizontal));
    sweep.relative_step_vertical =
        Some(number(sweep.step_vertical) - number(sweep.atom_step_vertical));
    let sweep = *sweep;
    let at_start = distance_squared_at(&sweep, 0.0);
    let relative_horizontal = number(sweep.relative_horizontal);
    let relative_vertical = number(sweep.relative_vertical);
    let relative_step_horizontal = number(sweep.relative_step_horizontal);
    let relative_step_vertical = number(sweep.relative_step_vertical);
    if relative_step_horizontal != 0.0 || relative_step_vertical != 0.0 {
        let at_end = distance_squared_at(&sweep, 1.0);
        let closest = (-DERIVATIVE_FACTOR * relative_horizontal * relative_step_horizontal
            - DERIVATIVE_FACTOR * relative_vertical * relative_step_vertical)
            / (DERIVATIVE_FACTOR * relative_step_horizontal * relative_step_horizontal
                + DERIVATIVE_FACTOR * relative_step_vertical * relative_step_vertical);
        if closest > 0.0 && closest < 1.0 {
            let at_closest = distance_squared_at(&sweep, closest);
            if at_closest <= at_start && at_closest <= at_end {
                return accept(state, closest, at_closest);
            }
        }
        if at_end < at_start {
            return accept(state, 1.0, at_end);
        }
    }
    accept(state, 0.0, at_start)
}

/// `pb2_bullet.$TApеoН(t, distance)`: whether the squared distance at
/// time `time` is within the radius; on a hit the time goes to `$ОTАpА`.
///
/// Original: `$TeMpeI.$TApеoН`, game/scripts/frame2.js:18009–18017
fn accept(state: &mut State, time: f64, distance_squared: f64) -> bool {
    if distance_squared <= number(state.bullet_logic.pb2_bullet.radius_squared) {
        state.bullet_logic.hit_fraction = time;
        return true;
    }
    false
}

/// `$0cc1АA(bullet, atom)`: whether projectile `bullet`'s last step
/// crossed atom `atom` during its last step; `false` for an atom without
/// an entry in `atom_pos_buffer`. `None` where the original throws: a
/// missing projectile.
///
/// Original: `$0cc1АA`, game/scripts/frame2.js:18058–18103
pub(crate) fn bullet_hits_atom(
    state: &mut State,
    world: &mut World,
    bullet: f64,
    atom: impl ElementKey,
) -> Option<bool> {
    let cache = slot(atom)
        .and_then(|index| world.atom_pos_buffer.get(index))
        .cloned()
        .flatten();
    let Some(cache) = cache else {
        return Some(false);
    };
    let is_hit = sweep_against_atom(state, world, &cache, bullet, atom)?;
    Some(is_hit)
}

/// `$ТОрoMO(cache, bullet, atom)`: the step's bounding box against the
/// box of the atom's last step widened by its radius, then the swept
/// circle test. `None` where projectile `bullet` is missing.
///
/// Original: `$ТОрoMO`, game/scripts/frame2.js:18104–18152
fn sweep_against_atom(
    state: &mut State,
    world: &World,
    cache: &crate::atom::AtomPosition,
    bullet: f64,
    atom: impl ElementKey,
) -> Option<bool> {
    let flown = projectile(world, bullet)?;
    let sweep = &mut state.bullet_logic.pb2_bullet;
    sweep.start_horizontal = Some(flown.flight.lx.to_number());
    sweep.start_vertical = Some(flown.flight.ly.to_number());
    sweep.step_horizontal = Some(flown.nx - flown.flight.lx.to_number());
    sweep.step_vertical = Some(flown.ny - flown.flight.ly.to_number());
    sweep.right_edge = Some(js_max(flown.flight.lx.to_number(), flown.nx));
    sweep.left_edge = Some(js_min(flown.flight.lx.to_number(), flown.nx));
    sweep.bottom_edge = Some(js_max(flown.flight.ly.to_number(), flown.ny));
    sweep.top_edge = Some(js_min(flown.flight.ly.to_number(), flown.ny));
    let right_edge = number(sweep.right_edge);
    let left_edge = number(sweep.left_edge);
    let bottom_edge = number(sweep.bottom_edge);
    let top_edge = number(sweep.top_edge);
    if right_edge + 0.0
        < js_min(
            cache.position_horizontal - number_at(&world.atoms.arad, atom),
            cache.lx - number_at(&world.atoms.arad, atom),
        )
    {
        return Some(false);
    }
    if left_edge - 0.0
        > js_max(
            cache.position_horizontal + number_at(&world.atoms.arad, atom),
            cache.lx + number_at(&world.atoms.arad, atom),
        )
    {
        return Some(false);
    }
    if bottom_edge + 0.0
        < js_min(
            cache.position_vertical - number_at(&world.atoms.arad, atom),
            cache.ly - number_at(&world.atoms.arad, atom),
        )
    {
        return Some(false);
    }
    if top_edge - 0.0
        > js_max(
            cache.position_vertical + number_at(&world.atoms.arad, atom),
            cache.ly + number_at(&world.atoms.arad, atom),
        )
    {
        return Some(false);
    }
    Some(hits(
        state,
        (cache.position_horizontal, cache.position_vertical),
        (cache.lx, cache.ly),
        number_at(&world.atoms.arad, atom),
    ))
}

/// `$ААHМpc(bullet, atoms, morph, center)`: whether projectile
/// `bullet`'s last step crosses an edge of the polygon through `atoms`,
/// each corner moved toward `center` by the share `morph` (a negative
/// share moves it away). An atom number that names no atom reads NaN, as
/// `undefined` does in the original's arithmetic. `None` where
/// projectile `bullet` is missing.
///
/// Original: `$ААHМpc`, game/scripts/frame2.js:19468–19503
pub(crate) fn crosses_polygon<Key: ElementKey>(
    state: &mut State,
    world: &mut World,
    bullet: f64,
    atoms: &[Key],
    morph: f64,
    center: (f64, f64),
) -> Option<bool> {
    let (center_horizontal, center_vertical) = center;
    for (corner, first) in atoms.iter().enumerate() {
        let next = (corner + 1) % atoms.len();
        let second = *atoms.get(next)?;
        let mut first_horizontal = number_at(&world.atoms.ax, *first);
        let mut first_vertical = number_at(&world.atoms.ay, *first);
        let mut second_horizontal = number_at(&world.atoms.ax, second);
        let mut second_vertical = number_at(&world.atoms.ay, second);
        first_horizontal = first_horizontal * (1.0 - morph) + center_horizontal * morph;
        first_vertical = first_vertical * (1.0 - morph) + center_vertical * morph;
        second_horizontal = second_horizontal * (1.0 - morph) + center_horizontal * morph;
        second_vertical = second_vertical * (1.0 - morph) + center_vertical * morph;
        let flown = projectile(world, bullet)?;
        if check_cross(
            state,
            flown.flight.lx.to_number(),
            flown.flight.ly.to_number(),
            flown.nx,
            flown.ny,
            first_horizontal,
            first_vertical,
            second_horizontal,
            second_vertical,
            bullet,
        ) {
            return Some(true);
        }
    }
    Some(false)
}
