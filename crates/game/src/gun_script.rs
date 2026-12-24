//! The gun frame scripts of `game/scripts/guns.js` that `PlayerLogic`
//! calls. A gun class keeps its frame scripts as text
//! (`Guns.gun_class_scripts`), which `$АpННAA` (guns.js:6825–6880) turns
//! into functions; one Rust function here stands for one such script,
//! read from the text, never run. `tools/oracle/gun-scripts.ts` parses
//! guns.js and checks that this list names every class that defines one.
use crate::contact::{Events, Sound, State};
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

/// A gun class whose first frame defines `ThinkNow` (`$clО0Aр`), which
/// the gun loop calls each tick with the tick speed (frame2.js:40529). A
/// gun of any other class has none, and the gun loop reads `undefined`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinkNowScript {
    /// `gun_oicw`, guns.js:608.
    GunOicw,
    /// `lazyrain_alien_laser_rifle`, guns.js:3493.
    LazyrainAlienLaserRifle,
    /// `lazyrain_alien_laser_rifle2`, guns.js:3593.
    LazyrainAlienLaserRifle2,
    /// `roxxar_rifle`, guns.js:4036.
    RoxxarRifle,
    /// `incompetence_cr30`, guns.js:4447.
    IncompetenceCr30,
    /// `darkstar_1_owo_rl`, guns.js:5349.
    Darkstar1OwoRl,
    /// `ditzy_focus_beam`, guns.js:6298.
    DitzyFocusBeam,
}

/// Shots a two-shot rifle is refilled to.
///
/// Original: literal in `$clО0Aр` of `gun_oicw`, game/scripts/guns.js:613–614
const TWO_SHOTS: f64 = 2.0;

/// Shots an alien laser rifle is refilled to.
///
/// Original: literal in `$clО0Aр` of `lazyrain_alien_laser_rifle`, game/scripts/guns.js:3501–3503
const LASER_SHOTS: f64 = 60.0;

/// Rockets `darkstar_1_owo_rl` is refilled to.
///
/// Original: literal in `$clО0Aр` of `darkstar_1_owo_rl`, game/scripts/guns.js:5357–5359
const OWO_ROCKETS: f64 = 4.0;

/// Shots `ditzy_focus_beam` is refilled to.
///
/// Original: literal in `$clО0Aр` of `ditzy_focus_beam`, game/scripts/guns.js:6306–6308
const FOCUS_BEAM_SHOTS: f64 = 20.0;

/// Run the `ThinkNow` script of the gun's class on the gun with the tick
/// speed `speed`: once `fire_tim` runs out the shots are refilled, some
/// classes with a sound at the gun. `None` where that sound throws
/// ([`crate::positioned_sound::place_sound`]).
pub fn think_now(
    script: ThinkNowScript,
    state: &mut State,
    gun: &mut Gun,
    events: &mut Events,
    speed: f64,
) -> Option<()> {
    match script {
        ThinkNowScript::GunOicw => think_now_gun_oicw(gun, speed),
        ThinkNowScript::LazyrainAlienLaserRifle => {
            think_now_lazyrain_alien_laser_rifle(state, gun, events, speed)?;
        }
        ThinkNowScript::LazyrainAlienLaserRifle2 => {
            think_now_lazyrain_alien_laser_rifle2(state, gun, events, speed)?;
        }
        ThinkNowScript::RoxxarRifle => think_now_roxxar_rifle(gun, speed),
        ThinkNowScript::IncompetenceCr30 => think_now_incompetence_cr30(gun, speed),
        ThinkNowScript::Darkstar1OwoRl => think_now_darkstar_1_owo_rl(state, gun, events, speed)?,
        ThinkNowScript::DitzyFocusBeam => think_now_ditzy_focus_beam(state, gun, events, speed)?,
    }
    Some(())
}

