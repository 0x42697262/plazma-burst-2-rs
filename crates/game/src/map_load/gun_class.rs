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
//! Only the classes of `CLASS_FRAMES` have their frame count here, and
//! only their `onmade` scripts are translated
//! ([`crate::map_load::gun_onmade`]).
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

/// The frame count of the sprite sheet of each class whose clip is
/// translated: the length of the symbol's `frames` array.
///
/// Original: frames of `pistol_instance_1`, `game/flash_export/guns.js:335`
/// Original: frames of `Shotgun_instance_1`, `game/flash_export/guns.js:159`
/// Original: frames of `pistol2_instance_1`, `game/flash_export/guns.js:346`
/// Original: frames of `Grenader_instance_1`, `game/flash_export/guns.js:16`
/// Original: frames of `Rocket_Launcher_instance_1`, `game/flash_export/guns.js:137`
/// Original: frames of `defibrillator_instance_1`, `game/flash_export/guns.js:225`
/// Original: frames of `PlasmaGun_instance_1`, `game/flash_export/guns.js:60`
pub(crate) const CLASS_FRAMES: [(&str, f64); 7] = [
    ("gun_pistol", 9.0),
    ("gun_shotgun", 20.0),
    ("gun_pistol2", 11.0),
    ("gun_gl", 40.0),
    ("gun_rl", 30.0),
    ("gun_defibrillator", 25.0),
    ("gun_plasmagun", 7.0),
];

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
