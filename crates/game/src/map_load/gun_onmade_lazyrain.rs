//! The `onmade` scripts of the fan-made `lazyrain_*` gun classes, run by
//! `crate::map_load::gun_onmade::onmade`.
#![expect(clippy::float_cmp, reason = "The original scripts compare exactly")]
use crate::contact::State;
use crate::integration::Gun;
use crate::map_load::gun::GunRecord;

/// The `lazyrain_alien_laser_rifle` class: slot 8, projectile 29, firing sound `beam1`.
///
/// Original: `$ATрIeО` of `lazyrain_alien_laser_rifle`, game/scripts/guns.js:3421–3486
pub(crate) fn onmade_lazyrain_alien_laser_rifle(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 8.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.shots_left = 60.0;
    gun.clip.fire_tim = 0.0;
    gun.stat_power = 0.1 * 2.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 29.0;
    gun.stat_class = 2.0;
    gun.has_sound = true;
    record.sou = "beam1";
    gun.clip.stat_cursor = 2.0;
    gun.knockback_multiplier = 0.0;
    gun.recoil_multiplier = 0.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    record.len1 = 0.0;
    record.len2 = 25.0;
    record.size1 = 7.0;
    record.size2 = 5.0;
    gun.forcars = false;
}

/// The `lazyrain_alien_laser_rifle2` class: slot 8, projectile 29, firing sound `beam1`.
///
/// Original: `$ATрIeО` of `lazyrain_alien_laser_rifle2`, game/scripts/guns.js:3521–3586
pub(crate) fn onmade_lazyrain_alien_laser_rifle2(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 8.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.shots_left = 60.0;
    gun.clip.fire_tim = 0.0;
    gun.stat_power = 0.135 * 2.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 29.0;
    gun.stat_class = 2.0;
    gun.has_sound = true;
    record.sou = "beam1";
    gun.clip.stat_cursor = 2.0;
    gun.knockback_multiplier = 0.0;
    gun.recoil_multiplier = 0.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    record.len1 = 0.0;
    record.len2 = 25.0;
    record.size1 = 7.0;
    record.size2 = 5.0;
    gun.forcars = false;
}

/// The `lazyrain_cannon` class: slot -2, projectile 31, firing sound `wea_vehcannon`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `lazyrain_cannon`, game/scripts/guns.js:3620–3671
pub(crate) fn onmade_lazyrain_cannon(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = -2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 3.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 31.0;
    gun.stat_class = 1.0;
    gun.has_sound = true;
    record.sou = "wea_vehcannon";
    gun.clip.stat_cursor = 2.0;
    if gun.clip.upg == 0.0 {
        gun.stat_power = 0.4;
    }
    if gun.clip.upg == 1.0 {
        gun.stat_power = 1.0;
    }
    if gun.clip.upg == 2.0 {
        gun.stat_power = 2.0;
    }
    if gun.clip.upg == 3.0 {
        gun.stat_power = 4.0;
    }
    record.len1 = 0.0;
    record.len2 = 84.0;
    record.size1 = 27.0;
    record.size2 = 18.0;
    gun.forcars = true;
}

/// The `lazyrain_cannon2` class: slot 5, projectile 31, firing sound `wea_vehcannon`.
///
/// Original: `$ATрIeО` of `lazyrain_cannon2`, game/scripts/guns.js:3671–3723
pub(crate) fn onmade_lazyrain_cannon2(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = -5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 3.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 31.0;
    gun.stat_class = 1.0;
    gun.has_sound = true;
    record.sou = "wea_vehcannon";
    gun.clip.stat_cursor = 2.0;
    gun.stat_power = 2.2;
    record.len1 = 0.0;
    record.len2 = 45.0;
    record.size1 = 10.0;
    record.size2 = 9.0;
    gun.forcars = false;
}

/// The `lazyrain_psi_cutter` class: slot 4, projectile 38, firing sound `wea_rail_alt2`.
///
/// Original: `$ATрIeО` of `lazyrain_psi_cutter`, game/scripts/guns.js:4191–4259
pub(crate) fn onmade_lazyrain_psi_cutter(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.4;
    gun.xpos2 = 1.0;
    gun.stat_power = 5.2;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.25;
    gun.stat_averange_add = 0.2;
    gun.clip.stat_averange_substract = 0.003;
    gun.stat_bullets = 38.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_rail_alt2";
    gun.clip.stat_cursor = 2.0;
    record.len1 = 0.0;
    record.len2 = 63.0;
    record.size1 = 12.0;
    record.size2 = 5.0;
    record.cost = 2700.0;
    record.costupg = 900.0;
    gun.forcars = false;
}

