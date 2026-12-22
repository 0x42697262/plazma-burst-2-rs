//! Whether a projectile's last step crosses an atom or a polygon of atoms:
//! `$0cc1АA` and `$ТОрoMO` with the swept circle test of the global
//! object `pb2_bullet` (`$TeMpeI`, frame2.js:17956–18017), and `$ААHМpc`.
//!
//! `pb2_bullet` keeps its properties between calls, but `$ТОрoMO` and
//! `$АMMeео` write each one before they read it, so they live in
//! [`SweptCircle`] for one call. Only `$ОTАpА`, which the characters'
//! block reads later, is a global:
//! [`crate::bullet_logic::globals::BulletGlobals::hit_fraction`].
use crate::atom::{World, slot};
use crate::barrel::number_at;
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

/// The properties of `pb2_bullet` one test writes and reads: the
/// projectile's step and the step relative to the atom.
#[derive(Debug, Clone, Copy)]
struct SweptCircle {
    /// `$e0оpМO`: the projectile's `lx`.
    start_horizontal: f64,
    /// `$oОТеcA`: the projectile's `ly`.
    start_vertical: f64,
    /// `$TОАМНА`: `nx-lx`.
    step_horizontal: f64,
    /// `$eHеTМО`: `ny-ly`.
    step_vertical: f64,
    /// `$оlОooM`: the atom's radius squared.
    radius_squared: f64,
    /// `$pсoOОо`: the projectile's start relative to the atom's.
    relative_horizontal: f64,
    /// `$ррАpIс`.
    relative_vertical: f64,
    /// `$10cIeO`: the projectile's step relative to the atom's.
    relative_step_horizontal: f64,
    /// `$loeТTT`.
    relative_step_vertical: f64,
}

impl SweptCircle {
    /// The squared distance between the projectile and the atom at time
    /// `time` of the step, 0 at its start and 1 at its end.
    ///
    /// Original: `$TeMpeI.$Tо00pр`, game/scripts/frame2.js:17963–17968
    fn distance_squared_at(&self, time: f64) -> f64 {
        let horizontal = self.relative_horizontal + self.relative_step_horizontal * time;
        let vertical = self.relative_vertical + self.relative_step_vertical * time;
        horizontal * horizontal + vertical * vertical
    }

    /// Whether the projectile's step passes within `radius` of the atom
    /// moving from (`last_horizontal`, `last_vertical`) to
    /// (`horizontal`, `vertical`): the closest of the start, the end and
    /// the closest approach inside the step.
    ///
    /// Original: `$TeMpeI.$АMMeео`, game/scripts/frame2.js:17970–18007
    fn hits(
        &mut self,
        state: &mut State,
        atom_now: (f64, f64),
        atom_last: (f64, f64),
        radius: f64,
    ) -> bool {
        let (horizontal, vertical) = atom_now;
        let (last_horizontal, last_vertical) = atom_last;
        self.radius_squared = radius * radius;
        let atom_start_horizontal =
            last_horizontal + (horizontal - last_horizontal) * ATOM_START_SHARE;
        let atom_start_vertical = last_vertical + (vertical - last_vertical) * ATOM_START_SHARE;
        let atom_step_horizontal = (horizontal - last_horizontal) * ATOM_STEP_SHARE;
        let atom_step_vertical = (vertical - last_vertical) * ATOM_STEP_SHARE;
        self.relative_horizontal = self.start_horizontal - atom_start_horizontal;
        self.relative_vertical = self.start_vertical - atom_start_vertical;
        self.relative_step_horizontal = self.step_horizontal - atom_step_horizontal;
        self.relative_step_vertical = self.step_vertical - atom_step_vertical;
        let at_start = self.distance_squared_at(0.0);
        if self.relative_step_horizontal != 0.0 || self.relative_step_vertical != 0.0 {
            let at_end = self.distance_squared_at(1.0);
            let closest =
                (-DERIVATIVE_FACTOR * self.relative_horizontal * self.relative_step_horizontal
                    - DERIVATIVE_FACTOR * self.relative_vertical * self.relative_step_vertical)
                    / (DERIVATIVE_FACTOR
                        * self.relative_step_horizontal
                        * self.relative_step_horizontal
                        + DERIVATIVE_FACTOR
                            * self.relative_step_vertical
                            * self.relative_step_vertical);
            if closest > 0.0 && closest < 1.0 {
                let at_closest = self.distance_squared_at(closest);
                if at_closest <= at_start && at_closest <= at_end {
                    return self.accept(state, closest, at_closest);
                }
            }
            if at_end < at_start {
                return self.accept(state, 1.0, at_end);
            }
        }
        self.accept(state, 0.0, at_start)
    }

    /// Whether the squared distance `distance_squared` at time `time` is
    /// within the radius; on a hit the time goes to `$ОTАpА`.
    ///
    /// Original: `$TeMpeI.$TApеoН`, game/scripts/frame2.js:18009–18017
    fn accept(&self, state: &mut State, time: f64, distance_squared: f64) -> bool {
        if distance_squared <= self.radius_squared {
            state.bullet_logic.hit_fraction = time;
            return true;
        }
        false
    }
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
    atom: f64,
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
    atom: f64,
) -> Option<bool> {
    let flown = projectile(world, bullet)?;
    let last_horizontal = flown.flight.lx.to_number();
    let last_vertical = flown.flight.ly.to_number();
    let mut circle = SweptCircle {
        start_horizontal: last_horizontal,
        start_vertical: last_vertical,
        step_horizontal: flown.nx - last_horizontal,
        step_vertical: flown.ny - last_vertical,
        radius_squared: 0.0,
        relative_horizontal: 0.0,
        relative_vertical: 0.0,
        relative_step_horizontal: 0.0,
        relative_step_vertical: 0.0,
    };
    let right_edge = js_max(last_horizontal, flown.nx);
    let left_edge = js_min(last_horizontal, flown.nx);
    let bottom_edge = js_max(last_vertical, flown.ny);
    let top_edge = js_min(last_vertical, flown.ny);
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
    Some(circle.hits(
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
pub(crate) fn crosses_polygon(
    state: &mut State,
    world: &mut World,
    bullet: f64,
    atoms: &[f64],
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
