//! Globals of the original that only `bullet_logic` and its callees use.

/// The globals only `bullet_logic` and its callees read or write; the
/// globals other systems share live in [`crate::contact::State`].
#[derive(Debug, Default, Clone, PartialEq)]
pub struct BulletGlobals {
    /// `pb2_bullet.hit_fraction` (`pb2_bullet`, initially 0): the
    /// fraction of the projectile's step, from `lx, ly` to `nx, ny`, at
    /// which the last crossing test found the hit (written at 18013 and
    /// 18211); the characters block sets it to 2 for none and reads it at
    /// 30402–30405.
    pub hit_fraction: f64,
    /// `shnades_next` (initially 0): the slot in `shnades` the next
    /// shield takes, set by `find_next_shield_slot`.
    pub shnades_next: f64,
    /// `nextsh_i2`: the loop variable of `find_next_shield_slot`.
    pub nextsh_i2: f64,
    /// The properties of the global object `pb2_bullet` that
    /// `sweep_against_atom` and its methods write.
    pub pb2_bullet: Pb2Bullet,
    /// The global vector `P`: the projectile's point at a time of the
    /// crossing search.
    pub segment_point: ScratchVector,
    /// The global vector `A`: the first atom's point at that time.
    pub segment_start: ScratchVector,
    /// The global vector `B`: the second atom's point at that time.
    pub segment_end: ScratchVector,
    /// The global vector `segment_closest`: the point of the segment
    /// from `A` to `B` closest to `P`, which `distance2_to_segment`
    /// writes.
    pub segment_closest: ScratchVector,
}

/// An object of the class `Point`: a point, `(0, 0)` when made.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct ScratchVector {
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
}

/// The properties of `pb2_bullet` besides `hit_fraction`, the constants
/// `step_position` and `step_share` and its methods; each is `undefined`
/// (`None`) until `sweep_against_atom` or `hits` first writes it.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Pb2Bullet {
    /// `start_horizontal`: the projectile's `lx`.
    pub start_horizontal: Option<f64>,
    /// `start_vertical`: the projectile's `ly`.
    pub start_vertical: Option<f64>,
    /// `step_horizontal`: `nx-lx`.
    pub step_horizontal: Option<f64>,
    /// `step_vertical`: `ny-ly`.
    pub step_vertical: Option<f64>,
    /// `csolver_maxx`: `Math.max(lx, nx)`.
    pub right_edge: Option<f64>,
    /// `csolver_minx`: `Math.min(lx, nx)`.
    pub left_edge: Option<f64>,
    /// `csolver_maxy`: `Math.max(ly, ny)`.
    pub bottom_edge: Option<f64>,
    /// `csolver_miny`: `Math.min(ly, ny)`.
    pub top_edge: Option<f64>,
    /// `radius_squared`: the atom's radius squared.
    pub radius_squared: Option<f64>,
    /// `atom_start_horizontal`: the atom's position at the share
    /// `step_position` of its step.
    pub atom_start_horizontal: Option<f64>,
    /// `atom_start_vertical`.
    pub atom_start_vertical: Option<f64>,
    /// `atom_step_horizontal`: the atom's step times `step_share`.
    pub atom_step_horizontal: Option<f64>,
    /// `atom_step_vertical`.
    pub atom_step_vertical: Option<f64>,
    /// `relative_horizontal`: the projectile's start relative to
    /// the atom's.
    pub relative_horizontal: Option<f64>,
    /// `relative_vertical`.
    pub relative_vertical: Option<f64>,
    /// `relative_step_horizontal`: the projectile's step relative
    /// to the atom's.
    pub relative_step_horizontal: Option<f64>,
    /// `relative_step_vertical`.
    pub relative_step_vertical: Option<f64>,
}
