//! The `onmade` scripts of the vehicle gun classes and the grenade
//! pickups of the original game, run by
//! `crate::map_load::gun_onmade::onmade`.
#![expect(clippy::float_cmp, reason = "The original scripts compare exactly")]
use crate::integration::Gun;
use crate::map_load::gun::GunRecord;

/// The `gun_vehgun` class: slot 5, projectile 7, firing sound `wea_rocket_launch`.
///
/// Original: `$ATрIeО` of `gun_vehgun`, game/scripts/guns.js:2410–2443
pub(crate) fn onmade_gun_vehgun(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.1;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.3;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.2;
    gun.clip.stat_averange_substract = 0.005;
    gun.stat_bullets = 7.0;
    gun.stat_class = 1.0;
    gun.has_sound = true;
    record.sou = "wea_rocket_launch";
    gun.clip.stat_cursor = 2.0;
    record.len1 = 0.0;
    record.len2 = 20.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    gun.forcars = true;
}

/// The `gun_vehcannon` class: slot -2, projectile 9, firing sound `wea_vehcannon`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `gun_vehcannon`, game/scripts/guns.js:2319–2369
pub(crate) fn onmade_gun_vehcannon(gun: &mut Gun, record: &mut GunRecord) {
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
    gun.stat_bullets = 9.0;
    gun.stat_class = 1.0;
    gun.has_sound = true;
    record.sou = "wea_vehcannon";
    gun.clip.stat_cursor = 3.0;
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
    record.len2 = 140.0;
    record.size1 = 27.0;
    record.size2 = 18.0;
    gun.forcars = true;
}

/// The `gun_vehminigl` class: slot -2, projectile 8, firing sound `wea_gl`.
///
/// Original: `$ATрIeО` of `gun_vehminigl`, game/scripts/guns.js:2467–2499
pub(crate) fn onmade_gun_vehminigl(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = -2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.6;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.3;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 8.0;
    gun.stat_class = 4.0;
    gun.has_sound = true;
    record.sou = "wea_gl";
    gun.clip.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 20.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    gun.forcars = true;
}

/// The `gun_vehminigun` class: slot -2, projectile 1, firing sound `wea_vehminigun`.
///
/// Original: `$ATрIeО` of `gun_vehminigun`, game/scripts/guns.js:2506–2538
pub(crate) fn onmade_gun_vehminigun(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = -2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 1.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_vehminigun";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 20.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    gun.forcars = true;
}

/// The `gun_fttp_vehgun` class: slot -2, projectile 1, firing sound `wea_vehminigun`.
///
/// The class is declared twice with the same script; the later
/// declaration, cited here, replaces the one at guns.js:339–371.
///
/// Original: `$ATрIeО` of `gun_fttp_vehgun`, game/scripts/guns.js:4635–4668
pub(crate) fn onmade_gun_fttp_vehgun(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = -2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 1.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_vehminigun";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 20.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    gun.forcars = true;
}

/// The `item_grenade` class: slot -2, projectile 3, no firing sound.
///
/// Original: `$ATрIeО` of `item_grenade`, game/scripts/guns.js:2669–2708
pub(crate) fn onmade_item_grenade(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = -2.0;
    gun.clip.zpos = 7.0;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.ready = true;
    gun.stat_power = 0.0;
    gun.stat_count = 0.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 3.0;
    gun.stat_class = 0.0;
    gun.clip.stat_cursor = 1.0;
    gun.clip.nadekind = 1.0;
    record.cost = 80.0;
    record.costupg = 0.0;
    record.len1 = 0.0;
    record.len2 = 3.0;
    record.size1 = 4.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The `item_grenade_port` class: slot -2, projectile 3, no firing sound.
///
/// Original: `$ATрIeО` of `item_grenade_port`, game/scripts/guns.js:2715–2753
pub(crate) fn onmade_item_grenade_port(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = -2.0;
    gun.clip.zpos = 7.0;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.ready = true;
    gun.stat_power = 0.0;
    gun.stat_count = 0.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 3.0;
    gun.stat_class = 0.0;
    gun.clip.stat_cursor = 1.0;
    gun.clip.nadekind = 2.0;
    record.cost = 200.0;
    record.costupg = 0.0;
    record.len1 = 0.0;
    record.len2 = 3.0;
    record.size1 = 4.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The `item_grenade_shield` class: slot -2, projectile 3, no firing sound.
///
/// Original: `$ATрIeО` of `item_grenade_shield`, game/scripts/guns.js:2760–2798
pub(crate) fn onmade_item_grenade_shield(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = -2.0;
    gun.clip.zpos = 7.0;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.ready = true;
    gun.stat_power = 0.0;
    gun.stat_count = 0.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.0;
    gun.stat_averange_add = 0.0;
    gun.clip.stat_averange_substract = 0.0;
    gun.stat_bullets = 3.0;
    gun.stat_class = 0.0;
    gun.clip.stat_cursor = 1.0;
    gun.clip.nadekind = 3.0;
    record.cost = 200.0;
    record.costupg = 0.0;
    record.len1 = 0.0;
    record.len2 = 2.0;
    record.size1 = 5.0;
    record.size2 = 5.0;
    gun.forcars = false;
}
