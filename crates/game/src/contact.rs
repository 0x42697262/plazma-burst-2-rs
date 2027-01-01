//! Player contacts with moving and static world boxes.
use crate::atom::World;
use crate::bone::turn_bone;
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::physics::{math_abs, math_pow2};
use crate::region::UseTarget;
use crate::script_value::ScriptValue;
use crate::spatial::{Door, SpatialIndex};
use alloc::{collections::VecDeque, string::String, vec::Vec};

/// The first of the two reduced game modes of a match.
pub(crate) const FIRST_REDUCED_MODE: f64 = 1.0;
/// The second of the two reduced game modes of a match.
pub(crate) const SECOND_REDUCED_MODE: f64 = 3.0;

/// The `lastshot` property: a string or a number.
///
/// The spawn function sets it to the empty string `""`, and every later
/// write stores a region number (the regions are numbers declared).
#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    /// A string value.
    Name(String),
    /// A number value.
    Number(f64),
}

impl Hit {
    /// `lastshot == number`: a string converts with
    /// [`crate::script_value::string_to_number`] first, so the initial empty
    /// string equals region 0, the head.
    ///
    /// # Quirk
    ///
    /// Flash compared names (`lastshot == "head"`); the HTML5 build
    /// compares numbers, so a character never hit before jolts as if hit
    /// in the head. Pinned by `replay_hurt` and `replay_physics`
    /// (`move-20-lite/pinch`) and by the `empty_string_equals_zero` test.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn loosely_equals_number(&self, number: f64) -> bool {
        match self {
            Self::Number(value) => *value == number,
            Self::Name(name) => crate::script_value::string_to_number(name) == number,
        }
    }
}

impl Default for Hit {
    fn default() -> Self {
        Self::Name(String::new())
    }
}

/// A step of `spawn_player_immediately` that only the display carries out;
/// [`crate::spawn::spawn_player_immediately`] makes the writes the
/// simulation reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpawnStep {
    /// `gotoAndStop(3)` then `gotoAndStop(2)` of the clip of a character
    /// that was not spawned.
    Frames,
    /// The health bar's info text: hidden without `info` or with
    /// `SHOW_EXP_BAR` 1, else `info`'s text at alpha 0.75 for the local
    /// player and 0.5 for others.
    InfoText,
    /// The nick shown in the health bar, after
    /// [`crate::spawn::update_team_color`].
    Nick,
    /// `update_player_color_sp` with this skin: the part clips' filters,
    /// from the hero's colors as they were then.
    Skin(f64, SkinPartColors),
    /// `update_player_color_mp` when the palette is set, and the model
    /// frames of the legs, arms, toe, body and head clips, of the
    /// unbroken ones for the breakable parts, up to the first whose frame
    /// change throws ([`crate::part_clip::show_models`]).
    Models,
}

/// The colors `update_player_color_sp` gives a skin's part clips, each
/// an index of the palette `clrs` (`skin_color_head[i3]`,
/// `skin_color_body[i3]`, `skin_color_arms[i3]`, `skin_color_legs[i3]`
/// when it runs).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkinPartColors {
    /// The head's.
    pub head: ScriptValue,
    /// The body's.
    pub body: ScriptValue,
    /// The arms' parts'.
    pub arms: ScriptValue,
    /// The legs' parts' and the toe's.
    pub legs: ScriptValue,
}

impl SkinPartColors {
    /// The colors `timeline` holds for `skin` now.
    #[must_use]
    pub fn of_skin(timeline: &crate::main_timeline::MainTimeline, skin: f64) -> Self {
        Self {
            head: crate::script_value::read(&timeline.skin_color_head, skin),
            body: crate::script_value::read(&timeline.skin_color_body, skin),
            arms: crate::script_value::read(&timeline.skin_color_arms, skin),
            legs: crate::script_value::read(&timeline.skin_color_legs, skin),
        }
    }
}

/// A list of lines of a character's voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceList {
    /// `hurt`.
    Hurt,
    /// `enemy_spotted`.
    EnemySpotted,
    /// `enemy_down`.
    EnemyDown,
    /// `death`.
    Death,
    /// `dying`.
    Dying,
}

/// A value of the global `LEVEL_END_FORCE`, one of the texts of the
/// original.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LevelEnd {
    /// `""`: the level goes on.
    Continue,
    /// `"exit"`, the declared value.
    #[default]
    Exit,
    /// `"complete"`.
    Complete,
    /// `"failed"`.
    Failed,
    /// `"restart"`.
    Restart,
    /// `"credits"`.
    Credits,
}

/// Sound argument passed to the audio subsystem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sound {
    /// Impact against a wall or floor.
    BodyFall,
    /// Sound class `chat`.
    Chat,
    /// Sound class `badge_earned`.
    BadgeEarned,
    /// Sound class `mission_done`.
    MissionDone,
    /// Sound class `ship_incoming`.
    ShipIncoming,
    /// Sound class `ship_explosion`.
    ShipExplosion,
    /// Sound class `hint_appear`.
    HintAppear,
    /// Sound class `hint_disappear`.
    HintDisappear,
    /// Sound class `hit_dmg`.
    HitDamage,
    /// Sound class `hit_dmg2`.
    HitDamage2,
    /// Sound class `hit_dmg3`.
    HitDamage3,
    /// Sound class `hit_frag`.
    HitFrag,
    /// Sound class `robo_step1`.
    RoboStep1,
    /// Sound class `robo_step2`.
    RoboStep2,
    /// Sound class `robo_step3`.
    RoboStep3,
    /// Sound class `robo_step4`.
    RoboStep4,
    /// Sound class `step1`.
    Step1,
    /// Sound class `step2`.
    Step2,
    /// Sound class `step3`.
    Step3,
    /// Sound class `step4`.
    Step4,
    /// Sound class `metal_hor`.
    MetalHor,
    /// Sound class `metal_ver1`.
    MetalVer1,
    /// Sound class `metal_ver2`.
    MetalVer2,
    /// Sound class `metal_ver3`.
    MetalVer3,
    /// Sound class `body0`.
    Body0,
    /// Sound class `body1`.
    Body1,
    /// Sound class `body2`.
    Body2,
    /// Sound class `body3`.
    Body3,
    /// Sound class `wea1`.
    Wea1,
    /// Sound class `wea2`.
    Wea2,
    /// Sound class `steel_hor`.
    SteelHor,
    /// Sound class `steel_low`.
    SteelLow,
    /// Sound class `steel_med`.
    SteelMed,
    /// Sound class `steel_hard`.
    SteelHard,
    /// Sound class `walker_step`.
    WalkerStep,
    /// Sound class `capsule_hit1`.
    CapsuleHit1,
    /// Sound class `capsule_hit2`.
    CapsuleHit2,
    /// Sound class `grenade_wet`.
    GrenadeWet,
    /// Sound class `grenade`.
    Grenade,
    /// Sound class `box_hor`.
    BoxHor,
    /// Sound class `box_ver1`.
    BoxVer1,
    /// Sound class `box_ver2`.
    BoxVer2,
    /// Sound class `box_ver3`.
    BoxVer3,
    /// Sound class `robo_bug_hit`.
    RoboBugHit,
    /// Sound class `t_switch2`.
    TSwitch2,
    /// Sound class `t_switch_denied`.
    TSwitchDenied,
    /// Sound class `nade_throw`.
    NadeThrow,
    /// The team switch sound `s_team_switch`.
    TeamSwitch,
    /// The first psi blade swing `s_psi1`, Flash
    /// `sou_blade_swing1`.
    Psi1,
    /// The second psi blade swing `s_psi2`, Flash
    /// `sou_blade_swing2`.
    Psi2,
    /// The third psi blade swing `s_psi3`, Flash
    /// `sou_blade_swing3`.
    Psi3,
    /// Sound class `metal_gib`.
    MetalGib,
    /// Sound class `blood_leg_arm`.
    BloodLegArm,
    /// Sound class `blood_body`.
    BloodBody,
    /// Sound class `blood_body2`.
    BloodBody2,
    /// Sound class `blood_head`.
    BloodHead,
    /// Sound class `blood_head2`.
    BloodHead2,
    /// Sound class `fail_shot`.
    FailShot,
    /// Sound class `water_splash1`.
    WaterSplash1,
    /// Sound class `water_splash2`.
    WaterSplash2,
    /// Sound class `water_splash3`.
    WaterSplash3,
    /// Sound class `teleport_spawn`.
    TeleportSpawn,
    /// Sound class `wea_pickup`.
    WeaPickup,
    /// Sound class `beam1_rechargeB`.
    Beam1RechargeB,
    /// Sound class `beam5_rechargeB`.
    Beam5RechargeB,
    /// Sound class `rl_reload`.
    RlReload,
    /// Sound class `reload`.
    Reload,
    /// Sound class `wea_real_shotgun_r`.
    WeaRealShotgunR,
    /// Sound class `test_sound`.
    TestSound,
    /// Sound class `glass1`.
    Glass1,
    /// Sound class `glass2`.
    Glass2,
    /// Sound class `barrel`.
    Barrel,
    /// Sound class `barrel2`.
    Barrel2,
    /// Sound class `explode_underwater`.
    ExplodeUnderwater,
    /// Sound class `grenade_act`.
    GrenadeAct,
    /// Sound class `portnade_act2`.
    PortnadeAct2,
    /// Sound class `shnade_act`.
    ShnadeAct,
    /// Sound class `shnade_explode`.
    ShnadeExplode,
    /// Sound class `shnade_hit`.
    ShnadeHit,
    /// Sound class `shnade_hit_low`.
    ShnadeHitLow,
    /// Sound class `shnade_offline`, at half volume (116).
    ShnadeOffline,
    /// Sound class `metal_hit`.
    MetalHit,
    /// Sound class `blood_hit_sword`.
    BloodHitSword,
    /// Sound class `blood_hit`.
    BloodHit,
    /// Sound class `bounce_bullet`.
    BounceBullet,
    /// Sound class `explode_bfg`.
    ExplodeBfg,
    /// Sound class `plasma_explosion`.
    PlasmaExplosion,
    /// Sound class `robo_bug_jump`.
    RoboBugJump,
    /// Sound class `portnade_explode`.
    PortnadeExplode,
}

impl Sound {
    /// The id of the sound in the library `library_sounds`: the class of
    /// the sound source the original plays.
    #[must_use]
    pub const fn library_name(self) -> &'static str {
        match self {
            Self::BodyFall => "body_fall",
            Self::Chat => "chat",
            Self::BadgeEarned => "badge_earned",
            Self::MissionDone => "mission_done",
            Self::ShipIncoming => "ship_incoming",
            Self::ShipExplosion => "ship_explosion",
            Self::HintAppear => "hint_appear",
            Self::HintDisappear => "hint_disappear",
            Self::HitDamage => "hit_dmg",
            Self::HitDamage2 => "hit_dmg2",
            Self::HitDamage3 => "hit_dmg3",
            Self::HitFrag => "hit_frag",
            Self::RoboStep1 => "robo_step1",
            Self::RoboStep2 => "robo_step2",
            Self::RoboStep3 => "robo_step3",
            Self::RoboStep4 => "robo_step4",
            Self::Step1 => "step1",
            Self::Step2 => "step2",
            Self::Step3 => "step3",
            Self::Step4 => "step4",
            Self::MetalHor => "metal_hor",
            Self::MetalVer1 => "metal_ver1",
            Self::MetalVer2 => "metal_ver2",
            Self::MetalVer3 => "metal_ver3",
            Self::Body0 => "body0",
            Self::Body1 => "body1",
            Self::Body2 => "body2",
            Self::Body3 => "body3",
            Self::Wea1 => "wea1",
            Self::Wea2 => "wea2",
            Self::SteelHor => "steel_hor",
            Self::SteelLow => "steel_low",
            Self::SteelMed => "steel_med",
            Self::SteelHard => "steel_hard",
            Self::WalkerStep => "walker_step",
            Self::CapsuleHit1 => "capsule_hit1",
            Self::CapsuleHit2 => "capsule_hit2",
            Self::GrenadeWet => "grenade_wet",
            Self::Grenade => "grenade",
            Self::BoxHor => "box_hor",
            Self::BoxVer1 => "box_ver1",
            Self::BoxVer2 => "box_ver2",
            Self::BoxVer3 => "box_ver3",
            Self::RoboBugHit => "robo_bug_hit",
            Self::TSwitch2 => "t_switch2",
            Self::TSwitchDenied => "t_switch_denied",
            Self::NadeThrow => "nade_throw",
            Self::TeamSwitch => "team_switch",
            Self::Psi1 => "sou_blade_swing1",
            Self::Psi2 => "sou_blade_swing2",
            Self::Psi3 => "sou_blade_swing3",
            Self::MetalGib => "metal_gib",
            Self::BloodLegArm => "blood_leg_arm",
            Self::BloodBody => "blood_body",
            Self::BloodBody2 => "blood_body2",
            Self::BloodHead => "blood_head",
            Self::BloodHead2 => "blood_head2",
            Self::FailShot => "fail_shot",
            Self::WaterSplash1 => "water_splash1",
            Self::WaterSplash2 => "water_splash2",
            Self::WaterSplash3 => "water_splash3",
            Self::TeleportSpawn => "teleport_spawn",
            Self::WeaPickup => "wea_pickup",
            Self::Beam1RechargeB => "beam1_rechargeB",
            Self::Beam5RechargeB => "beam5_rechargeB",
            Self::RlReload => "rl_reload",
            Self::Reload => "reload",
            Self::WeaRealShotgunR => "wea_real_shotgun_r",
            Self::TestSound => "test_sound",
            Self::Glass1 => "glass1",
            Self::Glass2 => "glass2",
            Self::Barrel => "barrel",
            Self::Barrel2 => "barrel2",
            Self::ExplodeUnderwater => "explode_underwater",
            Self::GrenadeAct => "grenade_act",
            Self::PortnadeAct2 => "portnade_act2",
            Self::ShnadeAct => "shnade_act",
            Self::ShnadeExplode => "shnade_explode",
            Self::ShnadeHit => "shnade_hit",
            Self::ShnadeHitLow => "shnade_hit_low",
            Self::ShnadeOffline => "shnade_offline",
            Self::MetalHit => "metal_hit",
            Self::BloodHitSword => "blood_hit_sword",
            Self::BloodHit => "blood_hit",
            Self::BounceBullet => "bounce_bullet",
            Self::ExplodeBfg => "explode_bfg",
            Self::PlasmaExplosion => "plasma_explosion",
            Self::RoboBugJump => "robo_bug_jump",
            Self::PortnadeExplode => "portnade_explode",
        }
    }

    /// The declared `custom_volume` of this sound source.
    #[must_use]
    pub fn custom_volume(self) -> f64 {
        crate::sound_library::library_custom_volume(self.library_name())
    }
}

/// A display change of `hurt_nopain` to the part clips of a broken or
/// mended limb: filters (`restore_limb_color`, `restore_limb_color`),
/// frames, visibility and blood color transforms. Only the display reads
/// them; [`crate::limb_break::hurt_nopain`] makes the writes the
/// simulation reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LimbChange {
    /// Broken legs: the middle parts' filters restored, the lower parts
    /// hidden, the middle parts at frame 30 in the blood color, the
    /// character's at that moment.
    LegsBroken(BloodColor),
    /// Mended legs: the lower parts shown, the middle parts' color
    /// reset.
    LegsMended,
    /// Broken arms: the lower parts' filters restored and at frame
    /// 20.
    ArmsBroken,
    /// The broken arms' lower parts in the blood color, the character's
    /// at that moment.
    ArmsBlood(BloodColor),
    /// Mended arms: the lower parts' color reset.
    ArmsMended,
    /// Broken body: the body's filters restored, the toe's blood shown,
    /// the body at frame 5.
    BodyBroken,
    /// The broken body and the toe's blood in the blood color, the
    /// character's at that moment.
    BodyBlood(BloodColor),
    /// Mended body: the toe's blood hidden, the body's color reset.
    BodyMended,
    /// Broken head: its filters restored, frame 10 in the blood
    /// color, the character's at that moment.
    HeadBroken(BloodColor),
    /// Mended head: its color reset.
    HeadMended,
}

/// A character's blood color as a limb's display change takes it, the
/// color transform's red, green and blue multipliers (`blood_red`,
/// `blood_green`, `blood_blue` when the change is made).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BloodColor {
    /// `blood_red`.
    pub red: f64,
    /// `blood_green`.
    pub green: f64,
    /// `blood_blue`.
    pub blue: f64,
}

impl BloodColor {
    /// The blood color `character` holds now.
    #[must_use]
    pub fn of(character: &Player) -> Self {
        Self {
            red: character.blood_red,
            green: character.blood_green,
            blue: character.blood_blue,
        }
    }
}

