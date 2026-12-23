//! The gun classes `make_gun_by_class` makes a gun of: the model names
//! each class test compares (frame2.js:8580–8849), and the frame count
//! of each class's clip.
//!
//! A gun clip is a `MovieClip` assembled by `AssembleGunMovieClip`
//! (game/scripts/spritesheets.js:1744–1791): setting its frame logic runs
//! it once (`onFrameChanged`, game/scripts/flash.js:930–944), which sets
//! `totalFrames` to the frame count of the class's sprite sheet
//! (spritesheets.js:345–349) and runs the class's first frame script,
//! which declares its functions. The sprite sheet of each class is
//! loaded from `game/flash_export` (spritesheets.js:2542–2617), one frame
//! per entry of the symbol's `frames` array.
//!
//! # Incomplete
//! `CLASS_FRAMES` holds the frame count of every class of
//! `Guns.gun_class_scripts` (all the classes of `CLASS_TESTS`); the
//! stub `AssembleGunMovieClip` installs when a class's sprite sheet is
//! missing (spritesheets.js:1748–1775) is not translated.
use crate::map_load::LoadError;

/// The line where `make_gun_by_class` calls the class's `onmade`
/// script, at which a class whose script is not translated stops.
///
/// Original: `$еАеО1`, game/scripts/frame2.js:9039–9039
pub(crate) const ONMADE_LINE: u32 = 9039;

/// The pickup counter a class test adds one to after making its clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ItemCount {
    /// None.
    Nothing,
    /// `mxnds1` (frame2.js:8838).
    Grenades,
    /// `mxnds2` (frame2.js:8843).
    PortalGrenades,
    /// `mxnds3` (frame2.js:8848).
    ShieldGrenades,
}

