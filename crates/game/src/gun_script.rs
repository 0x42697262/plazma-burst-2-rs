//! The gun frame scripts of `game/scripts/guns.js` that `PlayerLogic`
//! calls. A gun class keeps its frame scripts as text
//! (`Guns.gun_class_scripts`), which `$АpННAA` (guns.js:6825–6880) turns
//! into functions; one Rust function here stands for one such script,
//! read from the text, never run. `tools/oracle/gun-scripts.ts` parses
//! guns.js and checks that this list names every class that defines one.
use crate::integration::Gun;

/// A gun class whose first frame defines `CanShoot` (`$lOMO1I`). A gun
/// of any other class has none, and `PlayerLogic` reads `undefined`
/// (frame2.js:35518).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanShootScript {
    /// `lazyrain_alien_laser_rifle`, guns.js:3420.
    LazyrainAlienLaserRifle,
    /// `lazyrain_alien_laser_rifle2`, guns.js:3520.
    LazyrainAlienLaserRifle2,
    /// `darkstar_1_owo_rl`, guns.js:5280.
    Darkstar1OwoRl,
    /// `ditzy_focus_beam`, guns.js:6225.
    DitzyFocusBeam,
}

/// Run the `CanShoot` script of the gun's class on the gun.
#[must_use]
pub fn can_shoot(script: CanShootScript, gun: &Gun) -> bool {
    match script {
        CanShootScript::LazyrainAlienLaserRifle => can_shoot_lazyrain_alien_laser_rifle(gun),
        CanShootScript::LazyrainAlienLaserRifle2 => can_shoot_lazyrain_alien_laser_rifle2(gun),
        CanShootScript::Darkstar1OwoRl => can_shoot_darkstar_1_owo_rl(gun),
        CanShootScript::DitzyFocusBeam => can_shoot_ditzy_focus_beam(gun),
    }
}

/// The gun has shots left before it cools down.
///
/// Original: `$lOMO1I` of `lazyrain_alien_laser_rifle`, game/scripts/guns.js:3488–3491
fn can_shoot_lazyrain_alien_laser_rifle(gun: &Gun) -> bool {
    gun.shots_left > 0.0
}

/// The gun has shots left before it cools down.
///
/// Original: `$lOMO1I` of `lazyrain_alien_laser_rifle2`, game/scripts/guns.js:3588–3591
fn can_shoot_lazyrain_alien_laser_rifle2(gun: &Gun) -> bool {
    gun.shots_left > 0.0
}

/// The gun has rockets left before it reloads.
///
/// Original: `$lOMO1I` of `darkstar_1_owo_rl`, game/scripts/guns.js:5344–5347
fn can_shoot_darkstar_1_owo_rl(gun: &Gun) -> bool {
    gun.shots_left > 0.0
}

/// The gun has shots left before it cools down.
///
/// Original: `$lOMO1I` of `ditzy_focus_beam`, game/scripts/guns.js:6293–6296
fn can_shoot_ditzy_focus_beam(gun: &Gun) -> bool {
    gun.shots_left > 0.0
}
