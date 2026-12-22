//! The `onmade` scripts of the fan-made `moonhawk_*` and `roxxar_*` gun
//! classes, run by `crate::map_load::gun_onmade::onmade`.
#![expect(clippy::float_cmp, reason = "The original scripts compare exactly")]
use crate::contact::State;
use crate::integration::Gun;
use crate::map_load::gun::GunRecord;

/// The `moonhawk_phantom` class: slot 2, projectile 1, firing sound `wea_vehminigun`.
///
/// Original: `$ATрIeО` of `moonhawk_phantom`, game/scripts/guns.js:3723–3756
pub(crate) fn onmade_moonhawk_phantom(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.7;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.1;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.1;
    gun.stat_bullets = 1.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_vehminigun";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 38.0;
    record.size1 = 8.0;
    record.size2 = 6.0;
    gun.forcars = false;
}

/// The `moonhawk_phantom2` class: slot 2, projectile 1, firing sound `wea_vehminigun`.
///
/// Original: `$ATрIeО` of `moonhawk_phantom2`, game/scripts/guns.js:3756–3789
pub(crate) fn onmade_moonhawk_phantom2(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.7;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.1;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.1;
    gun.stat_bullets = 1.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_vehminigun";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 38.0;
    record.size1 = 8.0;
    record.size2 = 6.0;
    gun.forcars = false;
}

/// The `moonhawk_smg` class: slot 1, projectile 33, firing sound `wea_moonhawk_smg2`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `moonhawk_smg`, game/scripts/guns.js:3789–3851
pub(crate) fn onmade_moonhawk_smg(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 1.0;
    gun.clip.zpos = 3.0 + 2.5;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.8;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.5;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.05;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.3;
    gun.stat_averange_add = 0.15;
    gun.clip.stat_averange_substract = 0.03;
    gun.stat_bullets = 33.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_moonhawk_smg2";
    gun.clip.stat_cursor = 0.0;
    record.cost = 1300.0;
    record.costupg = 200.0;
    if !state.mp_mode {
        if gun.clip.upg == 0.0 {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.7;
        }
        if gun.clip.upg == 1.0 {
            gun.stat_averange *= 1.25;
            gun.stat_power *= 0.8;
            gun.stat_averange_add *= 0.9;
        }
        if gun.clip.upg == 2.0 {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.9;
            gun.stat_averange_add *= 0.8;
        }
        if gun.clip.upg == 3.0 {
            gun.stat_power *= 1.0;
            gun.stat_averange_add *= 0.7;
        }
    }
    record.len1 = 0.0;
    record.len2 = 17.0;
    record.size1 = 7.0;
    record.size2 = 6.0;
    gun.forcars = false;
}

/// The `moonhawk_crossfire` class: slot 5, projectile 37, firing sound `wea_crossfire2`.
///
/// Original: `$ATрIeО` of `moonhawk_crossfire`, game/scripts/guns.js:4128–4191
pub(crate) fn onmade_moonhawk_crossfire(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 2.5;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.25;
    gun.stat_averange_add = 0.2;
    gun.clip.stat_averange_substract = 0.004;
    gun.stat_bullets = 37.0;
    gun.stat_class = 5.0;
    gun.has_sound = true;
    record.sou = "wea_crossfire2";
    gun.clip.stat_cursor = 2.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    record.len1 = -6.0;
    record.len2 = 28.0;
    record.size1 = 10.0;
    record.size2 = 6.0;
    gun.forcars = false;
}

