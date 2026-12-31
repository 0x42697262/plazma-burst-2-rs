//! The `onmade` scripts of the alien and energy classes of the original
//! game, run by `crate::map_load::gun_onmade::onmade`.
use crate::contact::State;
use crate::integration::Gun;
use crate::map_load::gun::GunRecord;

/// The `gun_apistol` class: slot 1, projectile 1, firing sound `wea_apistol`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_gun_apistol(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 1.0;
    gun.clip.zpos = 0.0;
    gun.ready = true;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 0.6;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.08;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(1.0);
    gun.stat_class = 2.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_apistol");
    gun.clip.stat_cursor = 2.0;
    record.cost = 600.0;
    record.costupg = 250.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.75;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_averange *= 0.75;
            gun.stat_power *= 1.0;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.5;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_averange *= 0.25;
            gun.stat_power *= 1.5;
        }
    }
    gun.len1 = 0.0;
    gun.len2 = 3.0;
    record.size1 = 8.0;
    record.size2 = 7.0;
    gun.forcars = false;
}

/// The `gun_arifle` class: slot 2, projectile 4, firing sound `wea_rifle_alt`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_gun_arifle(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 2.0;
    gun.clip.zpos = 7.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.5;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.3;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.02;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.08;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(4.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_rifle_alt");
    gun.clip.stat_cursor = 0.0;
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
            gun.stat_power *= 1.2;
        }
    }
    gun.len1 = 0.0;
    gun.len2 = 30.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1400.0;
    record.costupg = 300.0;
    gun.forcars = false;
}

/// The `gun_arifle2` class: slot 3, projectile 4, firing sound `wea_shotgun_alt`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_gun_arifle2(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 3.0;
    gun.clip.zpos = 7.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.5;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.0;
    gun.stat_count = 2.0;
    gun.stat_averange = 0.05;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(4.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_shotgun_alt");
    gun.clip.stat_cursor = 0.0;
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
            gun.stat_power *= 0.85;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_averange *= 0.5;
            gun.stat_power *= 1.0;
        }
    }
    gun.len1 = 0.0;
    gun.len2 = 30.0;
    record.size1 = 7.0;
    record.size2 = 4.0;
    record.cost = 1500.0;
    record.costupg = 350.0;
    gun.forcars = false;
}

/// The `gun_vgun` class: slot 9, projectile 14, firing sound `robo_bug_launch`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_gun_vgun(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 9.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.0;
    gun.stat_count = 3.0;
    gun.stat_averange = 0.2;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.1;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(14.0);
    gun.stat_class = 6.0;
    gun.sou = crate::firing_sound::FiringSound::Library("robo_bug_launch");
    gun.clip.stat_cursor = 1.0;
    gun.len1 = 0.0;
    gun.len2 = 25.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 1800.0;
    record.costupg = 400.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_power *= 1.0;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_power *= 2.0;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_power *= 3.0;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_power *= 4.0;
        }
    }
    gun.forcars = false;
}

/// The `gun_bfg` class: slot 7, projectile 10, firing sound `wea_evil_shot`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_gun_bfg(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 7.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 4.0;
    gun.stat_count = 1.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.1;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.003;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(10.0);
    gun.stat_class = 5.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_evil_shot");
    gun.clip.stat_cursor = 1.0;
    gun.len1 = 0.0;
    gun.len2 = 25.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 4000.0;
    record.costupg = 1100.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_averange *= 1.25;
            gun.stat_power *= 0.7;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.8;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_averange *= 0.5;
            gun.stat_power *= 0.9;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_averange *= 0.2;
            gun.stat_power *= 1.0;
        }
    }
    gun.forcars = false;
}

/// The `gun_plasmacannon` class: slot 9, projectile 6, firing sound `wea_energy`; outside multiplayer its upgrade scales its stats.
pub(crate) fn onmade_gun_plasmacannon(state: &State, gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 9.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 1.0;
    gun.xpos1 = 0.6;
    gun.xpos2 = 1.0;
    gun.stat_power = 3.0;
    gun.stat_count = 2.0;
    gun.stat_averange = 0.15;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.4;
    gun.stat_averange_add = 0.4;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(6.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Library("wea_energy");
    gun.clip.stat_cursor = 0.0;
    gun.len1 = 0.0;
    gun.len2 = 20.0;
    record.size1 = 9.0;
    record.size2 = 8.0;
    record.cost = 2500.0;
    record.costupg = 2500.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.3;
            gun.stat_count = 3.0;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.5;
            gun.stat_count = 3.0;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.7;
            gun.stat_count = 3.0;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_power *= 0.7;
            gun.stat_count = 4.0;
        }
    }
    gun.forcars = false;
}

/// The `gun_sharkgun` class: slot 9, projectile 3, no firing sound.
pub(crate) fn onmade_gun_sharkgun(gun: &mut Gun, record: &mut GunRecord) {
    gun.wep = 9.0;
    gun.clip.zpos = 3.0;
    gun.ready = true;
    gun.clip.attachment = 0.0;
    gun.xpos1 = 1.0;
    gun.xpos2 = 1.0;
    gun.stat_power = 1.3;
    gun.stat_count = 0.0;
    gun.stat_averange = 0.1;
    gun.clip.stat_averange_min = 0.0;
    gun.clip.stat_averange_max = 0.2;
    gun.stat_averange_add = 0.1;
    gun.clip.stat_averange_substract = 0.01;
    gun.stat_bullets = crate::level_variables::VariableValue::Number(3.0);
    gun.stat_class = 0.0;
    gun.sou = crate::firing_sound::FiringSound::Null;
    gun.clip.stat_cursor = 0.0;
    record.cost = 500.0;
    record.costupg = 0.0;
    gun.len1 = 0.0;
    gun.len2 = 10.0;
    record.size1 = 10.0;
    record.size2 = 10.0;
    gun.forcars = false;
}