/// Calls crossing the simulation boundary, in source order.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// Sound, horizontal position and vertical position.
    PlaySound(Sound, f64, f64),
    /// A sound at this position whose ear volumes `play_sound` set and
    /// then threw on, as they are not finite or the library has no such
    /// sound ([`crate::positioned_sound::place_sound`]): the channel does
    /// not move on.
    SoundThrew(f64, f64, crate::positioned_sound::SoundThrow),
    /// A `play_sound` at this position on the slot a sound's throw left
    /// its update callback in: it stopped the slot's channel, set `smod`
    /// and `smod2` and threw when it wrote the master volume
    /// ([`crate::positioned_sound::place_sound`]); the channel does not
    /// move on.
    SoundOnStrandedChannel(f64, f64),
    /// A `play_sound_full` on that slot: it stopped the slot's channel and
    /// threw when it wrote the master volume.
    FullSoundOnStrandedChannel,
    /// A `play_sound_full` that wrote the slot's transform and then threw
    /// in the play (an unlisted sound or a volume that is not a finite
    /// single-precision float): the channel does not move on.
    FullSoundThrew(crate::positioned_sound::SoundThrow),
    /// A call of the trigger runner.
    Trigger(crate::trigger::events::TriggerEvent),
    /// A hit of `hurt_my_player`: horizontal and vertical direction and
    /// damage, for the display; the edges it fades in are
    /// [`State::screen_edges`].
    HurtMyPlayer(f64, f64, f64),
    /// A beep of the low health warning.
    HpBeep(crate::hurt_feedback::HpBeep),
    /// Slot index and class of a new clip of [`crate::effect::effect`]:
    /// `ef[nextef]` added to `game` or `graphics_3d_front` by its
    /// class.
    EffectPlaced(f64, crate::effect::EffectClass),
    /// Slot index and new clip of [`crate::effect::effect`] once `effect`
    /// has set it up; a clip whose setup threw has only its
    /// [`Event::EffectPlaced`].
    Effect(f64, alloc::boxed::Box<crate::effect::EffectClip>),
    /// `release_effect(i)`: the clip of this effect slot is hidden and
    /// leaves the display list; [`crate::effect::effect`] empties the slot.
    RemoveEffect(f64),
    /// Network message `RELIABLE_BARREL` of
    /// [`crate::barrel::hurt_barrel`]: barrel index, its health rounded up
    /// and at least 0, whether an explosion hurt it, and its position.
    SendBarrel(f64, f64, bool, f64, f64),
    /// The clip of this barrel index plays from this frame
    /// (`gotoAndPlay`) or stops at it (`gotoAndStop`, 17675); display
    /// only.
    BarrelFrame(f64, f64, bool),
    /// Network message of `flow_at`: origin, kind, speed and drop count.
    SendFlow(f64, f64, f64, f64, f64, f64),
    /// `throwOnce` of an explosion's atom without a character: the atom
    /// and its owner; only the error report reads it.
    ExplosionWithoutCharacter(f64, f64),
    /// `trace` of a wave on a character's atom number that names no
    /// atom; debug output only.
    WaveWithoutAtom(f64),
    /// `MP_custom_events` of a bleeding hit on the local player: its
    /// index, the atom's position, the flow's speed, the author and
    /// the damage.
    SendHurtFlow(f64, f64, f64, f64, f64, f64, f64),
    /// `damage_report`: damage for the hit sound's accumulator, which only
    /// the sound reads.
    DamageReport(f64),
    /// `MP_custom_events+=` the hit list of an explosion of the local
    /// player before netcode 3: the global's setter warns and keeps its
    /// value (debug output only).
    ExplosionHitList(alloc::string::String),
    /// `update_player_color_mp` of this character: its part clips take
    /// the filters of its palette's colors; display only.
    UpdatePlayerColorMp(f64),
    /// `frag_report`: whether the victim was of the local player's team,
    /// and its index; display and sound only.
    FragReport(bool, f64),
    /// The clips of this barrel index take an interpolation sample at
    /// this time (`SetMCInterpolationDataRecursively`); display only.
    SampleBarrelClips(f64, f64),
    /// Atom index and missing projectile owner from the reported message.
    ThrowOnce(f64, f64),
    /// Character index and a display step of
    /// [`crate::spawn::spawn_player_immediately`].
    SpawnDisplay(f64, SpawnStep),
    /// Character index and a display change of
    /// [`crate::limb_break::hurt_nopain`].
    LimbDisplay(f64, LimbChange),
    /// `gui.visible` of this character index; display only.
    GuiVisible(f64, bool),
    /// What `upload_screenshot` hands to the display and the network.
    Screenshot(crate::screenshot::ScreenshotEvent),
    /// Player index and health added by regeneration, for
    /// `include_regen_in_hp_limit`.
    IncludeRegenInHpLimit(f64, f64),
    /// Character index, the voice list, the index into it and the
    /// character's `x` and `y` when it speaks, for `say`, which plays the
    /// line unless the character spoke in the last 500 ms; it writes its
    /// own time stamp `last_say_sound`, which nothing else reads, and the
    /// volumes `smod` and `smod2` from that place, which only sound code
    /// reads. The last value is the `getTimer()` `say` reads first, read
    /// here in call order.
    Say(f64, VoiceList, f64, (f64, f64), f64),
    /// Debug output `trace("mp_x, mp_y glitch:", u, v, "[" + i + "]")`:
    /// both corrections and the player index.
    NetworkPositionGlitch(f64, f64, f64),
    /// `spawn_level_logic_error_if_needed` with the message "Region
    /// <uid> starts non-existing timer" for this region index, which
    /// only logs and shows the text.
    RegionTimerMissing(f64),
    /// `MP_custom_events+=";ss|"+mp_myid+"#"+tarx+"#"+tary`: the local
    /// player started to fire at this point.
    AnnounceShot(f64, f64, f64),
    /// Debug output
    /// `trace(hunt+" is hunting target of player is out of player ids limit")`.
    HuntOutOfRange(f64),
    /// `restart_button(region, frame)`: the button clip of this region index
    /// shows frame 2 (usable) or 3 (denied); display only.
    RegionButton(f64, f64),
    /// Debug output `trace(text)` with one of the bot logic's fixed
    /// texts.
    DebugTrace(&'static str),
    /// The display part of `update_weps`: redraw the weapon bar of the
    /// local player, its slot and grenade clips and its height.
    /// [`crate::weapon_bar::update_weps`] makes the writes the simulation
    /// reads.
    UpdateWeps,
    /// The clip scales `redraw_psi` sets for this player index: each
    /// part's `scaleX` (`side*scale` at that moment) and its `scaleY`
    /// (`scale`); display only.
    RedrawClipScales(f64, f64, f64),
    /// `say` with its third argument `true`: the line plays even if
    /// the character spoke in the last 500 ms. Character index, voice
    /// list, line, the character's `x` and `y`, and the `getTimer()`
    /// `say` reads first.
    SayAlways(f64, VoiceList, f64, (f64, f64), f64),
    /// `play_sound_full`: a sound heard everywhere.
    PlaySoundFull(Sound),
    /// `play_sound_full` of the sound source the library names (`None`
    /// for no name), at its `custom_volume`.
    PlaySoundSourceFull(Option<alloc::string::String>, f64),
    /// Network message `RELIABLE_PROJECTILE_CREATE` from
    /// `sync_projectile_create`: the projectile's network kind, its
    /// network id, the position and the angle times 1000.
    SendProjectileCreate(f64, f64, f64, f64, f64),
    /// Network message `RELIABLE_PROJECTILE_REMOVE` from
    /// `send_projectile_remove`: the network id and the rounded
    /// position.
    SendProjectileRemove(f64, f64, f64),
    /// `puls[i]=layer.addChildAt(new lazer, place)`: a new clip for this
    /// projectile slot in this layer; display only.
    AddProjectileClip(
        f64,
        crate::projectile::ClipLayer,
        crate::projectile::ChildPlace,
    ),
    /// `puls[i].alpha=0`: a shot's new projectile clip starts hidden
    /// until its first step shows it
    /// ([`crate::bullet_logic::events::BulletEvent::ShowClip`]); display
    /// only.
    HideProjectileClip(f64),
    /// `puls[i].parent.removeChild(puls[i])`: the clip of this projectile
    /// slot leaves its layer; display only.
    RemoveProjectileClip(f64),
    /// `gotoAndStop` of this projectile slot's clip: its frame handler
    /// runs at the frame it now shows, which draws the frame and runs
    /// the frame's script; display only.
    ProjectileFrameChanged(f64, f64),
    /// `rot_glow.runOwnEvents(ENTER_FRAME)` of this projectile slot's
    /// clip: its glow takes the clip's `x` and `y` and its `scaleX` and
    /// `scaleY`, as they are now; display only.
    PlaceProjectileGlow(f64, (f64, f64), (f64, f64)),
    /// `new_active.visible=true; new_active.gotoAndPlay(1)`: the team
    /// switch banner; display only.
    ShowNewActive,
    /// `clearMCInterpolationData` of `game`, `graphics_3d` and
    /// `graphics_3d_front`; display only.
    ClearViewInterpolation,
    /// `game.x` and `game.y` after the death shake moved them: the view
    /// moves there, and a sound placed after it in the frame reads this
    /// position.
    ShakeView(f64, f64),
    /// `game.x` and `game.y` after a teleport moved the local player's
    /// view by `u` and `v`, or a respawn put it on the player: the view
    /// moves there, and a sound placed after it in the frame reads this
    /// position; display only.
    MoveView(f64, f64),
    /// `LAST_ERROR` set to this text; read only by the alert screen and
    /// error reports.
    LastError(&'static str),
    /// `MP_custom_events+=";dd|"+i+...`: the player index and position and
    /// speed of each of its ten atoms, which the message formats with
    /// `r2`.
    AnnounceDeathPose(f64, Vec<f64>),
    /// `GCTime`: asks the runtime to collect garbage.
    GcTime,
    /// Network message `RELIABLE_THROW_GUN`: the gun's `idd`, then
    /// position and speed times 5 of its two atoms.
    SendThrowGun(f64, [f64; 8]),
    /// `mc.report_health()`: a timer that sends this bot's health to the
    /// server 200 ms later; it writes only its own handle.
    ReportBotHealth(f64),
    /// `play_sound(mc2.sou, mc2.x, mc2.y)`: the firing sound of this gun
    /// index at the gun's position.
    PlayGunSound(f64, f64, f64),
    /// Network message `RELIABLE_PROJECTILE_CREATE` sent once for all the
    /// bullets of a shot: the values after the message name, the gun slot
    /// and then four per numbered bullet.
    SendProjectileBatch(Vec<f64>),
    /// `MP_custom_events+=";acs|"+[mp_myid,x,y,angle].join("#")`: the
    /// shooter's first bullet position and angle.
    AnnounceClearShot(f64, f64, f64, f64),
    /// `MP_custom_events+=";heal|"+[mp_myid,target,power,0,model]`: the
    /// target index and the power of a gun index.
    AnnounceHeal(f64, f64, f64),
    /// Network message `RELIABLE_HEAL_PLAYER`: power times
    /// `multiplayer.network_power_scale`, the gun's `idd`, the target index
    /// and its `respawns`.
    SendHealPlayer(f64, f64, f64, f64),
    /// Network message `RELIABLE_SWORD_ATTACK`.
    SendSwordAttack,
    /// `draw_debug_line`: a debug line from the first point to the
    /// second shown for the given milliseconds while debug drawing is
    /// on; display only.
    DebugLine(f64, f64, f64, f64, f64),
    /// `exp_track_my_healing` of this character index: once per
    /// character, a timer that tells the server 7 s later that it was
    /// healed, if it is alive; it writes only its own list
    /// `exp_heal_tracked_players`.
    ExpTrackMyHealing(f64),
    /// `gui.alpha=1; gui.visible=true` of this character index;
    /// display only.
    ShowGui(f64),
    /// `gotoAndStop(frame)` of a part clip of this character index, the
    /// frame held between 1 and the part's frame count: its frame logic
    /// clears the clip's graphics and draws that frame of its sprite sheet
    /// part, or throws where the frame is not a whole number; then the
    /// lower arm's glow `psi` goes to the same frame. Display only.
    PartFrame(f64, crate::part_clip::PartSlot, f64),
    /// `redraw_character` of this character index at this time: its gui,
    /// leg, toe, body, arm and head clips go to these places, from the
    /// interpolated positions of its atoms. Display only:
    /// [`crate::character_redraw::redraw_character`] makes the writes the
    /// simulation reads (the samples' times and `xx`) before it sends this.
    RedrawCharacter(f64, f64, crate::character_redraw::RedrawnParts),
    /// The leg and arm bones the redraw of this character index bent:
    /// the clips they place. Display only; [`crate::limb_bone`] writes
    /// the globals.
    LimbBones(f64, crate::limb_bone::LimbBones),
    /// `if(mc.gui.currentFrame!==frame) mc.gui.gotoAndStop(frame)`:
    /// the health bar of this character index shows frame 1, or 2
    /// while a damage over time effect runs. Only these lines read or
    /// write the bar's frame; display only.
    GuiFrame(f64, f64),
    /// The health bar of this character index with its `real_hea`, `hea`
    /// and `hmax` and the tick speed `gspeed`: while the bar is visible,
    /// its fill `gui.h.scaleX` is 1.1 above full health or the share of
    /// health while `real_hea` is above 0, else the fill is 0 and the bar
    /// fades by 0.1 times `gspeed` until it is hidden. Only the display
    /// reads the bar's `visible`, `alpha` and fill.
    UpdateHealthBar(f64, f64, f64, f64, f64),
    /// The skin animation of this character index advanced by these
    /// milliseconds (`thispulspeed*33.3333333`): while its flag
    /// `skin_animating` holds, each animated part of `animated_parts` is
    /// redrawn at the frame of the time `skin_animation_time`, which grows
    /// by the milliseconds while a part has more than one frame, else the
    /// flag clears. Only the display and the sprite sheets read the flag,
    /// the parts and the time.
    AnimateSkin(f64, f64),
    /// `game.removeChild(mc)`: the clip of this character index leaves
    /// the display list after its corpse faded.
    RemoveCharacterClip(f64),
    /// `ReportCaughtError(e)` and
    /// `spawn_level_logic_error_if_needed(e, "Some level objects or logic have caused error within game loop")`:
    /// the error is logged and shown; they write only the error list
    /// `error_log` the error screen reads.
    FrameError,
    /// `ReportCaughtError(e)` and
    /// `spawn_level_logic_error_if_needed(e, "In-game Timeout callback error: "+e)`:
    /// a call of the timer lists threw
    /// ([`crate::timeouts::run_timeouts`]); they write only the error
    /// list `error_log` the error screen reads.
    TimeoutError,
    /// `spawn_level_logic_error_if_needed(new Error("Song file size is 0
    /// bytes, …"), "Song")` with level logic errors off: a song played by
    /// a trigger has a sound of size 0 ([`crate::custom_song::fade_tick`]);
    /// it writes only the error list `error_log` the error screen reads.
    SongSizeZero,
    /// `loader.load(request)` of `goto_map`: the page asks the server for
    /// the map of this name (`rq=cmap`, with the saved login); its answer
    /// is a task of the page.
    MapRequest(String),
    /// `talkerch.stop()`: the talker's sound channel stops; only sound
    /// code reads it.
    StopTalker,
    /// `ExternalInterface.call(text)`: a call to the page; nothing in
    /// the game reads its result.
    CallPage(&'static str),
    /// `chat.item<line>.txt.htmlText=text`: display only.
    ChatLineText(f64, alloc::string::String),
    /// The box on the stage that `ChatNewMsg` shows without the chat
    /// clip: its number, its text, and the time in milliseconds after
    /// which the host calls [`crate::chat_message::remove_chat_box`].
    ChatBox(f64, alloc::string::String, f64),
    /// `trace(text)`: debug output.
    Trace(alloc::string::String),
    /// `save_game()`: every saved setting is written to the browser's
    /// storage. It writes no global the simulation reads unless the
    /// storage fails, where it sets `last_error` and shows a screen.
    SaveGame,
    /// `interpolate_trigger_clips(mens[i])` of this character index: a
    /// copy of its clip stays behind and fades; display only.
    CopyCharacterClip(f64),
    /// The blood overlays `pb0` to `pb4` are set to the blood mode's
    /// frame and hidden; display only.
    BloodOverlaysReset,
    /// Network message `RELIABLE_RESPAWN`: the respawn point and the
    /// local player's health.
    SendRespawn(f64, f64, f64),
    /// `mp_get()`: ask the server for its state.
    MpGet,
    /// `setTimeout` of `play_sound_full`: the sound plays after this many
    /// milliseconds.
    PlaySoundFullLater(Sound, f64),
    /// `play_sound` of a vehicle's sound at this point; sound only.
    PlayVehicleSound(crate::vehicle_kinds::VehicleSound, f64, f64),
    /// `gotoAndStop(frame)` of the clip of this vehicle index;
    /// [`crate::atom::Vehicle::current_frame`] keeps the frame the simulation reads,
    /// the shown frame is display only.
    VehicleFrame(f64, f64),
    /// `rotation` of the clip of this vehicle index; display only.
    VehicleRotation(f64, f64),
    /// `carbody.scaleY` of this vehicle index; display only.
    VehicleBodyScale(f64, f64),
    /// `carbody.rotation` of this vehicle index in degrees; display
    /// only.
    VehicleBodyTurn(f64, f64),
    /// `carbody.y` of this vehicle index; display only.
    VehicleBodyLift(f64, f64),
    /// The wheel clips `w1` and `w2` of this car index: position and
    /// rotation of each; display only.
    PlaceCarWheels(f64, [f64; 6]),
    /// The leg clips `leg1` and `leg2` of this walker index placed at (0,
    /// 0) and the `scaleX` of `leg1`, `leg2`, `leg1b` and `leg2b` set to
    /// its side as it dies; display only.
    WalkerLegsSide(f64, f64),
    /// The leg and foot clips of this walker index; display only.
    PlaceWalkerLegs(f64, crate::vehicle_kinds::walker::WalkerLegs),
    /// The cap clips `cap_b`, `cap_t`, `cap_l` and `cap_r` of this
    /// capsule index: position and rotation of each; display only.
    PlaceCapsuleCaps(f64, [[f64; 3]; 4]),
    /// The segment clip `"ch"+n` of this rope index: segment number,
    /// then its position, rotation and `scaleY`; display only.
    PlaceRopeSegment(f64, f64, [f64; 4]),
    /// `gui.txt1.textColor` of this vehicle index; display only.
    VehicleNameColor(f64, crate::vehicle_kinds::NameColor),
    /// `vehhp.visible`, the HUD's vehicle health bar; display only.
    VehicleHealthShown(bool),
    /// `lag_panel.val.text`, the lag panel's line; display only.
    LagPanelText(alloc::string::String),
    /// `RELIABLE_ENTER_RESPAWN_QUEUE` sent with a reply id: the server is
    /// asked for a place in its respawn queue; the answer's handler
    /// compares this count of maps loaded with the page's.
    EnterRespawnQueue(f64),
    /// A looping sound's channel of `update_gravitator_vol` stops,
    /// plays or takes a mix.
    LoopSound(
        crate::gravitator_sound::LoopSound,
        crate::gravitator_sound::LoopSoundAction,
    ),
    /// The debug screen `debug_screen` takes the position of
    /// `game`; display only.
    PlaceDebugScreen(f64, f64),
    /// The team buttons of a multiplayer HUD show or hide; display
    /// only.
    ShowTeamButtons(bool),
    /// `_onEndReached()` of the clip in this effect slot: `visible` hides
    /// it and takes it off its parent; display only.
    EffectEndReached(f64),
    /// `gotoAndStop(frame)` of the clip in this effect slot; the clip's
    /// `current_frame` is state, the shown frame display only.
    EffectFrame(f64, f64),
    /// The child `expl` of the clip in this effect slot steps this many
    /// frames, at most to its last; display only.
    AdvanceEffectExpl(f64, f64),
    /// `SetMCInterpolationData(time)` of the clip in this effect
    /// slot: slot, time; display only.
    InterpolateEffect(f64, f64),
    /// `play_sound(t_door1_stop, x, y, door)` for this door index at this
    /// point: the sound stops the door's last one and becomes its
    /// channel; sound only.
    DoorStopSound(f64, f64, f64),
    /// `timeshiftch=s_slow_up.play(0,0,vol)`: the time shift's end
    /// sound; only sound code reads the channel.
    TimeshiftEnd,
    /// `animate_region_buttons` for this region index with this
    /// `gspeed`: the region's button clip counts its animation timer and
    /// steps its frame; only display code reads the clip.
    AnimateRegionButton(f64, f64),
    /// `close_protected_arrays()`: the integrity check refreshes its
    /// copies of the protected arrays; it writes only its own flag and
    /// map, which only the integrity checks read.
    TamperSnapshot,
    /// `gui.txt1.textColor=nick_color` of this player index, at the end
    /// of [`crate::spawn::update_team_color`], with the color it sets;
    /// display only.
    UpdateTeamColor(f64, crate::spawn::NameColor),
    /// `myCursor` placed at this stage position; display only.
    PlaceCursor(f64, f64),
    /// `new_active` placed at this stage position while it is
    /// shown; display only.
    PlaceNewActive(f64, f64),
    /// The heal hint `heal_hint` shown at this stage position;
    /// display only.
    ShowHealHint(f64, f64),
    /// The heal hint `heal_hint` hidden; display only.
    HideHealHint,
    /// `graphics_3d` and `graphics_3d_front` scaled to this zoom;
    /// display only.
    ScaleLayers(f64),
    /// Each interpolated clip forgets its samples; display only.
    ClearInterpolatedClips,
    /// `graphics_3d` and `graphics_3d_front` placed at `game`'s position
    /// and the three take an interpolation sample at this time; display
    /// only.
    PlaceLayers(f64, f64, f64),
    /// `SetMCInterpolationData(time)` of the five ghosts of this flare
    /// index; display only.
    FlareInterpolation(f64, f64),
    /// `SetMCInterpolationData(time)` of each clip a trigger asked to
    /// interpolate, then the set emptied; display only.
    InterpolateTriggerClips(f64),
    /// The samples `SetMCInterpolationData(time)` takes of the
    /// decorations a trigger asked to interpolate, while the refresh rate
    /// is unlimited: each one's index, `x`, `y` and `rotation` as a number;
    /// display only.
    DecorInterpolation(f64, alloc::vec::Vec<(f64, (f64, f64), f64)>),
    /// `HUD.make_coop_timer` empties the HUD's button layer; display
    /// only.
    TeamButtonsCleared,
    /// `HUD.make_coop_timer` made the co-op timer's clip; display only.
    CoopTimerMade,
    /// `HUD.make_coop_timer` made the team button at this place of
    /// [`crate::frame_close::FrameClose::team_buttons`], with its listeners;
    /// display only.
    TeamButtonMade(usize),
    /// The co-op timer of a multiplayer HUD takes its place beside the
    /// quality button or the team buttons; display only.
    PlaceCoopTimer,
    /// `game.removeChild(barrels[index])` at a new round of a match: the
    /// barrel's clip and its parts leave the display; display only.
    RemoveBarrelClip(f64),
    /// `fade_clip_copies(gspeed)`: the clip copies fade and are removed at
    /// no opacity; display only.
    FadeClipCopies(f64),
    /// Surface link `surf_lnk[i]` placed at its door's position and
    /// sampled at this time: index, position, time; display only.
    PlaceSurfaceLink(f64, f64, f64, f64),
    /// The health bar of this vehicle index with its `hea`, `hmax` and the
    /// tick speed `gspeed`: while the bar is shown it sits 150 units above
    /// the vehicle and its fill is the share of health, else it fades by
    /// 0.1 times `gspeed` until hidden. Only the display reads the bar.
    UpdateVehicleHealthBar(f64, f64, f64, f64),
    /// The clips of this vehicle index take an interpolation sample at
    /// this time; display only.
    SampleVehicleClips(f64, f64),
    /// `vehicles[i].visible` set to this value when it differs; only the
    /// display and the tooltip read it.
    VehicleVisible(f64, bool),
    /// The clips `gui`, `body`, `head`, `toe`, `arm1`, `arm2`, `leg1` and
    /// `leg2` of this character index moved by this offset as it climbs a
    /// ledge; display only.
    ShiftCharacterClips(f64, f64, f64),
    /// The weapon slot icon `gi<wep>` of the HUD goes to this
    /// frame; display only.
    WeaponSlotFrame(f64, f64),
    /// The `riflestatus` lamp of this gun index goes to this frame;
    /// display only.
    RifleStatusFrame(f64, f64),
    /// `trace("timer", i, enabledd, maxcalls, ticknew, ddelay, actions_target)`
    /// of this timer index in debug mode; only the debug output
    /// reads it.
    TraceTimer(f64),
    /// The `riflestatus` lamp of this gun index is shown or hidden by a
    /// frame script of its class; display only.
    RifleStatusVisible(f64, bool),
    /// The clip of this gun index leaves the scene,
    /// `game.removeChild`; display only.
    RemoveGunClip(f64),
    /// The laser `ray` of this gun index is shown at this `x` (43), with
    /// this `scaleX` (`(u-43)/100` of the traced length `u`) and this
    /// `rotation` (`((90-rotation)-ang/PI*180)*sign(scaleY)` of the gun
    /// and its holder's aim `ang` when the gun loop placed it); display
    /// only.
    ShowGunRay(f64, f64, f64, f64),
    /// The laser `ray` of this gun index is hidden.
    HideGunRay(f64),
    /// What the main timeline's frame change shows, plays or asks of the
    /// page (its callees).
    Screen(crate::main_timeline::events::ScreenEvent),
    /// What `LoadMap` showed, played or asked of the page when the level
    /// start called it, in order.
    LoadMap(Vec<crate::map_load::events::MapEvent>),
    /// A display, sound or network call of `bullet_logic`.
    Bullet(crate::bullet_logic::events::BulletEvent),
}

/// Output log retained by the caller across contacts.
#[derive(Default, Debug)]
pub struct Events(pub Vec<Event>);

impl Events {
    pub(crate) fn play_sound(&mut self, sound: Sound, horizontal: f64, vertical: f64) {
        self.0.push(Event::PlaySound(sound, horizontal, vertical));
    }
    pub(crate) fn throw_once(&mut self, atom: f64, owner: f64) {
        self.0.push(Event::ThrowOnce(atom, owner));
    }
    pub(crate) fn include_regen_in_hp_limit(&mut self, player_index: f64, health: f64) {
        self.0
            .push(Event::IncludeRegenInHpLimit(player_index, health));
    }
    pub(crate) fn announce_shot(&mut self, player_index: f64, horizontal: f64, vertical: f64) {
        self.0
            .push(Event::AnnounceShot(player_index, horizontal, vertical));
    }
    pub(crate) fn hunt_out_of_range(&mut self, hunt: f64) {
        self.0.push(Event::HuntOutOfRange(hunt));
    }
    pub(crate) fn region_timer_missing(&mut self, region: f64) {
        self.0.push(Event::RegionTimerMissing(region));
    }
    pub(crate) fn region_button(&mut self, region: f64, frame: f64) {
        self.0.push(Event::RegionButton(region, frame));
    }
    pub(crate) fn debug_trace(&mut self, text: &'static str) {
        self.0.push(Event::DebugTrace(text));
    }
    pub(crate) fn redraw_clip_scales(&mut self, player_index: f64, (scale_x, scale_y): (f64, f64)) {
        self.0
            .push(Event::RedrawClipScales(player_index, scale_x, scale_y));
    }
    pub(crate) fn gui_frame(&mut self, player_index: f64, frame: f64) {
        self.0.push(Event::GuiFrame(player_index, frame));
    }
    pub(crate) fn push(&mut self, event: Event) {
        self.0.push(event);
    }
    pub(crate) fn network_position_glitch(
        &mut self,
        horizontal: f64,
        vertical: f64,
        player_index: f64,
    ) {
        self.0.push(Event::NetworkPositionGlitch(
            horizontal,
            vertical,
            player_index,
        ));
    }
}

/// What `lock_camera_region` holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraLock {
    /// `null`.
    #[default]
    Null,
    /// `undefined`: case 245 with an index no region has
    /// (`regions[parseFloat(A)]`).
    Undefined,
    /// `regions[index]`, an object: the camera reads its place each frame,
    /// so it follows the region where a trigger moves it.
    Region(usize),
}

/// Player fields accessed during world and atom contact.
#[derive(Debug, Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent character flags from the original object"
)]
pub struct Player {
    /// Whether the player is submerged.
    pub inwater: bool,
    /// Horizontal world coordinate.
    pub position_horizontal: f64,
    /// Vertical world coordinate.
    pub position_vertical: f64,
    /// Character size multiplier: any value case 221 gives it from a level
    /// variable, a number from every other write. Arithmetic reads it as
    /// `Number(scale)` ([`Player::scale_number`]).
    pub scale: crate::level_variables::VariableValue,
    /// Crouch amount.
    pub sit: f64,
    /// Horizontal speed.
    pub tox: f64,
    /// Vertical speed.
    pub toy: f64,
    /// Mobility multiplier.
    pub mobility: f64,
    /// Balance remaining after impacts.
    pub stability: f64,
    /// Player-controlled character flag. `undefined` for a character the
    /// spawn function made (does not set it) until the original writes a
    /// boolean. The original only tests its truthiness (no `==` or `===`
    /// on it in the original), for which `undefined` and `false` agree.
    pub isplayer: bool,
    /// Current health.
    pub hea: f64,
    /// Torso health.
    pub hp_body: f64,
    /// Leg health.
    pub hp_legs: f64,
    /// Most recent hit region.
    pub lastshot: Hit,
    /// Most recent damage source.
    pub lastshotbygun: crate::last_shot_by_gun::LastShotByGun,
    /// Vertical movement input.
    pub act_movey: f64,
    /// Horizontal movement input.
    pub act_movex: f64,
    /// Jump multiplier.
    pub jump_scale: f64,
    /// First leg atom. This and the other atom ids `b_leg2`, `b_body`,
    /// `b_toe`, `b_head_end`, `b_head_start`, `b_arm1`, `b_arm2`,
    /// `b_brk1` and `b_brk2` are `None` for `undefined`, which the
    /// original writes when it removes a corpse.
    pub b_leg1: Option<f64>,
    /// Second leg bone.
    pub b_leg2: Option<f64>,
    /// Head health.
    pub hp_head: f64,
    /// Ground contact.
    pub stand: bool,
    /// Armor kind; 2 selects robotic sounds.
    pub armored: f64,
    /// Torso atom.
    pub b_body: Option<f64>,
    /// Toe atom.
    pub b_toe: Option<f64>,
    /// Head end atom.
    pub b_head_end: Option<f64>,
    /// Head start atom.
    pub b_head_start: Option<f64>,
    /// First arm atom.
    pub b_arm1: Option<f64>,
    /// Second arm atom.
    pub b_arm2: Option<f64>,
    /// Arm health.
    pub hp_arms: f64,
    /// Vehicle index, `-1` on foot.
    pub incar: f64,
    /// `char` when it is not a number: a custom character's text or
    /// `undefined` (see [`crate::map_load::character::CharacterValue`]).
    /// While it is set, [`Player::char`] is not read.
    pub char_value: Option<crate::map_load::character::CharacterValue>,
    /// The part models `mdl_leg1_upper` to `mdl_head`; the redraw reads
    /// `mdl_leg1_upper`.
    pub models: crate::map_load::character::PartModels,
    /// `incar` when it holds text: the `#` name of a vehicle as the map
    /// gives it, which a multiplayer player keeps when `put_in_car`
    /// returns early. While it is set, `incar` is that text and
    /// [`Player::incar`] is not read.
    pub incar_text: Option<alloc::string::String>,
    /// Dead flag.
    pub dead: bool,
    /// Dying flag.
    pub dying: bool,
    /// Slot in use.
    pub io: bool,
    /// Ticks of being crushed.
    pub pressure: f64,
    /// Gun index held, `-1` for none.
    pub curwea: f64,
    /// Team number.
    pub team: f64,
    /// `nick_color`, the color of the name: `undefined`, here `None`,
    /// until the map loader or [`crate::spawn::update_team_color`]
    /// writes one; read only by the health bar's text color.
    pub nick_color: Option<crate::spawn::NameColor>,
    /// Ticks since the last hit, counted up to the regeneration limit.
    pub regentim: f64,
    /// Health limit of regeneration.
    pub hmax: f64,
    /// Body split in two at the waist.
    pub brk_body: bool,
    /// Waiting for `spawn_player_immediately`.
    pub notspawned: bool,
    /// `list_only`: the entry stands for a player without a character in
    /// the player list; `false` for a character.
    /// `spawn_player_immediately` leaves such an entry alone.
    pub list_only: bool,
    /// Health as the local game last confirmed it.
    pub real_hea: f64,
    /// A network position update is still being applied. Set `false` by the
    /// spawn function; set `true` only by the network handlers, which in
    /// the same block write [`Player::mp_time`] and parse every `mp_*`
    /// position and speed.
    pub mp_controlled: bool,
    /// Network toe position, horizontal. A number: the spawn function sets
    /// 0 and the network handlers `parseFloat`.
    pub mp_x: f64,
    /// Network toe position, vertical; a number as [`Player::mp_x`].
    pub mp_y: f64,
    /// Network body position, horizontal. `undefined` until the first
    /// network update (the spawn function does not set it; the player
    /// snapshots have no such property in single player), then
    /// `parseFloat`.
    pub mp_x2: ScriptValue,
    /// Network body position, vertical; as [`Player::mp_x2`].
    pub mp_y2: ScriptValue,
    /// Network toe speed, horizontal; a number as [`Player::mp_x`].
    pub mp_tox: f64,
    /// Network toe speed, vertical; a number as [`Player::mp_x`].
    pub mp_toy: f64,
    /// Network body speed, horizontal; as [`Player::mp_x2`].
    pub mp_tox2: ScriptValue,
    /// Network body speed, vertical; as [`Player::mp_x2`].
    pub mp_toy2: ScriptValue,
    /// Milliseconds since the network update. `undefined` until the first
    /// network update sets 0.
    pub mp_time: ScriptValue,
    /// Round trip time in milliseconds.
    pub ping: f64,
    /// Upper atom of a split body; `b_body` while whole.
    pub b_brk1: Option<f64>,
    /// Lower atom of a split body; `b_toe` while whole.
    pub b_brk2: Option<f64>,
    /// Hunted player index, `-1` for none.
    pub hunt: f64,
    /// Bot behavior identifier.
    pub botaction: f64,
    /// Display flag.
    pub visible: bool,
    /// Hidden by the view test this tick.
    pub notseen: bool,
    /// Player index of this character.
    pub idd: f64,
    /// Facing, `1` or `-1`; pain jolts the limbs along it.
    pub side: f64,
    /// Ticks since the last contact with another character or a hit.
    pub last_contact: f64,
    /// Ghost character, drawn translucent.
    pub is_ghost: bool,
    /// Display opacity.
    pub alpha: f64,
    /// `Date.now()` after which pain lines may play again; `make_dying`
    /// sets it 64 ms after the dying line.
    pub voice_quiet_until: f64,
    /// `last_say_sound`: the `getTimer()` of the character's last line, `undefined`
    /// before it says one ([`crate::positioned_sound::say`]).
    pub last_say_sound: crate::script_value::ScriptValue,
    /// Number of pain lines of the character's voice, `voice.hurt.length`.
    pub voice_hurt_lines: f64,
    /// Character model number, the property `char`.
    pub char: f64,
    /// Fire held this tick. A boolean: the spawn function sets `false` and
    /// every write stores a boolean, so the original's `act_fire==false` is
    /// a boolean test.
    pub act_fire: bool,
    /// The gun of each weapon slot from `0` to `9` that this character
    /// owns, the data properties `_slot0` to `_slot9`: the gun's `idd`,
    /// `None` for `multiplayer.nobody`, `-1`, the only other value the
    /// game stores there.
    pub weapon_slots: [Option<f64>; 10],
    /// Aim point, horizontal, in world units; 0 from the spawn
    /// function.
    pub tarx: f64,
    /// Aim point, vertical; as [`Player::tarx`].
    pub tary: f64,
    /// Number of lines of the voice's `enemy_spotted` list.
    pub voice_enemy_spotted_lines: f64,
    /// Number of lines of the voice's `enemy_down` list.
    pub voice_enemy_down_lines: f64,
    /// The voice's `enemy_down_sp_chance`, `undefined` for the voices of
    /// `voice` that leave it out.
    pub voice_enemy_down_chance: ScriptValue,
    /// What `voice` holds: a voice of the table, whose lists the counts
    /// above give, or a value with no lists, which a trigger action can
    /// store.
    pub voice_held: crate::map_load::voices::VoiceHeld,
    /// The head is cut off.
    pub brk_head: bool,
    /// An arm is cut off.
    pub brk_arms: bool,
    /// A leg is cut off.
    pub brk_legs: bool,
    /// Constraint of the first leg's length, `ch_leg1_max`: 31 times the
    /// scale while whole, 20 times broken.
    pub ch_leg1_max: f64,
    /// Constraint of the second leg's length, `ch_leg2_max`.
    pub ch_leg2_max: f64,
    /// Constraint that stiffens the first leg, `ch_leg1_damp`; removed
    /// while the legs are broken.
    pub ch_leg1_damp: f64,
    /// Constraint that stiffens the second leg, `ch_leg2_damp`.
    pub ch_leg2_damp: f64,
    /// First constraint of the body's angle, `ch_body_ang1`.
    pub ch_body_ang1: f64,
    /// Second constraint of the body's angle, `ch_body_ang2`.
    pub ch_body_ang2: f64,
    /// Constraint from the toe to the body, `ch_body`.
    pub ch_body: f64,
    /// Constraint of the spine, `ch_spine`.
    pub ch_spine: f64,
    /// Constraint from the toe to the lower half of a broken body,
    /// `ch_brk1`; the spine while whole.
    pub ch_brk1: f64,
    /// Constraint from the body to its upper half, `ch_brk2`.
    pub ch_brk2: f64,
    /// Red factor of the blood color, `blood_red`; read by the display.
    pub blood_red: f64,
    /// Green factor of the blood color, `blood_green`.
    pub blood_green: f64,
    /// Blue factor of the blood color, `blood_blue`.
    pub blood_blue: f64,
    /// Ticks since death; a bot reviving the character resets it.
    pub deadtim: f64,
    /// Ticks a bot keeps aiming at its hunted enemy after losing sight.
    pub enemy_vis_tim: f64,
    /// First random number of a bot's aim, drawn.
    pub rand: f64,
    /// Second random number of a bot's aim, drawn.
    pub rand2: f64,
    /// Third random number of a bot's aim, drawn.
    pub rand3: f64,
    /// Direction of a bot's idle look, `1`, `-1` or `0` before the first.
    pub randtim: f64,
    /// The psi blade of the first arm is shown: `arm1.lower.psi.visible`.
    /// The bot logic reads it, so it is simulation state although it
    /// lives on a display clip.
    pub arm1_psi_visible: bool,
    /// The psi blade of the second arm is shown: `arm2.lower.psi.visible`.
    pub arm2_psi_visible: bool,
    /// Ticks before the gun may fire after a change of weapon.
    pub wep_pause: f64,
    /// The character never shows the psi blade: the property `no_psi`,
    /// Flash `no_psi` (`RedrawPsi`).
    pub no_psi: bool,
    /// Horizontal position at the last step of a walking bot; `undefined`
    /// until `unstick_walk` first sets it.
    pub walk_x: ScriptValue,
    /// Time a walking bot has not moved; `undefined` until `unstick_walk`
    /// sets a number.
    pub walk_bug: ScriptValue,
    /// Number of lines of the voice's `death` list.
    pub voice_death_lines: f64,
    /// Player index of the last shooter, `-1` for none.
    pub lastshotby: f64,
    /// `getTimer()` of the last hit, 0 from the spawn function.
    pub whenlastshot: f64,
    /// Trigger run when the character dies, `-1` for none; read from the
    /// map like a region's target.
    pub ondeath: UseTarget,
    /// Atom of the grenade held in the hand, the property `arm_nade`.
    /// `undefined` until a grenade is taken: the spawn function does not
    /// set it.
    pub arm_nade: ScriptValue,
    /// Aim angle in radians, 0 from the spawn function.
    pub ang: f64,
    /// A shot waits for the hand to be empty, the property
    /// `fire_pending`; only ever set `false`.
    pub fire_pending: bool,
    /// The character may still shoot after its health ran out; `false`
    /// from the spawn function, `true` at 21473.
    pub last_shoot_chance: bool,
    /// The character may drop its gun; `true` from the spawn
    /// function.
    pub can_drop_guns: bool,
    /// Strength of the next sword swing, 1 from the spawn function.
    pub sword_spam_strength: f64,
    /// `getTimer()` of a shot the server announced, `undefined` from the
    /// spawn function and after the shot.
    pub mp_must_shoot_once: ScriptValue,
    /// Shot correction the server sent for this remote player,
    /// `mp_shot_correct`; `undefined` from the spawn function and
    /// set at 23185.
    pub mp_shot_correct: Option<ShotCorrection>,
    /// Horizontal network offset of the character's drawing,
    /// `mp_offset_x`; 0 from the spawn function.
    pub mp_offset_x: f64,
    /// Vertical network offset, `mp_offset_y`.
    pub mp_offset_y: f64,
    /// Charge of the psi blade's boost, `boost`; 0 from the spawn
    /// function.
    pub boost: f64,
    /// Phase of the melee animation in radians, `melee_ani`.
    pub melee_ani: f64,
    /// Time since the last sword swing in radians, `melee_tim`.
    pub melee_tim: f64,
    /// Lifetime of the character's sword swings, `sword_life`; `-1` for
    /// the default.
    pub sword_life: f64,
    /// Effects on the character, `effects`.
    pub effects: Vec<StatusEffect>,
    /// Revivals by defibrillator in this match, `defih`.
    pub defih: f64,
    /// Other characters' defibrillators reach this one, `can_be_hit`.
    pub can_be_hit: bool,
    /// Number of dying lines of the character's voice, `voice.dying.length`.
    pub voice_dying_lines: f64,
    /// Respawns in this match, the property `respawns`, sent with a heal.
    pub respawns: f64,
    /// Phase of the body's sway, `waiting`: 0 at creation, advanced by
    /// 0.1 per tick and wrapped at 2π while the character stands.
    pub waiting: f64,
    /// Phase of the legs' cycle, the property `idle_phase`: 0 at
    /// creation, moved by the walk.
    pub idle_phase: f64,
    /// Walking speed of the keys, the property `moving_speed`: 0 at
    /// creation, set every tick the character is stable.
    pub moving_speed: f64,
    /// Phase of the step sounds, the property `step_sound_phase`: 0 at
    /// creation, moved by the walk and wrapped at ±π with a step sound.
    pub step_sound_phase: f64,
    /// Vehicle index of the ledge or rope the character hangs on,
    /// `holding_vehicle`, `-1` for none.
    pub holding_vehicle: f64,
    /// The fall key holds this character down, the property `key_fall`:
    /// `false` at creation and when it leaves a vehicle; the local
    /// player copies the global `key_fall` into it every living tick.
    /// Read at 37382, 37431, 40037 and 40198.
    pub key_fall: bool,
    /// Strength of the antigravity field around the character, the
    /// property `antigravity`: 0 at creation, set by triggers; a nonzero
    /// value pushes nearby characters and projectiles away.
    pub antigravity: f64,
    /// Reach of the antigravity field, the property `antigravity_radius`:
    /// 200 at creation, set by triggers.
    pub antigravity_radius: f64,
}