/// The `moonhawk_railgun` class: slot 4, projectile 40, firing sound `wea_moonhawk_railgun`.
///
/// Original: `$ATрIeО` of `moonhawk_railgun`, game/scripts/guns.js:4878–4941
pub(crate) fn onmade_moonhawk_railgun(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.5;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.25;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 40.0;
    gun.stat_class = 2.0;
    gun.has_sound = true;
    record.sou = "wea_moonhawk_railgun";
    gun.clip.stat_cursor = 2.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    record.len1 = 0.0;
    record.len2 = 22.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The `moonhawk_railgun2` class: slot 4, projectile 40, firing sound `wea_moonhawk_railgun`.
///
/// Original: `$ATрIeО` of `moonhawk_railgun2`, game/scripts/guns.js:4941–5004
pub(crate) fn onmade_moonhawk_railgun2(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.5;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.25;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 40.0;
    gun.stat_class = 2.0;
    gun.has_sound = true;
    record.sou = "wea_moonhawk_railgun";
    gun.clip.stat_cursor = 2.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    record.len1 = 0.0;
    record.len2 = 22.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The `roxxar_marksman_rifle` class: slot 4, projectile 36, firing sound `wea_railgun`.
///
/// Original: `$ATрIeО` of `roxxar_marksman_rifle`, game/scripts/guns.js:3911–3947
pub(crate) fn onmade_roxxar_marksman_rifle(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 4.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.4;
    gun.xpos2 = 1.0;
    gun.stat_power = 2.9;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.25;
    gun.stat_averange_add = 0.2;
    gun.clip.stat_averange_substract = 0.004;
    gun.stat_bullets = 36.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_railgun";
    gun.clip.stat_cursor = 2.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    record.len1 = 0.0;
    record.len2 = 45.0;
    record.size1 = 9.0;
    record.size2 = 5.0;
    gun.forcars = false;
}

/// The `roxxar_pistol` class: slot 1, projectile 35, firing sound `wea_vehminigun`.
///
/// Original: `$ATрIeО` of `roxxar_pistol`, game/scripts/guns.js:3952–3991
pub(crate) fn onmade_roxxar_pistol(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 1.0;
    gun.clip.zpos = 7.0;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.ready = true;
    gun.stat_power = 1.9;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.15;
    gun.clip.stat_averange_substract = 0.006;
    gun.stat_bullets = 35.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_vehminigun";
    gun.clip.stat_cursor = 0.0;
    record.cost = 800.0;
    record.costupg = 200.0;
    record.len1 = 0.0;
    record.len2 = 15.0;
    record.size1 = 5.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The `roxxar_rifle` class: slot 3, projectile 34, firing sound `wea_roxxar_rifle`.
///
/// Original: `$ATрIeО` of `roxxar_rifle`, game/scripts/guns.js:3992–4034
pub(crate) fn onmade_roxxar_rifle(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 3.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.shots_left = 2.0;
    gun.clip.fire_tim = 0.0;
    gun.stat_power = 0.4;
    gun.stat_count = 2.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 34.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_roxxar_rifle";
    gun.clip.stat_cursor = 0.0;
    record.cost = 1300.0;
    record.costupg = 200.0;
    record.len1 = 0.0;
    record.len2 = 25.0;
    record.size1 = 7.0;
    record.size2 = 6.0;
    gun.forcars = false;
}

/// The `roxxar_shotgun` class: slot 5, projectile 45, firing sound `wea_shotgun`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `roxxar_shotgun`, game/scripts/guns.js:4065–4128
pub(crate) fn onmade_roxxar_shotgun(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.6;
    gun.stat_count = 3.0;
    gun.stat_averange = 0.6;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.003;
    gun.stat_bullets = 45.0;
    gun.stat_class = 4.0;
    gun.has_sound = true;
    record.sou = "wea_shotgun";
    gun.clip.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 25.0;
    record.size1 = 7.0;
    record.size2 = 6.0;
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

/// The `roxxar_android_railgun` class: slot 4, projectile 1, firing sound `wea_android_railgun`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `roxxar_android_railgun`, game/scripts/guns.js:6642–6702
pub(crate) fn onmade_roxxar_android_railgun(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.4;
    gun.xpos2 = 1.0;
    gun.stat_power = 4.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.25;
    gun.stat_averange_add = 0.2;
    gun.clip.stat_averange_substract = 0.004;
    gun.stat_bullets = 1.0;
    gun.stat_class = 2.0;
    gun.has_sound = true;
    record.sou = "wea_android_railgun";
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