/// The class tests of `make_gun_by_class` in source order: the model
/// names a test compares with `===` (each through [`cet`]), the class it
/// makes a clip of, and the counter it adds to. Every test runs; a model
/// both `gun_raygun` and `gun_plasmacannon` name makes a
/// `gun_plasmacannon` clip (8637–8638).
///
/// Original: `$еАеО1`, game/scripts/frame2.js:8578–8851
pub(crate) const CLASS_TESTS: [(&[&str], &str, ItemCount); 100] = [
    (&["gun_rifle"], "gun_rifle", ItemCount::Nothing),
    (&["gun_rifle_b"], "gun_rifle_b", ItemCount::Nothing),
    (&["gun_pistol"], "gun_pistol", ItemCount::Nothing),
    (&["gun_pistol_b"], "gun_pistol_b", ItemCount::Nothing),
    (&["gun_shotgun"], "gun_shotgun", ItemCount::Nothing),
    (&["gun_shotgun_b"], "gun_shotgun_b", ItemCount::Nothing),
    (&["gun_pistol2"], "gun_pistol2", ItemCount::Nothing),
    (&["gun_vehgun"], "gun_vehgun", ItemCount::Nothing),
    (&["gun_gl"], "gun_gl", ItemCount::Nothing),
    (&["gun_sp_sh"], "gun_sp_sh", ItemCount::Nothing),
    (&["gun_rl"], "gun_rl", ItemCount::Nothing),
    (&["gun_rl0"], "gun_rl0", ItemCount::Nothing),
    (&["gun_vgun"], "gun_vgun", ItemCount::Nothing),
    (&["gun_railgun"], "gun_railgun", ItemCount::Nothing),
    (&["gun_railgun2"], "gun_railgun2", ItemCount::Nothing),
    (&["gun_sniper"], "gun_sniper", ItemCount::Nothing),
    (&["gun_apistol"], "gun_apistol", ItemCount::Nothing),
    (&["gun_arifle"], "gun_arifle", ItemCount::Nothing),
    (&["gun_arifle2"], "gun_arifle2", ItemCount::Nothing),
    (&["gun_vehcannon"], "gun_vehcannon", ItemCount::Nothing),
    (&["gun_minigun"], "gun_minigun", ItemCount::Nothing),
    (&["gun_m4a1"], "gun_m4a1", ItemCount::Nothing),
    (&["gun_glock"], "gun_glock", ItemCount::Nothing),
    (
        &["gun_defibrillator"],
        "gun_defibrillator",
        ItemCount::Nothing,
    ),
    (&["gun_bfg"], "gun_bfg", ItemCount::Nothing),
    (
        &["gun_raygun", "gun_plasmacannon"],
        "gun_plasmacannon",
        ItemCount::Nothing,
    ),
    (&["gun_vehminigun"], "gun_vehminigun", ItemCount::Nothing),
    (&["gun_vehminigl"], "gun_vehminigl", ItemCount::Nothing),
    (
        &["gun_real_shotgun"],
        "gun_real_shotgun",
        ItemCount::Nothing,
    ),
    (&["gun_real_rifle"], "gun_real_rifle", ItemCount::Nothing),
    (&["gun_oicw"], "gun_oicw", ItemCount::Nothing),
    (&["gun_plasmagun"], "gun_plasmagun", ItemCount::Nothing),
    (&["gun_rayrifle"], "gun_rayrifle", ItemCount::Nothing),
    (&["gun_pixel_rifle"], "gun_pixel_rifle", ItemCount::Nothing),
    (&["gun_pixel_rl"], "gun_pixel_rl", ItemCount::Nothing),
    (
        &["darkstar_1_assault_rifle"],
        "darkstar_1_assault_rifle",
        ItemCount::Nothing,
    ),
    (
        &["darkstar_1_gauss_rifle"],
        "darkstar_1_gauss_rifle",
        ItemCount::Nothing,
    ),
    (
        &["darkstar_1_minigun"],
        "darkstar_1_minigun",
        ItemCount::Nothing,
    ),
    (
        &["darkstar_1_phanx_rifle"],
        "darkstar_1_phanx_rifle",
        ItemCount::Nothing,
    ),
    (
        &["darkstar_1_usniper"],
        "darkstar_1_usniper",
        ItemCount::Nothing,
    ),
    (
        &["lostmydollar_av135"],
        "lostmydollar_av135",
        ItemCount::Nothing,
    ),
    (
        &["lostmydollar_needle"],
        "lostmydollar_needle",
        ItemCount::Nothing,
    ),
    (
        &["lostmydollar_qccv50"],
        "lostmydollar_qccv50",
        ItemCount::Nothing,
    ),
    (
        &["lostmydollar_rmk36"],
        "lostmydollar_rmk36",
        ItemCount::Nothing,
    ),
    (
        &["lostmydollar_rpg"],
        "lostmydollar_rpg",
        ItemCount::Nothing,
    ),
    (
        &["lazyrain_alien_laser_rifle"],
        "lazyrain_alien_laser_rifle",
        ItemCount::Nothing,
    ),
    (
        &["lazyrain_alien_laser_rifle2"],
        "lazyrain_alien_laser_rifle2",
        ItemCount::Nothing,
    ),
    (&["lazyrain_cannon"], "lazyrain_cannon", ItemCount::Nothing),
    (
        &["lazyrain_cannon2"],
        "lazyrain_cannon2",
        ItemCount::Nothing,
    ),
    (
        &["moonhawk_phantom"],
        "moonhawk_phantom",
        ItemCount::Nothing,
    ),
    (
        &["moonhawk_phantom2"],
        "moonhawk_phantom2",
        ItemCount::Nothing,
    ),
    (&["moonhawk_smg"], "moonhawk_smg", ItemCount::Nothing),
    (
        &["ditzy_energy_rifle"],
        "ditzy_energy_rifle",
        ItemCount::Nothing,
    ),
    (
        &["roxxar_marksman_rifle"],
        "roxxar_marksman_rifle",
        ItemCount::Nothing,
    ),
    (&["roxxar_pistol"], "roxxar_pistol", ItemCount::Nothing),
    (&["roxxar_rifle"], "roxxar_rifle", ItemCount::Nothing),
    (&["roxxar_shotgun"], "roxxar_shotgun", ItemCount::Nothing),
    (
        &["moonhawk_crossfire"],
        "moonhawk_crossfire",
        ItemCount::Nothing,
    ),
    (
        &["lazyrain_psi_cutter"],
        "lazyrain_psi_cutter",
        ItemCount::Nothing,
    ),
    (
        &["mrjaksnes_android_sniper"],
        "mrjaksnes_android_sniper",
        ItemCount::Nothing,
    ),
    (
        &["incompetence_cr30"],
        "incompetence_cr30",
        ItemCount::Nothing,
    ),
    (
        &["darkstar_1_cs_ragequit"],
        "darkstar_1_cs_ragequit",
        ItemCount::Nothing,
    ),
    (&["gun_fttp_vehgun"], "gun_fttp_vehgun", ItemCount::Nothing),
    (
        &["thetoppestkek_shotgun_nxs25"],
        "thetoppestkek_shotgun_nxs25",
        ItemCount::Nothing,
    ),
    (
        &["incompetence_archetype_27xx"],
        "incompetence_archetype_27xx",
        ItemCount::Nothing,
    ),
    (&["phsc_aug"], "phsc_aug", ItemCount::Nothing),
    (
        &["moonhawk_railgun"],
        "moonhawk_railgun",
        ItemCount::Nothing,
    ),
    (
        &["moonhawk_railgun2"],
        "moonhawk_railgun2",
        ItemCount::Nothing,
    ),
    (
        &["lazyrain_heal_pistol"],
        "lazyrain_heal_pistol",
        ItemCount::Nothing,
    ),
    (
        &["incompetence_glhf"],
        "incompetence_glhf",
        ItemCount::Nothing,
    ),
    (
        &["incompetence_glhf2"],
        "incompetence_glhf2",
        ItemCount::Nothing,
    ),
    (
        &["lazyrain_gravy_rl"],
        "lazyrain_gravy_rl",
        ItemCount::Nothing,
    ),
    (
        &["lazyrain_gravy_rl2"],
        "lazyrain_gravy_rl2",
        ItemCount::Nothing,
    ),
    (
        &["darkstar_1_owo_rl"],
        "darkstar_1_owo_rl",
        ItemCount::Nothing,
    ),
    (
        &["phsc_plasma_shotgun"],
        "phsc_plasma_shotgun",
        ItemCount::Nothing,
    ),
    (
        &["phsc_android_shotgun"],
        "phsc_android_shotgun",
        ItemCount::Nothing,
    ),
    (&["ditzy_cs_ik"], "ditzy_cs_ik", ItemCount::Nothing),
    (&["ditzy_cs_ik2"], "ditzy_cs_ik2", ItemCount::Nothing),
    (&["phsc_ph01"], "phsc_ph01", ItemCount::Nothing),
    (&["phsc_ph01b"], "phsc_ph01b", ItemCount::Nothing),
    (
        &["darkstar_1_railgun"],
        "darkstar_1_railgun",
        ItemCount::Nothing,
    ),
    (
        &["darkstar_1_railgun2"],
        "darkstar_1_railgun2",
        ItemCount::Nothing,
    ),
    (
        &["darkstar_1_alien_rail_sg"],
        "darkstar_1_alien_rail_sg",
        ItemCount::Nothing,
    ),
    (
        &["darkstar_1_nade_c9"],
        "darkstar_1_nade_c9",
        ItemCount::Nothing,
    ),
    (
        &["darkstar_1_nade_c9b"],
        "darkstar_1_nade_c9b",
        ItemCount::Nothing,
    ),
    (&["darkstar_1_rl"], "darkstar_1_rl", ItemCount::Nothing),
    (
        &["darkstar_1_bison"],
        "darkstar_1_bison",
        ItemCount::Nothing,
    ),
    (
        &["darkstar_1_auto_sg"],
        "darkstar_1_auto_sg",
        ItemCount::Nothing,
    ),
    (
        &["ditzy_focus_beam"],
        "ditzy_focus_beam",
        ItemCount::Nothing,
    ),
    (&["boom5_revolver"], "boom5_revolver", ItemCount::Nothing),
    (
        &["thetoppestkek_scavenger_sg"],
        "thetoppestkek_scavenger_sg",
        ItemCount::Nothing,
    ),
    (
        &["lazyrain_acid_gl"],
        "lazyrain_acid_gl",
        ItemCount::Nothing,
    ),
    (
        &["lazyrain_plasma_smg"],
        "lazyrain_plasma_smg",
        ItemCount::Nothing,
    ),
    (
        &["lazyrain_plasma_smg2"],
        "lazyrain_plasma_smg2",
        ItemCount::Nothing,
    ),
    (
        &["roxxar_android_railgun"],
        "roxxar_android_railgun",
        ItemCount::Nothing,
    ),
    (&["gun_invisgun"], "gun_invisgun", ItemCount::Nothing),
    (&["gun_sharkgun"], "gun_sharkgun", ItemCount::Nothing),
    (&["item_grenade"], "item_grenade", ItemCount::Grenades),
    (
        &["item_port"],
        "item_grenade_port",
        ItemCount::PortalGrenades,
    ),
    (
        &["item_shield"],
        "item_grenade_shield",
        ItemCount::ShieldGrenades,
    ),
];

