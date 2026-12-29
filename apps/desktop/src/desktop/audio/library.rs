//! The named sound sources of the game's sound list and the voice lines
//! that its character events play.
use pb2_game::contact::{Sound, VoiceList};
use pb2_game::gravitator_sound::LoopSound;
use pb2_game::vehicle_kinds::VehicleSound;
use std::path::{Path, PathBuf};

/// One voice line and the volume its voice table gives it.
pub(crate) type VoiceLine = (&'static str, f64);

/// The five lists of one character voice.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Voice {
    /// The key of the voice in the original table.
    pub(crate) name: &'static str,
    /// Lines spoken when the character dies.
    pub(crate) death: &'static [VoiceLine],
    /// Lines spoken after an enemy goes down.
    pub(crate) enemy_down: &'static [VoiceLine],
    /// Lines spoken when an enemy is spotted.
    pub(crate) enemy_spotted: &'static [VoiceLine],
    /// Lines spoken when the character is hurt.
    pub(crate) hurt: &'static [VoiceLine],
    /// Lines spoken while the character dies.
    pub(crate) dying: &'static [VoiceLine],
}

impl Voice {
    /// The list an event names.
    #[must_use]
    pub(crate) fn lines(self, list: VoiceList) -> &'static [VoiceLine] {
        match list {
            VoiceList::Hurt => self.hurt,
            VoiceList::EnemySpotted => self.enemy_spotted,
            VoiceList::EnemyDown => self.enemy_down,
            VoiceList::Death => self.death,
            VoiceList::Dying => self.dying,
        }
    }
}

/// The custom volumes assigned by the sound list, in its statement order.
const CUSTOM_VOLUMES: &[(&str, f64)] = &[
    ("shnade_offline", 0.5),
    ("wea_moonhawk_smg2", 1.0),
    ("wea_roxxar_rifle", 4.0),
    ("beam1", 2.0),
    ("beam5", 2.0),
    ("beam1_recharge", 2.0),
    ("beam1_rechargeB", 2.0),
    ("beam5_recharge", 2.0),
    ("beam5_rechargeB", 2.0),
    ("hexagon_welcome1", 4.0),
    ("hexagon_welcome2", 4.0),
    ("hexagon_welcome3", 4.0),
    ("hexagon_death1", 4.0),
    ("hexagon_death2", 4.0),
    ("hexagon_pain1", 4.0),
    ("hexagon_pain2", 4.0),
    ("hexagon_pain3", 4.0),
    ("hexagon_pain4", 4.0),
    ("android_miner_die", 1.0),
    ("android_miner_enemy_down", 1.0),
    ("android_miner_welcome2", 1.0),
    ("android_miner_hurt", 1.0),
    ("reakhohsha_welcome1", 2.0),
    ("reakhohsha_welcome2", 2.0),
    ("reakhohsha_hurt1", 2.0),
    ("reakhohsha_hurt2", 2.0),
    ("reakhohsha_hurt3", 2.0),
    ("reakhohsha_death3", 2.0),
    ("exp_level", 4.0),
    ("exp_tick", 1.0),
    ("exp_event_stop", 4.0),
    ("bounce_bullet", 1.5),
    ("wea_rail_alt2", 4.0),
    ("wea_android_sniper", 2.5),
    ("wea_android_shotgun", 3.0),
    ("wea_crossfire2", 2.0),
    ("wea_incompetence_archetype_27xx_fire", 3.0),
    ("wea_thetoppestkek_shotgun_nxs25", 2.0),
    ("wea_moonhawk_railgun", 8.0),
    ("dart4", 5.0),
    ("wea_glhf", 4.0),
    ("wea_lazyrain_gravy_rl", 8.0),
    ("wea_m202", 2.75),
    ("wea_plasma_shotgun", 3.0),
    ("wea_ph01", 3.0),
    ("wea_rail_toxic2", 1.6),
    ("wea_auto_sg2", 2.0),
    ("wea_darkstar_rl3", 3.0),
    ("wea_alien_rail_sg", 2.0),
    ("wea_bison", 1.8),
    ("wea_phanx", 1.3),
    ("wea_rifle_nade", 3.0),
    ("wea_revolver5", 2.0),
    ("wea_android_railgun", 4.0),
    ("wea_plasma_smg", 1.5),
    ("wea_acid_gl3", 3.5),
    ("grenade_wet", 3.0),
    ("hit_dmg", 3.0),
    ("hit_dmg2", 5.0),
    ("hit_dmg3", 7.0),
    ("hit_frag", 6.0),
    ("wea_lmg", 3.0),
    ("wea_ditzy_energy_rifle", 4.0),
    ("wea_ditzy_cs_ik2", 1.5),
    ("sd_death", 2.0),
    ("sd_hurt1", 2.0),
    ("sd_hurt2", 2.0),
    ("sd_welcome2", 2.0),
    ("android2_die", 2.0),
    ("android2_hurt", 2.0),
    ("android2_welcome2", 4.0),
];

