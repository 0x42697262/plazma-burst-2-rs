//! The `onmade` scripts of the fan-made `darkstar_1_*` gun classes, run
//! by `crate::map_load::gun_onmade::onmade`.
use crate::contact::State;
use crate::integration::Gun;
use crate::map_load::gun::GunRecord;

/// The `darkstar_1_assault_rifle` class: slot 2, projectile 1, firing sound `wea_mingun`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_darkstar_1_assault_rifle(
    state: &State,
    gun: &mut Gun,
    record: &mut GunRecord,
) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0 + 2.3;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.7;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.7;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.05;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.15;
    gun.clip.stat_averange_substract = 0.04;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(1.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_mingun");
    gun.clip.stat_cursor = 0.0;
    record.cost = 1300.0;
    record.costupg = 200.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.7;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_averange *= 1.25;
            gun.stat_power *= 0.8;
            gun.stat_averange_add *= 0.9;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.9;
            gun.stat_averange_add *= 0.8;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_power *= 1.0;
            gun.stat_averange_add *= 0.7;
        }
    }
    gun.len1 = 0.0;
    gun.len2 = 32.0;
    record.size1 = 10.0;
    record.size2 = 9.0;
    gun.forcars = false;
}

/// The `darkstar_1_gauss_rifle` class: slot 4, projectile 37, firing sound `wea_rail_alt`; outside multiplayer its upgrade scales its stats.
#[expect(
    clippy::if_not_else,
    reason = "Keep the original's tests and branch order as written"
)]
pub(crate) fn onmade_darkstar_1_gauss_rifle(state: &State, gun: &mut Gun, record: &mut GunRecord) {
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
    gun.stat_bullets = crate::level_variables::VariableValue::Number(37.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_rail_alt");
    gun.clip.stat_cursor = 2.0;
    gun.len1 = 0.0;
    gun.len2 = 57.0;
    record.size1 = 10.0;
    record.size2 = 6.0;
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

/// The `darkstar_1_minigun` class: slot 2, projectile 5, firing sound `wea_lmg`.
pub(crate) fn onmade_darkstar_1_minigun(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0 + 2.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.7;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.3;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.015;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(5.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_lmg");
    gun.clip.stat_cursor = 0.0;
    gun.len1 = 0.0;
    gun.len2 = 51.0;
    record.size1 = 8.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The `darkstar_1_phanx_rifle` class: slot 2, projectile 5, firing sound `wea_phanx`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_darkstar_1_phanx_rifle(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.8;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.1;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.04;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.04;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(5.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_phanx");
    gun.clip.stat_cursor = 0.0;
    gun.len1 = 0.0;
    gun.len2 = 38.0;
    record.size1 = 8.0;
    record.size2 = 6.0;
    record.cost = 1200.0;
    record.costupg = 350.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.7;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_averange *= 1.25;
            gun.stat_power *= 0.8;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.9;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_power *= 1.0;
        }
    }
    gun.forcars = false;
}

/// The `darkstar_1_usniper` class: slot 4, projectile 4, firing sound `charged_explosion`; it adds a `riflestatus` lamp and a laser `ray`.
pub(crate) fn onmade_darkstar_1_usniper(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.4;
    gun.xpos2 = 1.0;
    gun.stat_power = 6.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.5;
    gun.stat_averange_add = 0.5;
    gun.clip.stat_averange_substract = 0.1;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(4.0);
    gun.stat_class = 2.0;
    gun.sou = crate::firing_sound::FiringSound::Library("charged_explosion");
    gun.clip.stat_cursor = 2.0;
    record.cost = 2500.0;
    record.costupg = 850.0;
    gun.len1 = 0.0;
    gun.len2 = 64.0;
    record.size1 = 12.0;
    record.size2 = 5.0;
    gun.forcars = false;
    gun.clip.has_rifle_status = true;
    record.rifle_status_horizontal = 12.7;
    record.rifle_status_vertical = -1.65;
    record.rifle_status_parts = &["riflestatus2"];
    gun.clip.has_ray = true;
    record.ray_horizontal = 0.0;
    record.ray_vertical = 0.0;
    record.ray_parts = &["ray blue"];
    record.rifle_status_frame = Some(1.0);
}

/// The `darkstar_1_cs_ragequit` class: slot 4, projectile 5, firing sound `wea_sniper`; it adds a `riflestatus` lamp and a laser `ray`.
pub(crate) fn onmade_darkstar_1_cs_ragequit(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.4;
    gun.xpos2 = 1.0;
    gun.stat_power = 5.5;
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
    record.size1 = 10.0;
    record.size2 = 14.0;
    gun.forcars = false;
    gun.clip.has_rifle_status = true;
    record.rifle_status_horizontal = 10.6;
    record.rifle_status_vertical = 2.95;
    record.rifle_status_parts = &["riflestatus"];
    gun.clip.has_ray = true;
    record.ray_horizontal = 0.0;
    record.ray_vertical = 0.0;
    record.ray_parts = &["ray", "Symbol 102"];
    record.rifle_status_frame = Some(1.0);
}

/// The `darkstar_1_owo_rl` class: slot 5, projectile 44, firing sound `wea_m202`.
pub(crate) fn onmade_darkstar_1_owo_rl(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.shots_left = 4.0;
    gun.clip.fire_tim = 0.0;
    gun.stat_power = 1.5;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.005;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(44.0);
    gun.stat_class = 1.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_m202");
    gun.clip.stat_cursor = 2.0;
    gun.len1 = 0.0;
    gun.len2 = 18.0;
    record.size1 = 11.0;
    record.size2 = 11.0;
    record.cost = 1800.0;
    record.costupg = 650.0;
    gun.forcars = false;
}

/// The `darkstar_1_railgun` class: slot 4, projectile 48, firing sound `wea_rail_toxic2`.
pub(crate) fn onmade_darkstar_1_railgun(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.7 * 2.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.08;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(48.0);
    gun.stat_class = 2.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_rail_toxic2");
    gun.clip.stat_cursor = 2.0;
    gun.len1 = 0.0;
    gun.len2 = 20.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1400.0;
    record.costupg = 300.0;
    gun.forcars = false;
}

/// The `darkstar_1_railgun2` class: slot 4, projectile 48, firing sound `wea_rail_toxic2`.
pub(crate) fn onmade_darkstar_1_railgun2(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 4.0;
    gun.clip.zpos = 5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.9;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.7 * 2.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.08;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(48.0);
    gun.stat_class = 2.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_rail_toxic2");
    gun.clip.stat_cursor = 2.0;
    gun.len1 = 0.0;
    gun.len2 = 20.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1400.0;
    record.costupg = 300.0;
    gun.forcars = false;
}

/// The `darkstar_1_alien_rail_sg` class: slot 3, projectile 4, firing sound `wea_alien_rail_sg`.
pub(crate) fn onmade_darkstar_1_alien_rail_sg(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 3.0;
    gun.clip.zpos = 7.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.5;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.6;
    gun.stat_count = 3.0;
    gun.stat_averange = 0.2;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(4.0);
    gun.stat_class = 2.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_alien_rail_sg");
    gun.clip.stat_cursor = 0.0;
    gun.len1 = 0.0;
    gun.len2 = 10.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1500.0;
    record.costupg = 350.0;
    gun.forcars = false;
}

/// The `darkstar_1_nade_c9` class: slot 5, projectile 49, firing sound `wea_rifle_nade`.
pub(crate) fn onmade_darkstar_1_nade_c9(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.shots_left = 1.0;
    gun.clip.fire_tim = 0.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 2.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.025;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.003;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(49.0);
    gun.stat_class = 4.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_rifle_nade");
    gun.clip.stat_cursor = 1.0;
    gun.len1 = 0.0;
    gun.len2 = 35.0;
    record.size1 = 8.0;
    record.size2 = 6.0;
    record.cost = 1600.0;
    record.costupg = 200.0;
    gun.forcars = false;
}

/// The `darkstar_1_nade_c9b` class: slot 5, projectile 55, firing sound `wea_rifle_nade`.
pub(crate) fn onmade_darkstar_1_nade_c9b(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 5.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.shots_left = 1.0;
    gun.clip.fire_tim = 0.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 2.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.025;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.003;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(55.0);
    gun.stat_class = 4.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_rifle_nade");
    gun.clip.stat_cursor = 1.0;
    gun.len1 = 0.0;
    gun.len2 = 35.0;
    record.size1 = 8.0;
    record.size2 = 6.0;
    record.cost = 1600.0;
    record.costupg = 200.0;
    gun.forcars = false;
}

/// The `darkstar_1_rl` class: slot 5, projectile 50, firing sound `wea_darkstar_rl3`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_darkstar_1_rl(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 5.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.25;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.0;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.1;
    gun.stat_averange_add = 0.05;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(50.0);
    gun.stat_class = 1.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_darkstar_rl3");
    gun.clip.stat_cursor = 2.0;
    gun.len1 = 0.0;
    gun.len2 = 25.0;
    record.size1 = 9.0;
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

/// The `darkstar_1_bison` class: slot 2, projectile 5, firing sound `wea_bison`.
pub(crate) fn onmade_darkstar_1_bison(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.7;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.2;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.3;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.015;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(5.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_bison");
    gun.clip.stat_cursor = 0.0;
    gun.len1 = 0.0;
    gun.len2 = 43.0;
    record.size1 = 8.0;
    record.size2 = 6.0;
    gun.forcars = false;
}

/// The `darkstar_1_auto_sg` class: slot 3, projectile 5, firing sound `wea_auto_sg2`.
pub(crate) fn onmade_darkstar_1_auto_sg(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 3.0;
    gun.clip.zpos = 6.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.8;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.3;
    gun.stat_count = 4.0;
    gun.stat_averange = 0.2;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.04;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(5.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_auto_sg2");
    gun.clip.stat_cursor = 1.0;
    gun.len1 = 0.0;
    gun.len2 = 42.0;
    record.size1 = 8.0;
    record.size2 = 6.0;
    record.cost = 1200.0;
    record.costupg = 350.0;
    gun.forcars = false;
}