/// `cet(str, hash, len)`: the text itself; the hash and the length are
/// not read.
///
/// Original: `$pTсHO`, game/scripts/frame2.js:309–334
pub(crate) const fn cet(text: &'static str) -> &'static str {
    text
}

/// The frame count of the sprite sheet of each class: the length of the
/// `frames` array of the symbol `SpriteSheets.$АllеIH` names for it
/// (spritesheets.js:106–168, or the class name with `_` as spaces,
/// 171–181).
///
/// Original: frames of `pistol_instance_1`, `game/flash_export/guns.js:335`
/// Original: frames of `Shotgun_instance_1`, `game/flash_export/guns.js:159`
/// Original: frames of `pistol2_instance_1`, `game/flash_export/guns.js:346`
/// Original: frames of `Grenader_instance_1`, `game/flash_export/guns.js:16`
/// Original: frames of `Rocket_Launcher_instance_1`, `game/flash_export/guns.js:137`
/// Original: frames of `defibrillator_instance_1`, `game/flash_export/guns.js:225`
/// Original: frames of `PlasmaGun_instance_1`, `game/flash_export/guns.js:60`
/// Original: frames of `Rifle_instance_1`, `game/flash_export/guns.js:104`
/// Original: frames of `RifleB_instance_1`, `game/flash_export/guns.js:126`
/// Original: frames of `Rifle_real_instance_1`, `game/flash_export/guns.js:115`
/// Original: frames of `gun_oicw_instance_1`, `game/flash_export/guns.js:313`
/// Original: frames of `gun_m4a1_instance_1`, `game/flash_export/guns.js:291`
/// Original: frames of `pixel_rifle_instance_1`, `game/flash_export/guns.js:368`
/// Original: frames of `RayRifle_instance_1`, `game/flash_export/guns.js:93`
/// Original: frames of `gun_minigun_instance_1`, `game/flash_export/guns.js:302`
/// Original: frames of `invisgun_instance_1`, `game/flash_export/guns.js:324`
/// Original: frames of `gun_glock_instance_1`, `game/flash_export/guns.js:280`
/// Original: frames of `pistolB_instance_1`, `game/flash_export/guns.js:357`
/// Original: frames of `alien-gun_instance_1`, `game/flash_export/guns.js:192`
/// Original: frames of `alien-rifle_instance_1`, `game/flash_export/guns.js:203`
/// Original: frames of `alien-rifle-advanced_instance_1`, `game/flash_export/guns.js:214`
/// Original: frames of `Virus_Gun_instance_1`, `game/flash_export/guns.js:181`
/// Original: frames of `BFG9000_instance_1`, `game/flash_export/guns.js:5`
/// Original: frames of `Plasma_Cannon_instance_1`, `game/flash_export/guns.js:49`
/// Original: frames of `sharkgun_instance_1`, `game/flash_export/guns.js:577`
/// Original: frames of `Rocket_Launcher_old_instance_1`, `game/flash_export/guns.js:148`
/// Original: frames of `pixel_rl_instance_1`, `game/flash_export/guns.js:379`
/// Original: frames of `Railgun_instance_1`, `game/flash_export/guns.js:71`
/// Original: frames of `Railgun2_instance_1`, `game/flash_export/guns.js:82`
/// Original: frames of `sniper_instance_1`, `game/flash_export/guns.js:588`
/// Original: frames of `sp_sh_instance_1`, `game/flash_export/guns.js:599`
/// Original: frames of `real-shotgun_instance_1`, `game/flash_export/guns.js:511`
/// Original: frames of `ShotgunB_instance_1`, `game/flash_export/guns.js:170`
/// Original: frames of `rl_instance_1`, `game/flash_export/guns.js:555`
/// Original: frames of `vehcannon_instance_1`, `game/flash_export/guns.js:610`
/// Original: frames of `Minigl_instance_1`, `game/flash_export/guns.js:27`
/// Original: frames of `Minigun_instance_1`, `game/flash_export/guns.js:38`
/// Original: frames of `fttp_vehgun_instance_1`, `game/flash_export/guns.js:236`
/// Original: frames of `grenade_pickable_instance_1`, `game/flash_export/guns.js:247`
/// Original: frames of `grenade_port_instance_1`, `game/flash_export/guns.js:258`
/// Original: frames of `grenade_shield_instance_1`, `game/flash_export/guns.js:269`
/// Original: frames of `darkstar_1_assault_rifle_instance_1`, `game/flash_export/fanart_guns.js:27`
/// Original: frames of `darkstar_1_gauss_rifle_instance_1`, `game/flash_export/fanart_guns.js:71`
/// Original: frames of `darkstar_1_minigun_instance_1`, `game/flash_export/fanart_guns.js:82`
/// Original: frames of `darkstar_1_phanx_rifle_instance_1`, `game/flash_export/fanart_guns.js:126`
/// Original: frames of `darkstar_1_usniper_instance_1`, `game/flash_export/fanart_guns.js:170`
/// Original: frames of `darkstar_1_cs_ragequit_instance_1`, `game/flash_export/fanart_guns.js:60`
/// Original: frames of `darkstar_1_owo_rl_instance_1`, `game/flash_export/fanart_guns.js:115`
/// Original: frames of `darkstar_1_railgun_instance_1`, `game/flash_export/fanart_guns.js:137`
/// Original: frames of `darkstar_1_railgun2_instance_1`, `game/flash_export/fanart_guns.js:148`
/// Original: frames of `darkstar_1_alien_rail_sg_instance_1`, `game/flash_export/fanart_guns.js:16`
/// Original: frames of `darkstar_1_nade_c9_instance_1`, `game/flash_export/fanart_guns.js:93`
/// Original: frames of `darkstar_1_nade_c9b_instance_1`, `game/flash_export/fanart_guns.js:104`
/// Original: frames of `darkstar_1_rl_instance_1`, `game/flash_export/fanart_guns.js:159`
/// Original: frames of `darkstar_1_bison_instance_1`, `game/flash_export/fanart_guns.js:49`
/// Original: frames of `darkstar_1_auto_sg_instance_1`, `game/flash_export/fanart_guns.js:38`
/// Original: frames of `lazyrain_alien_laser_rifle_instance_1`, `game/flash_export/fanart_guns.js:280`
/// Original: frames of `lazyrain_alien_laser_rifle2_instance_1`, `game/flash_export/fanart_guns.js:291`
/// Original: frames of `lazyrain_cannon_instance_1`, `game/flash_export/fanart_guns.js:302`
/// Original: frames of `lazyrain_cannon2_instance_1`, `game/flash_export/fanart_guns.js:313`
/// Original: frames of `lazyrain_psi_cutter_instance_1`, `game/flash_export/fanart_guns.js:379`
/// Original: frames of `lazyrain_heal_pistol_instance_1`, `game/flash_export/fanart_guns.js:346`
/// Original: frames of `lazyrain_gravy_rl_instance_1`, `game/flash_export/fanart_guns.js:324`
/// Original: frames of `lazyrain_gravy_rl2_instance_1`, `game/flash_export/fanart_guns.js:335`
/// Original: frames of `lazyrain_acid_gl_instance_1`, `game/flash_export/fanart_guns.js:269`
/// Original: frames of `lazyrain_plasma_smg_instance_1`, `game/flash_export/fanart_guns.js:357`
/// Original: frames of `lazyrain_plasma_smg2_instance_1`, `game/flash_export/fanart_guns.js:368`
/// Original: frames of `moonhawk_phantom_instance_1`, `game/flash_export/fanart_guns.js:456`
/// Original: frames of `moonhawk_phantom2_instance_1`, `game/flash_export/fanart_guns.js:467`
/// Original: frames of `moonhawk_smg_instance_1`, `game/flash_export/fanart_guns.js:500`
/// Original: frames of `moonhawk_crossfire_instance_1`, `game/flash_export/fanart_guns.js:445`
/// Original: frames of `moonhawk_railgun_instance_1`, `game/flash_export/fanart_guns.js:478`
/// Original: frames of `moonhawk_railgun2_instance_1`, `game/flash_export/fanart_guns.js:489`
/// Original: frames of `roxxar_marksman_rifle_instance_1`, `game/flash_export/fanart_guns.js:588`
/// Original: frames of `roxxar_pistol_instance_1`, `game/flash_export/fanart_guns.js:599`
/// Original: frames of `roxxar_rifle_instance_1`, `game/flash_export/fanart_guns.js:610`
/// Original: frames of `roxxar_shotgun_instance_1`, `game/flash_export/fanart_guns.js:621`
/// Original: frames of `roxxar_android_railgun_instance_1`, `game/flash_export/fanart_guns.js:577`
/// Original: frames of `phsc_aug_instance_1`, `game/flash_export/fanart_guns.js:533`
/// Original: frames of `phsc_plasma_shotgun_instance_1`, `game/flash_export/fanart_guns.js:566`
/// Original: frames of `phsc_android_shotgun_instance_1`, `game/flash_export/fanart_guns.js:522`
/// Original: frames of `phsc_ph01_instance_1`, `game/flash_export/fanart_guns.js:544`
/// Original: frames of `phsc_ph01b_instance_1`, `game/flash_export/fanart_guns.js:555`
/// Original: frames of `ditzy_energy_rifle_instance_1`, `game/flash_export/fanart_guns.js:203`
/// Original: frames of `ditzy_cs_ik_instance_1`, `game/flash_export/fanart_guns.js:181`
/// Original: frames of `ditzy_cs_ik2_instance_1`, `game/flash_export/fanart_guns.js:192`
/// Original: frames of `ditzy_focus_beam_instance_1`, `game/flash_export/fanart_guns.js:214`
/// Original: frames of `lostmydollar_av135_instance_1`, `game/flash_export/fanart_guns.js:390`
/// Original: frames of `lostmydollar_needle_instance_1`, `game/flash_export/fanart_guns.js:401`
/// Original: frames of `lostmydollar_qccv50_instance_1`, `game/flash_export/fanart_guns.js:412`
/// Original: frames of `lostmydollar_rmk36_instance_1`, `game/flash_export/fanart_guns.js:423`
/// Original: frames of `lostmydollar_rpg_instance_1`, `game/flash_export/fanart_guns.js:434`
/// Original: frames of `incompetence_cr30_instance_1`, `game/flash_export/fanart_guns.js:236`
/// Original: frames of `incompetence_archetype_27xx_instance_1`, `game/flash_export/fanart_guns.js:225`
/// Original: frames of `incompetence_glhf_instance_1`, `game/flash_export/fanart_guns.js:247`
/// Original: frames of `incompetence_glhf2_instance_1`, `game/flash_export/fanart_guns.js:258`
/// Original: frames of `thetoppestkek_shotgun_nxs25_instance_1`, `game/flash_export/fanart_guns.js:643`
/// Original: frames of `thetoppestkek_scavenger_sg_instance_1`, `game/flash_export/fanart_guns.js:632`
/// Original: frames of `mrjaksnes_android_sniper_instance_1`, `game/flash_export/fanart_guns.js:511`
/// Original: frames of `boom5_revolver_instance_1`, `game/flash_export/fanart_guns.js:5`
pub(crate) const CLASS_FRAMES: [(&str, f64); 100] = [
    ("gun_pistol", 9.0),
    ("gun_shotgun", 20.0),
    ("gun_pistol2", 11.0),
    ("gun_gl", 40.0),
    ("gun_rl", 30.0),
    ("gun_defibrillator", 25.0),
    ("gun_plasmagun", 7.0),
    ("gun_rifle", 5.0),
    ("gun_rifle_b", 5.0),
    ("gun_real_rifle", 6.0),
    ("gun_oicw", 30.0),
    ("gun_m4a1", 40.0),
    ("gun_pixel_rifle", 6.0),
    ("gun_rayrifle", 5.0),
    ("gun_minigun", 5.0),
    ("gun_invisgun", 15.0),
    ("gun_glock", 31.0),
    ("gun_pistol_b", 9.0),
    ("gun_apistol", 10.0),
    ("gun_arifle", 12.0),
    ("gun_arifle2", 12.0),
    ("gun_vgun", 90.0),
    ("gun_bfg", 60.0),
    ("gun_plasmacannon", 55.0),
    ("gun_sharkgun", 10.0),
    ("gun_rl0", 30.0),
    ("gun_pixel_rl", 30.0),
    ("gun_railgun", 35.0),
    ("gun_railgun2", 75.0),
    ("gun_sniper", 60.0),
    ("gun_sp_sh", 40.0),
    ("gun_real_shotgun", 20.0),
    ("gun_shotgun_b", 20.0),
    ("gun_vehgun", 40.0),
    ("gun_vehcannon", 10.0),
    ("gun_vehminigl", 15.0),
    ("gun_vehminigun", 9.0),
    ("gun_fttp_vehgun", 8.0),
    ("item_grenade", 9.0),
    ("item_grenade_port", 9.0),
    ("item_grenade_shield", 9.0),
    ("darkstar_1_assault_rifle", 5.0),
    ("darkstar_1_gauss_rifle", 75.0),
    ("darkstar_1_minigun", 5.0),
    ("darkstar_1_phanx_rifle", 8.0),
    ("darkstar_1_usniper", 60.0),
    ("darkstar_1_cs_ragequit", 64.0),
    ("darkstar_1_owo_rl", 30.0),
    ("darkstar_1_railgun", 35.0),
    ("darkstar_1_railgun2", 35.0),
    ("darkstar_1_alien_rail_sg", 20.0),
    ("darkstar_1_nade_c9", 70.0),
    ("darkstar_1_nade_c9b", 70.0),
    ("darkstar_1_rl", 15.0),
    ("darkstar_1_bison", 5.0),
    ("darkstar_1_auto_sg", 8.0),
    ("lazyrain_alien_laser_rifle", 30.0),
    ("lazyrain_alien_laser_rifle2", 30.0),
    ("lazyrain_cannon", 20.0),
    ("lazyrain_cannon2", 20.0),
    ("lazyrain_psi_cutter", 55.0),
    ("lazyrain_heal_pistol", 45.0),
    ("lazyrain_gravy_rl", 30.0),
    ("lazyrain_gravy_rl2", 30.0),
    ("lazyrain_acid_gl", 50.0),
    ("lazyrain_plasma_smg", 6.0),
    ("lazyrain_plasma_smg2", 6.0),
    ("moonhawk_phantom", 7.0),
    ("moonhawk_phantom2", 7.0),
    ("moonhawk_smg", 4.0),
    ("moonhawk_crossfire", 42.0),
    ("moonhawk_railgun", 15.0),
    ("moonhawk_railgun2", 15.0),
    ("roxxar_marksman_rifle", 22.0),
    ("roxxar_pistol", 17.0),
    ("roxxar_rifle", 25.0),
    ("roxxar_shotgun", 36.0),
    ("roxxar_android_railgun", 40.0),
    ("phsc_aug", 12.0),
    ("phsc_plasma_shotgun", 27.0),
    ("phsc_android_shotgun", 30.0),
    ("phsc_ph01", 16.0),
    ("phsc_ph01b", 16.0),
    ("ditzy_energy_rifle", 30.0),
    ("ditzy_cs_ik", 6.0),
    ("ditzy_cs_ik2", 6.0),
    ("ditzy_focus_beam", 30.0),
    ("lostmydollar_av135", 6.0),
    ("lostmydollar_needle", 13.0),
    ("lostmydollar_qccv50", 4.0),
    ("lostmydollar_rmk36", 7.0),
    ("lostmydollar_rpg", 50.0),
    ("incompetence_cr30", 16.0),
    ("incompetence_archetype_27xx", 30.0),
    ("incompetence_glhf", 14.0),
    ("incompetence_glhf2", 14.0),
    ("thetoppestkek_shotgun_nxs25", 30.0),
    ("thetoppestkek_scavenger_sg", 15.0),
    ("mrjaksnes_android_sniper", 30.0),
    ("boom5_revolver", 13.0),
];

/// The class `make_gun_by_class` makes the clip of a gun of `model`
/// from: the class of the first test that names it; `None` for a model
/// no test names, whose constructor returns `null` (frame2.js:8578).
///
/// Original: block in `$еАеО1`, game/scripts/frame2.js:8580–8849
pub(crate) fn class_of(model: &str) -> Option<&'static str> {
    CLASS_TESTS
        .iter()
        .find(|(models, _, _)| models.contains(&model))
        .map(|(_, class, _)| *class)
}

/// The frame count of `class`'s clip.
///
/// # Errors
/// [`LoadError::Untranslated`] at [`ONMADE_LINE`] for a class whose clip
/// and `onmade` script are not translated.
pub(crate) fn class_frames(class: &str) -> Result<f64, LoadError> {
    CLASS_FRAMES
        .iter()
        .find(|(name, _)| *name == class)
        .map(|(_, frames)| *frames)
        .ok_or(LoadError::Untranslated(ONMADE_LINE))
}