/// The volume a named source made by the sound list gives its plays.
#[must_use]
pub(crate) fn custom_volume(name: &str) -> f64 {
    CUSTOM_VOLUMES
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map_or(1.0, |(_, volume)| *volume)
}

/// The asset name of a sound event.
#[must_use]
pub(crate) fn sound_name(sound: Sound) -> &'static str {
    match sound {
        Sound::BodyFall => "body_fall",
        Sound::Chat => "chat",
        Sound::BadgeEarned => "badge_earned",
        Sound::MissionDone => "mission_done",
        Sound::HintAppear => "hint_appear",
        Sound::HintDisappear => "hint_disappear",
        Sound::HitDamage => "hit_dmg",
        Sound::HitDamage2 => "hit_dmg2",
        Sound::HitDamage3 => "hit_dmg3",
        Sound::HitFrag => "hit_frag",
        Sound::RoboStep1 => "robo_step1",
        Sound::RoboStep2 => "robo_step2",
        Sound::RoboStep3 => "robo_step3",
        Sound::RoboStep4 => "robo_step4",
        Sound::Step1 => "step1",
        Sound::Step2 => "step2",
        Sound::Step3 => "step3",
        Sound::Step4 => "step4",
        Sound::MetalHor => "metal_hor",
        Sound::MetalVer1 => "metal_ver1",
        Sound::MetalVer2 => "metal_ver2",
        Sound::MetalVer3 => "metal_ver3",
        Sound::Body0 => "body0",
        Sound::Body1 => "body1",
        Sound::Body2 => "body2",
        Sound::Body3 => "body3",
        Sound::Wea1 => "wea1",
        Sound::Wea2 => "wea2",
        Sound::SteelHor => "steel_hor",
        Sound::SteelLow => "steel_low",
        Sound::SteelMed => "steel_med",
        Sound::SteelHard => "steel_hard",
        Sound::WalkerStep => "walker_step",
        Sound::CapsuleHit1 => "capsule_hit1",
        Sound::CapsuleHit2 => "capsule_hit2",
        Sound::GrenadeWet => "grenade_wet",
        Sound::Grenade => "grenade",
        Sound::BoxHor => "box_hor",
        Sound::BoxVer1 => "box_ver1",
        Sound::BoxVer2 => "box_ver2",
        Sound::BoxVer3 => "box_ver3",
        Sound::RoboBugHit => "robo_bug_hit",
        Sound::TSwitch2 => "t_switch2",
        Sound::TSwitchDenied => "t_switch_denied",
        Sound::NadeThrow => "nade_throw",
        Sound::TeamSwitch => "team_switch",
        Sound::Psi1 => "sou_blade_swing1",
        Sound::Psi2 => "sou_blade_swing2",
        Sound::Psi3 => "sou_blade_swing3",
        Sound::MetalGib => "metal_gib",
        Sound::BloodLegArm => "blood_leg_arm",
        Sound::BloodBody => "blood_body",
        Sound::BloodBody2 => "blood_body2",
        Sound::BloodHead => "blood_head",
        Sound::BloodHead2 => "blood_head2",
        Sound::FailShot => "fail_shot",
        Sound::WaterSplash1 => "water_splash1",
        Sound::WaterSplash2 => "water_splash2",
        Sound::WaterSplash3 => "water_splash3",
        Sound::TeleportSpawn => "teleport_spawn",
        Sound::WeaPickup => "wea_pickup",
        Sound::Beam1RechargeB => "beam1_rechargeB",
        Sound::Beam5RechargeB => "beam5_rechargeB",
        Sound::RlReload => "rl_reload",
        Sound::Reload => "reload",
        Sound::WeaRealShotgunR => "wea_real_shotgun_r",
        Sound::TestSound => "test_sound",
        Sound::Glass1 => "glass1",
        Sound::Glass2 => "glass2",
        Sound::Barrel => "barrel",
        Sound::Barrel2 => "barrel2",
        Sound::ExplodeUnderwater => "explode_underwater",
        Sound::GrenadeAct => "grenade_act",
        Sound::PortnadeAct2 => "portnade_act2",
        Sound::ShnadeAct => "shnade_act",
        Sound::ShnadeExplode => "shnade_explode",
        Sound::ShnadeHit => "shnade_hit",
        Sound::ShnadeHitLow => "shnade_hit_low",
        Sound::ShnadeOffline => "shnade_offline",
        Sound::MetalHit => "metal_hit",
        Sound::BloodHitSword => "blood_hit_sword",
        Sound::BloodHit => "blood_hit",
        Sound::BounceBullet => "bounce_bullet",
        Sound::ExplodeBfg => "explode_bfg",
        Sound::PlasmaExplosion => "plasma_explosion",
        Sound::RoboBugJump => "robo_bug_jump",
        Sound::PortnadeExplode => "portnade_explode",
    }
}

