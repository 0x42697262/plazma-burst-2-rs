//! The `onmade` scripts of the launcher, railgun, sniper and shotgun
//! classes of the original game, run by
//! `crate::map_load::gun_onmade::onmade`.
use crate::contact::State;
use crate::integration::Gun;
use crate::map_load::gun::GunRecord;

/// The `gun_rl0` class: slot 5, projectile 7, firing sound `wea_rocket_launch`.
pub(crate) fn onmade_gun_rl0(gun: &mut Gun, record: &mut GunRecord) {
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
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.2;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(7.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_rocket_launch");
    gun.clip.stat_cursor = 2.0;
    gun.len1 = 0.0;
    gun.len2 = 29.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 1800.0;
    record.costupg = 650.0;
    gun.forcars = false;
}

/// The `gun_pixel_rl` class: slot 5, projectile 28, firing sound `wea_rocket_launch`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_gun_pixel_rl(state: &State, gun: &mut Gun, record: &mut GunRecord) {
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
    gun.stat_bullets = crate::level_variables::VariableValue::Number(28.0);
    gun.stat_class = 1.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_rocket_launch");
    gun.clip.stat_cursor = 2.0;
    gun.len1 = -11.0;
    gun.len2 = 20.0;
    record.size1 = 7.0;
    record.size2 = 7.0;
    record.cost = 1800.0;
    record.costupg = 650.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_averange *= 2.0;
            gun.stat_power *= 0.7;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.8;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.9;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_averange *= 0.5;
            gun.stat_power *= 1.0;
        }
    }
    gun.forcars = false;
}

/// The `gun_railgun` class: slot 4, projectile 1, firing sound `wea_railgun`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_gun_railgun(state: &State, gun: &mut Gun, record: &mut GunRecord) {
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
    gun.stat_bullets = crate::level_variables::VariableValue::Number(1.0);
    gun.stat_class = 2.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_railgun");
    gun.clip.stat_cursor = 2.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_averange = 0.1;
            gun.stat_power = 2.5;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_averange = 0.05;
            gun.stat_power = 3.0;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_averange = 0.02;
            gun.stat_power = 3.5;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_averange = 0.0;
            gun.stat_power = 4.0;
        }
    }
    gun.len1 = 0.0;
    gun.len2 = 25.0;
    record.size1 = 7.0;
    record.size2 = 5.0;
    gun.forcars = false;
}

/// The `gun_railgun2` class: slot 4, projectile 1, firing sound `wea_rail_alt`; outside multiplayer its upgrade scales its stats.
#[expect(
    clippy::if_not_else,
    reason = "Keep the original's tests and branch order as written"
)]
pub(crate) fn onmade_gun_railgun2(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.4;
    gun.xpos2 = 1.0;
    gun.stat_power = 8.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.25;
    gun.stat_averange_add = 0.2;
    gun.clip.stat_averange_substract = 0.003;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(1.0);
    gun.stat_class = 2.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_rail_alt");
    gun.clip.stat_cursor = 2.0;
    gun.len1 = 0.0;
    gun.len2 = 25.0;
    record.size1 = 7.0;
    record.size2 = 5.0;
    record.cost = 2700.0;
    record.costupg = 900.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.5;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_averange *= 1.25;
            gun.stat_power *= 0.75;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 1.0;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_averange *= 0.5;
            gun.stat_power *= 1.25;
        }
    } else {
        gun.stat_averange *= 0.5;
    }
    gun.forcars = false;
}

/// The `gun_sniper` class: slot 4, projectile 5, firing sound `wea_sniper`; it adds a `riflestatus` lamp and a laser `ray`.
pub(crate) fn onmade_gun_sniper(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.4;
    gun.xpos2 = 1.0;
    gun.stat_power = 5.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.5;
    gun.stat_averange_add = 0.5;
    gun.clip.stat_averange_substract = 0.1;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(5.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_sniper");
    gun.clip.stat_cursor = 0.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    gun.len1 = 0.0;
    gun.len2 = 63.0;
    record.size1 = 12.0;
    record.size2 = 5.0;
    gun.forcars = false;
    gun.clip.has_rifle_status = true;
    record.rifle_status_horizontal = 30.2;
    record.rifle_status_vertical = -2.35;
    record.rifle_status_parts = &["riflestatus"];
    gun.clip.has_ray = true;
    record.ray_horizontal = 0.0;
    record.ray_vertical = 0.0;
    record.ray_parts = &["ray", "Symbol 102"];
    record.rifle_status_frame = Some(1.0);
}

/// The `gun_sp_sh` class: slot 7, projectile 19, firing sound `nade_throw`.
pub(crate) fn onmade_gun_sp_sh(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 7.0;
    gun.clip.zpos = 0.0;
    gun.ready = true;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 0.7;
    gun.xpos2 = 0.7;
    gun.stat_power = 10.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.003;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(19.0);
    gun.stat_class = 6.0;
    gun.sou = crate::firing_sound::FiringSound::Library("nade_throw");
    gun.clip.stat_cursor = 1.0;
    gun.len1 = 0.0;
    gun.len2 = 2.0;
    record.size1 = 5.0;
    record.size2 = 5.0;
    gun.forcars = false;
}

/// The `gun_real_shotgun` class: slot 3, projectile 5, firing sound `wea_real_shotgun`; outside multiplayer its upgrade scales its stats.
#[expect(
    clippy::if_not_else,
    reason = "Keep the original's tests and branch order as written"
)]
pub(crate) fn onmade_gun_real_shotgun(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 3.0;
    gun.clip.zpos = 7.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.5;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.9;
    gun.stat_count = 4.0;
    gun.stat_averange = 0.35;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.005;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(5.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_real_shotgun");
    gun.clip.stat_cursor = 1.0;
    gun.len1 = 0.0;
    gun.len2 = 30.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1600.0;
    record.costupg = 300.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_averange *= 1.1;
            gun.stat_power *= 0.7;
            gun.stat_count = 3.0;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.8;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_averange *= 0.9;
            gun.stat_power *= 0.9;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_averange *= 0.7;
            gun.stat_power *= 1.0;
        }
    } else {
        gun.stat_averange *= 0.7;
    }
    gun.forcars = false;
}

/// The `gun_shotgun_b` class: slot 3, projectile 1, firing sound `wea_shotgun`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_gun_shotgun_b(state: &State, gun: &mut Gun, record: &mut GunRecord) {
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
    gun.stat_bullets = crate::level_variables::VariableValue::Number(1.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_shotgun");
    gun.clip.stat_cursor = 1.0;
    gun.len1 = 0.0;
    gun.len2 = 15.0;
    record.size1 = 7.0;
    record.size2 = 3.0;
    record.cost = 1500.0;
    record.costupg = 400.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.5;
            gun.stat_count = 3.0;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_averange *= 1.25;
            gun.stat_power *= 0.65;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.75;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_power *= 1.0;
        }
    }
    gun.forcars = false;
}
