//! The `onmade` scripts of the gun classes, which `make_gun_by_class`
//! calls once it has placed the clip: each sets the gun's stats, its
//! upgrade's share of them outside multiplayer, its two atoms' offsets
//! and sizes, then calls `create_gun` and shows frame 2. A class keeps
//! the script as the text of its first frame in
//! `Guns.gun_class_scripts`, which `frame_scripts` turns into a function
//! stored on the clip.
//!
//! The scripts of the seven first classes live here; those of the other
//! 93 classes live in the `gun_onmade_*` modules, grouped by kind and
//! fan-art author.
//!
//! `tests/replay_load_map.rs` compares every property these scripts write
//! on the clip, bit for bit, for one gun of each of the 100 classes at
//! each upgrade 0 to 3 (`maps/test/guns_upg0.xml` to `guns_upg3.xml`,
//! single player), with the original after the second pass.
//!
//! # Incomplete
//! Every class `make_gun_by_class` makes a clip of (the classes of
//! `crate::map_load::gun_class::CLASS_TESTS`, every class of
//! `Guns.gun_class_scripts`) has its `onmade` script translated. The
//! `riflestatus` and `ray` child clips some scripts add and
//! `gun_invisgun`'s `graphics.clear()` are recorded on [`GunRecord`]
//! and not drawn. A class with no arm stops with
//! [`LoadError::Untranslated`].
use crate::atom::World;
use crate::contact::{Events, State};
use crate::gun_frame::goto_and_stop;
use crate::integration::Gun;
use crate::map_load::LoadError;
use crate::map_load::gun::GunRecord;
use crate::map_load::gun_class::ONMADE_LINE;
use crate::map_load::level::Level;

/// The frame every `onmade` script shows last.
const MADE_FRAME: f64 = 2.0;

/// Run the `onmade` script of the class of gun `at`, then its last two
/// statements, which every script shares: `create_gun(this)` and
/// `this.gotoAndStop(2)`.
///
/// # Errors
/// [`LoadError::Untranslated`] for a class whose script is not translated;
/// [`LoadError::Thrown`] there where its frame 2 script throws;
/// [`LoadError::Unrepresentable`] where the gun is missing.
pub(crate) fn onmade(
    state: &mut State,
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
    class_script(state, gun, record)?;
    create_gun();
    goto_and_stop(state, world, events, at, MADE_FRAME).ok_or(LoadError::Thrown(ONMADE_LINE))
}

/// The `onmade` script of a clip that no element of `guns` holds, the one
/// a trigger makes from the plain object a thrown grenade leaves: the
/// class's statements, `create_gun(this)` and `this.gotoAndStop(2)`,
/// whose frame has no script in any class
/// ([`crate::gun_frame::goto_and_stop_unlisted`]).
///
/// # Errors
/// As [`onmade`].
pub(crate) fn onmade_unlisted(
    state: &State,
    gun: &mut Gun,
    record: &mut GunRecord,
) -> Result<(), LoadError> {
    class_script(state, gun, record)?;
    create_gun();
    crate::gun_frame::goto_and_stop_unlisted(gun, MADE_FRAME).ok_or(LoadError::Thrown(ONMADE_LINE))
}

/// The weapon slot and the two shop prices the class's first frame sets.
/// The equipment screen reads these after making an unlisted preview clip.
pub(crate) fn shop_metadata(state: &State, model: &str) -> Option<(f64, f64, f64)> {
    let class = crate::map_load::gun_class::class_of(model)?;
    let mut gun = Gun {
        model: model.into(),
        ..Gun::default()
    };
    let mut record = GunRecord {
        class,
        ..GunRecord::default()
    };
    class_script(state, &mut gun, &mut record).ok()?;
    Some((gun.wep, record.cost, record.costupg))
}