/// The asset name of a vehicle sound event.
#[must_use]
pub(crate) const fn vehicle_sound_name(sound: VehicleSound) -> &'static str {
    match sound {
        VehicleSound::SteelHard => "steel_hard",
        VehicleSound::WalkerDie => "walker_die",
        VehicleSound::WalkerPhase1 => "walker_phase1",
        VehicleSound::WalkerPhase2 => "walker_phase2",
        VehicleSound::BoxDie => "box_die",
        VehicleSound::DroneDie => "drone_die",
        VehicleSound::CorvettDie => "corvett_die",
        VehicleSound::Explode1 => "explode1",
        VehicleSound::Explode2 => "explode2",
        VehicleSound::ExplodeUnderwater => "explode_underwater",
    }
}

/// The asset name of a looping sound event.
#[must_use]
pub(crate) const fn loop_sound_name(sound: LoopSound) -> &'static str {
    match sound {
        LoopSound::Gravitator => "gravitator2",
        LoopSound::Music => "gameplay_song",
        LoopSound::AmbientWind => "am_wind",
        LoopSound::AmbientBase => "am_base",
        LoopSound::MainSong => "main_song",
    }
}

/// The local file of one named sound.
#[must_use]
pub(crate) fn sound_path(root: &Path, name: &str) -> PathBuf {
    match name {
        "am_base" | "am_wind" | "gravitator2" => {
            root.join("audio_overrides").join(format!("{name}.ogg"))
        }
        _ => root.join("sounds").join(format!("{name}.mp3")),
    }
}

const MUTE: Voice = Voice {
    name: "mute",
    death: &[],
    enemy_down: &[],
    enemy_spotted: &[],
    hurt: &[],
    dying: &[],
};

const MARINE: Voice = Voice {
    name: "marine",
    death: &[("hero_death1", 1.0), ("hero_death2", 1.0)],
    enemy_down: &[],
    enemy_spotted: &[
        ("hero_welcome1", 1.0),
        ("hero_welcome2", 1.0),
        ("hero_welcome3", 1.0),
    ],
    hurt: &[
        ("hero_pain1", 1.0),
        ("hero_pain2", 1.0),
        ("hero_pain3", 1.0),
        ("hero_pain4", 1.0),
    ],
    dying: &[],
};

const CS: Voice = Voice {
    name: "cs",
    death: &[
        ("marine_death1", 1.0),
        ("marine_death2", 1.0),
        ("marine_death3", 1.0),
    ],
    enemy_down: &[],
    enemy_spotted: &[
        ("marine_alert", 1.0),
        ("marine_alert2", 1.0),
        ("marine_alert3", 1.0),
        ("marine_alert4", 1.0),
    ],
    hurt: &[
        ("marine_hurt1", 1.0),
        ("marine_hurt2", 1.0),
        ("marine_hurt3", 1.0),
    ],
    dying: &[("marine_dying", 1.0)],
};