/// The shot position and angle the server sent for a remote player,
/// with the `getTimer()` it arrived at.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShotCorrection {
    /// Horizontal position, `x`.
    pub position_horizontal: f64,
    /// Vertical position, `y`.
    pub position_vertical: f64,
    /// Angle in radians, `xx`.
    pub angle: f64,
    /// `getTimer()` at arrival, `time`.
    pub time: f64,
}

/// The `type` of a [`StatusEffect`]: every effect the game pushes is of
/// type `"DOT"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EffectKind {
    /// `"DOT"`: damage over time.
    #[default]
    Dot,
}

/// One effect of [`Player::effects`]: `{type, power, duration}`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StatusEffect {
    /// Effect type, `type`.
    pub kind: EffectKind,
    /// Effect power, `power`: a number, or the target case 281 gives it
    /// as it is (a text or `undefined`), which only `*` reads.
    pub power: crate::level_variables::VariableValue,
    /// Ticks left, `duration`: a number, or case 281's target until the
    /// first `-=` makes it one.
    pub duration: crate::level_variables::VariableValue,
}

/// What the global `mc3` holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThirdClip {
    /// `undefined`, where it is declared.
    #[default]
    Undefined,
    /// `null`, what the gun constructor returns for a model no class test
    /// matches.
    Null,
    /// An element of `mens` or `guns`.
    Subject(Subject),
    /// A `player` clip added to the stage that no list holds: cases 514
    /// and 515 make one and throw before it becomes a character.
    NewCharacterClip,
}