/// The statements of the `onmade` script of the clip's class.
///
/// # Errors
/// [`LoadError::Untranslated`] for a class whose script is not
/// translated.
fn class_script(state: &State, gun: &mut Gun, record: &mut GunRecord) -> Result<(), LoadError> {
    match record.class {
        "boom5_revolver" => {
            crate::map_load::gun_onmade_fanart::onmade_boom5_revolver(gun, record);
        }
        "darkstar_1_alien_rail_sg" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_alien_rail_sg(gun, record);
        }
        "darkstar_1_assault_rifle" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_assault_rifle(
                state, gun, record,
            );
        }
        "darkstar_1_auto_sg" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_auto_sg(gun, record);
        }
        "darkstar_1_bison" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_bison(gun, record);
        }
        "darkstar_1_cs_ragequit" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_cs_ragequit(gun, record);
        }
        "darkstar_1_gauss_rifle" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_gauss_rifle(state, gun, record);
        }
        "darkstar_1_minigun" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_minigun(gun, record);
        }
        "darkstar_1_nade_c9" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_nade_c9(gun, record);
        }
        "darkstar_1_nade_c9b" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_nade_c9b(gun, record);
        }
        "darkstar_1_owo_rl" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_owo_rl(gun, record);
        }
        "darkstar_1_phanx_rifle" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_phanx_rifle(state, gun, record);
        }
        "darkstar_1_railgun" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_railgun(gun, record);
        }
        "darkstar_1_railgun2" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_railgun2(gun, record);
        }
        "darkstar_1_rl" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_rl(state, gun, record);
        }
        "darkstar_1_usniper" => {
            crate::map_load::gun_onmade_darkstar::onmade_darkstar_1_usniper(gun, record);
        }
        "ditzy_cs_ik" => {
            crate::map_load::gun_onmade_phsc_ditzy::onmade_ditzy_cs_ik(state, gun, record);
        }
        "ditzy_cs_ik2" => {
            crate::map_load::gun_onmade_phsc_ditzy::onmade_ditzy_cs_ik2(state, gun, record);
        }
        "ditzy_energy_rifle" => {
            crate::map_load::gun_onmade_phsc_ditzy::onmade_ditzy_energy_rifle(state, gun, record);
        }
        "ditzy_focus_beam" => {
            crate::map_load::gun_onmade_phsc_ditzy::onmade_ditzy_focus_beam(gun, record);
        }
        "gun_apistol" => {
            crate::map_load::gun_onmade_alien::onmade_gun_apistol(state, gun, record);
        }
        "gun_arifle" => {
            crate::map_load::gun_onmade_alien::onmade_gun_arifle(state, gun, record);
        }
        "gun_arifle2" => {
            crate::map_load::gun_onmade_alien::onmade_gun_arifle2(state, gun, record);
        }
        "gun_bfg" => {
            crate::map_load::gun_onmade_alien::onmade_gun_bfg(state, gun, record);
        }
        "gun_defibrillator" => onmade_gun_defibrillator(gun, record),
        "gun_fttp_vehgun" => {
            crate::map_load::gun_onmade_vehicle::onmade_gun_fttp_vehgun(gun, record);
        }
        "gun_gl" => onmade_gun_gl(state, gun, record),
        "gun_glock" => {
            crate::map_load::gun_onmade_rifle::onmade_gun_glock(gun, record);
        }
        "gun_invisgun" => {
            crate::map_load::gun_onmade_rifle::onmade_gun_invisgun(gun, record);
        }
        "gun_m4a1" => {
            crate::map_load::gun_onmade_rifle::onmade_gun_m4a1(gun, record);
        }
        "gun_minigun" => {
            crate::map_load::gun_onmade_rifle::onmade_gun_minigun(gun, record);
        }
        "gun_oicw" => {
            crate::map_load::gun_onmade_rifle::onmade_gun_oicw(gun, record);
        }
        "gun_pistol" => onmade_gun_pistol(state, gun, record),
        "gun_pistol2" => onmade_gun_pistol2(state, gun, record),
        "gun_pistol_b" => {
            crate::map_load::gun_onmade_rifle::onmade_gun_pistol_b(state, gun, record);
        }
        "gun_pixel_rifle" => {
            crate::map_load::gun_onmade_rifle::onmade_gun_pixel_rifle(state, gun, record);
        }
        "gun_pixel_rl" => {
            crate::map_load::gun_onmade_heavy::onmade_gun_pixel_rl(state, gun, record);
        }
        "gun_plasmacannon" => {
            crate::map_load::gun_onmade_alien::onmade_gun_plasmacannon(state, gun, record);
        }
        "gun_plasmagun" => onmade_gun_plasmagun(state, gun, record),
        "gun_railgun" => {
            crate::map_load::gun_onmade_heavy::onmade_gun_railgun(state, gun, record);
        }
        "gun_railgun2" => {
            crate::map_load::gun_onmade_heavy::onmade_gun_railgun2(state, gun, record);
        }
        "gun_rayrifle" => {
            crate::map_load::gun_onmade_rifle::onmade_gun_rayrifle(gun, record);
        }
        "gun_real_rifle" => {
            crate::map_load::gun_onmade_rifle::onmade_gun_real_rifle(state, gun, record);
        }
        "gun_real_shotgun" => {
            crate::map_load::gun_onmade_heavy::onmade_gun_real_shotgun(state, gun, record);
        }
        "gun_rifle" => {
            crate::map_load::gun_onmade_rifle::onmade_gun_rifle(state, gun, record);
        }
        "gun_rifle_b" => {
            crate::map_load::gun_onmade_rifle::onmade_gun_rifle_b(state, gun, record);
        }
        "gun_rl" => onmade_gun_rl(state, gun, record),
        "gun_rl0" => {
            crate::map_load::gun_onmade_heavy::onmade_gun_rl0(gun, record);
        }
        "gun_sharkgun" => {
            crate::map_load::gun_onmade_alien::onmade_gun_sharkgun(gun, record);
        }
        "gun_shotgun" => onmade_gun_shotgun(state, gun, record),
        "gun_shotgun_b" => {
            crate::map_load::gun_onmade_heavy::onmade_gun_shotgun_b(state, gun, record);
        }
        "gun_sniper" => {
            crate::map_load::gun_onmade_heavy::onmade_gun_sniper(gun, record);
        }
        "gun_sp_sh" => {
            crate::map_load::gun_onmade_heavy::onmade_gun_sp_sh(gun, record);
        }
        "gun_vehcannon" => {
            crate::map_load::gun_onmade_vehicle::onmade_gun_vehcannon(gun, record);
        }
        "gun_vehgun" => {
            crate::map_load::gun_onmade_vehicle::onmade_gun_vehgun(gun, record);
        }
        "gun_vehminigl" => {
            crate::map_load::gun_onmade_vehicle::onmade_gun_vehminigl(gun, record);
        }
        "gun_vehminigun" => {
            crate::map_load::gun_onmade_vehicle::onmade_gun_vehminigun(gun, record);
        }
        "gun_vgun" => {
            crate::map_load::gun_onmade_alien::onmade_gun_vgun(state, gun, record);
        }
        "incompetence_archetype_27xx" => {
            crate::map_load::gun_onmade_fanart::onmade_incompetence_archetype_27xx(gun, record);
        }
        "incompetence_cr30" => {
            crate::map_load::gun_onmade_fanart::onmade_incompetence_cr30(gun, record);
        }
        "incompetence_glhf" => {
            crate::map_load::gun_onmade_fanart::onmade_incompetence_glhf(gun, record);
        }
        "incompetence_glhf2" => {
            crate::map_load::gun_onmade_fanart::onmade_incompetence_glhf2(state, gun, record);
        }
        "item_grenade" => {
            crate::map_load::gun_onmade_vehicle::onmade_item_grenade(gun, record);
        }
        "item_grenade_port" => {
            crate::map_load::gun_onmade_vehicle::onmade_item_grenade_port(gun, record);
        }
        "item_grenade_shield" => {
            crate::map_load::gun_onmade_vehicle::onmade_item_grenade_shield(gun, record);
        }
        "lazyrain_acid_gl" => {
            crate::map_load::gun_onmade_lazyrain::onmade_lazyrain_acid_gl(state, gun, record);
        }
        "lazyrain_alien_laser_rifle" => {
            crate::map_load::gun_onmade_lazyrain::onmade_lazyrain_alien_laser_rifle(gun, record);
        }
        "lazyrain_alien_laser_rifle2" => {
            crate::map_load::gun_onmade_lazyrain::onmade_lazyrain_alien_laser_rifle2(gun, record);
        }
        "lazyrain_cannon" => {
            crate::map_load::gun_onmade_lazyrain::onmade_lazyrain_cannon(gun, record);
        }
        "lazyrain_cannon2" => {
            crate::map_load::gun_onmade_lazyrain::onmade_lazyrain_cannon2(gun, record);
        }
        "lazyrain_gravy_rl" => {
            crate::map_load::gun_onmade_lazyrain::onmade_lazyrain_gravy_rl(gun, record);
        }
        "lazyrain_gravy_rl2" => {
            crate::map_load::gun_onmade_lazyrain::onmade_lazyrain_gravy_rl2(gun, record);
        }
        "lazyrain_heal_pistol" => {
            crate::map_load::gun_onmade_lazyrain::onmade_lazyrain_heal_pistol(gun, record);
        }
        "lazyrain_plasma_smg" => {
            crate::map_load::gun_onmade_lazyrain::onmade_lazyrain_plasma_smg(gun, record);
        }
        "lazyrain_plasma_smg2" => {
            crate::map_load::gun_onmade_lazyrain::onmade_lazyrain_plasma_smg2(gun, record);
        }
        "lazyrain_psi_cutter" => {
            crate::map_load::gun_onmade_lazyrain::onmade_lazyrain_psi_cutter(gun, record);
        }
        "lostmydollar_av135" => {
            crate::map_load::gun_onmade_fanart::onmade_lostmydollar_av135(state, gun, record);
        }
        "lostmydollar_needle" => {
            crate::map_load::gun_onmade_fanart::onmade_lostmydollar_needle(gun, record);
        }
        "lostmydollar_qccv50" => {
            crate::map_load::gun_onmade_fanart::onmade_lostmydollar_qccv50(state, gun, record);
        }
        "lostmydollar_rmk36" => {
            crate::map_load::gun_onmade_fanart::onmade_lostmydollar_rmk36(state, gun, record);
        }
        "lostmydollar_rpg" => {
            crate::map_load::gun_onmade_fanart::onmade_lostmydollar_rpg(state, gun, record);
        }
        "moonhawk_crossfire" => {
            crate::map_load::gun_onmade_moonhawk_roxxar::onmade_moonhawk_crossfire(gun, record);
        }
        "moonhawk_phantom" => {
            crate::map_load::gun_onmade_moonhawk_roxxar::onmade_moonhawk_phantom(gun, record);
        }
        "moonhawk_phantom2" => {
            crate::map_load::gun_onmade_moonhawk_roxxar::onmade_moonhawk_phantom2(gun, record);
        }
        "moonhawk_railgun" => {
            crate::map_load::gun_onmade_moonhawk_roxxar::onmade_moonhawk_railgun(gun, record);
        }
        "moonhawk_railgun2" => {
            crate::map_load::gun_onmade_moonhawk_roxxar::onmade_moonhawk_railgun2(gun, record);
        }
        "moonhawk_smg" => {
            crate::map_load::gun_onmade_moonhawk_roxxar::onmade_moonhawk_smg(state, gun, record);
        }
        "mrjaksnes_android_sniper" => {
            crate::map_load::gun_onmade_fanart::onmade_mrjaksnes_android_sniper(gun, record);
        }
        "phsc_android_shotgun" => {
            crate::map_load::gun_onmade_phsc_ditzy::onmade_phsc_android_shotgun(gun, record);
        }
        "phsc_aug" => {
            crate::map_load::gun_onmade_phsc_ditzy::onmade_phsc_aug(gun, record);
        }
        "phsc_ph01" => {
            crate::map_load::gun_onmade_phsc_ditzy::onmade_phsc_ph01(gun, record);
        }
        "phsc_ph01b" => {
            crate::map_load::gun_onmade_phsc_ditzy::onmade_phsc_ph01b(gun, record);
        }
        "phsc_plasma_shotgun" => {
            crate::map_load::gun_onmade_phsc_ditzy::onmade_phsc_plasma_shotgun(gun, record);
        }
        "roxxar_android_railgun" => {
            crate::map_load::gun_onmade_moonhawk_roxxar::onmade_roxxar_android_railgun(
                state, gun, record,
            );
        }
        "roxxar_marksman_rifle" => {
            crate::map_load::gun_onmade_moonhawk_roxxar::onmade_roxxar_marksman_rifle(gun, record);
        }
        "roxxar_pistol" => {
            crate::map_load::gun_onmade_moonhawk_roxxar::onmade_roxxar_pistol(gun, record);
        }
        "roxxar_rifle" => {
            crate::map_load::gun_onmade_moonhawk_roxxar::onmade_roxxar_rifle(gun, record);
        }
        "roxxar_shotgun" => {
            crate::map_load::gun_onmade_moonhawk_roxxar::onmade_roxxar_shotgun(state, gun, record);
        }
        "thetoppestkek_scavenger_sg" => {
            crate::map_load::gun_onmade_fanart::onmade_thetoppestkek_scavenger_sg(gun, record);
        }
        "thetoppestkek_shotgun_nxs25" => {
            crate::map_load::gun_onmade_fanart::onmade_thetoppestkek_shotgun_nxs25(gun, record);
        }
        _ => return Err(LoadError::Untranslated(ONMADE_LINE)),
    }
    Ok(())
}