const GHOST: Voice = Voice {
    name: "ghost",
    death: &[("slicer_die", 1.0)],
    enemy_down: &[],
    enemy_spotted: &[("slicer_alert", 1.0)],
    hurt: &[],
    dying: &[],
};

const USURPATION: Voice = Voice {
    name: "usurpation",
    death: &[
        ("enemy_die_4", 1.0),
        ("enemy_die1", 1.0),
        ("enemy_die_1", 1.0),
        ("enemy_die_2", 1.0),
        ("enemy_die_3", 1.0),
    ],
    enemy_down: &[],
    enemy_spotted: &[("enemy_alert", 1.0)],
    hurt: &[
        ("enemy_hurt1", 1.0),
        ("enemy_hurt_1", 1.0),
        ("enemy_hurt_2", 1.0),
        ("enemy_hurt_3", 1.0),
    ],
    dying: &[],
};

const USURPATION_DESTROYER: Voice = Voice {
    name: "usurpation_destroyer",
    death: &[("usurpation_death2", 1.0), ("usurpation_death3", 1.0)],
    enemy_down: &[],
    enemy_spotted: &[("usurpation_alert", 1.0)],
    hurt: &[("usurpation_hurt", 1.0)],
    dying: &[("usurpation_dying", 1.0)],
};

const ANDROID: Voice = Voice {
    name: "android",
    death: &[("android_die_1", 1.0)],
    enemy_down: &[("android_enemy_down1", 0.81)],
    enemy_spotted: &[
        ("android_welcome1", 0.81),
        ("android_welcome2", 0.81),
        ("android_welcome3", 0.81),
    ],
    hurt: &[("android_hurt", 0.81)],
    dying: &[],
};

const HUM_DROID: Voice = Voice {
    name: "hum_droid",
    death: &[("android2_die", 1.0)],
    enemy_down: &[],
    enemy_spotted: &[("android2_welcome2", 1.0)],
    hurt: &[("android2_hurt", 1.0)],
    dying: &[],
};

const PROXY: Voice = Voice {
    name: "proxy",
    death: &[
        ("helm_proxy_death6", 1.0),
        ("helm_proxy_death5", 1.0),
        ("helm_proxy_death4", 1.0),
        ("helm_proxy_death3", 1.0),
    ],
    enemy_down: &[
        ("helm_proxy_enemy_down_niceC", 1.0),
        ("helm_proxy_enemy_down_niceA", 1.0),
        ("helm_proxy_enemy_down_got_oneD", 1.0),
        ("helm_proxy_enemy_down_fantasticA", 1.0),
    ],
    enemy_spotted: &[
        ("helm_proxy_alert_up_thereA", 1.0),
        ("helm_proxy_alert_take_coverB", 1.0),
        ("helm_proxy_alert_over_hereB", 1.0),
    ],
    hurt: &[
        ("helm_proxy_hurt9", 1.0),
        ("helm_proxy_hurt8", 1.0),
        ("helm_proxy_hurt5", 1.0),
        ("helm_proxy_hurt4", 1.0),
        ("helm_proxy_hurt17", 1.0),
        ("helm_proxy_hurt15", 1.0),
        ("helm_proxy_hurt14", 1.0),
        ("helm_proxy_hurt13", 1.0),
        ("helm_proxy_hurt12", 1.0),
        ("helm_proxy_hurt11", 1.0),
    ],
    dying: &[("helm_proxy_dyingF", 1.0), ("helm_proxy_dyingC", 1.0)],
};

