//! The `onmade` scripts of the rifle and pistol classes of the original
//! game, run by `crate::map_load::gun_onmade::onmade`.
#![expect(clippy::float_cmp, reason = "The original scripts compare exactly")]
use crate::contact::State;
use crate::integration::Gun;
use crate::map_load::gun::GunRecord;

/// The `gun_rifle` class: slot 2, projectile 1, firing sound `wea_rifle`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `gun_rifle`, game/scripts/guns.js:1629–1690
pub(crate) fn onmade_gun_rifle(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.7;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.05;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.15;
    gun.clip.stat_averange_substract = 0.03;
    gun.stat_bullets = 1.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_rifle";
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
    record.len2 = 25.0;
    record.size1 = 7.0;
    record.size2 = 6.0;
    gun.forcars = false;
}

/// The `gun_rifle_b` class: slot 2, projectile 2, firing sound `wea_rifle`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `gun_rifle_b`, game/scripts/guns.js:1697–1758
pub(crate) fn onmade_gun_rifle_b(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.7;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.05;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.15;
    gun.clip.stat_averange_substract = 0.03;
    gun.stat_bullets = 2.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_rifle";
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
    record.len2 = 25.0;
    record.size1 = 7.0;
    record.size2 = 6.0;
    gun.forcars = false;
}

/// The `gun_real_rifle` class: slot 2, projectile 5, firing sound `wea_real_rifle`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `gun_real_rifle`, game/scripts/guns.js:1480–1538
pub(crate) fn onmade_gun_real_rifle(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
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
    record.sou = "wea_real_rifle";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 38.0;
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

/// The `gun_oicw` class: slot 2, projectile 26, firing sound `wea_real_rifle`.
///
/// Original: `$ATрIeО` of `gun_oicw`, game/scripts/guns.js:565–607
pub(crate) fn onmade_gun_oicw(gun: &mut Gun, record: &mut GunRecord) {
    gun.shots_left = 2.0;
    gun.clip.fire_tim = 0.0;
    gun.wep = 2.0;
    gun.clip.zpos = 1.5;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.15;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.05;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.15;
    gun.clip.stat_averange_substract = 0.03;
    gun.stat_bullets = 26.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_real_rifle";
    gun.clip.stat_cursor = 0.0;
    record.cost = 1300.0;
    record.costupg = 200.0;
    record.len1 = -6.0;
    record.len2 = 28.0;
    record.size1 = 10.0;
    record.size2 = 6.0;
    gun.forcars = false;
}

/// The `gun_m4a1` class: slot 2, projectile 15, firing sound `wea_real_rifle`; it fills its magazine.
///
/// Original: `$ATрIeО` of `gun_m4a1`, game/scripts/guns.js:6706–6744
pub(crate) fn onmade_gun_m4a1(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.4;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.2;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.05;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.07;
    gun.clip.stat_averange_substract = 0.03;
    gun.stat_bullets = 15.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_real_rifle";
    gun.clip.stat_cursor = 0.0;
    gun.clip.maxbullets = 30.0;
    gun.clip.curbullets = 30.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    record.len1 = 0.0;
    record.len2 = 25.0;
    record.size1 = 7.0;
    record.size2 = 5.0;
    gun.forcars = false;
}

/// The `gun_pixel_rifle` class: slot 2, projectile 27, firing sound `wea_real_rifle`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `gun_pixel_rifle`, game/scripts/guns.js:949–1007
pub(crate) fn onmade_gun_pixel_rifle(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.9;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.15;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 27.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_real_rifle";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 14.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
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

/// The `gun_rayrifle` class: slot 2, projectile 6, firing sound `s_gun_rayrifle`.
///
/// Original: `$ATрIeО` of `gun_rayrifle`, game/scripts/guns.js:1410–1473
pub(crate) fn onmade_gun_rayrifle(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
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
    gun.stat_bullets = 6.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "s_gun_rayrifle";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 16.0;
    record.size1 = 10.0;
    record.size2 = 6.0;
    record.cost = 1800.0;
    record.costupg = 800.0;
    gun.forcars = false;
}

/// The `gun_minigun` class: slot 2, projectile 2, firing sound `wea_mingun2`.
///
/// Original: `$ATрIeО` of `gun_minigun`, game/scripts/guns.js:525–557
pub(crate) fn onmade_gun_minigun(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.2;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.3;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.015;
    gun.stat_bullets = 2.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_mingun2";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 48.0;
    record.size1 = 8.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The `gun_invisgun` class: slot 2, projectile 6, firing sound `s_gun_rayrifle`; it clears its drawing.
///
/// Original: `$ATрIeО` of `gun_invisgun`, game/scripts/guns.js:454–518
pub(crate) fn onmade_gun_invisgun(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.9;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.15;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.06;
    gun.clip.stat_averange_substract = 0.03;
    gun.stat_bullets = 6.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "s_gun_rayrifle";
    gun.clip.stat_cursor = 0.0;
    record.len1 = 0.0;
    record.len2 = 5.0;
    record.size1 = 5.0;
    record.size2 = 5.0;
    record.cost = 1800.0;
    record.costupg = 800.0;
    record.is_graphics_cleared = true;
    gun.forcars = false;
}

/// The `gun_glock` class: slot 1, projectile 15, firing sound `wea_pistol2`; it fills its magazine.
///
/// Original: `$ATрIeО` of `gun_glock`, game/scripts/guns.js:844–884
pub(crate) fn onmade_gun_glock(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 1.0;
    gun.clip.zpos = 7.0;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.ready = true;
    gun.stat_power = 0.7;
    gun.stat_power = 1.5;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.02;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.25;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 15.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_pistol2";
    gun.clip.stat_cursor = 0.0;
    gun.clip.maxbullets = 10.0;
    gun.clip.curbullets = 10.0;
    record.cost = 750.0;
    record.costupg = 125.0;
    record.len1 = 0.0;
    record.len2 = 15.0;
    record.size1 = 5.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The `gun_pistol_b` class: slot 1, projectile 16, firing sound `wea_pistol`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `gun_pistol_b`, game/scripts/guns.js:712–771
pub(crate) fn onmade_gun_pistol_b(state: &State, gun: &mut Gun, record: &mut GunRecord) {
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
    gun.stat_bullets = 16.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_pistol";
    gun.clip.stat_cursor = 0.0;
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
