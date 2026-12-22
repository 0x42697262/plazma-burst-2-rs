//! Globals of the original that only `bullet_logic` and its callees use.

/// The globals only `bullet_logic` and its callees read or write; the
/// globals other systems share live in [`crate::contact::State`].
#[derive(Debug, Default, Clone, PartialEq)]
pub struct BulletGlobals {
    /// Loop variable `i7` (`$cеНlН`) of the inner loop, frame2.js:28411.
    pub i7: f64,
    /// `pb2_bullet.$ОTАpА` (`$TeMpeI`, frame2.js:17960, initially 0): the
    /// fraction of the projectile's step, from `lx, ly` to `nx, ny`, at
    /// which the last crossing test found the hit (written at 18013 and
    /// 18211); the characters block sets it to 2 for none (30328) and
    /// reads it at 30402–30405.
    pub hit_fraction: f64,
    /// `shnades_next` (`$рТTcl`, frame2.js:4841, initially 0): the slot
    /// in `shnades` the next shield takes, set by
    /// `find_next_shield_slot` (`$оpHНI`, frame2.js:6793–6809).
    pub shnades_next: f64,
    /// `nextsh_i2` (`$0МMOM`, frame2.js:6792): the loop variable of
    /// `find_next_shield_slot` (`$оpHНI`, frame2.js:6793–6809).
    pub nextsh_i2: f64,
    /// The properties of the global object `pb2_bullet` (`$TeMpeI`,
    /// frame2.js:17956) that `$ТОрoMO` and its methods write.
    pub pb2_bullet: Pb2Bullet,
    /// The global vector `P` (frame2.js:18239): the projectile's point at
    /// a time of the crossing search.
    pub segment_point: ScratchVector,
    /// The global vector `A` (frame2.js:18240): the first atom's point at
    /// that time.
    pub segment_start: ScratchVector,
    /// The global vector `B` (frame2.js:18241): the second atom's point at
    /// that time.
    pub segment_end: ScratchVector,
    /// The global vector `$АеAОIО` (frame2.js:18238): the point of the
    /// segment from `A` to `B` closest to `P`, which `$ТMTOM` writes.
    pub segment_closest: ScratchVector,
}

/// An object of the class `$AlIНlТ` (frame2.js:18220–18237): a point,
/// `(0, 0)` when made.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct ScratchVector {
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
}

/// The properties of `pb2_bullet` (`$TeMpeI`) besides `$ОTАpА`, the
/// constants `$TeeАTе` and `$TAecМО` and its methods; each is `undefined`
/// (`None`) until `$ТОрoMO` (frame2.js:18104–18152) or `$АMMeео`
/// (17970–18007) first writes it.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Pb2Bullet {
    /// `$e0оpМO`: the projectile's `lx`.
    pub start_horizontal: Option<f64>,
    /// `$oОТеcA`: the projectile's `ly`.
    pub start_vertical: Option<f64>,
    /// `$TОАМНА`: `nx-lx`.
    pub step_horizontal: Option<f64>,
    /// `$eHеTМО`: `ny-ly`.
    pub step_vertical: Option<f64>,
    /// `csolver_maxx` (`$оo0pcI`): `Math.max(lx, nx)`.
    pub right_edge: Option<f64>,
    /// `csolver_minx` (`$pо1MHе`): `Math.min(lx, nx)`.
    pub left_edge: Option<f64>,
    /// `csolver_maxy` (`$еНTIpe`): `Math.max(ly, ny)`.
    pub bottom_edge: Option<f64>,
    /// `csolver_miny` (`$eHоcIT`): `Math.min(ly, ny)`.
    pub top_edge: Option<f64>,
    /// `$оlОooM`: the atom's radius squared.
    pub radius_squared: Option<f64>,
    /// `$cсOоOc`: the atom's position at the share `$TeeАTе` of its step.
    pub atom_start_horizontal: Option<f64>,
    /// `$pАоAеp`.
    pub atom_start_vertical: Option<f64>,
    /// `$МOlОМl`: the atom's step times `$TAecМО`.
    pub atom_step_horizontal: Option<f64>,
    /// `$cсTеАе`.
    pub atom_step_vertical: Option<f64>,
    /// `$pсoOОо`: the projectile's start relative to the atom's.
    pub relative_horizontal: Option<f64>,
    /// `$ррАpIс`.
    pub relative_vertical: Option<f64>,
    /// `$10cIeO`: the projectile's step relative to the atom's.
    pub relative_step_horizontal: Option<f64>,
    /// `$loeТTT`.
    pub relative_step_vertical: Option<f64>,
}