/// What the global `mc2` names: a character or a gun. The bot logic
/// stores a gun in it while it looks for a gun to pick up and then
/// reads properties a gun does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// An element of `mens`.
    Character(usize),
    /// An element of `guns`.
    Gun(usize),
    /// An element of `barrels`: the barrel contacts of `PlayerLogic` store
    /// each barrel in it. A barrel has no `isplayer`, `io`, `dying`,
    /// `dead` or `incar`, which read `undefined`.
    Barrel(usize),
    /// An element of `vehicles`: the gun loop stores the vehicle that
    /// holds a vehicle gun. A vehicle has no `dying` or `incar`, which
    /// read `undefined`.
    Vehicle(usize),
    /// An element of `decors`: trigger cases 466 and 467 store the
    /// decoration they scale in `mcc`.
    Decor(usize),
}

/// A value of the global `str`, which holds a text or a number.
#[derive(Debug, Clone, PartialEq)]
pub enum StrValue {
    /// A text.
    Text(String),
    /// A number.
    Number(f64),
}

impl StrValue {
    /// The value as `String(str)` gives it, as concatenation and
    /// `htmlText` read it.
    #[must_use]
    pub fn to_text(&self) -> String {
        match self {
            Self::Text(found) => found.clone(),
            Self::Number(found) => crate::number_text::number_to_string(*found),
        }
    }
}

/// A clip's `rotation` and `alpha`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipLook {
    /// `rotation`, in degrees.
    pub rotation: f64,
    /// `alpha`.
    pub alpha: f64,
}

impl Default for ClipLook {
    /// A new clip's: unturned and opaque.
    fn default() -> Self {
        Self {
            rotation: 0.0,
            alpha: 1.0,
        }
    }
}