/// Refill two shots once the cooldown is over.
///
/// Original: `$clО0Aр` of `gun_oicw`, game/scripts/guns.js:608–615
fn think_now_gun_oicw(gun: &mut Gun, speed: f64) {
    if gun.clip.fire_tim > 0.0 {
        gun.clip.fire_tim -= speed;
    } else if gun.shots_left < TWO_SHOTS {
        gun.shots_left = TWO_SHOTS;
    }
}

/// Refill 60 shots with a recharge sound once the cooldown is over.
///
/// Original: `$clО0Aр` of `lazyrain_alien_laser_rifle`, game/scripts/guns.js:3493–3507
fn think_now_lazyrain_alien_laser_rifle(
    state: &mut State,
    gun: &mut Gun,
    events: &mut Events,
    speed: f64,
) -> Option<()> {
    if gun.clip.fire_tim > 0.0 {
        gun.clip.fire_tim -= speed;
    } else if gun.shots_left < LASER_SHOTS {
        gun.shots_left = LASER_SHOTS;
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::Beam1RechargeB,
            gun.position_horizontal,
            gun.position_vertical,
        )?;
    }
    Some(())
}

/// Refill 60 shots with a recharge sound once the cooldown is over.
///
/// Original: `$clО0Aр` of `lazyrain_alien_laser_rifle2`, game/scripts/guns.js:3593–3607
fn think_now_lazyrain_alien_laser_rifle2(
    state: &mut State,
    gun: &mut Gun,
    events: &mut Events,
    speed: f64,
) -> Option<()> {
    if gun.clip.fire_tim > 0.0 {
        gun.clip.fire_tim -= speed;
    } else if gun.shots_left < LASER_SHOTS {
        gun.shots_left = LASER_SHOTS;
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::Beam1RechargeB,
            gun.position_horizontal,
            gun.position_vertical,
        )?;
    }
    Some(())
}

/// Refill two shots once the cooldown is over.
///
/// Original: `$clО0Aр` of `roxxar_rifle`, game/scripts/guns.js:4036–4043
fn think_now_roxxar_rifle(gun: &mut Gun, speed: f64) {
    if gun.clip.fire_tim > 0.0 {
        gun.clip.fire_tim -= speed;
    } else if gun.shots_left < TWO_SHOTS {
        gun.shots_left = TWO_SHOTS;
    }
}

/// Refill two shots once the cooldown is over.
///
/// Original: `$clО0Aр` of `incompetence_cr30`, game/scripts/guns.js:4447–4454
fn think_now_incompetence_cr30(gun: &mut Gun, speed: f64) {
    if gun.clip.fire_tim > 0.0 {
        gun.clip.fire_tim -= speed;
    } else if gun.shots_left < TWO_SHOTS {
        gun.shots_left = TWO_SHOTS;
    }
}

/// Refill four rockets with a reload sound once the cooldown is over.
///
/// Original: `$clО0Aр` of `darkstar_1_owo_rl`, game/scripts/guns.js:5349–5363
fn think_now_darkstar_1_owo_rl(
    state: &mut State,
    gun: &mut Gun,
    events: &mut Events,
    speed: f64,
) -> Option<()> {
    if gun.clip.fire_tim > 0.0 {
        gun.clip.fire_tim -= speed;
    } else if gun.shots_left < OWO_ROCKETS {
        gun.shots_left = OWO_ROCKETS;
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::RlReload,
            gun.position_horizontal,
            gun.position_vertical,
        )?;
    }
    Some(())
}

/// Refill 20 shots with a recharge sound once the cooldown is over.
///
/// Original: `$clО0Aр` of `ditzy_focus_beam`, game/scripts/guns.js:6298–6312
fn think_now_ditzy_focus_beam(
    state: &mut State,
    gun: &mut Gun,
    events: &mut Events,
    speed: f64,
) -> Option<()> {
    if gun.clip.fire_tim > 0.0 {
        gun.clip.fire_tim -= speed;
    } else if gun.shots_left < FOCUS_BEAM_SHOTS {
        gun.shots_left = FOCUS_BEAM_SHOTS;
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::Beam5RechargeB,
            gun.position_horizontal,
            gun.position_vertical,
        )?;
    }
    Some(())
}
