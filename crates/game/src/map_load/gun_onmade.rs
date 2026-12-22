//! The `onmade` scripts (`$ATрIeО`) of the gun classes, which
//! `make_gun_by_class` calls once it has placed the clip: each sets the
//! gun's stats, its upgrade's share of them outside multiplayer, its two
//! atoms' offsets and sizes, then calls `create_gun` and shows frame 2.
//! A class keeps the script as the text of its first frame in
//! `Guns.gun_class_scripts` (game/scripts/guns.js), which `$АpННAA`
//! (guns.js:6814–6880) turns into a function stored on the clip.
//!
//! # Incomplete
//! Only the scripts of the seven classes of
//! `crate::map_load::gun_class::CLASS_FRAMES` are translated; a gun of
//! any other class stops at frame2.js:9039 with
//! [`LoadError::Untranslated`].
#![expect(clippy::float_cmp, reason = "The original scripts compare exactly")]
use crate::atom::World;
use crate::contact::{Events, State};
use crate::gun_frame::goto_and_stop;
use crate::integration::Gun;
use crate::map_load::LoadError;
use crate::map_load::gun::GunRecord;
use crate::map_load::gun_class::ONMADE_LINE;
use crate::map_load::level::Level;

/// The frame every `onmade` script shows last.
///
/// Original: literal in `$ATрIeО` of `gun_pistol`, game/scripts/guns.js:704–704
const MADE_FRAME: f64 = 2.0;

/// Run the `onmade` script of the class of gun `at`, then its last two
/// statements, which every script shares: `create_gun(this)` and
/// `this.gotoAndStop(2)`.
///
/// # Errors
/// [`LoadError::Untranslated`] at frame2.js:9039 for a class whose script
/// is not translated, or whose frame 2 script is not
/// ([`crate::gun_frame::UNTRANSLATED_FRAME_SCRIPTS`]);
/// [`LoadError::Unrepresentable`] where the gun is missing.
pub(crate) fn onmade(
    state: &State,
    world: &mut World,
    level: &mut Level,
    at: usize,
    events: &mut Events,
) -> Result<(), LoadError> {
    let gun = world
        .guns
        .get_mut(at)
        .ok_or(LoadError::Unrepresentable(ONMADE_LINE))?;
    let record = level
        .guns
        .get_mut(at)
        .ok_or(LoadError::Unrepresentable(ONMADE_LINE))?;
    match record.class {
        "gun_defibrillator" => onmade_gun_defibrillator(gun, record),
        "gun_gl" => onmade_gun_gl(state, gun, record),
        "gun_pistol" => onmade_gun_pistol(state, gun, record),
        "gun_pistol2" => onmade_gun_pistol2(state, gun, record),
        "gun_plasmagun" => onmade_gun_plasmagun(state, gun, record),
        "gun_rl" => onmade_gun_rl(state, gun, record),
        "gun_shotgun" => onmade_gun_shotgun(state, gun, record),
        _ => return Err(LoadError::Untranslated(ONMADE_LINE)),
    }
    create_gun();
    goto_and_stop(world, events, at, MADE_FRAME).ok_or(LoadError::Untranslated(ONMADE_LINE))
}

/// `create_gun(gun)`, which every `onmade` script calls: its body is
/// empty.
///
/// Original: `$MО1ОНA`, game/scripts/frame2.js:8568–8572
/// Flash: `create_gun`, `flash/pb2_re34_fla/MainTimeline.as:9985`
const fn create_gun() {}

/// The defibrillator heals, has no upgrades and no spread.
///
/// Original: `$ATрIeО` of `gun_defibrillator`, game/scripts/guns.js:297–332
fn onmade_gun_defibrillator(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 6.0;
    gun.clip.zpos = 0.0;
    gun.ready = true;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.0;
    gun.stat_count = 0.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 4.0;
    gun.stat_class = 7.0;
    gun.has_sound = true;
    record.sou = "wea_defibrillator";
    record.stat_cursor = 2.0;
    record.cost = 500.0;
    record.costupg = 0.0;
    record.len1 = 0.0;
    record.len2 = 15.0;
    record.size1 = 8.0;
    record.size2 = 7.0;
    gun.forcars = false;
}

/// The grenade launcher: slot 6 in single player on a campaign map,
/// otherwise 5; its fourth upgrade fires two grenades with more spread.
///
/// Original: `$ATрIeО` of `gun_gl`, game/scripts/guns.js:378–441
fn onmade_gun_gl(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    if !state.mp_mode && !state.force_custom_map {
        gun.wep = 6.0;
    } else {
        gun.wep = 5.0;
    }
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.6;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.003;
    gun.stat_bullets = 8.0;
    gun.stat_class = 4.0;
    gun.has_sound = true;
    record.sou = "wea_gl";
    record.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 15.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 1600.0;
    record.costupg = 200.0;
    if !state.mp_mode {
        if gun.clip.upg == 0.0 {
            gun.stat_power *= 0.75;
        }
        if gun.clip.upg == 1.0 {
            gun.stat_power *= 1.0;
        }
        if gun.clip.upg == 2.0 {
            gun.stat_power *= 1.5;
        }
        if gun.clip.upg == 3.0 {
            gun.stat_count = 2.0;
            gun.stat_averange = 0.3;
        }
    }
    gun.forcars = false;
}