const PROXY_HELMETLESS: Voice = Voice {
    name: "proxy_helmetless",
    death: &[
        ("proxy_death6", 0.8),
        ("proxy_death5", 0.8),
        ("proxy_death4", 0.8),
        ("proxy_death3", 0.8),
    ],
    enemy_down: &[
        ("proxy_enemy_down_niceC", 1.0),
        ("proxy_enemy_down_niceA", 1.0),
        ("proxy_enemy_down_got_oneD", 1.0),
        ("proxy_enemy_down_fantasticA", 1.0),
    ],
    enemy_spotted: &[
        ("proxy_alert_up_thereA", 1.0),
        ("proxy_alert_take_coverB", 1.0),
        ("proxy_alert_over_hereB", 1.0),
    ],
    hurt: &[
        ("proxy_hurt9", 0.8),
        ("proxy_hurt8", 0.8),
        ("proxy_hurt5", 0.8),
        ("proxy_hurt4", 0.8),
        ("proxy_hurt17", 0.8),
        ("proxy_hurt15", 0.8),
        ("proxy_hurt14", 0.8),
        ("proxy_hurt13", 0.8),
        ("proxy_hurt12", 0.8),
        ("proxy_hurt11", 0.8),
    ],
    dying: &[("proxy_dyingF", 0.8), ("proxy_dyingC", 0.8)],
};

const SILK: Voice = Voice {
    name: "silk",
    death: &[("silk_death1B", 1.58), ("silk_death2B", 1.58)],
    enemy_down: &[
        ("silk_enemy_down_minus_oneB", 1.58),
        ("silk_enemy_down_brilliantC", 1.58),
        ("silk_enemy_down_eliminatedB", 1.58),
        ("silk_enemy_down_hell_yeahB", 1.58),
        ("silk_enemy_down_ive_got_oneB", 1.58),
        ("silk_enemy_down_no_kicking_for_youB", 1.58),
    ],
    enemy_spotted: &[
        ("silk_alert_contactA", 1.0),
        ("silk_alert_i_see_oneA", 1.0),
        ("silk_alert_there_is_oneA", 1.0),
    ],
    hurt: &[
        ("silk_hurt1B", 1.0),
        ("silk_hurt2B", 1.0),
        ("silk_hurt5", 1.0),
        ("silk_hurt6", 1.0),
    ],
    dying: &[("silk_dyingB", 1.58)],
};

const NOIR_LIME: Voice = Voice {
    name: "noir_lime",
    death: &[("noir_die", 1.0)],
    enemy_down: &[],
    enemy_spotted: &[],
    hurt: &[("noir_hurt1", 1.0), ("noir_hurt2", 1.0)],
    dying: &[],
};

const GRUB: Voice = Voice {
    name: "grub",
    death: &[("g_death1", 0.7), ("g_death2", 0.7), ("g_death3", 0.7)],
    enemy_down: &[],
    enemy_spotted: &[("g_welcome1", 0.7)],
    hurt: &[("g_pain1", 0.7), ("g_pain2", 0.7), ("g_pain3", 0.7)],
    dying: &[],
};

const FALKOK: Voice = Voice {
    name: "falkok",
    death: &[("f_death1", 1.0), ("f_death2", 1.0), ("f_death3", 1.0)],
    enemy_down: &[],
    enemy_spotted: &[("f_welcome1", 1.0)],
    hurt: &[("f_pain2", 1.0), ("f_pain3", 1.0), ("f_pain4", 1.0)],
    dying: &[],
};

const FALKOK_PHOENIX: Voice = Voice {
    name: "falkok_phoenix",
    death: &[("fp_death1", 0.6), ("fp_death2", 0.6), ("fp_death3", 0.6)],
    enemy_down: &[],
    enemy_spotted: &[("fp_welcome1", 0.6)],
    hurt: &[("fp_pain2", 0.6), ("fp_pain3", 0.6), ("fp_pain4", 0.6)],
    dying: &[],
};

const STAR_DEFENDER: Voice = Voice {
    name: "star_defender",
    death: &[("sd_death", 1.0)],
    enemy_down: &[],
    enemy_spotted: &[("sd_welcome2", 1.0)],
    hurt: &[("sd_hurt1", 1.0), ("sd_hurt2", 1.0)],
    dying: &[],
};

const MINE_DROID: Voice = Voice {
    name: "mine_droid",
    death: &[("android_miner_die", 1.0)],
    enemy_down: &[("android_miner_enemy_down", 0.9)],
    enemy_spotted: &[("android_miner_welcome2", 0.9)],
    hurt: &[("android_miner_hurt", 0.8)],
    dying: &[],
};