/// Simulation globals accessed by player contact.
#[derive(Default, Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent global flags from the physics state"
)]
pub struct State {
    /// Maximum crouch height.
    pub sitmax: f64,
    /// Overhead obstacle flag.
    pub hup: bool,
    /// Contact flag.
    pub ok: bool,
    /// Multiplayer flag.
    pub mp_mode: bool,
    /// Secondary simulation speed.
    pub gspeed2: f64,
    /// Local player index.
    pub mp_myid: f64,
    /// Simulation speed.
    pub gspeed: f64,
    /// Inside the current box.
    pub ok2: bool,
    /// Horizontal contact component.
    pub horizontal_contact: f64,
    /// Vertical contact component.
    pub vertical_contact: f64,
    /// Unscaled player width.
    pub player_width: f64,
    /// Apply stability loss from impact.
    pub fall_impact_stability: bool,
    /// Stability threshold multiplier.
    pub fall_impact_height: f64,
    /// Impact sensitivity.
    pub global_fall_sensitivity_mult: f64,
    /// Local spectator flag.
    pub mp_spectator: bool,
    /// Character supplying the effect color.
    pub effcolor: Option<f64>,
    /// Multiplayer rule identifier.
    pub game_mode: f64,
    /// Health damage factor.
    pub global_fall_damage_mult: f64,
    /// Limb damage factor.
    pub global_fall_damage_mult_limbs: f64,
    /// Torso hit identifier.
    pub body_hit: f64,
    /// Wall impact identifier.
    pub wall_hit: f64,
    /// Right-side response flag.
    pub rx: f64,
    /// Horizontal trace result.
    pub retux: f64,
    /// Current impulse speed.
    pub thispulspeed: f64,
    /// Gravitational acceleration.
    pub gravity: f64,
    /// Vertical trace result.
    pub retuy: f64,
    /// Vertical response flag.
    pub ry: f64,
    /// Current box index in the point trace.
    pub tracep: usize,
    /// World geometry.
    pub spatial: SpatialIndex,
    /// Draws supplied by the caller in original consumption order.
    pub draws: VecDeque<f64>,
    /// The values `performance.now()` returns, supplied by the caller in
    /// original read order, as the draws are: only the trigger runner's
    /// profile reads them.
    pub performance_reads: VecDeque<f64>,
    /// `MovieClip.schedule_mouse_move_event`: a clip with mouse move or
    /// over listeners got one or changed its visibility, so the page runs
    /// the mouse's listeners at its next tick without a move; `false`
    /// where it is declared. Of the clips that set it, only the team
    /// buttons are kept.
    pub schedule_mouse_move_event: bool,
    /// The setting `RENDER_RESOLUTION`.
    pub render_resolution: crate::page::settings::RenderResolution,
    /// The time each action type took, the profile the trigger runner
    /// fills.
    pub action_times: crate::trigger::ActionTimes,
    /// The page's local time zone, which `new Date(year, month, day)`
    /// reads; supplied by the caller, as the draws are, UTC by default.
    pub local_time_zone: crate::local_time::LocalTimeZone,
    /// Left side was pressed against. `pres_*` are declared without a
    /// value and `undefined` before the first physics tick; physics
    /// assigns `false` before every read and `phys_hit` only assigns
    /// `true`, so they are booleans wherever read.
    pub pres_left: bool,
    /// Right side was pressed against.
    pub pres_right: bool,
    /// Top side was pressed against.
    pub pres_top: bool,
    /// Bottom side was pressed against.
    pub pres_bottom: bool,
    /// Some side was pressed against.
    pub pres_ok: bool,
    /// The badge globals.
    pub badges: crate::badge::Badges,
    /// The campaign globals.
    pub campaign: crate::campaign::Campaign,
    /// The setting `censoreship` (Flash `CENSORESHIP`): the chat hides
    /// [`State::bad_words`]; `false` where it is declared, set by the
    /// menu.
    pub censoreship: bool,
    /// The global `bad_words`.
    pub bad_words: crate::censor::BadWords,
    /// The global `c_i`: the filter's word.
    pub c_i: Option<f64>,
    /// The global `c_i2`: where the filter found its word, -1 for
    /// nowhere.
    pub c_i2: Option<f64>,
    /// The global `c_str`: the filtered text in lower case.
    pub c_str: Option<alloc::string::String>,
    /// The global `trans`: the share of the limb's bend part a leg or
    /// arm bone last reached; `None` while `undefined`, before the first
    /// bone.
    pub trans: Option<f64>,
    /// The global `minus_trans`: one minus [`State::trans`].
    pub minus_trans: Option<f64>,
    /// The global `xx`: an impact speed, a trace step factor, or the
    /// toe correction length of `PlayerLogic`.
    pub xx: f64,
    /// Shared scratch value, the impact speed along the contact normal.
    pub yy: f64,
    /// Shared loop and random sound variable.
    pub i3: f64,
    /// First owner index of barrels.
    pub owner_base_barrels: f64,
    /// First owner index of vehicles.
    pub owner_base_vehicles: f64,
    /// First owner index of projectiles.
    pub owner_base_projectiles: f64,
    /// Doors in slot order.
    pub doors: Vec<Door>,
    /// Door count used by traces.
    pub doorstotal: f64,
    /// Global loop variable `i` of the original.
    pub loop_index: f64,
    /// Global loop variable `i2`.
    pub i2: f64,
    /// The locals of `upload_screenshot`.
    pub screenshot: crate::screenshot::ScreenshotUpload,
    /// The global `mc3`: the character or gun the trigger actions that
    /// copy a character or make guns hold last.
    pub mc3: ThirdClip,
    /// The global tries counter of the trigger actions that put a
    /// character at a random point (cases 371, 514, 515 and 556): an
    /// implicit global, never declared.
    pub placement_tries: f64,
    /// The global `matrix`: the last color matrix the script built, the
    /// palettes' at its load, case 378's after it.
    pub matrix: Vec<f64>,
    /// `slots_total`: the slots of the match, which the match connection
    /// sets from the match's details; 0, as declared, outside a match.
    pub slots_total: f64,
    /// Horizontal midpoint scratch value.
    pub cx: f64,
    /// Vertical midpoint scratch value.
    pub cy: f64,
    /// Debug drawing flag.
    pub debug_mode: bool,
    /// Reduced physics setting read by `get_lite_phys`.
    pub lite_phys: bool,
    /// Atom count.
    pub atotal: f64,
    /// Number of entries scanned in `mp_myspecials`.
    pub mp_myspecials_total: f64,
    /// Set while an atom is being disposed.
    pub disposing_atom: bool,
    /// Time stamp of the last frame, in milliseconds.
    pub fps_last: f64,
    /// Ticks until the next blood emission.
    pub blood_effect_timer: f64,
    /// Alternation flag of reduced physics.
    pub lite_phys_tim: bool,
    /// Owner parity integrated this tick in reduced physics.
    pub lite_phys_from: f64,
    /// Sweep length multiplier, 2 in reduced physics.
    pub extra_low_mult: f64,
    /// Time stamps of interpolation samples advance only while this holds.
    pub system_non_stop: bool,
    /// Keep interpolation samples for display refresh above the tick rate.
    pub unlimited_screen_refresh_rate: bool,
    /// Atom-atom collision setting.
    pub ragdoll_collide: bool,
    /// First owner index of players.
    pub owner_base_players: f64,
    /// Size of each owner index block.
    pub owner_range: f64,
    /// First owner index of guns.
    pub owner_base_guns: f64,
    /// Share of a collision push applied to the first atom; `None` while
    /// `undefined`.
    pub offset_balance: Option<f64>,
    /// Collision push strength; `None` while `undefined`.
    pub temp_coef: Option<f64>,
    /// Pusher count.
    pub pushstotal: f64,
    /// Lowest vertical coordinate before atoms are slowed and lifted.
    pub g_maxy: f64,
    /// Left edge of the rendered area.
    pub render_min_x: f64,
    /// Right edge of the rendered area.
    pub render_max_x: f64,
    /// Top edge of the rendered area.
    pub render_min_y: f64,
    /// Bottom edge of the rendered area.
    pub render_max_y: f64,
    /// Water region count.
    pub watertotal: f64,
    /// Blood setting.
    pub violence: bool,
    /// No box under the atom. Declared without a value; physics assigns
    /// `true` at 25565 before its reads at 25580.
    pub f_ok: bool,
    /// Largest downward step that keeps the atom above the boxes. Declared
    /// without a value; physics assigns a number at 25566 before its reads
    /// at 25581 and 25588.
    pub f_min: f64,
    /// Box list of the current atom's grid cell; `None` while `undefined`.
    pub atom_near_boxes: Option<Vec<usize>>,
    /// The global `mc`: the clip `LoadMap` made last, then the
    /// character, vehicle, gun, barrel or flare the per-tick loops
    /// name.
    pub mc: crate::map_load::level::ClipRef,
    /// The gun clip [`State::mc`] holds while it is
    /// [`crate::map_load::level::ClipRef::FormerGun`]: a gun a trigger
    /// replaced, which only `mc` still holds. Not an original global: the
    /// object of that reference.
    pub former_gun: Option<alloc::boxed::Box<crate::integration::Gun>>,
    /// Frag grenades the local player carries, `grenades_total`.
    pub grenades_total: f64,
    /// Portal grenades the local player carries, `grenades_port_total`.
    pub grenades_port_total: f64,
    /// Shield grenades the local player carries, `grenades_sh_total`.
    pub grenades_sh_total: f64,
    /// The level's variables `level_variables`, emptied by the map loader
    /// and read by [`crate::level_variables::set_hint`].
    pub level_variables: crate::level_variables::LevelVariables,
    /// What the trigger runner's stores into [`State::level_variables`]
    /// have cached, which decides whether V8 keeps a NaN's bits there;
    /// kept for the whole page.
    pub variable_store_caches: crate::level_variables::StoreCaches,
    /// `carried_values`, the values trigger case 162 keeps by name for a
    /// later map of the page, a plain object kept as the level's variables
    /// are; made once with the page, emptied by case 161 only.
    pub carried_values: crate::level_variables::LevelVariables,
    /// `carried_value_maps`, the map id each carried value was kept on, by
    /// its name; made and emptied with [`State::carried_values`].
    pub carried_value_maps: crate::level_variables::LevelVariables,
    /// `map_id`, the id of the custom map the page was asked to play, `""`
    /// where none was.
    pub map_id: alloc::string::String,
    /// The trigger runner's keyed store sites that stored into the atom
    /// arrays, which decides whether V8 keeps a NaN's bits there; kept
    /// for the whole page.
    pub element_store_sites: crate::double_elements::ElementStoreSites,
    /// The exception the original is throwing, from where a translated
    /// function records it ([`crate::thrown::throw`]) to the `catch` that
    /// takes it ([`crate::thrown::catch`]). Not an original global: the
    /// script engine's pending exception.
    pub exception: Option<crate::thrown::Exception>,
    /// Loop variable of the weapon bar, the global `upd_weps_i`
    /// (declared without a value): [`crate::weapon_bar::update_weps`]
    /// and the bar's setup assign it before they read it. `NaN` stands
    /// for `undefined` before its first assignment.
    pub upd_weps_i: f64,
    /// Inner loop variable of the weapon bar, the global
    /// `upd_weps_i2`, as [`State::upd_weps_i`].
    pub upd_weps_i2: f64,
    /// `fps_now`, the time stamp the rifle status lamp blinks by.
    pub fps_now: f64,
    /// A dying bot may drop its gun: the map flag `no_dying_weapon_drop`
    /// clears it.
    pub dying_weapon_drop: bool,
    /// An unstable bot may drop its gun: the map flag
    /// `no_unstable_weapon_drop` clears it.
    pub unstable_weapon_drop: bool,
    /// The setting `auto_pick_new_weps`: the local player takes a picked
    /// gun in hand.
    pub auto_pick_new_weps: bool,
    /// `curA`, the model of the first gun chosen in the menu.
    pub cur_a: String,
    /// `curB`, the model of the second gun chosen in the menu.
    pub cur_b: String,
    /// Box count.
    pub boxestotal: f64,
    /// Rectangle loop variable of line traces.
    pub tracer_i4: f64,
    /// Left edge of the traced rectangle.
    pub a_rectangle_min_x: f64,
    /// Top edge of the traced rectangle.
    pub a_rectangle_min_y: f64,
    /// Right edge of the traced rectangle.
    pub a_rectangle_max_x: f64,
    /// Bottom edge of the traced rectangle.
    pub a_rectangle_max_y: f64,
    /// Left end of the clipped segment.
    pub min_x: f64,
    /// Right end of the clipped segment.
    pub max_x: f64,
    /// Upper end of the clipped segment.
    pub min_y: f64,
    /// Lower end of the clipped segment.
    pub max_y: f64,
    /// Horizontal extent of the traced segment.
    pub dx: f64,
    /// Slope of the traced line, the global `a`.
    pub slope: f64,
    /// Intercept of the traced line, the global `b`.
    pub intercept: f64,
    /// Swap scratch value.
    pub tmp2: f64,
    /// Player slot count.
    pub playerstotal: f64,
    /// Bots of every team regenerate.
    pub pro_bots: bool,
    /// Regeneration delay multiplier.
    pub global_regen_delay: f64,
    /// Regeneration speed multiplier.
    pub global_regen_speed: f64,
    /// Arcade rules: regenerate early, then stop.
    pub arcade_game_mode: bool,
    /// Second scratch distance.
    pub xx2: f64,
    /// Body correction toward the network position, horizontal; the
    /// global `u2`. `undefined` until `PlayerLogic` assigns a difference
    /// at 33461, before its reads.
    pub u2: f64,
    /// Body correction toward the network position, vertical; the global
    /// `v2`, `undefined` in the player snapshots until `PlayerLogic`
    /// assigns a difference at 33462, before its reads.
    pub v2: f64,
    /// Apply pain jolts to characters other clients control; never set
    /// in this build (declared `false`).
    pub apply_remote_impulses: bool,
    /// Health below which a hit makes a character dying.
    pub dying_after: f64,
    /// Head hit identifier.
    pub head_hit: f64,
    /// Arms hit identifier.
    pub arms_hit: f64,
    /// Legs hit identifier.
    pub legs_hit: f64,
    /// Region count.
    pub regionstotal: f64,
    /// The use key was pressed; regions clear it when used.
    pub key_pick: bool,
    /// Player index of the character that started the running trigger.
    pub trigger_player_initiator: f64,
    /// `action_loop_index`: the loop index of the trigger actions that
    /// visit every character.
    pub action_loop_index: f64,
    /// `action_atom_index`, never declared: the loop index over the atoms
    /// of trigger actions 429 to 432, an implicit global, `undefined`
    /// until the first of them runs.
    pub action_atom_index: crate::script_value::ScriptValue,
    /// `action_player_loop`: the loop index of a completed level's
    /// characters.
    pub action_player_loop: f64,
    /// `unknown_trigger_actions`: the action types the trigger
    /// runner traced as unknown, in the order it met them.
    pub unknown_trigger_actions: Vec<f64>,
    /// Global counter `i4`.
    pub i4: f64,
    /// The local player is driven by the bot logic.
    pub mp_half_bot: bool,
    /// Left key held.
    pub key_left: bool,
    /// Right key held.
    pub key_right: bool,
    /// Up key held.
    pub key_up: bool,
    /// Down key held.
    pub key_down: bool,
    /// Mouse position on the stage, horizontal.
    pub mouse_x: f64,
    /// Mouse position on the stage, vertical.
    pub mouse_y: f64,
    /// Horizontal position of the `game` clip on the stage, `game.x`.
    pub game_horizontal: f64,
    /// Vertical position of the `game` clip on the stage, `game.y`.
    pub game_vertical: f64,
    /// Zoom of the `game` clip.
    pub game_scale: f64,
    /// The fire button is held: the global `is_fire_held`, set `true`
    /// by the mouse-down handler and `false` by the mouse-up handler
    /// and on start.
    pub is_fire_held: bool,
    /// A quick save is being loaded, `QuickSave.loading`: the `picken_by`
    /// setter then skips its ownership test.
    pub quicksave_loading: bool,
    /// Shots are announced by the shooter's own messages.
    pub mp_favor_the_shooter: bool,
    /// A bot stands in an enemy's bug swarm this tick: the global `bugs`.
    pub bugs: bool,
    /// A bot is reviving or helping a fallen teammate this tick: the global
    /// `injured`.
    pub injured: bool,
    /// Easy difficulty.
    pub easy_mode: bool,
    /// Highest projectile slot.
    pub pulsmax: f64,
    /// Casual rules.
    pub casual_mode: bool,
    /// `QUICK_SAVE_ENABLED`: 2, the default, lets F5 save the level and
    /// F9 load it.
    pub quick_save_enabled: f64,
    /// `last_key_code`: the key code of the last key pressed, `-1` at
    /// page load.
    pub last_key_code: f64,
    /// A key other than the last one was pressed. Only a timer that never
    /// starts reads it.
    pub key_pressed_anew: bool,
    /// The level's keys (screenshots, Escape and Tab) also work on the
    /// `loading` frame while the chat is open: `false` where it is
    /// declared, and no script sets it.
    pub keys_while_loading: bool,
    /// Bots revive fallen teammates: the global `auto_revive`, Flash
    /// `AUTO_REVIVE`; `true`, set `false` by a map setting at 12009.
    pub auto_revive: bool,
    /// Gun slot count.
    pub gunstotal: f64,
    /// The global `mc2`; `None` while it holds a value this crate does not
    /// model, such as `undefined`.
    pub mc2: Option<Subject>,
    /// Projectile speed bots lead their aim by.
    pub pspeed: f64,
    /// Reduced health setting.
    pub low_hps: bool,
    /// A custom map is forced.
    pub force_custom_map: bool,
    /// Ticks without contact after which a bot gives up its hunt.
    pub hunt_lost: f64,
    /// Half the screen width, the global `hscreen_x` (400).
    pub hscreen_x: f64,
    /// Half the screen height.
    pub hscreen_y: f64,
    /// Screen width, the global `screenX` (800).
    pub screen_x: f64,
    /// Screen height, the global `screenY` (400).
    pub screen_y: f64,
    /// No character shows the psi blade: the global `no_psi`, Flash
    /// `NO_PSI` (`RedrawPsi`); `false`.
    pub no_psi: bool,
    /// Result of the last `calc_wep_priority`.
    pub cwp: f64,
    /// Distance from the holder to its aim point in `calc_wep_priority`;
    /// kept from an earlier call when the gun has no holder.
    pub cwp_d: f64,
    /// Barrel count.
    pub barrelstotal: f64,
    /// Timers in use, `timerstotal`.
    pub timerstotal: f64,
    /// Vehicle count, `vehiclestotal` (0).
    pub vehiclestotal: f64,
    /// Collision resolves the contact it tests: the global `ok3`
    /// (declared without a value), passed as `Collision`'s ninth
    /// argument; the contacts of `PlayerLogic` assign it before every
    /// call.
    pub ok3: bool,
    /// Horizontal surface speed passed to `Collision`, the global `x4`
    /// (declared without a value); the contacts of `PlayerLogic` assign
    /// it before every call (36049 and below). `NaN` stands for
    /// `undefined` before its first assignment.
    pub x4: f64,
    /// Vertical surface speed passed to `Collision`, the global `y4`, as
    /// [`State::x4`].
    pub y4: f64,
    /// Height passed to `Collision`, the global `yy2` (declared without a
    /// value); the contacts of `PlayerLogic` assign it before every call
    /// (36068 and below).
    pub yy2: f64,
    /// A teammate stands near the barrel in `trace_ally_line`.
    pub tracer_ok: bool,
    /// Player loop variable of `trace_ally_line`.
    pub tracer_i5: f64,
    /// The global `APRIL_2025`: `false`, set `true` at 14559 when the
    /// date list names today.
    pub april_2025: bool,
    /// The local player waits for its first spawn in multiplayer.
    pub spawn: bool,
    /// How the level ends; read by the trigger runner and the main
    /// loop.
    pub level_end_force: LevelEnd,
    /// The death screen `darkness` is shown.
    pub darkness_visible: bool,
    /// Opacity of the death screen, which the main loop reads to end a
    /// level.
    pub darkness_alpha: f64,
    /// Next effect slot, `nextef`; 0 and at each level start.
    pub nextef: f64,
    /// Effect slots `ef`: `None` for `null` or a slot past the end;
    /// emptied at each level start.
    pub ef: Vec<Option<crate::effect::EffectClip>>,
    /// Number of effect slots, `maxef`; 64 by the quality setting.
    pub maxef: f64,
    /// Share of the given speed a new drop keeps, `eftemp`;
    /// `undefined` until then.
    pub eftemp: f64,
    /// Angle of a new drop's push, `ef_xx`.
    pub ef_xx: f64,
    /// Speed of a new drop's push, `ef_yy`.
    pub ef_yy: f64,
    /// `character_text[0]`: the text a trigger asked to show over a
    /// character, or `None` for -1.
    pub spawn_text: Option<String>,
    /// `character_text[1]`: the character of that text, or -1.
    pub spawn_text_target: f64,
    /// Character of the last spawn text, `spawn_text_for`;
    /// `undefined` until a text names one.
    pub spawn_text_for: f64,
    /// The global `str`: a text where `effect` and the tooltip set it, a
    /// number where `bullet_logic` stores a limb part in it (30339 and
    /// below); `None` while `undefined`.
    pub str_value: Option<StrValue>,
    /// Limbs may break, `limb_breaking_allowed`; `true`, set by a
    /// trigger action.
    pub limb_breaking_allowed: bool,
    /// A teammate's broken limb fails the level, `strict_mode`.
    pub strict_mode: bool,
    /// Middle of the toe and the body when a body breaks,
    /// `hurt_x4`; `undefined` until then.
    pub hurt_x4: f64,
    /// Vertical middle of the toe and the body, `hurt_y4`.
    pub hurt_y4: f64,
    /// Mean horizontal speed of the toe and the body, `hurt_xx2`.
    pub hurt_xx2: f64,
    /// Mean vertical speed of the toe and the body, `hurt_yy2`.
    pub hurt_yy2: f64,
    /// Hints are shown: the global `HINTS`.
    pub hints: bool,
    /// Deaths counted for the death report, `-1` once one was not sent.
    pub mp_enc_deaths: f64,
    /// Deaths the server confirmed, `mp_real_deaths`.
    pub mp_real_deaths: f64,
    /// Gun held at the last death, `mp_gbd`, Flash `MP_gbd`.
    pub mp_gbd: f64,
    /// Kills since the last death.
    pub mp_kills_in_a_row: f64,
    /// The longest streak of kills, `mp_kills_in_a_row_top`, Flash
    /// `MP_kills_in_a_row_top`: 1 where it is declared.
    pub mp_kills_in_a_row_top: f64,
    /// Enemies eliminated, `fun_eliminated`, Flash `FUN_ELEMINATED`;
    /// read by the trigger runner.
    pub fun_eliminated: f64,
    /// Shooter of the character whose death runs a trigger.
    pub trigger_player_killer: f64,
    /// Projectile slot the next projectile takes.
    pub pulscur: f64,
    /// No free projectile slot was found by `nextpul`.
    pub nextpulf: bool,
    /// Loop variable of `nextpul`.
    pub nextpuli: f64,
    /// Slot of `mp_myspecials` a new special is assigned to.
    pub mp_assigning_special: f64,
    /// Next network id of a projectile, `projectile_sync_counter`.
    pub projectile_sync_counter: f64,
    /// Seconds played, `fun_time_spend`; time stamp of ignore entries.
    pub fun_time_spend: f64,
    /// Free atom found by `create_point`.
    pub cr_i4: f64,
    /// Atom loop variable of `create_point`.
    pub i5: f64,
    /// `i7` (declared): the index `link_surface` writes at, the door
    /// count `LoadMap` keeps while it counts the doors again and the
    /// loop variable of `bullet_logic`'s inner loop.
    pub i7: f64,
    /// Water loop variable of `create_point`.
    pub crjoint_cycle: f64,
    /// The drop key is held: the global `key_grab`, Flash
    /// `key_grab`.
    pub key_grab: bool,
    /// Guns the local player dropped, `temp_ignore_gun_pick`, Flash
    /// `temp_ignore_gun_pick`.
    pub temp_ignore_gun_pick: Vec<crate::gun_drop::IgnoredGunPick>,
    /// Ping to the server in milliseconds, `mp_ping2`, Flash
    /// `MP_ping2`.
    pub mp_ping2: f64,
    /// Milliseconds per simulation tick, `c_sim_rt2`, Flash
    /// `c_sim_rt2`.
    pub c_sim_rt2: f64,
    /// Bullets the local player fired, `FUN_SPENT_BULLETS`.
    pub fun_spent_bullets: f64,
    /// `getTimer()` of the last announced first bullet,
    /// `MP_last_clear_shot_time`.
    pub mp_last_clear_shot_time: f64,
    /// Plasma speed multiplier, `plasma_speed_mult`.
    pub plasma_speed_mult: f64,
    /// Rocket speed multiplier, `rocket_speed_mult`.
    pub rocket_speed_mult: f64,
    /// Grenade speed multiplier, `grenade_speed_mult`.
    pub grenade_speed_mult: f64,
    /// Lifetime of a new bullet in ticks, the global `maxbulletlife`.
    pub maxbulletlife: f64,
    /// Push of the psi blade's boost, `boost_mult`.
    pub boost_mult: f64,
    /// Boost on the atoms with reduced physics, `boost_low_physics`.
    pub boost_low_physics: f64,
    /// Boost on the atoms with full physics, `boost_high_physics`.
    pub boost_high_physics: f64,
    /// Psi blade swing sound played last, 1 to 3, `last_psi`.
    pub last_psi: f64,
    /// Loop variable of `p_alert`, `alert_i5`.
    pub alert_i5: f64,
    /// Distance `p_alert` measured last, `alert_tes`.
    pub alert_tes: f64,
    /// Playing in the multiplayer app, `mp_app`, Flash `MP_app`;
    /// `false`.
    pub mp_app: bool,
    /// The setting `SHOW_EXP_BAR`, how the experience shows: 2 where it is
    /// declared, saved with the settings; 1 hides the health bar's info
    /// text.
    pub show_exp_bar: f64,
    /// Names are hidden, `anonymous_mode`.
    pub anonymous_mode: bool,
    /// The Plazma Burst 2 game itself rather than another game on its
    /// engine, `plazma_game`; `true`, `false` at 11997.
    pub plazma_game: bool,
    /// The server lets clients kill, `mp_allow_client_side_kills`.
    pub mp_allow_client_side_kills: bool,
    /// `multiplayer.connection.is_open`: `None` while
    /// `multiplayer.connection` is `null`. The connection sets it
    /// `false` and nothing sets it `true`.
    pub connection_flag: Option<bool>,
    /// Health floors kept for characters until the server confirms,
    /// `temp_keep_dmg_belows`, filled by `apply_lowered_hp`.
    pub temp_keep_dmg_belows: Vec<crate::heal::KeptHealth>,
    /// The map has no top edge, `open_top`.
    pub open_top: bool,
    /// Top edge of the map, `g_miny`.
    pub g_miny: f64,
    /// Left edge of the map, `g_minx`.
    pub g_minx: f64,
    /// Right edge of the map, `g_maxx`.
    pub g_maxx: f64,
    /// Characters push each other apart, `global_collision`: `true` from
    /// the map loader until a trigger of kind 453 sets it.
    pub global_collision: bool,
    /// Length from toe to body of a character of scale 1,
    /// `normal_spine_length`, 23 where it is declared and never assigned
    /// again.
    pub normal_spine_length: f64,
    /// Length from body to head of a character of scale 1,
    /// `normal_shoulder_length`, 4 where it is declared and never
    /// assigned again.
    pub normal_shoulder_length: f64,
    /// The kinetic key is held: the global `key_kinetic`, Flash
    /// `key_kinetic`; `false` where it is declared, set `true` while the
    /// local player grabs an atom and `false` on release.
    pub key_kinetic: bool,
    /// Atom the local player holds with the kinetic key, `-1` for none: the
    /// global `cinetic_target`, Flash `cinetic_target`; `-1` where it is
    /// declared, set to the grabbed atom at 27545 and back to `-1` at
    /// 27499, 37230 and 37235.
    pub cinetic_target: f64,
    /// Farthest reach of the kinetic pull: the global `kinetic_range`,
    /// Flash `kinetic_range`; 0 where it is declared, 750 from the map
    /// loader.
    pub kinetic_range: f64,
    /// The kinetic pull needs no clear line: the global
    /// `kinetic_through_walls`, Flash `kinetic_through_walls`; `false`
    /// from the map loader, set by a trigger of kind 441.
    pub kinetic_through_walls: bool,
    /// The fall key is held: the global `key_fall`; `false` where it is
    /// declared, `true` while the key is down, `false` on release and
    /// reset.
    pub key_fall: bool,
    /// The fastest graphics setting, `SUPER_COMPUTER`: `false` where it is
    /// declared, set from the settings menu.
    pub super_computer: bool,
    /// High quality graphics, `HQ`: `true` where it is declared.
    pub hq: bool,
    /// The simulation is behind, `c_sim_stress`: `false` where it is
    /// declared, set each frame from the time the simulation takes.
    pub c_sim_stress: bool,
    /// A map setting, Flash `MEAT_MODE`: `false` where it is declared and
    /// on reset, `true` from the map. Dead bots count `deadtim` under it on
    /// every quality setting.
    pub meat_mode: bool,
    /// The fire button went down since the last frame: the global
    /// `fire_press_pending`, `false` where it is declared, set `true`
    /// with the fire button by the mouse-down handler and `false` by the
    /// game loop.
    pub fire_press_pending: bool,
    /// The jump key went down since the last frame: the global
    /// `key_up_pending`, `false` where it is declared, set `true` with
    /// `key_up` by the key-down handler and `false` by the game loop.
    pub key_up_pending: bool,
    /// Frame of the main timeline, the root's `currentFrame`: 18 while a
    /// level plays.
    pub main_timeline_frame: f64,
    /// The protected values were just stored, `vc_fresh`: `true` where it
    /// is declared, set by the level start and `stop_reconnect`, cleared at
    /// 38024.
    pub vc_fresh: bool,
    /// The frame handler may be restarted to unlag,
    /// `allow_unlag_fps`; set every frame, read and cleared by
    /// `unlag_fps`.
    pub allow_unlag_fps: bool,
    /// A server answer waits to be applied, `mp_get_done_hap`.
    pub mp_get_done_hap: bool,
    /// The connection was dropped on purpose, `mp_force_disconnect`.
    pub mp_force_disconnect: bool,
    /// Flash `RECONNECT_ON_LOST_CONNECTION`, the global
    /// `reconnect_on_lost_connection`, read only inside `if(false)`.
    pub reconnect_on_lost_connection: bool,
    /// `getTimer()` of the last server answer, `mp_ping1`.
    pub mp_ping1: f64,
    /// `getTimer()` of the last ping, `mp_ping_last`, after which the lag
    /// panel waits half a second.
    pub mp_ping_last: f64,
    /// The last ping in milliseconds, `mp_ping_rl`, which the lag panel
    /// shows.
    pub mp_ping_rl: f64,
    /// The statics of the multiplayer class the frame reads.
    pub multiplayer: crate::multiplayer::Multiplayer,
    /// `globalThis.hud_layer_effects.visible`: the HUD layer the lag
    /// display shows while a player-hosted connection is being opened.
    pub hud_layer_effects_shown: bool,
    /// `lag_panel.visible`, the lag panel shows.
    pub lag_panel_shown: bool,
    /// `hero`, the scoreboard's row clips by slot.
    pub hero: Vec<crate::lag_display::ScoreboardRow>,
    /// `getTimer()` when the simulation of the frame started, then the
    /// milliseconds it took, `c_sim_rt`.
    pub c_sim_rt: f64,
    /// The level has not drawn its first frame yet, Flash `firstframe`:
    /// `true` where it is declared and at a level start, `false` at the
    /// end of the first frame.
    pub firstframe: bool,
    /// Left edge of the screen in world units, `screen_min_x`, read by
    /// the on-screen test `is_on_screen`.
    pub screen_min_x: f64,
    /// Top edge of the screen in world units, `screen_min_y`.
    pub screen_min_y: f64,
    /// Right edge of the screen in world units, `screen_max_x`.
    pub screen_max_x: f64,
    /// Bottom edge of the screen in world units, `screen_max_y`.
    pub screen_max_y: f64,
    /// Flash `FREEZE_OFFSCREEN_ENTITIES`, the global
    /// `freeze_offscreen_entities`: `true` where it is declared.
    pub freeze_offscreen_entities: bool,
    /// Smoothed frame time in ticks of 1/30 s, `WSPEED`: 0.5 where it
    /// is declared, set by `get_fps`.
    pub wspeed: f64,
    /// Time shift may be used, `ALLOW_TIMESHIFT`.
    pub allow_timeshift: bool,
    /// Time shift running, `timeshift`.
    pub timeshift: f64,
    /// Time shift energy, `energy`.
    pub energy: f64,
    /// Most time shift energy, `energy_max`.
    pub energy_max: f64,
    /// Flash `SCREEN_EFFECTS`, the global `screen_effects`: `true` where it
    /// is declared, set from the settings.
    pub screen_effects: bool,
    /// The globals of `hurt_my_player`.
    pub hurt_feedback: crate::hurt_feedback::HurtFeedback,
    /// The health and energy bars the game loop reads back.
    pub hud: crate::hud::Hud,
    /// The local player's grenade throw.
    pub held_grenade: crate::held_grenade::HeldGrenade,
    /// The globals of `get_fps` besides the time stamps and the speeds.
    pub frame_rate: crate::fps::FrameRate,
    /// Opacity of the white screen flash `whitness`; display.
    pub whitness_alpha: f64,
    /// The white screen flash is shown.
    pub whitness_visible: bool,
    /// Opacity of the overlay `globalThis.damage_overlay`, which
    /// the original shows from 0; display.
    pub overlay_alpha: f64,
    /// The overlay `globalThis.damage_overlay` is shown.
    pub overlay_visible: bool,
    /// The explosion damage report `network_report` (an object keyed by
    /// character): empty at a level start and after each report sent.
    pub network_report: Vec<crate::multiplayer::report::ReportEntry>,
    /// `TRACK_MP_LOGS`: the received reliable messages are logged too
    /// while it is truthy; 0 where it is declared.
    pub track_mp_logs: f64,
    /// The HUD layer the network shows over the overlay while the server
    /// says the match is not listed (`globalThis.hud_layer_chat`): `None`
    /// before the game scene makes it, else whether it is shown.
    pub hud_layer_chat_shown: Option<bool>,
    /// The HUD layer the network shows while the server pauses the match
    /// (`globalThis.hud_layer_bars`): `None` before the game scene makes
    /// it, else whether it is shown.
    pub hud_layer_bars_shown: Option<bool>,
    /// Flake count, `flakes_total`.
    pub flakes_total: f64,
    /// Pull of the camera toward a region, `lock_camera_intensity`:
    /// 0 where it is declared.
    pub lock_camera_intensity: f64,
    /// The region the camera is pulled to, `lock_camera_region`: `null`
    /// where it is declared and after case 246, a region by reference
    /// after case 245.
    pub lock_camera_region: CameraLock,
    /// `game.scaleX` and `game.scaleY`, set to `game_scale` when it
    /// changes.
    pub game_clip_scale: (f64, f64),
    /// `game.rotation` and `game.alpha`, which only a trigger sprite's
    /// layer (case 383's prototype sprite's `parent`) changes; display.
    pub game_clip_look: ClipLook,
    /// Zoom applied to the clips, `lgame_scale`: 1 where it is declared.
    pub lgame_scale: f64,
    /// Screen shake, `SHAKEAMMOUT`: 0 where it is declared.
    pub shakeammout: f64,
    /// Player the camera follows after death or as a spectator,
    /// `death_cam`: -1 where it is declared.
    pub death_cam: f64,
    /// The camera eases toward its target, Flash `SOFT_SCREEN`:
    /// `true` where it is declared.
    pub soft_screen: bool,
    /// Speed of the spectator's free camera, the globals
    /// `spectator_speed_x` and `spectator_speed_y`: 0 where they are
    /// declared.
    pub spectator_speed: (f64, f64),
    /// Shift is held, the global `key_shift`: `true` on key down,
    /// `false` on key up and reset.
    pub key_shift: bool,
    /// The grenade key is down, the global `key_grenade`: `false` where
    /// it is declared and at a level start.
    pub key_grenade: bool,
    /// A slow motion key is down, so holding it toggles once: the global
    /// `key_alt`, `false` at a level start.
    pub key_alt: bool,
    /// The gun the local player held before the last weapon switch,
    /// `last_gun_b4_psi`: -1 where it is declared; Q switches back
    /// to it.
    pub last_gun_b4_psi: f64,
    /// `weapon_slot_order`: the weapon slots in the order the local player
    /// last chose them, at most 20; `[0]` where it is declared, kept by
    /// `remember_slot` and read by Q.
    pub weapon_slot_order: Vec<f64>,
    /// The setting `Q_KEY_ACTION`: 1 makes Q go through the last chosen
    /// slots, anything else swaps with [`State::last_gun_b4_psi`].
    pub q_key_action: f64,
    /// Position of the cursor clip `myCursor` on the stage.
    pub cursor_position: (f64, f64),
    /// Vehicle the local player grabbed last in multiplayer,
    /// `mp_last_linked`.
    pub mp_last_linked: f64,
    /// Door each surface link follows, `surf_lnk_to`; the links
    /// `surf_lnk` are pushed with it.
    pub surf_lnk_to: Vec<f64>,
    /// Loop variable `n2` of the barrel loop and `hurt_barrel`.
    pub n2: f64,
    /// Loop variable `i6` where it is not declared with `let`.
    pub i6: f64,
    /// Loop variable `is2` of the shield grenades in
    /// `physics_explosion_no_sprite`.
    pub is2: f64,
    /// `allow`: no shield grenade covers the atom.
    pub allow: bool,
    /// `expl_hurt_full`: an explosion hurts its own team, set around a
    /// barrel's explosion.
    pub expl_hurt_full: bool,
    /// `dist_to_face`: 600 where it is declared.
    pub dist_to_face: f64,
    /// `ALLOW_LIGHT_BREAK`: `true` where it is declared.
    pub allow_light_break: bool,
    /// Lamp count, `lampstotal`.
    pub lampstotal: f64,
    /// Power of each lamp, `lamps_power2`; a lamp that is out has 0.
    pub lamps_power2: crate::number_array::NumberArray,
    /// Horizontal position of each lamp, `lamps_x`.
    pub lamps_x: Vec<f64>,
    /// Vertical position of each lamp, `lamps_y`.
    pub lamps_y: Vec<f64>,
    /// Shield grenade count, `shnades_total`.
    pub shnades_total: f64,
    /// Shield grenades, `shnades`.
    pub shnades: Vec<Shnade>,
    /// The globals only `bullet_logic` and its callees use.
    pub bullet_logic: crate::bullet_logic::globals::BulletGlobals,
    /// The red screen edges `stage["pb"+n]`.
    pub screen_edges: crate::screen_edges::ScreenEdges,
    /// The cursor clip `myCursor` and its crosshair lines.
    pub crosshair: crate::crosshair::Crosshair,
    /// The globals of `handle_respawn_and_level_end` and its callees that no
    /// other field holds.
    pub respawn: crate::respawn::Respawn,
    /// Flash `TOOLTIPS`, a setting: `true` where it is declared, set from
    /// the settings menu; a [`State::default`] has it `false`.
    pub tooltips: bool,
    /// The cursor's tooltip and its globals.
    pub tooltip: crate::tooltip::Tooltip,
    /// The chat lines and their loop's globals.
    pub chat: crate::chat::Chat,
    /// The flakes of snow or rain and the globals of `think_of_flakes`.
    pub flakes: crate::flakes::Flakes,
    /// The hint bar and its globals.
    pub hint: crate::hint::Hint,
    /// The globals `x3` and `y3` of the vehicle kinds' logic.
    pub vehicle_kinds: crate::vehicle_kinds::VehicleKinds,
    /// The looping sounds of `update_gravitator_vol`.
    pub sound_mix: crate::gravitator_sound::SoundMix,
    /// The loading of the sound library, an input
    /// ([`crate::sound_library::SoundLibrary`]).
    pub sound_library: crate::sound_library::SoundLibrary,
    /// `talkerch`, the channel of the triggers' voice lines.
    pub talkerch: crate::sound_library::TalkerChannel,
    /// The hit sounds of `damage_sound_logic`.
    pub hit_sound: crate::hit_sound::HitSounds,
    /// The globals of the frame's last statements.
    pub frame_close: crate::frame_close::FrameClose,
    /// The in-level menu and the panels around it.
    pub esc_menu: crate::esc_menu::EscMenu,
    /// The quick saves and their keys' variables.
    pub quick_save: crate::quick_save::QuickSave,
    /// The chat input's globals.
    pub chat_input: crate::chat_input::ChatInput,
    /// `render_frame_starts`, a top-level `let` of the page: the start of
    /// each drawing of the last second, which the frame counter shows and
    /// a trigger action reads.
    pub render_frame_starts: VecDeque<f64>,
    /// The global `current_song` and the intervals of `custom_song_play`.
    pub song_player: crate::custom_song::SongPlayer,
    /// `cached_maps`: the maps the page holds, by name (the campaign's
    /// levels), which `goto_map` takes without a request. An array with
    /// named properties only: its texts are the host's, as the page's
    /// script gives them.
    pub cached_maps: Vec<(String, String)>,
    /// `next_map_temp`: the name `goto_map` was last given, `None` for
    /// `undefined` where it is declared.
    pub next_map_temp: Option<String>,
    /// The custom maps already rated in this page, by the name
    /// `next_map_temp` had (the object the page declares empty, whose
    /// keys a level start of a forced custom map sets to `true`).
    pub rated_custom_maps: alloc::collections::BTreeSet<String>,
    /// `chat_lastid`: the last chat line of the match seen, -1 for none.
    pub chat_lastid: f64,
    /// The globals of the main timeline's frame change and its callees.
    pub main_timeline: crate::main_timeline::MainTimeline,
    /// Damage the local player made, `fun_damage_made`, Flash
    /// `FUN_DAMAGE_MADE`: 0 where it is declared.
    pub fun_damage_made: f64,
    /// Damage the local player took, `fun_damage_taken`, Flash
    /// `FUN_DAMAGE_TAKEN`: 0 where it is declared.
    pub fun_damage_taken: f64,
    /// Headshots the local player made, `fun_headshots_made`, Flash
    /// `FUN_HEADSHOTS_MADE`: 0 where it is declared.
    pub fun_headshots_made: f64,
    /// Projectiles of the local player that hit, `fun_nice_bullets`,
    /// Flash `FUN_NICE_BULLETS`: 0 where it is declared.
    pub fun_nice_bullets: f64,
    /// `weapon_penetration_factor`, Flash `weapon_penetration_factor`: how
    /// far a bullet goes through a wall; 0 where it is declared, 1 at each
    /// level start, set by a trigger action.
    pub weapon_penetration_factor: f64,
    /// `trigger_projectile_power`, Flash `TRIGGER_PROJECTILE_POWER`: the
    /// power of the projectile that runs a door's `onshot` trigger; -1
    /// where it is declared, read by trigger actions.
    pub trigger_projectile_power: f64,
    /// `possible_bullet_data`: where other players' projectiles were
    /// in the last 3 seconds, filled by `register_possible_bullet` and
    /// read by `is_bullet_here_possible`; emptied at each level start.
    pub possible_bullet_data: Vec<PossibleBullet>,
    /// The global `mcc`: the character a teleport grenade moves;
    /// `None` until set.
    pub mcc: Option<Subject>,
    /// `interpolated_decors`, the Set of clips the frame loop
    /// interpolates with the atoms and then empties: the decorations
    /// case 300 follows a gun with, by index, in the order they were
    /// added, each once.
    pub interpolated_decors: Vec<f64>,
    /// Loop variable `a_int` of the flare loops of `turn_off_lamp` and
    /// `turn_on_lamp`.
    pub a_int: f64,
    /// `optimalupd`: the light map is redrawn when a lamp breaks; `true`
    /// where it is declared and at each level load, `false` once a redraw
    /// took too long or with light physics; a [`State::default`] has it
    /// `false`.
    pub optimalupd: bool,
    /// `naive_hit_confirmation`: the server takes every hit; `false`
    /// where it is declared and at each level start, `true` when the
    /// map loader finds a mark named `naive_hit_confirmation`; read by
    /// `is_bullet_here_possible`.
    pub naive_hit_confirmation: bool,
    /// The anti-tamper copies `vc_cache`, one hash per protected value
    /// (see [`crate::var_change_cache::store_protected_values`]).
    pub vc_cache: Vec<crate::var_change_cache::CachedValue>,
    /// The salt of the text hashes, `vs_salt`: a digit drawn when the
    /// script loads.
    pub vs_salt: f64,
    /// Scale and position of the `game` clip's parent, `game.parent`.
    pub game_parent: crate::var_change_cache::ClipPlacement,
    /// `KINETIC_MODULE_ENABLED`.
    pub kinetic_module_enabled: bool,
    /// `mp_let_alive_players_hear_dead`.
    pub mp_let_alive_players_hear_dead: bool,
    /// `mp_allow_leaderboard_details`.
    pub mp_allow_leaderboard_details: bool,
    /// `GUEST_ACCESS`.
    pub guest_access: bool,
    /// The login of the saved account, `def_login`.
    pub def_login: String,
    /// The multiplayer room's name, `MP_room_name`.
    pub mp_room_name: String,
    /// `user_says_id`: who said the line that ran the chat trigger;
    /// `undefined` where it is declared, set only by `user_says`, which
    /// the chat calls and this crate does not translate.
    pub user_says_id: crate::level_variables::VariableValue,
    /// `user_says_text`: the line that ran the chat trigger;
    /// `undefined` where it is declared, set only by `user_says`.
    pub user_says_text: crate::level_variables::VariableValue,
    /// `lightmap_cache` holds a bitmap: the finished light map kept for the
    /// map text in
    /// [`crate::map_load::lighting::LightMap::lightmap_cache_key`], which a
    /// redraw that does not use it lets go.
    pub lightmap_cache: bool,
    /// The light map's bitmaps, sprites and cache key, globals the loader
    /// makes and a lamp switched on or off redraws from.
    pub light_map: crate::map_load::lighting::LightMap,
    /// `color_filter`, the implicit global the color filter cases make:
    /// `undefined` (`None`) until one runs.
    pub color_filter: Option<crate::trigger::filters::ColorFilter>,
    /// The multiplayer map's name, `MP_map_name`.
    pub mp_map_name: String,
    /// The debug switch of the menus, `main_debug_mode`.
    pub main_debug_mode: bool,
}