/// The pistol.
///
/// Original: `$ATрIeО` of `gun_pistol`, game/scripts/guns.js:646–705
fn onmade_gun_pistol(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 1.0;
    gun.clip.zpos = 7.0;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.ready = true;
    gun.stat_power = 1.3;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 3.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_pistol";
    record.stat_cursor = 0.0;
    record.cost = 800.0;
    record.costupg = 200.0;
    if !state.mp_mode {
        if gun.clip.upg == 0.0 {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.7;
        }
        if gun.clip.upg == 1.0 {
            gun.stat_averange *= 1.25;
            gun.stat_power *= 0.8;
        }
        if gun.clip.upg == 2.0 {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.9;
        }
        if gun.clip.upg == 3.0 {
            gun.stat_averange *= 0.5;
            gun.stat_power *= 1.0;
        }
    }
    record.len1 = 0.0;
    record.len2 = 15.0;
    record.size1 = 5.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The second pistol.
///
/// Original: `$ATрIeО` of `gun_pistol2`, game/scripts/guns.js:778–837
fn onmade_gun_pistol2(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 1.0;
    gun.clip.zpos = 7.0;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.ready = true;
    gun.stat_power = 1.1;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.02;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.005;
    gun.stat_bullets = 5.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_pistol2";
    record.stat_cursor = 0.0;
    record.cost = 750.0;
    record.costupg = 125.0;
    if !state.mp_mode {
        if gun.clip.upg == 0.0 {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.7;
        }
        if gun.clip.upg == 1.0 {
            gun.stat_averange *= 1.25;
            gun.stat_power *= 0.8;
        }
        if gun.clip.upg == 2.0 {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.9;
        }
        if gun.clip.upg == 3.0 {
            gun.stat_averange *= 0.5;
            gun.stat_power *= 1.0;
        }
    }
    record.len1 = 0.0;
    record.len2 = 15.0;
    record.size1 = 5.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The plasma gun.
///
/// Original: `$ATрIeО` of `gun_plasmagun`, game/scripts/guns.js:1186–1244
fn onmade_gun_plasmagun(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 8.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.4;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.25;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.015;
    gun.stat_bullets = 12.0;
    gun.stat_class = 5.0;
    gun.has_sound = true;
    record.sou = "wea_plasmagun";
    record.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 25.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 2000.0;
    record.costupg = 650.0;
    if !state.mp_mode {
        if gun.clip.upg == 0.0 {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.4;
        }
        if gun.clip.upg == 1.0 {
            gun.stat_averange *= 1.25;
            gun.stat_power *= 0.65;
        }
        if gun.clip.upg == 2.0 {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.8;
        }
        if gun.clip.upg == 3.0 {
            gun.stat_averange *= 0.5;
            gun.stat_power *= 1.0;
        }
    }
    gun.forcars = false;
}

/// The rocket launcher.
///
/// Original: `$ATрIeО` of `gun_rl`, game/scripts/guns.js:1765–1823
fn onmade_gun_rl(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 2.5;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.2;
    gun.clip.stat_averange_substract = 0.005;
    gun.stat_bullets = 7.0;
    gun.stat_class = 1.0;
    gun.has_sound = true;
    record.sou = "wea_rocket_launch";
    record.stat_cursor = 2.0;
    record.len1 = 0.0;
    record.len2 = 25.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 1800.0;
    record.costupg = 650.0;
    if !state.mp_mode {
        if gun.clip.upg == 0.0 {
            gun.stat_averange *= 2.0;
            gun.stat_power *= 0.7;
        }
        if gun.clip.upg == 1.0 {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.8;
        }
        if gun.clip.upg == 2.0 {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.9;
        }
        if gun.clip.upg == 3.0 {
            gun.stat_averange *= 0.5;
            gun.stat_power *= 1.0;
        }
    }
    gun.forcars = false;
}

/// The shotgun: three pellets; its fourth upgrade keeps the spread.
///
/// Original: `$ATрIeО` of `gun_shotgun`, game/scripts/guns.js:2014–2074
fn onmade_gun_shotgun(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 3.0;
    gun.clip.zpos = 9.0;
    gun.ready = true;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.1;
    gun.stat_count = 3.0;
    gun.stat_averange = 0.2;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.005;
    gun.stat_bullets = 2.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_shotgun";
    record.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 15.0;
    record.size1 = 7.0;
    record.size2 = 3.0;
    record.cost = 1500.0;
    record.costupg = 400.0;
    if !state.mp_mode {
        if gun.clip.upg == 0.0 {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.5;
            gun.stat_count = 3.0;
        }
        if gun.clip.upg == 1.0 {
            gun.stat_averange *= 1.25;
            gun.stat_power *= 0.65;
        }
        if gun.clip.upg == 2.0 {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.75;
        }
        if gun.clip.upg == 3.0 {
            gun.stat_power *= 1.0;
        }
    }
    gun.forcars = false;
}
