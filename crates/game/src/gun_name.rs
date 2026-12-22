//! The name a gun shows for its model, as the original's
//! `gun_model_to_gun_name` picks it with a `switch` on the model.

/// The name of a vehicle gun and of a gun with no name of its own: the
/// empty string `$Аcle`, which the original also starts its result with.
///
/// Original: $Аcle in `$еMpll`, game/scripts/frame2.js:8365–8365
const NO_NAME: &str = "";

/// Picks the shown name of the gun model `model`, one arm per `case` of
/// the original `switch` in source order. A model without a case is its
/// own name, as in the `default` branch.
///
/// Every case ends in `break` and no label repeats, so no case falls
/// through and the first matching arm is the only one.
///
/// Original: $еMpll, game/scripts/frame2.js:8363–8558
#[must_use]
#[expect(
    clippy::match_same_arms,
    reason = "One arm per case of the original switch, in source order"
)]
pub fn gun_model_to_gun_name(model: &str) -> &str {
    match model {
        "gun_rifle" => "Assault Rifle C-01r",
        "gun_rifle_b" => "Assault Rifle C-01r",
        "gun_pistol" => "Pistol C-01p",
        "gun_pistol_b" => "Pistol C-01p",
        "gun_pistol2" => "Pistol CS-Pro",
        "gun_vehgun" => NO_NAME,
        "gun_gl" => "Grenade Launcher CS-SpamThemBaby",
        "gun_sp_sh" => "Portable Shield v07 CS-Quarium",
        "gun_rl" => "Rocket Launcher CS-LitBro",
        "gun_rl0" => "Not A Rocket Launcher",
        "gun_railgun" => "Lite Railgun v01 CS-HShot",
        "gun_railgun2" => "Heavy Railgun v04 CS-OneSOneK",
        "gun_sniper" => "Sniper Rifle CS-YippeeKiYay",
        "gun_shotgun" => "Shotgun C-01s",
        "gun_shotgun_b" => "Shotgun C-01s",
        "gun_apistol" => "Alien Pistol",
        "gun_arifle" => "Alien Rifle",
        "gun_arifle2" => "Alien Shotgun",
        "gun_vehcannon" => NO_NAME,
        "gun_minigun" => "Minigun C-02m",
        "gun_defibrillator" => "Defibrillator",
        "gun_bfg" => "CS-BNG",
        "gun_raygun" => "Ray Gun C-01y",
        "gun_vehminigun" => NO_NAME,
        "gun_vehminigl" => NO_NAME,
        "gun_real_shotgun" => "Shotgun CS-DAZ",
        "gun_real_rifle" => "Assault Rifle CS-RC",
        "gun_oicw" => "Combat Rifle CS-OICW",
        "gun_plasmagun" => "Plasmagun CS-Bloom",
        "item_grenade" => "Grenade C-00n",
        "item_port" => "Teleport Grenade v03 CS-PortNade",
        "item_shield" => "Portable Shield v07 CS-Quarium",
        "gun_vgun" => "Drone Gun CS-Virus",
        "gun_rayrifle" => "Ray Rifle TCoRR",
        "gun_pixel_rifle" => "Star Defender Rifle",
        "gun_pixel_rl" => "Star Defender Rocket Launcher",
        "darkstar_1_assault_rifle" => "CP-Assault Rifle",
        "darkstar_1_gauss_rifle" => "CS-GaussRifle",
        "darkstar_1_minigun" => "Light Machine Gun CS-LMG",
        "darkstar_1_phanx_rifle" => "PHANX-92 Falconet",
        "darkstar_1_usniper" => "Alien Sniper Rifle",
        "lostmydollar_av135" => "Assault Rifle AV-135",
        "lostmydollar_needle" => "Needle",
        "lostmydollar_qccv50" => "QCcV-50 Little Bastard",
        "lostmydollar_rmk36" => "RMK-36",
        "lostmydollar_rpg" => "RPG",
        "lazyrain_alien_laser_rifle" => "Alien Laser Rifle",
        "lazyrain_alien_laser_rifle2" => "Alien Heater Rifle",
        "lazyrain_cannon" => "CS-Autocannon",
        "lazyrain_cannon2" => "CS-Autocannon",
        "moonhawk_phantom" => "Crossfire CR-45 Phantom",
        "moonhawk_phantom2" => "Crossfire CR-45 Phantom",
        "moonhawk_smg" => "Crossfire CR-42 Ghost",
        "ditzy_energy_rifle" => "Energy Rifle",
        "roxxar_marksman_rifle" => "Falkonian Marksman Rifle",
        "roxxar_pistol" => "Falkonian Pistol",
        "roxxar_rifle" => "Falkonian Shotgun",
        "roxxar_shotgun" => "Falkonian Grenade Launcher",
        "moonhawk_crossfire" => "Crossfire CR-145 Vortex",
        "lazyrain_psi_cutter" => "Falkonian PSI Cutter",
        "mrjaksnes_android_sniper" => "Android Sniper Rifle",
        "incompetence_cr30" => "OEDA CR-30 Rifle",
        "darkstar_1_cs_ragequit" => "Heavy Sniper Rifle RQ-10",
        "gun_fttp_vehgun" => NO_NAME,
        "thetoppestkek_shotgun_nxs25" => "Shotgun NXS-25",
        "incompetence_archetype_27xx" => "Archetype 27XX",
        "phsc_aug" => "Marksman Rifle CS-RM",
        "moonhawk_railgun" => "Crossfire CR-34 Marauder",
        "moonhawk_railgun2" => "Crossfire CR-34 Marauder",
        "lazyrain_heal_pistol" => "Medic Pistol",
        "incompetence_glhf" => "Grenade Launcher CS-GLHF",
        "incompetence_glhf2" => "OEDA EA-109H Launcher",
        "lazyrain_gravy_rl" => "Falkonian Anti-Gravity Rocket Launcher",
        "lazyrain_gravy_rl2" => "Falkonian Anti-Gravity Rocket Launcher",
        "darkstar_1_owo_rl" => "Rocket Launcher CS-Barrage",
        "phsc_plasma_shotgun" => "Plasma Shotgun",
        "phsc_android_shotgun" => "Android Shotgun",
        "ditzy_cs_ik" => "Assault Rifle CS-IK",
        "ditzy_cs_ik2" => "Assault Rifle NXR-17C",
        "phsc_ph01" => "Crossfire CR-54 Viper",
        "phsc_ph01b" => "Crossfire CR-54 Viper",
        "darkstar_1_railgun" => "PHANX-230 Cobra",
        "darkstar_1_railgun2" => "Eos Toxic Railgun",
        "darkstar_1_alien_rail_sg" => "Alien Rail Shotgun",
        "darkstar_1_nade_c9" => "Grenade Launcher C-00t",
        "darkstar_1_nade_c9b" => "Grenade Launcher C-00t",
        "darkstar_1_rl" => "Eos Rocket Launcher",
        "darkstar_1_bison" => "PHANX-150 Bison",
        "darkstar_1_auto_sg" => "Eos Auto Shotgun",
        "ditzy_focus_beam" => "Reakhohsha Focus Beam",
        "boom5_revolver" => "Revolver MK1",
        "thetoppestkek_scavenger_sg" => "Scavenger Shotgun",
        "lazyrain_acid_gl" => "Alien Acid Grenade Launcher",
        "lazyrain_plasma_smg" => "Alien Plasma Pistol",
        "lazyrain_plasma_smg2" => "Alien Plasma Pistol",
        "roxxar_android_railgun" => "Android Railgun",
        "gun_invisgun" => NO_NAME,
        "gun_sharkgun" => "Shark",
        _ => model,
    }
}
