//! The `onmade` scripts of the fan-made `phsc_*` and `ditzy_*` gun
//! classes, run by `crate::map_load::gun_onmade::onmade`.
#![expect(clippy::float_cmp, reason = "The original scripts compare exactly")]
use crate::contact::State;
use crate::integration::Gun;
use crate::map_load::gun::GunRecord;

/// The `phsc_aug` class: slot 2, projectile 5, firing sound `wea_vehminigun`.
///
/// Original: `$ATрIeО` of `phsc_aug`, game/scripts/guns.js:4818–4878
pub(crate) fn onmade_phsc_aug(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.3;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.02;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.08;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 5.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_vehminigun";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 30.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1400.0;
    record.costupg = 300.0;
    gun.forcars = false;
}

/// The `phsc_plasma_shotgun` class: slot 3, projectile 46, firing sound `wea_plasma_shotgun`.
///
/// Original: `$ATрIeО` of `phsc_plasma_shotgun`, game/scripts/guns.js:5371–5430
pub(crate) fn onmade_phsc_plasma_shotgun(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 3.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.2;
    gun.stat_count = 3.0;
    gun.stat_averange = 0.25;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.1;
    gun.stat_bullets = 46.0;
    gun.stat_class = 5.0;
    gun.has_sound = true;
    record.sou = "wea_plasma_shotgun";
    gun.clip.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 25.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 2000.0;
    record.costupg = 650.0;
    gun.forcars = false;
}

/// The `phsc_android_shotgun` class: slot 3, projectile 47, firing sound `wea_android_shotgun`.
///
/// Original: `$ATрIeО` of `phsc_android_shotgun`, game/scripts/guns.js:5430–5490
pub(crate) fn onmade_phsc_android_shotgun(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 3.0;
    gun.clip.zpos = 7.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.5;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.2;
    gun.stat_count = 3.0;
    gun.stat_averange = 0.2;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.005;
    gun.stat_bullets = 47.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_android_shotgun";
    gun.clip.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 30.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1600.0;
    record.costupg = 300.0;
    gun.forcars = false;
}

/// The `phsc_ph01` class: slot 4, projectile 48, firing sound `wea_ph01`.
///
/// Original: `$ATрIeО` of `phsc_ph01`, game/scripts/guns.js:5608–5668
pub(crate) fn onmade_phsc_ph01(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.7;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.08;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 48.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_ph01";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 40.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1400.0;
    record.costupg = 300.0;
    gun.forcars = false;
}

/// The `phsc_ph01b` class: slot 4, projectile 48, firing sound `wea_ph01`.
///
/// Original: `$ATрIeО` of `phsc_ph01b`, game/scripts/guns.js:5668–5729
pub(crate) fn onmade_phsc_ph01b(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.7;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.08;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 48.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_ph01";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 40.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1400.0;
    record.costupg = 300.0;
    gun.forcars = false;
}

/// The `ditzy_energy_rifle` class: slot 4, projectile 6, firing sound `wea_ditzy_energy_rifle`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `ditzy_energy_rifle`, game/scripts/guns.js:3851–3910
pub(crate) fn onmade_ditzy_energy_rifle(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.8;
    gun.xpos2 = 1.0;
    gun.stat_power = 3.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.25;
    gun.stat_averange_add = 0.2;
    gun.clip.stat_averange_substract = 0.004;
    gun.stat_bullets = 6.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_ditzy_energy_rifle";
    gun.clip.stat_cursor = 2.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    if !state.mp_mode {
        if gun.clip.upg == 0.0 {
            gun.stat_averange = 0.1;
            gun.stat_power = 2.5;
        }
        if gun.clip.upg == 1.0 {
            gun.stat_averange = 0.05;
            gun.stat_power = 3.0;
        }
        if gun.clip.upg == 2.0 {
            gun.stat_averange = 0.02;
            gun.stat_power = 3.5;
        }
        if gun.clip.upg == 3.0 {
            gun.stat_averange = 0.0;
            gun.stat_power = 4.0;
        }
    }
    record.len1 = 0.0;
    record.len2 = 25.0;
    record.size1 = 7.0;
    record.size2 = 5.0;
    gun.forcars = false;
}

/// The `ditzy_cs_ik` class: slot 2, projectile 5, firing sound `wea_ditzy_cs_ik`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `ditzy_cs_ik`, game/scripts/guns.js:5490–5549
pub(crate) fn onmade_ditzy_cs_ik(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.8;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.9;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.15;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 5.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_ditzy_cs_ik";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 30.0;
    record.size1 = 8.0;
    record.size2 = 6.0;
    record.cost = 1200.0;
    record.costupg = 350.0;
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
            gun.stat_power *= 1.0;
        }
    }
    gun.forcars = false;
}

/// The `ditzy_cs_ik2` class: slot 2, projectile 1, firing sound `wea_ditzy_cs_ik2`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `ditzy_cs_ik2`, game/scripts/guns.js:5549–5608
pub(crate) fn onmade_ditzy_cs_ik2(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.8;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.9;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.15;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 1.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_ditzy_cs_ik2";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 30.0;
    record.size1 = 8.0;
    record.size2 = 6.0;
    record.cost = 1200.0;
    record.costupg = 350.0;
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
            gun.stat_power *= 1.0;
        }
    }
    gun.forcars = false;
}

/// The `ditzy_focus_beam` class: slot 8, projectile 51, firing sound `beam5`.
///
/// Original: `$ATрIeО` of `ditzy_focus_beam`, game/scripts/guns.js:6226–6291
pub(crate) fn onmade_ditzy_focus_beam(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 8.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.shots_left = 20.0;
    gun.clip.fire_tim = 0.0;
    gun.stat_power = 0.135 * 2.5;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 51.0;
    gun.stat_class = 2.0;
    gun.has_sound = true;
    record.sou = "beam5";
    gun.clip.stat_cursor = 2.0;
    gun.knockback_multiplier = 0.0;
    gun.recoil_multiplier = 0.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    record.len1 = 0.0;
    record.len2 = 35.0;
    record.size1 = 7.0;
    record.size2 = 5.0;
    gun.forcars = false;
}