/// The `lazyrain_heal_pistol` class: slot 6, projectile 41, firing sound `dart4`.
///
/// Original: `$ATрIeО` of `lazyrain_heal_pistol`, game/scripts/guns.js:5004–5040
pub(crate) fn onmade_lazyrain_heal_pistol(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 6.0;
    gun.clip.zpos = 8.0;
    gun.ready = true;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 41.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "dart4";
    gun.clip.stat_cursor = 2.0;
    record.cost = 500.0;
    record.costupg = 0.0;
    record.len1 = 0.0;
    record.len2 = 15.0;
    record.size1 = 8.0;
    record.size2 = 7.0;
    gun.forcars = false;
}

/// The `lazyrain_gravy_rl` class: slot 5, projectile 43, firing sound `wea_lazyrain_gravy_rl`.
///
/// Original: `$ATрIeО` of `lazyrain_gravy_rl`, game/scripts/guns.js:5162–5221
pub(crate) fn onmade_lazyrain_gravy_rl(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.6;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 43.0;
    gun.stat_class = 1.0;
    gun.has_sound = true;
    record.sou = "wea_lazyrain_gravy_rl";
    gun.clip.stat_cursor = 2.0;
    record.len1 = 0.0;
    record.len2 = 30.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 1800.0;
    record.costupg = 650.0;
    gun.forcars = false;
}

/// The `lazyrain_gravy_rl2` class: slot 5, projectile 54, firing sound `wea_lazyrain_gravy_rl`.
///
/// Original: `$ATрIeО` of `lazyrain_gravy_rl2`, game/scripts/guns.js:5221–5280
pub(crate) fn onmade_lazyrain_gravy_rl2(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.3;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 54.0;
    gun.stat_class = 1.0;
    gun.has_sound = true;
    record.sou = "wea_lazyrain_gravy_rl";
    gun.clip.stat_cursor = 2.0;
    record.len1 = 0.0;
    record.len2 = 30.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 1800.0;
    record.costupg = 650.0;
    gun.forcars = false;
}

/// The `lazyrain_acid_gl` class: slot 6 in single player on a campaign map, otherwise 5, projectile 52, firing sound `wea_acid_gl3`.
///
/// Original: `$ATрIeО` of `lazyrain_acid_gl`, game/scripts/guns.js:6450–6514
pub(crate) fn onmade_lazyrain_acid_gl(state: &State, gun: &mut Gun, record: &mut GunRecord) {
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
    gun.stat_bullets = 52.0;
    gun.stat_class = 6.0;
    gun.has_sound = true;
    record.sou = "wea_acid_gl3";
    gun.clip.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 15.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 1600.0;
    record.costupg = 200.0;
    gun.forcars = false;
}

/// The `lazyrain_plasma_smg` class: slot 1, projectile 53, firing sound `wea_plasma_smg`.
///
/// Original: `$ATрIeО` of `lazyrain_plasma_smg`, game/scripts/guns.js:6514–6578
pub(crate) fn onmade_lazyrain_plasma_smg(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 1.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.9;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.15;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.06;
    gun.clip.stat_averange_substract = 0.03;
    gun.stat_bullets = 53.0;
    gun.stat_class = 5.0;
    gun.has_sound = true;
    record.sou = "wea_plasma_smg";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 10.0;
    record.size1 = 10.0;
    record.size2 = 6.0;
    record.cost = 1800.0;
    record.costupg = 800.0;
    gun.forcars = false;
}

/// The `lazyrain_plasma_smg2` class: slot 1, projectile 53, firing sound `wea_plasma_smg`.
///
/// Original: `$ATрIeО` of `lazyrain_plasma_smg2`, game/scripts/guns.js:6578–6642
pub(crate) fn onmade_lazyrain_plasma_smg2(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 1.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.5;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.15;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.06;
    gun.clip.stat_averange_substract = 0.03;
    gun.stat_bullets = 53.0;
    gun.stat_class = 5.0;
    gun.has_sound = true;
    record.sou = "wea_plasma_smg";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 10.0;
    record.size1 = 10.0;
    record.size2 = 6.0;
    record.cost = 1800.0;
    record.costupg = 800.0;
    gun.forcars = false;
}
