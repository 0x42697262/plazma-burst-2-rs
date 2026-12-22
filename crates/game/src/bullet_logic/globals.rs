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
}
