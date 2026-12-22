//! The `onmade` scripts of the fan-made gun classes of `lostmydollar`,
//! `incompetence`, `thetoppestkek`, `mrjaksnes` and `boom5`, run by
//! `crate::map_load::gun_onmade::onmade`.
#![expect(clippy::float_cmp, reason = "The original scripts compare exactly")]
use crate::contact::State;
use crate::integration::Gun;
use crate::map_load::gun::GunRecord;

/// The `lostmydollar_av135` class: slot 2, projectile 5, firing sound `wea_impulse`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `lostmydollar_av135`, game/scripts/guns.js:3081–3140
pub(crate) fn onmade_lostmydollar_av135(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0 + 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.7;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.075;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.05;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.25;
    gun.stat_averange_add = 0.08;
    gun.clip.stat_averange_substract = 0.012;
    gun.stat_bullets = 5.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_impulse";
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

/// The `lostmydollar_needle` class: slot 4, projectile 5, firing sound `silenced`.
///
/// Original: `$ATрIeО` of `lostmydollar_needle`, game/scripts/guns.js:3140–3178
pub(crate) fn onmade_lostmydollar_needle(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 6.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.7;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.6;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.5;
    gun.stat_averange_add = 0.5;
    gun.clip.stat_averange_substract = 0.1;
    gun.stat_bullets = 5.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "silenced";
    gun.clip.stat_cursor = 0.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    record.len1 = 0.0;
    record.len2 = 40.0;
    record.size1 = 12.0;
    record.size2 = 5.0;
    gun.forcars = false;
}

/// The `lostmydollar_qccv50` class: slot 1, projectile 5, firing sound `wea_pistol2`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `lostmydollar_qccv50`, game/scripts/guns.js:3178–3240
pub(crate) fn onmade_lostmydollar_qccv50(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 1.0;
    gun.clip.zpos = 3.0 + 3.5;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.4;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.025;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.3;
    gun.stat_averange_add = 0.15;
    gun.clip.stat_averange_substract = 0.03;
    gun.stat_bullets = 5.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_pistol2";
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
    record.len2 = 26.0;
    record.size1 = 7.0;
    record.size2 = 6.0;
    gun.forcars = false;
}

/// The `lostmydollar_rmk36` class: slot 8, projectile 32, firing sound `wea_evil_shot`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `lostmydollar_rmk36`, game/scripts/guns.js:3240–3299
pub(crate) fn onmade_lostmydollar_rmk36(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 8.0;
    gun.clip.zpos = 3.0 + 4.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.8;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.4;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.05;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.38;
    gun.stat_averange_add = 0.15;
    gun.clip.stat_averange_substract = 0.016;
    gun.stat_bullets = 32.0;
    gun.stat_class = 5.0;
    gun.has_sound = true;
    record.sou = "wea_evil_shot";
    gun.clip.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 43.0;
    record.size1 = 10.0;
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

/// The `lostmydollar_rpg` class: slot 5, projectile 30, firing sound `wea_rocket_launch`; outside multiplayer its upgrade scales its stats.
///
/// Original: `$ATрIeО` of `lostmydollar_rpg`, game/scripts/guns.js:3300–3358
pub(crate) fn onmade_lostmydollar_rpg(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 3.0 + 2.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 3.4;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.2;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.2;
    gun.clip.stat_averange_substract = 0.006;
    gun.stat_bullets = 30.0;
    gun.stat_class = 1.0;
    gun.has_sound = true;
    record.sou = "wea_rocket_launch";
    gun.clip.stat_cursor = 2.0;
    record.len1 = 0.0;
    record.len2 = 14.0;
    record.size1 = 14.0;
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

/// The `incompetence_cr30` class: slot 2, projectile 26, firing sound `wea_real_rifle`.
///
/// Original: `$ATрIeО` of `incompetence_cr30`, game/scripts/guns.js:4342–4446
pub(crate) fn onmade_incompetence_cr30(gun: &mut Gun, record: &mut GunRecord) {
    gun.shots_left = 2.0;
    gun.clip.fire_tim = 0.0;
    gun.wep = 2.0;
    gun.clip.zpos = 5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.8;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.6;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.05;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.05;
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

/// The `incompetence_archetype_27xx` class: slot 4, projectile 2, firing sound `wea_incompetence_archetype_27xx_fire`; it adds a `riflestatus` lamp and a laser `ray`.
///
/// Original: `$ATрIeО` of `incompetence_archetype_27xx`, game/scripts/guns.js:4745–4818
pub(crate) fn onmade_incompetence_archetype_27xx(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.75;
    gun.stat_count = 4.0;
    gun.stat_averange = 0.04;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.005;
    gun.stat_bullets = 2.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_incompetence_archetype_27xx_fire";
    gun.clip.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 15.0;
    record.size1 = 7.0;
    record.size2 = 3.0;
    record.cost = 1500.0;
    record.costupg = 400.0;
    gun.clip.has_rifle_status = true;
    record.rifle_status_horizontal = 12.7;
    record.rifle_status_vertical = -1.65;
    record.rifle_status_parts = &["riflestatus2"];
    gun.clip.has_ray = true;
    record.ray_horizontal = 0.0;
    record.ray_vertical = 0.0;
    record.ray_parts = &["ray cyan"];
    gun.forcars = false;
}

/// The `incompetence_glhf` class: slot 5, projectile 42, firing sound `wea_glhf`.
///
/// Original: `$ATрIeО` of `incompetence_glhf`, game/scripts/guns.js:5040–5098
pub(crate) fn onmade_incompetence_glhf(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.8;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.003;
    gun.stat_bullets = 42.0;
    gun.stat_class = 4.0;
    gun.has_sound = true;
    record.sou = "wea_glhf";
    gun.clip.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 38.0;
    record.size1 = 8.0;
    record.size2 = 6.0;
    record.cost = 1600.0;
    record.costupg = 200.0;
    gun.forcars = false;
}

/// The `incompetence_glhf2` class: slot 6 in single player on a campaign map, otherwise 5, projectile 42, firing sound `wea_glhf`.
///
/// Original: `$ATрIeО` of `incompetence_glhf2`, game/scripts/guns.js:5098–5162
pub(crate) fn onmade_incompetence_glhf2(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    if !state.mp_mode && !state.force_custom_map {
        gun.wep = 6.0;
    } else {
        gun.wep = 5.0;
    }
    gun.clip.zpos = 5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.75;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.8;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.003;
    gun.stat_bullets = 42.0;
    gun.stat_class = 4.0;
    gun.has_sound = true;
    record.sou = "wea_glhf";
    gun.clip.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 38.0;
    record.size1 = 8.0;
    record.size2 = 6.0;
    record.cost = 1600.0;
    record.costupg = 200.0;
    gun.forcars = false;
}

/// The `thetoppestkek_shotgun_nxs25` class: slot 3, projectile 1, firing sound `wea_thetoppestkek_shotgun_nxs25`.
///
/// Original: `$ATрIeО` of `thetoppestkek_shotgun_nxs25`, game/scripts/guns.js:4669–4729
pub(crate) fn onmade_thetoppestkek_shotgun_nxs25(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 3.0;
    gun.clip.zpos = 7.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.5;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.1;
    gun.stat_count = 4.0;
    gun.stat_averange = 0.28;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.005;
    gun.stat_bullets = 1.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_thetoppestkek_shotgun_nxs25";
    gun.clip.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 30.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1600.0;
    record.costupg = 300.0;
    gun.forcars = false;
}

/// The `thetoppestkek_scavenger_sg` class: slot 3, projectile 5, firing sound `wea_real_shotgun`.
///
/// Original: `$ATрIeО` of `thetoppestkek_scavenger_sg`, game/scripts/guns.js:6386–6447
pub(crate) fn onmade_thetoppestkek_scavenger_sg(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 3.0;
    gun.clip.zpos = 7.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.5;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.7;
    gun.stat_count = 4.0;
    gun.stat_averange = 0.2;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.005;
    gun.stat_bullets = 5.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_real_shotgun";
    gun.clip.stat_cursor = 1.0;
    record.len1 = 0.0;
    record.len2 = 30.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1600.0;
    record.costupg = 300.0;
    gun.forcars = false;
}

/// The `mrjaksnes_android_sniper` class: slot 4, projectile 39, firing sound `wea_android_sniper`; it adds a `riflestatus` lamp and a laser `ray`.
///
/// Original: `$ATрIeО` of `mrjaksnes_android_sniper`, game/scripts/guns.js:4260–4312
pub(crate) fn onmade_mrjaksnes_android_sniper(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.shots_left = 1.0;
    gun.clip.fire_tim = 0.0;
    gun.clip.zpos = 6.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.7;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.5;
    gun.stat_averange_add = 0.5;
    gun.clip.stat_averange_substract = 0.1;
    gun.stat_bullets = 39.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_android_sniper";
    gun.clip.stat_cursor = 0.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    record.len1 = 0.0;
    record.len2 = 43.0;
    record.size1 = 12.0;
    record.size2 = 5.0;
    gun.clip.has_rifle_status = true;
    record.rifle_status_horizontal = -1.35;
    record.rifle_status_vertical = 2.25;
    record.rifle_status_parts = &["riflestatus3"];
    gun.clip.has_ray = true;
    record.ray_horizontal = 0.0;
    record.ray_vertical = 0.0;
    record.ray_parts = &["ray", "Symbol 102"];
    record.rifle_status_frame = Some(1.0);
    gun.forcars = false;
}

/// The `boom5_revolver` class: slot 1, projectile 16, firing sound `wea_revolver5`.
///
/// Original: `$ATрIeО` of `boom5_revolver`, game/scripts/guns.js:6325–6385
pub(crate) fn onmade_boom5_revolver(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 1.0;
    gun.clip.zpos = 7.0;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.ready = true;
    gun.stat_power = 1.6;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.05;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = 16.0;
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_revolver5";
    gun.clip.stat_cursor = 0.0;
    record.cost = 800.0;
    record.costupg = 200.0;
    record.len1 = 0.0;
    record.len2 = 15.0;
    record.size1 = 5.0;
    record.size2 = 4.0;
    gun.forcars = false;
}