/// One entry of [`State::possible_bullet_data`]:
/// `{x, y, currentFrame, master, timer}`.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PossibleBullet {
    /// The projectile's `x`.
    pub position_horizontal: f64,
    /// The projectile's `y`.
    pub position_vertical: f64,
    /// The projectile's `currentFrame`.
    pub current_frame: f64,
    /// The projectile's owner, `master`.
    pub master: f64,
    /// `getTimer()` when it was registered.
    pub timer: f64,
}

/// A shield grenade's fields that an explosion reads.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Shnade {
    /// Slot in use.
    pub io: bool,
    /// Horizontal position, the property `x`.
    pub position_horizontal: f64,
    /// Vertical position, the property `y`.
    pub position_vertical: f64,
    /// Radius of the shield, `radius`.
    pub radius: f64,
    /// Index of the grenade projectile that made the shield,
    /// `parentish`.
    pub parentish: f64,
}

/// The key of the match details' co-op state.
const MATCH_COOP_STATE: &str = "coop_state";

/// The co-op state while a round is played, `match_playing`.
const MATCH_PLAYING: f64 = 0.0;

impl State {
    /// The global `mp_gamestate`, a getter: the match's co-op state in a
    /// match with details (NaN where that is no number, which no strict
    /// comparison with a number matches), else `match_playing`, 0. Its
    /// setter does nothing.
    #[must_use]
    pub fn mp_gamestate(&self) -> f64 {
        match &self.multiplayer.match_details {
            Some(details) if self.mp_mode => match details.get(MATCH_COOP_STATE) {
                crate::map_load::first_pass::skin_properties::SkinValue::Number(state) => *state,
                crate::map_load::first_pass::skin_properties::SkinValue::Undefined
                | crate::map_load::first_pass::skin_properties::SkinValue::Null
                | crate::map_load::first_pass::skin_properties::SkinValue::Boolean(_)
                | crate::map_load::first_pass::skin_properties::SkinValue::Text(_)
                | crate::map_load::first_pass::skin_properties::SkinValue::Array(_)
                | crate::map_load::first_pass::skin_properties::SkinValue::Object(_) => f64::NAN,
            },
            Some(_) | None => MATCH_PLAYING,
        }
    }