/// `create_gun(gun)`, which every `onmade` script calls: its body is
/// empty.
const fn create_gun() {}

/// The defibrillator heals, has no upgrades and no spread.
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
    gun.stat_bullets = crate::level_variables::VariableValue::Number(4.0);
    gun.stat_class = 7.0;
    gun.has_sound = true;
    record.sou = "wea_defibrillator";
    gun.clip.stat_cursor = 2.0;
    record.cost = 500.0;
    record.costupg = 0.0;
    gun.len1 = 0.0;
    gun.len2 = 15.0;
    record.size1 = 8.0;
    record.size2 = 7.0;
    gun.forcars = false;
}

/// The grenade launcher: slot 6 in single player on a campaign map,
/// otherwise 5; its fourth upgrade fires two grenades with more spread.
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
    gun.stat_bullets = crate::level_variables::VariableValue::Number(8.0);
    gun.stat_class = 4.0;
    gun.has_sound = true;
    record.sou = "wea_gl";
    gun.clip.stat_cursor = 1.0;
    gun.len1 = 0.0;
    gun.len2 = 15.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 1600.0;
    record.costupg = 200.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_power *= 0.75;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_power *= 1.0;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_power *= 1.5;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_count = 2.0;
            gun.stat_averange = 0.3;
        }
    }
    gun.forcars = false;
}