const REAKHOHSHA: Voice = Voice {
    name: "reakhohsha",
    death: &[("reakhohsha_death3", 1.0)],
    enemy_down: &[],
    enemy_spotted: &[("reakhohsha_welcome1", 1.0), ("reakhohsha_welcome2", 1.0)],
    hurt: &[
        ("reakhohsha_hurt1", 1.0),
        ("reakhohsha_hurt2", 1.0),
        ("reakhohsha_hurt3", 1.0),
    ],
    dying: &[],
};

const HEXAGON: Voice = Voice {
    name: "hexagon",
    death: &[("hexagon_death1", 1.35), ("hexagon_death2", 1.35)],
    enemy_down: &[],
    enemy_spotted: &[
        ("hexagon_welcome1", 1.35),
        ("hexagon_welcome2", 1.35),
        ("hexagon_welcome3", 1.35),
    ],
    hurt: &[
        ("hexagon_pain1", 1.35),
        ("hexagon_pain2", 1.35),
        ("hexagon_pain3", 1.35),
        ("hexagon_pain4", 1.35),
    ],
    dying: &[],
};

const CIVILIAN_MALE: Voice = Voice {
    name: "civilian_male",
    death: &[("civilian_male_death1", 1.3), ("civilian_male_death2", 1.3)],
    enemy_down: &[
        ("civilian_male_celebrate1", 1.2),
        ("civilian_male_celebrate2", 1.2),
    ],
    enemy_spotted: &[
        ("civilian_male_welcome1", 1.2),
        ("civilian_male_welcome2", 1.2),
    ],
    hurt: &[
        ("civilian_male_hurt1", 1.3),
        ("civilian_male_hurt2", 1.3),
        ("civilian_male_hurt3", 1.3),
        ("civilian_male_hurt4", 1.3),
    ],
    dying: &[("civilian_male_dying2", 1.2)],
};

const VULTURE: Voice = Voice {
    name: "vulture",
    death: &[("vulture_death1", 1.1), ("vulture_death2", 1.1)],
    enemy_down: &[
        ("vulture_celebrate1", 1.1),
        ("vulture_celebrate2", 1.1),
        ("vulture_celebrate3", 1.1),
    ],
    enemy_spotted: &[
        ("vulture_welcome1", 0.9),
        ("vulture_welcome2", 0.9),
        ("vulture_welcome3", 0.9),
    ],
    hurt: &[
        ("vulture_hurt1", 1.1),
        ("vulture_hurt2", 1.1),
        ("vulture_hurt3", 1.1),
        ("vulture_hurt4", 1.1),
    ],
    dying: &[("vulture_dying", 1.1)],
};

const CROSSFIRE_SENTINEL: Voice = Voice {
    name: "crossfire_sentinel",
    death: &[
        ("crossfire_sentinel_death1", 0.7),
        ("crossfire_sentinel_death2", 0.7),
        ("crossfire_sentinel_death3", 0.7),
    ],
    enemy_down: &[
        ("crossfire_sentinel_celebrate1", 0.8),
        ("crossfire_sentinel_celebrate2", 0.8),
    ],
    enemy_spotted: &[
        ("crossfire_sentinel_welcome1", 0.8),
        ("crossfire_sentinel_welcome2", 0.8),
        ("crossfire_sentinel_welcome3", 0.8),
    ],
    hurt: &[
        ("crossfire_sentinel_hurt1", 0.8),
        ("crossfire_sentinel_hurt2", 0.8),
        ("crossfire_sentinel_hurt3", 0.8),
    ],
    dying: &[("crossfire_sentinel_dying", 0.8)],
};

/// The voices in the original table's order.
pub(crate) const VOICES: &[Voice] = &[
    MUTE,
    MARINE,
    CS,
    GHOST,
    USURPATION,
    USURPATION_DESTROYER,
    ANDROID,
    HUM_DROID,
    PROXY,
    PROXY_HELMETLESS,
    SILK,
    NOIR_LIME,
    GRUB,
    FALKOK,
    FALKOK_PHOENIX,
    STAR_DEFENDER,
    MINE_DROID,
    REAKHOHSHA,
    HEXAGON,
    CIVILIAN_MALE,
    VULTURE,
    CROSSFIRE_SENTINEL,
];

/// The voice table's entry for `name`.
#[must_use]
pub(crate) fn voice(name: &str) -> Option<Voice> {
    VOICES.iter().find(|voice| voice.name == name).copied()
}