    pub(crate) fn random(&mut self) -> Option<f64> {
        self.draws.pop_front()
    }
    /// The next `performance.now()` value, `None` when the caller supplied
    /// none.
    pub(crate) fn performance_now(&mut self) -> Option<f64> {
        self.performance_reads.pop_front()
    }
}

/// `Math.min(first, second)` ([`pb2_js_number::js_min`]): the x64 default
/// NaN where either is NaN, whatever NaN came in (`minOfNaNFirst`,
/// `maxOfNaN` and `optimizedMin` of `tools/oracle/nan-bits.ts`, and a heal
/// of `parseFloat` of a text, in target/custom-trigger49), -0 below +0.
pub(crate) fn js_min(first: f64, second: f64) -> f64 {
    pb2_js_number::js_min(first, second)
}
/// `Math.max(first, second)` ([`pb2_js_number::js_max`]): NaN where either
/// is NaN, +0 above -0.
pub(crate) fn js_max(first: f64, second: f64) -> f64 {
    pb2_js_number::js_max(first, second)
}

/// Contact parameters including the source's writable argument slots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    /// Index of the character.
    pub player_index: f64,
    /// Left boundary.
    pub left: f64,
    /// Right boundary.
    pub right: f64,
    /// Top boundary.
    pub top: f64,
    /// Bottom boundary.
    pub bottom: f64,
    /// Computed horizontal extent.
    pub width: f64,
    /// Computed vertical extent.
    pub height: f64,
    /// Enable positional correction.
    pub resolve_contact: bool,
    /// Horizontal surface velocity.
    pub surface_horizontal: f64,
    /// Vertical surface velocity.
    pub surface_vertical: f64,
}