/// The pistol.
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
    gun.stat_bullets = crate::level_variables::VariableValue::Number(3.0);
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_pistol";
    gun.clip.stat_cursor = 0.0;
    record.cost = 800.0;
    record.costupg = 200.0;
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
            gun.stat_averange *= 0.5;
            gun.stat_power *= 1.0;
        }
    }
    gun.len1 = 0.0;
    gun.len2 = 15.0;
    record.size1 = 5.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The second pistol.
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
    gun.stat_bullets = crate::level_variables::VariableValue::Number(5.0);
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_pistol2";
    gun.clip.stat_cursor = 0.0;
    record.cost = 750.0;
    record.costupg = 125.0;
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
            gun.stat_averange *= 0.5;
            gun.stat_power *= 1.0;
        }
    }
    gun.len1 = 0.0;
    gun.len2 = 15.0;
    record.size1 = 5.0;
    record.size2 = 4.0;
    gun.forcars = false;
}

/// The plasma gun.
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
    gun.stat_bullets = crate::level_variables::VariableValue::Number(12.0);
    gun.stat_class = 5.0;
    gun.has_sound = true;
    record.sou = "wea_plasmagun";
    gun.clip.stat_cursor = 1.0;
    gun.len1 = 0.0;
    gun.len2 = 25.0;
    record.size1 = 9.0;
    record.size2 = 7.0;
    record.cost = 2000.0;
    record.costupg = 650.0;
    if !state.mp_mode {
        if gun.clip.upg.loosely_equals_number(0.0) {
            gun.stat_averange *= 1.5;
            gun.stat_power *= 0.4;
        }
        if gun.clip.upg.loosely_equals_number(1.0) {
            gun.stat_averange *= 1.25;
            gun.stat_power *= 0.65;
        }
        if gun.clip.upg.loosely_equals_number(2.0) {
            gun.stat_averange *= 1.0;
            gun.stat_power *= 0.8;
        }
        if gun.clip.upg.loosely_equals_number(3.0) {
            gun.stat_averange *= 0.5;
            gun.stat_power *= 1.0;
        }
    }
    gun.forcars = false;
}

/// The rocket launcher.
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
    gun.stat_bullets = crate::level_variables::VariableValue::Number(7.0);
    gun.stat_class = 1.0;
    gun.has_sound = true;
    record.sou = "wea_rocket_launch";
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

/// The shotgun: three pellets; its fourth upgrade keeps the spread.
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
    gun.stat_bullets = crate::level_variables::VariableValue::Number(2.0);
    gun.stat_class = 0.0;
    gun.has_sound = true;
    record.sou = "wea_shotgun";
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