/// Resolve the contact of the character in slot `character` of `mens`,
/// the original's `mc`, with one box; `contact.player_index` is the
/// original's `i`, which every caller passes as `mc.idd`. `clock` is
/// passed to [`hurt`], and is the `getTimer()` of
/// [`crate::badge::inc_badge`] at the wall jump. Missing characters,
/// atoms, geometry or random draws return `None`.
#[expect(
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::float_cmp,
    clippy::manual_midpoint,
    clippy::unnecessary_semicolon,
    clippy::assign_op_pattern,
    reason = "Preserve original nested tests, exact comparisons and assignment order"
)]
pub fn collision(
    state: &mut State,
    world: &mut World,
    character: usize,
    contact: &mut Contact,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let mut player = world.mens.get_mut(character)?;
    contact.width = contact.right - contact.left;
    contact.height = contact.bottom - contact.top;
    if !player.inwater {
        if player.position_horizontal >= contact.left + 1.0 {
            if player.position_horizontal <= contact.right - 1.0 {
                if player.position_vertical
                    >= contact.bottom
                        - state.sitmax * player.scale_number(&state.level_variables.arrays)
                {
                    if player.position_vertical
                        <= contact.bottom
                            + player.sit
                                * state.sitmax
                                * player.scale_number(&state.level_variables.arrays)
                    {
                        state.hup = true;
                    }
                }
            }
        }
        if player.sit != 0.0 {
            if player.position_horizontal >= contact.left {
                if player.position_horizontal <= contact.right {
                    if player.position_vertical >= contact.bottom - 5.0 {
                        if player.position_vertical <= contact.bottom + 5.0 {
                            state.ok = true;
                        }
                    }
                }
            }
        }
    }
    if state.mp_mode {
        if player.tox > 0.0 {
            contact.right += player.tox * state.gspeed2 * 2.0;
        }
        if player.tox < 0.0 {
            contact.left += player.tox * state.gspeed2 * 2.0;
        }
        if player.toy > 0.0 {
            contact.bottom += player.toy * state.gspeed2 * 2.0;
        }
        if player.toy < 0.0 {
            contact.top += player.toy * state.gspeed2 * 2.0;
        }
    } else {
        if contact.player_index == state.mp_myid {
            contact.surface_horizontal *= state.gspeed / state.gspeed2;
            contact.surface_vertical *= state.gspeed / state.gspeed2;
        }
    }
    if player.position_horizontal >= contact.left {
        if player.position_horizontal <= contact.right {
            if player.position_vertical >= contact.top {
                if player.position_vertical <= contact.bottom {
                    state.ok2 = true;
                    if player.position_vertical < contact.top + 42.0 {
                        state.horizontal_contact = 0.0;
                        state.vertical_contact = 1.0;
                        if player.position_horizontal
                            < contact.left
                                + state.player_width
                                    * player.scale_number(&state.level_variables.arrays)
                            || player.position_horizontal
                                > contact.right
                                    - state.player_width
                                        * player.scale_number(&state.level_variables.arrays)
                        {
                            if player.position_horizontal > (contact.left + contact.right) / 2.0 {
                                if !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        - state.player_width
                                            * player.scale_number(&state.level_variables.arrays)
                                        - 5.0,
                                    contact.top
                                        - 75.0 * player.scale_number(&state.level_variables.arrays),
                                    &mut state.tracep,
                                )? || !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        - state.player_width
                                            * player.scale_number(&state.level_variables.arrays)
                                        - 5.0,
                                    contact.top
                                        - 35.0 * player.scale_number(&state.level_variables.arrays),
                                    &mut state.tracep,
                                )? {
                                    state.horizontal_contact = -1.0;
                                    state.vertical_contact = 0.0;
                                }
                            } else {
                                if !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        + state.player_width
                                            * player.scale_number(&state.level_variables.arrays)
                                        + 5.0,
                                    contact.top
                                        - 75.0 * player.scale_number(&state.level_variables.arrays),
                                    &mut state.tracep,
                                )? || !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        + state.player_width
                                            * player.scale_number(&state.level_variables.arrays)
                                        + 5.0,
                                    contact.top
                                        - 35.0 * player.scale_number(&state.level_variables.arrays),
                                    &mut state.tracep,
                                )? {
                                    state.horizontal_contact = 1.0;
                                    state.vertical_contact = 0.0;
                                }
                            }
                        }
                        if state.vertical_contact != 0.0 {
                            if player.position_vertical
                                > contact.top
                                    + 15.0 * player.scale_number(&state.level_variables.arrays)
                            {
                                player.tox *= 0.8;
                            }
                        }
                    } else {
                        if player.position_vertical
                            > contact.bottom
                                - 100.0 * player.scale_number(&state.level_variables.arrays)
                        {
                            state.horizontal_contact = 0.0;
                            state.vertical_contact = -1.0;
                            if player.position_horizontal
                                > contact.right
                                    - 20.0 * player.scale_number(&state.level_variables.arrays)
                            {
                                state.horizontal_contact = -1.0;
                                state.vertical_contact = 0.0;
                            }
                            if player.position_horizontal
                                < contact.left
                                    + 20.0 * player.scale_number(&state.level_variables.arrays)
                            {
                                state.horizontal_contact = 1.0;
                                state.vertical_contact = 0.0;
                            }
                        } else {
                            if contact.width > contact.height {
                                state.vertical_contact = contact.top + contact.height * 0.5;
                                contact.height = contact.height * 0.5;
                                state.horizontal_contact = js_max(
                                    contact.left + contact.height,
                                    js_min(
                                        contact.right - contact.height,
                                        player.position_horizontal - player.tox * state.gspeed,
                                    ),
                                );
                            } else {
                                state.horizontal_contact = contact.left + contact.width * 0.5;
                                contact.width = contact.width * 0.5;
                                state.vertical_contact = js_max(
                                    contact.top + contact.width,
                                    js_min(
                                        contact.bottom - contact.width,
                                        player.position_vertical
                                            - 41.0
                                                * player
                                                    .scale_number(&state.level_variables.arrays)
                                            - player.toy * state.gspeed,
                                    ),
                                );
                            }
                            state.horizontal_contact = state.horizontal_contact
                                - (player.position_horizontal - player.tox * state.gspeed);
                            state.vertical_contact = state.vertical_contact
                                - (player.position_vertical
                                    - 41.0 * player.scale_number(&state.level_variables.arrays)
                                    - player.toy * state.gspeed);
                        }
                    }
                    if math_abs(state.horizontal_contact) > math_abs(state.vertical_contact) {
                        if state.fall_impact_stability {
                            if math_abs(player.tox - contact.surface_horizontal)
                                > 14.0 * player.mobility * state.fall_impact_height
                            {
                                player.stability -=
                                    math_abs(player.tox - contact.surface_horizontal) * 0.2;
                            }
                        }
                        if math_abs(player.tox - contact.surface_horizontal)
                            * state.global_fall_sensitivity_mult
                            > 17.0
                        {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::BodyFall,
                                player.position_horizontal,
                                player.position_vertical,
                            )?;
                            if !state.mp_mode
                                || state.mp_myid == contact.player_index && !state.mp_spectator
                                || !player.isplayer
                            {
                                state.effcolor = Some(contact.player_index);
                                if state.horizontal_contact > 0.0 {
                                    let origin_horizontal = player.position_horizontal + 20.0;
                                    let origin_vertical =
                                        player.position_vertical - state.random()? * 80.0;
                                    let speed_horizontal = -3.0 + state.random()? * 6.0;
                                    let speed_vertical = -3.0 + state.random()? * 6.0;
                                    let sync = crate::flow::FlowSync::from_flag(
                                        state.mp_myid == contact.player_index,
                                    );
                                    crate::flow::flow_at(
                                        state,
                                        world,
                                        events,
                                        (origin_horizontal, origin_vertical),
                                        0.0,
                                        (speed_horizontal, speed_vertical),
                                        5.0,
                                        sync,
                                    )?;
                                    player = world.mens.get_mut(character)?;
                                } else {
                                    let origin_horizontal = player.position_horizontal - 20.0;
                                    let origin_vertical =
                                        player.position_vertical - state.random()? * 80.0;
                                    let speed_horizontal = -3.0 + state.random()? * 6.0;
                                    let speed_vertical = -3.0 + state.random()? * 6.0;
                                    let sync = crate::flow::FlowSync::from_flag(
                                        state.mp_myid == contact.player_index,
                                    );
                                    crate::flow::flow_at(
                                        state,
                                        world,
                                        events,
                                        (origin_horizontal, origin_vertical),
                                        0.0,
                                        (speed_horizontal, speed_vertical),
                                        5.0,
                                        sync,
                                    )?;
                                    player = world.mens.get_mut(character)?;
                                }
                                if state.mp_mode
                                    && (state.game_mode == FIRST_REDUCED_MODE
                                        || state.game_mode == SECOND_REDUCED_MODE)
                                {
                                    player.hea -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.1
                                            * state.global_fall_damage_mult;
                                    player.hp_body -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.05
                                            * state.global_fall_damage_mult
                                            * state.global_fall_damage_mult_limbs;
                                    player.hp_legs -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.05
                                            * state.global_fall_damage_mult
                                            * state.global_fall_damage_mult_limbs;
                                } else {
                                    player.hea -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.2
                                            * state.global_fall_damage_mult;
                                    player.hp_body -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.1
                                            * state.global_fall_damage_mult
                                            * state.global_fall_damage_mult_limbs;
                                    player.hp_legs -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.1
                                            * state.global_fall_damage_mult
                                            * state.global_fall_damage_mult_limbs;
                                }
                                player.lastshot = Hit::Number(state.body_hit);
                                player.lastshotbygun =
                                    crate::last_shot_by_gun::LastShotByGun::Number(state.wall_hit);
                                if contact.player_index == state.mp_myid {
                                    let power =
                                        math_pow2(player.tox - contact.surface_horizontal) * 0.1;
                                    crate::hurt_feedback::hurt_my_player(
                                        state,
                                        world,
                                        events,
                                        (state.horizontal_contact, 0.0),
                                        power,
                                    )?;
                                }
                                hurt(
                                    state,
                                    world,
                                    events,
                                    contact.player_index,
                                    DEFAULT_HURT_POWER,
                                    clock,
                                )?;
                                player = world.mens.get_mut(character)?;
                            }
                        }
                        if player.hea > 0.0 {
                            if player.act_movey == -1.0
                                && contact.bottom > player.position_vertical + 30.0
                                && (contact.player_index != state.mp_myid && player.isplayer
                                    || contact.player_index == state.mp_myid
                                        && (state.horizontal_contact > 0.0
                                            && player.act_movex != 1.0
                                            || state.horizontal_contact < 0.0
                                                && player.act_movex != -1.0))
                                && math_abs(player.tox - contact.surface_horizontal) > 6.0
                                && math_abs(player.tox - contact.surface_horizontal) < 16.0
                                && player.toy - contact.surface_vertical > -8.0
                                && player.toy - contact.surface_vertical < 4.0
                            {
                                if state.horizontal_contact < 0.0
                                    && player.position_horizontal
                                        > (contact.left + contact.right) / 2.0
                                {
                                    player.tox =
                                        7.0 * player.jump_scale + contact.surface_horizontal;
                                } else {
                                    player.tox =
                                        -7.0 * player.jump_scale + contact.surface_horizontal;
                                }
                                player.toy = js_min(
                                    (contact.surface_vertical - 14.0 * player.jump_scale) * 0.5,
                                    player.toy,
                                );
                                if contact.player_index == state.mp_myid {
                                    crate::badge::inc_badge(state, events, clock, 20.0)?;
                                }
                                let leg = player.b_leg1;
                                let target = (
                                    player.position_horizontal
                                        - player.tox * 2.0
                                        - 5.0 * player.scale_number(&state.level_variables.arrays),
                                    player.position_vertical,
                                );
                                turn_bone(state, world, leg, target, character, 1.0)?;
                                player = world.mens.get_mut(character)?;
                                let leg = player.b_leg2;
                                let target = (
                                    player.position_horizontal - player.tox * 2.0
                                        + 5.0 * player.scale_number(&state.level_variables.arrays),
                                    player.position_vertical,
                                );
                                turn_bone(state, world, leg, target, character, 1.0)?;
                            } else {
                                if math_abs(player.tox - contact.surface_horizontal) < 4.0 {
                                    player.tox = contact.surface_horizontal;
                                } else {
                                    player.toy =
                                        (contact.surface_vertical + player.toy * 9.0) * 0.1;
                                }
                                if state.horizontal_contact < 0.0 {
                                    if contact.resolve_contact {
                                        player.position_horizontal = contact.right + 1.0;
                                    }
                                    if contact.resolve_contact {
                                        if player.tox < 0.0 {
                                            player.tox = 0.0;
                                        }
                                    }
                                    player.tox +=
                                        math_abs(player.tox - contact.surface_horizontal) * 0.25;
                                } else {
                                    if contact.resolve_contact {
                                        player.position_horizontal = contact.left - 1.0;
                                    }
                                    if contact.resolve_contact {
                                        if player.tox > 0.0 {
                                            player.tox = 0.0;
                                        }
                                    }
                                    player.tox -=
                                        math_abs(player.tox - contact.surface_horizontal) * 0.25;
                                }
                            }
                            if contact.resolve_contact {
                                if state.horizontal_contact < 0.0 {
                                    state.rx = 1.0;
                                } else {
                                    state.retux = 1.0;
                                }
                            }
                        }
                    } else {
                        if state.fall_impact_stability {
                            if state.vertical_contact < 0.0 {
                                if math_abs(player.toy - contact.surface_vertical)
                                    > 12.0 * state.fall_impact_height
                                {
                                    player.stability -=
                                        math_abs(player.toy - contact.surface_vertical) * 0.2;
                                }
                            } else {
                                if math_abs(player.toy - contact.surface_vertical)
                                    > 17.0 * state.fall_impact_height
                                {
                                    player.stability -=
                                        math_abs(player.toy - contact.surface_vertical) * 0.05;
                                }
                            }
                        }
                        if math_abs(player.toy - contact.surface_vertical)
                            * state.global_fall_sensitivity_mult
                            > 17.0
                        {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::BodyFall,
                                player.position_horizontal,
                                player.position_vertical,
                            )?;
                            if !state.mp_mode
                                || state.mp_myid == contact.player_index && !state.mp_spectator
                                || !player.isplayer
                            {
                                state.effcolor = Some(contact.player_index);
                                if state.vertical_contact < 0.0 {
                                    let origin_horizontal =
                                        player.position_horizontal - 20.0 + state.random()? * 40.0;
                                    let origin_vertical = player.position_vertical - 80.0;
                                    let speed_horizontal = -3.0 + state.random()? * 6.0;
                                    let speed_vertical = -3.0 + state.random()? * 6.0;
                                    let sync = crate::flow::FlowSync::from_flag(
                                        state.mp_myid == contact.player_index,
                                    );
                                    crate::flow::flow_at(
                                        state,
                                        world,
                                        events,
                                        (origin_horizontal, origin_vertical),
                                        0.0,
                                        (speed_horizontal, speed_vertical),
                                        5.0,
                                        sync,
                                    )?;
                                    player = world.mens.get_mut(character)?;
                                } else {
                                    let origin_horizontal =
                                        player.position_horizontal - 20.0 + state.random()? * 40.0;
                                    let origin_vertical = player.position_vertical - 10.0;
                                    let speed_horizontal = -3.0 + state.random()? * 6.0;
                                    let speed_vertical = -3.0 + state.random()? * 6.0;
                                    let sync = crate::flow::FlowSync::from_flag(
                                        state.mp_myid == contact.player_index,
                                    );
                                    crate::flow::flow_at(
                                        state,
                                        world,
                                        events,
                                        (origin_horizontal, origin_vertical),
                                        0.0,
                                        (speed_horizontal, speed_vertical),
                                        5.0,
                                        sync,
                                    )?;
                                    player = world.mens.get_mut(character)?;
                                }
                                if state.vertical_contact > 0.0 {
                                    if state.mp_mode
                                        && (state.game_mode == FIRST_REDUCED_MODE
                                            || state.game_mode == SECOND_REDUCED_MODE)
                                    {
                                        player.hp_legs -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.05
                                                * state.global_fall_damage_mult
                                                * state.global_fall_damage_mult_limbs;
                                        player.hea -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.1
                                                * state.global_fall_damage_mult;
                                    } else {
                                        player.hp_legs -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.1
                                                * state.global_fall_damage_mult
                                                * state.global_fall_damage_mult_limbs;
                                        player.hea -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.2
                                                * state.global_fall_damage_mult;
                                    }
                                } else {
                                    if state.mp_mode
                                        && (state.game_mode == FIRST_REDUCED_MODE
                                            || state.game_mode == SECOND_REDUCED_MODE)
                                    {
                                        player.hp_head -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.05
                                                * state.global_fall_damage_mult
                                                * state.global_fall_damage_mult_limbs;
                                        player.hea -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.1
                                                * state.global_fall_damage_mult;
                                    } else {
                                        player.hp_head -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.1
                                                * state.global_fall_damage_mult
                                                * state.global_fall_damage_mult_limbs;
                                        player.hea -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.2
                                                * state.global_fall_damage_mult;
                                    }
                                }
                                player.lastshot = Hit::Number(state.body_hit);
                                player.lastshotbygun =
                                    crate::last_shot_by_gun::LastShotByGun::Number(state.wall_hit);
                                if contact.player_index == state.mp_myid {
                                    let power =
                                        math_pow2(player.toy - contact.surface_vertical) * 0.1;
                                    crate::hurt_feedback::hurt_my_player(
                                        state,
                                        world,
                                        events,
                                        (0.0, state.vertical_contact),
                                        power,
                                    )?;
                                }
                            }
                            hurt(
                                state,
                                world,
                                events,
                                contact.player_index,
                                DEFAULT_HURT_POWER,
                                clock,
                            )?;
                            player = world.mens.get_mut(character)?;
                        }
                        if player.hea > 0.0 {
                            if !player.stand {
                                player.tox += (contact.surface_horizontal / 6.0
                                    - player.tox
                                        / 6.0
                                        / player.scale_number(&state.level_variables.arrays))
                                    * state.thispulspeed
                                    * player.scale_number(&state.level_variables.arrays);
                                if player.tox
                                    > contact.surface_horizontal
                                        + 1.5
                                            * state.thispulspeed
                                            * player.scale_number(&state.level_variables.arrays)
                                {
                                    player.tox -= 1.5
                                        * state.thispulspeed
                                        * player.scale_number(&state.level_variables.arrays);
                                } else {
                                    if player.tox
                                        < contact.surface_horizontal
                                            - 1.5
                                                * state.thispulspeed
                                                * player.scale_number(&state.level_variables.arrays)
                                    {
                                        player.tox += 1.5
                                            * state.thispulspeed
                                            * player.scale_number(&state.level_variables.arrays);
                                    } else {
                                        player.tox = contact.surface_horizontal;
                                    }
                                }
                            }
                            if state.vertical_contact < 0.0 {
                                if contact.resolve_contact {
                                    if player.toy < 0.0 {
                                        player.toy = 0.0;
                                    }
                                }
                                player.toy += (math_abs(player.toy - contact.surface_vertical)
                                    + contact.surface_vertical)
                                    * 0.25;
                                state.ok = true;
                                if contact.resolve_contact {
                                    player.position_vertical = contact.bottom + 2.0;
                                }
                            } else {
                                if contact.resolve_contact {
                                    if contact.surface_vertical < 0.0 {
                                        player.toy = (contact.surface_vertical + player.toy) * 0.5
                                            + state.gravity;
                                    } else {
                                        player.toy = contact.surface_vertical;
                                    }
                                }
                                player.stand = true;
                                if state.retuy != 1.0 {
                                    if contact.resolve_contact {
                                        player.position_vertical = contact.top + 1.0;
                                    }
                                }
                            }
                            if contact.resolve_contact {
                                if state.vertical_contact < 0.0 {
                                    state.retuy = 1.0;
                                } else {
                                    state.ry = 1.0;
                                }
                            }
                        }
                    };
                }
            }
        }
    }
    Some(())
}
