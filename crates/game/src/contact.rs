//! Player contacts with moving and static world boxes.
use crate::atom::World;
use crate::bone::turn_bone;
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::physics::{math_abs, math_pow2};
use crate::region::UseTarget;
use crate::script_value::ScriptValue;
use crate::spatial::{Door, SpatialIndex};
use alloc::{collections::VecDeque, string::String, vec::Vec};

/// Original: `$ММ.$IсОeо`, game/scripts/libs/flash.js:37–37
pub(crate) const FIRST_REDUCED_MODE: f64 = 1.0;
/// Original: `$ММ.$eHTНT`, game/scripts/libs/flash.js:39–39
pub(crate) const SECOND_REDUCED_MODE: f64 = 3.0;

/// The `lastshot` property: a string or a number.
///
/// The spawn function sets it to the empty string `$0OрТ`
/// (frame2.js:7616; `$0OрТ=''` in game/_strings.js:1), and every
/// later write stores a region number (frame2.js:5391, 23854, 23996,
/// 24780, 32491, 35932–35974, 36329; the regions are numbers declared at
/// 4797–4800).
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

/// A step of `spawn_player_immediately` (frame2.js:24126–24272) that
/// only the display carries out; [`crate::spawn::spawn_player_immediately`]
/// makes the writes the simulation reads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpawnStep {
    /// `gotoAndStop(3)` then `gotoAndStop(2)` of the clip of a character
    /// that was not spawned (frame2.js:24136–24137).
    Frames,
    /// The health bar's info text: hidden without `info` or with
    /// `SHOW_EXP_BAR` 1, else `info`'s text at alpha 0.75 for the local
    /// player and 0.5 for others (frame2.js:24140–24147).
    InfoText,
    /// The nick shown in the health bar (frame2.js:24162), after
    /// [`crate::spawn::update_team_color`].
    Nick,
    /// `update_player_color_sp` (`$0cТeо`, frame2.js:2654) with this skin:
    /// the part clips' filters.
    Skin(f64),
    /// `update_player_color_mp` (`$1loHе`, frame2.js:2786) when the
    /// palette is set, and the model frames of the legs, arms, toe, body
    /// and head clips, of the unbroken ones for the breakable parts
    /// (frame2.js:24215–24265), up to the first whose frame change throws
    /// ([`crate::part_clip::show_models`]).
    Models,
}

/// A list of lines of a character's voice (frame2.js:4183–4363).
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

/// A value of the global `LEVEL_END_FORCE` (`$AAсAр`, frame2.js:2391),
/// one of the texts of game/_strings.js.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LevelEnd {
    /// `""` (`$Аcle`): the level goes on.
    Continue,
    /// `"exit"` (`$е1cA`), the declared value.
    #[default]
    Exit,
    /// `"complete"` (`$c0еТ`).
    Complete,
    /// `"failed"` (`$соOO`).
    Failed,
    /// `"restart"` (`$АТОТ`).
    Restart,
    /// `"credits"` (`$Аo1O`).
    Credits,
}

/// Sound argument passed to the audio subsystem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sound {
    /// Impact against a wall or floor.
    BodyFall,
    /// Sound class `chat` (`$AAHoАc`), game/scripts/sounds.js:8.
    Chat,
    /// Sound class `badge_earned` (`$cМосТ`), game/scripts/sounds.js:9.
    BadgeEarned,
    /// Sound class `mission_done` (`$eIрoс`), game/scripts/sounds.js:11.
    MissionDone,
    /// Sound class `hint_appear` (`$ТТе0HТ`), game/scripts/sounds.js:19.
    HintAppear,
    /// Sound class `hint_disappear` (`$HoНAрI`), sounds.js:20.
    HintDisappear,
    /// Sound class `hit_dmg` (`$pсМНl`), sounds.js:148.
    HitDamage,
    /// Sound class `hit_dmg2` (`$pHеpe`), sounds.js:149.
    HitDamage2,
    /// Sound class `hit_dmg3` (`$ОoАоA`), sounds.js:150.
    HitDamage3,
    /// Sound class `hit_frag` (`$НоIрА`), sounds.js:151.
    HitFrag,
    /// Sound class `robo_step1`, game/scripts/sounds.js.
    RoboStep1,
    /// Sound class `robo_step2`, game/scripts/sounds.js.
    RoboStep2,
    /// Sound class `robo_step3`, game/scripts/sounds.js.
    RoboStep3,
    /// Sound class `robo_step4`, game/scripts/sounds.js.
    RoboStep4,
    /// Sound class `step1`, game/scripts/sounds.js.
    Step1,
    /// Sound class `step2`, game/scripts/sounds.js.
    Step2,
    /// Sound class `step3`, game/scripts/sounds.js.
    Step3,
    /// Sound class `step4`, game/scripts/sounds.js.
    Step4,
    /// Sound class `metal_hor`, game/scripts/sounds.js.
    MetalHor,
    /// Sound class `metal_ver1`, game/scripts/sounds.js.
    MetalVer1,
    /// Sound class `metal_ver2`, game/scripts/sounds.js.
    MetalVer2,
    /// Sound class `metal_ver3`, game/scripts/sounds.js.
    MetalVer3,
    /// Sound class `body0`, game/scripts/sounds.js.
    Body0,
    /// Sound class `body1`, game/scripts/sounds.js.
    Body1,
    /// Sound class `body2`, game/scripts/sounds.js.
    Body2,
    /// Sound class `body3`, game/scripts/sounds.js.
    Body3,
    /// Sound class `wea1`, game/scripts/sounds.js.
    Wea1,
    /// Sound class `wea2`, game/scripts/sounds.js.
    Wea2,
    /// Sound class `steel_hor`, game/scripts/sounds.js.
    SteelHor,
    /// Sound class `steel_low`, game/scripts/sounds.js.
    SteelLow,
    /// Sound class `steel_med`, game/scripts/sounds.js.
    SteelMed,
    /// Sound class `steel_hard`, game/scripts/sounds.js.
    SteelHard,
    /// Sound class `walker_step`, game/scripts/sounds.js.
    WalkerStep,
    /// Sound class `capsule_hit1`, game/scripts/sounds.js.
    CapsuleHit1,
    /// Sound class `capsule_hit2`, game/scripts/sounds.js.
    CapsuleHit2,
    /// Sound class `grenade_wet`, game/scripts/sounds.js.
    GrenadeWet,
    /// Sound class `grenade`, game/scripts/sounds.js.
    Grenade,
    /// Sound class `box_hor`, game/scripts/sounds.js.
    BoxHor,
    /// Sound class `box_ver1`, game/scripts/sounds.js.
    BoxVer1,
    /// Sound class `box_ver2`, game/scripts/sounds.js.
    BoxVer2,
    /// Sound class `box_ver3`, game/scripts/sounds.js.
    BoxVer3,
    /// Sound class `robo_bug_hit`, game/scripts/sounds.js.
    RoboBugHit,
    /// Sound class `t_switch2`, game/scripts/sounds.js:46.
    TSwitch2,
    /// Sound class `t_switch_denied`, game/scripts/sounds.js:47.
    TSwitchDenied,
    /// Sound class `nade_throw`, game/scripts/sounds.js:423.
    NadeThrow,
    /// The team switch sound `s_team_switch` (`$clpOA`), Flash
    /// MainTimeline.as:31307.
    TeamSwitch,
    /// The first psi blade swing `s_psi1` (`$leTOIМ`), Flash
    /// `sou_blade_swing1` (MainTimeline.as:43199).
    Psi1,
    /// The second psi blade swing `s_psi2` (`$lTсОIp`), Flash
    /// `sou_blade_swing2` (MainTimeline.as:43200).
    Psi2,
    /// The third psi blade swing `s_psi3` (`$MсТНсI`), Flash
    /// `sou_blade_swing3` (MainTimeline.as:43201).
    Psi3,
    /// Sound class `metal_gib`, game/scripts/sounds.js:70.
    MetalGib,
    /// Sound class `blood_leg_arm`, game/scripts/sounds.js:286.
    BloodLegArm,
    /// Sound class `blood_body`, game/scripts/sounds.js:284.
    BloodBody,
    /// Sound class `blood_body2`, game/scripts/sounds.js:285.
    BloodBody2,
    /// Sound class `blood_head`, game/scripts/sounds.js:282.
    BloodHead,
    /// Sound class `blood_head2`, game/scripts/sounds.js:283.
    BloodHead2,
    /// Sound class `fail_shot`, game/scripts/sounds.js:271.
    FailShot,
    /// Sound class `water_splash1`, game/scripts/sounds.js:276.
    WaterSplash1,
    /// Sound class `water_splash2`, game/scripts/sounds.js:277.
    WaterSplash2,
    /// Sound class `water_splash3`, game/scripts/sounds.js:278.
    WaterSplash3,
    /// Sound class `teleport_spawn`, game/scripts/sounds.js:106.
    TeleportSpawn,
    /// Sound class `wea_pickup`, game/scripts/sounds.js:298.
    WeaPickup,
    /// Sound class `beam1_rechargeB`, game/scripts/sounds.js:186.
    Beam1RechargeB,
    /// Sound class `beam5_rechargeB`, game/scripts/sounds.js:188.
    Beam5RechargeB,
    /// Sound class `rl_reload`, game/scripts/sounds.js:344.
    RlReload,
    /// Sound class `reload` (`$сеАcMе`), game/scripts/sounds.js:343.
    Reload,
    /// Sound class `wea_real_shotgun_r` (`$0АМoHl`), game/scripts/sounds.js:327.
    WeaRealShotgunR,
    /// Sound class `test_sound` (`$MpMOН`), game/scripts/sounds.js:17.
    TestSound,
    /// Sound class `glass1`, game/scripts/sounds.js:77.
    Glass1,
    /// Sound class `glass2`, game/scripts/sounds.js:78.
    Glass2,
    /// Sound class `barrel`, game/scripts/sounds.js:79.
    Barrel,
    /// Sound class `barrel2`, game/scripts/sounds.js:80.
    Barrel2,
    /// Sound class `explode_underwater`, game/scripts/sounds.js:424.
    ExplodeUnderwater,
    /// Sound class `grenade_act` (`$lOМclI`), game/scripts/sounds.js:422.
    GrenadeAct,
    /// Sound class `portnade_act2` (`$AHMpТM`), game/scripts/sounds.js:109.
    PortnadeAct2,
    /// Sound class `shnade_act` (`$IОMHcА`), game/scripts/sounds.js:111.
    ShnadeAct,
    /// Sound class `shnade_explode` (`$ТeоеHp`), game/scripts/sounds.js:112.
    ShnadeExplode,
    /// Sound class `shnade_hit` (`$lMMеМo`), game/scripts/sounds.js:113.
    ShnadeHit,
    /// Sound class `shnade_hit_low` (`$1OсpIO`), game/scripts/sounds.js:114.
    ShnadeHitLow,
    /// Sound class `shnade_offline` (`$сTclM`), game/scripts/sounds.js:115,
    /// at half volume (116).
    ShnadeOffline,
    /// Sound class `metal_hit` (`$о1А0M`), game/scripts/sounds.js:290.
    MetalHit,
    /// Sound class `blood_hit_sword` (`$IсlMр`), game/scripts/sounds.js:281.
    BloodHitSword,
    /// Sound class `blood_hit` (`$TсAMT`), game/scripts/sounds.js:280.
    BloodHit,
    /// Sound class `bounce_bullet` (`$МA1Alр`), game/scripts/sounds.js:118.
    BounceBullet,
    /// Sound class `explode_bfg` (`$AIlНTT`), game/scripts/sounds.js:341.
    ExplodeBfg,
    /// Sound class `plasma_explosion` (`$сAсНoe`), game/scripts/sounds.js:425.
    PlasmaExplosion,
    /// Sound class `robo_bug_jump` (`$АА0еНc`), game/scripts/sounds.js:25.
    RoboBugJump,
    /// Sound class `portnade_explode` (`$НОolОМ`), game/scripts/sounds.js:108.
    PortnadeExplode,
}

/// A display change of `hurt_nopain` (frame2.js:16273–16655) to the part
/// clips of a broken or mended limb: filters (`restore_limb_color`,
/// `$TlАcо`), frames, visibility and blood color transforms. Only the
/// display reads them; [`crate::limb_break::hurt_nopain`] makes the
/// writes the simulation reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimbChange {
    /// Broken legs: the middle parts' filters restored, the lower parts
    /// hidden, the middle parts at frame 30 in the blood color
    /// (frame2.js:16293–16303).
    LegsBroken,
    /// Mended legs: the lower parts shown, the middle parts' color reset
    /// (frame2.js:16348–16352).
    LegsMended,
    /// Broken arms: the lower parts' filters restored and at frame 20
    /// (frame2.js:16386–16390).
    ArmsBroken,
    /// The broken arms' lower parts in the blood color
    /// (frame2.js:16405–16406).
    ArmsBlood,
    /// Mended arms: the lower parts' color reset (frame2.js:16446–16447).
    ArmsMended,
    /// Broken body: the body's filters restored, the toe's blood shown,
    /// the body at frame 5 (frame2.js:16476, 16484–16485).
    BodyBroken,
    /// The broken body and the toe's blood in the blood color
    /// (frame2.js:16507–16508).
    BodyBlood,
    /// Mended body: the toe's blood hidden, the body's color reset
    /// (frame2.js:16555–16557).
    BodyMended,
    /// Broken head: its filters restored, frame 10 in the blood color
    /// (frame2.js:16583–16586).
    HeadBroken,
    /// Mended head: its color reset (frame2.js:16616).
    HeadMended,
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
    /// (frame2.js:3667, [`crate::positioned_sound::place_sound`]); the
    /// channel does not move on.
    SoundOnStrandedChannel(f64, f64),
    /// A `play_sound_full` on that slot: it stopped the slot's channel and
    /// threw when it wrote the master volume (frame2.js:3735).
    FullSoundOnStrandedChannel,
    /// A call of the trigger runner (game/scripts/actions.js).
    Trigger(crate::trigger::events::TriggerEvent),
    /// A hit of `hurt_my_player` (frame2.js:15584–15649): horizontal and
    /// vertical direction and damage, for the display; the edges it fades
    /// in are [`State::screen_edges`].
    HurtMyPlayer(f64, f64, f64),
    /// A beep of the low health warning (frame2.js:15664–15696).
    HpBeep(crate::hurt_feedback::HpBeep),
    /// Slot index and class of a new clip of [`crate::effect::effect`]:
    /// `ef[nextef]` added to `game` or `graphics_3d_front` by its class
    /// (frame2.js:6150–6590).
    EffectPlaced(f64, crate::effect::EffectClass),
    /// Slot index and new clip of [`crate::effect::effect`] once `effect`
    /// has set it up (frame2.js:6600–6664); a clip whose setup threw has
    /// only its [`Event::EffectPlaced`].
    Effect(f64, alloc::boxed::Box<crate::effect::EffectClip>),
    /// `$рНе01(i)` (frame2.js:32986–32993): the clip of this effect slot is
    /// hidden and leaves the display list; [`crate::effect::effect`]
    /// empties the slot.
    RemoveEffect(f64),
    /// Network message `RELIABLE_BARREL` of [`crate::barrel::hurt_barrel`]
    /// (frame2.js:17560–17567): barrel index, its health rounded up and
    /// at least 0, whether an explosion hurt it, and its position.
    SendBarrel(f64, f64, bool, f64, f64),
    /// The clip of this barrel index plays from this frame
    /// (`gotoAndPlay`, frame2.js:17573) or stops at it (`gotoAndStop`,
    /// 17675); display only.
    BarrelFrame(f64, f64, bool),
    /// Network message of `flow_at` (frame2.js:6684–6692): origin, kind,
    /// speed and drop count.
    SendFlow(f64, f64, f64, f64, f64, f64),
    /// `throwOnce` of an explosion's atom without a character
    /// (frame2.js:17293): the atom and its owner; only the error report
    /// reads it.
    ExplosionWithoutCharacter(f64, f64),
    /// `trace` of a wave on a character's atom number that names no atom
    /// (frame2.js:31106); debug output only.
    WaveWithoutAtom(f64),
    /// `MP_custom_events` of a bleeding hit on the local player
    /// (frame2.js:31340): its index, the atom's position, the flow's
    /// speed, the author and the damage.
    SendHurtFlow(f64, f64, f64, f64, f64, f64, f64),
    /// `damage_report` (`$орOeТ`, frame2.js:4387–4393): damage for the hit
    /// sound's accumulator, which only the sound reads.
    DamageReport(f64),
    /// `frag_report` (`$сpНеH`, frame2.js:4394): whether the victim was of
    /// the local player's team, and its index; display and sound only.
    FragReport(bool, f64),
    /// The clips of this barrel index take an interpolation sample at
    /// this time (`SetMCInterpolationDataRecursively`, frame2.js:41192);
    /// display only.
    SampleBarrelClips(f64, f64),
    /// Atom index and missing projectile owner from the reported message.
    ThrowOnce(f64, f64),
    /// Character index and a display step of
    /// [`crate::spawn::spawn_player_immediately`].
    SpawnDisplay(f64, SpawnStep),
    /// Character index and a display change of
    /// [`crate::limb_break::hurt_nopain`].
    LimbDisplay(f64, LimbChange),
    /// `gui.visible` of this character index (frame2.js:24168, 24175,
    /// 24183, 24195, 24198); display only.
    GuiVisible(f64, bool),
    /// Player index and health added by regeneration, for
    /// `include_regen_in_hp_limit` (frame2.js:2325–2333, owed).
    IncludeRegenInHpLimit(f64, f64),
    /// Character index, the voice list, the index into it and the
    /// character's `x` and `y` when it speaks, for `say` (frame2.js:6811),
    /// which plays the line unless the character spoke in the last 500 ms;
    /// it writes its own time stamp `$pсНoТ`, which nothing else reads,
    /// and the volumes `smod` and `smod2` from that place (6859–6860),
    /// which only sound code reads. The last value is the `getTimer()`
    /// `say` reads first (6813), read here in call order.
    Say(f64, VoiceList, f64, (f64, f64), f64),
    /// Debug output `trace("mp_x, mp_y glitch:", u, v, "[" + i + "]")`:
    /// both corrections and the player index.
    NetworkPositionGlitch(f64, f64, f64),
    /// Network message `RELIABLE_EXEC_TRIGGER` with the trigger and the
    /// region index (frame2.js:33788–33797).
    SendExecTrigger(UseTarget, f64),
    /// `spawn_level_logic_error_if_needed` with the message
    /// "Region <uid> starts non-existing timer" for this region index
    /// (frame2.js:33812), which only logs and shows the text.
    RegionTimerMissing(f64),
    /// `MP_custom_events+=";ss|"+mp_myid+"#"+tarx+"#"+tary`
    /// (frame2.js:33889): the local player started to fire at this point.
    AnnounceShot(f64, f64, f64),
    /// Debug output `trace(hunt+" is hunting target of player is out of
    /// player ids limit")` (frame2.js:33943).
    HuntOutOfRange(f64),
    /// `$OcОAp(region, frame)`: the button clip of this region index shows
    /// frame 2 (usable) or 3 (denied) (frame2.js:37847–37858); display only.
    RegionButton(f64, f64),
    /// Debug output `trace(text)` with one of the bot logic's fixed texts
    /// (game/_strings.js).
    DebugTrace(&'static str),
    /// The display part of `update_weps` (frame2.js:4953–5125): redraw the
    /// weapon bar of the local player, its slot and grenade clips and its
    /// height. [`crate::weapon_bar::update_weps`] makes the writes the
    /// simulation reads.
    UpdateWeps,
    /// The clip scales `redraw_psi` sets for this player index
    /// (frame2.js:19717–19736): each part's `scaleX` is `side*scale` and
    /// its `scaleY` is `scale`; display only.
    RedrawClipScales(f64),
    /// `say` with its third argument `true` (frame2.js:6811): the line
    /// plays even if the character spoke in the last 500 ms. Character
    /// index, voice list, line, the character's `x` and `y`, and the
    /// `getTimer()` `say` reads first (6813).
    SayAlways(f64, VoiceList, f64, (f64, f64), f64),
    /// `play_sound_full` (frame2.js:3723): a sound heard everywhere.
    PlaySoundFull(Sound),
    /// Network message `RELIABLE_PROJECTILE_CREATE` from `$ссссol`
    /// (frame2.js:31576–31604): the projectile's network kind, its
    /// network id, the position and the angle times 1000.
    SendProjectileCreate(f64, f64, f64, f64, f64),
    /// Network message `RELIABLE_PROJECTILE_REMOVE` from `$АТ0Тe`
    /// (frame2.js:31605–31617): the network id and the rounded position.
    SendProjectileRemove(f64, f64, f64),
    /// `puls[i]=layer.addChildAt(new lazer, place)`: a new clip for this
    /// projectile slot in this layer (frame2.js:31704–31707, 32059,
    /// 35845); display only.
    AddProjectileClip(
        f64,
        crate::projectile::ClipLayer,
        crate::projectile::ChildPlace,
    ),
    /// `puls[i].alpha=0` (frame2.js:31756): a shot's new projectile clip
    /// starts hidden until its first step shows it
    /// ([`crate::bullet_logic::events::BulletEvent::ShowClip`]); display
    /// only.
    HideProjectileClip(f64),
    /// `puls[i].parent.removeChild(puls[i])` (frame2.js:6738): the clip of
    /// this projectile slot leaves its layer; display only.
    RemoveProjectileClip(f64),
    /// `new_active.visible=true; new_active.gotoAndPlay(1)`
    /// (frame2.js:35181–35182): the team switch banner; display only.
    ShowNewActive,
    /// `clearMCInterpolationData` of `game`, `graphics_3d` and
    /// `graphics_3d_front` (frame2.js:35221–35223); display only.
    ClearViewInterpolation,
    /// `game.x` and `game.y` after the death shake moved them
    /// (frame2.js:35219–35220): the view moves there, and a sound placed
    /// after it in the frame reads this position.
    ShakeView(f64, f64),
    /// `game.x` and `game.y` after a teleport moved the local player's
    /// view by `u` and `v` (actions.js:540–541, 1009–1010, 1070–1071,
    /// 1836–1837; frame2.js:30888–30889): the view moves
    /// there, and a sound placed after it in the frame reads this
    /// position; display only.
    MoveView(f64, f64),
    /// `LAST_ERROR` (`$Т1рcН`) set to this text; read only by the alert
    /// screen (frame18.js:1764) and error reports (frame2.js:14449–14494).
    LastError(&'static str),
    /// `MP_custom_events+=";dd|"+i+...` (frame2.js:35320–35334): the
    /// player index and position and speed of each of its ten atoms, which
    /// the message formats with `r2` (frame2.js:28191).
    AnnounceDeathPose(f64, Vec<f64>),
    /// `GCTime` (`$ОНAMр`, frame2.js:358): asks the runtime to collect
    /// garbage.
    GcTime,
    /// Network message `RELIABLE_THROW_GUN` (frame2.js:35461–35474): the
    /// gun's `idd`, then position and speed times 5 of its two atoms.
    SendThrowGun(f64, [f64; 8]),
    /// `mc.$pHсоH()` (frame2.js:8204–8223): a timer that sends this bot's
    /// health to the server 200 ms later; it writes only its own handle.
    ReportBotHealth(f64),
    /// `play_sound(mc2.sou, mc2.x, mc2.y)` (frame2.js:35730): the firing
    /// sound of this gun index at the gun's position.
    PlayGunSound(f64, f64, f64),
    /// Network message `RELIABLE_PROJECTILE_CREATE` sent once for all the
    /// bullets of a shot (frame2.js:35675): the values after the message
    /// name, the gun slot and then four per numbered bullet.
    SendProjectileBatch(Vec<f64>),
    /// `MP_custom_events+=";acs|"+[mp_myid,x,y,angle].join("#")`
    /// (frame2.js:31856–31861): the shooter's first bullet position and
    /// angle.
    AnnounceClearShot(f64, f64, f64, f64),
    /// `MP_custom_events+=";heal|"+[mp_myid,target,power,0,model]`
    /// (frame2.js:35699–35705): the target index and the power of a gun
    /// index.
    AnnounceHeal(f64, f64, f64),
    /// Network message `RELIABLE_HEAL_PLAYER` (frame2.js:35708–35719):
    /// power times `$ММ.$Мссe1o`, the gun's `idd`, the target index and its
    /// `respawns`.
    SendHealPlayer(f64, f64, f64, f64),
    /// Network message `RELIABLE_SWORD_ATTACK` (frame2.js:35853).
    SendSwordAttack,
    /// `$A0eAcM` (game/scripts/main.js:347–365): a debug line from the
    /// first point to the second shown for the given milliseconds while
    /// debug drawing is on; display only.
    DebugLine(f64, f64, f64, f64, f64),
    /// `exp_track_my_healing` (frame2.js:44460–44473) of this character
    /// index: once per character, a timer that tells the server 7 s later
    /// that it was healed, if it is alive; it writes only its own list
    /// `exp_heal_tracked_players`.
    ExpTrackMyHealing(f64),
    /// `gui.alpha=1; gui.visible=true` of this character index
    /// (frame2.js:5356–5363); display only.
    ShowGui(f64),
    /// `redraw_character` (`$OМoMА`, frame2.js:7891–8119) of this
    /// character index at this time: its gui, leg, arm, body and head clips
    /// are placed at the interpolated positions of its atoms. Display only:
    /// [`crate::character_redraw::redraw_character`] makes the writes the
    /// simulation reads (the samples' times and `xx`) before it sends this.
    RedrawCharacter(f64, f64),
    /// The leg and arm bones (frame2.js:20418–20530) the redraw of this
    /// character index bent (frame2.js:7932–7960): the clips they place.
    /// Display only; [`crate::limb_bone`] writes the globals.
    LimbBones(f64, crate::limb_bone::LimbBones),
    /// `if(mc.gui.currentFrame!==frame) mc.gui.gotoAndStop(frame)`
    /// (frame2.js:36931–36932): the health bar of this character index
    /// shows frame 1, or 2 while a damage over time effect runs. Only
    /// these lines read or write the bar's frame; display only.
    GuiFrame(f64, f64),
    /// The health bar of this character index (frame2.js:37500–37523)
    /// with its `real_hea`, `hea` and `hmax` and the tick speed `gspeed`:
    /// while the bar is visible, its fill `gui.h.scaleX` is 1.1 above full
    /// health or the share of health while `real_hea` is above 0, else the
    /// fill is 0 and the bar fades by 0.1 times `gspeed` until it is
    /// hidden. Only the display reads the bar's `visible`, `alpha` and
    /// fill.
    UpdateHealthBar(f64, f64, f64, f64, f64),
    /// The skin animation of this character index (frame2.js:37530–37626)
    /// advanced by these milliseconds (`thispulspeed*33.3333333`): while its
    /// flag `$рAТTе` holds (set by game/scripts/spritesheets.js:1426,
    /// 1453), each animated part of `$еТMТН` is redrawn at the frame of the
    /// time `$оНeMТ`, which grows by the milliseconds while a part has
    /// more than one frame, else the flag clears. Only the display and the
    /// sprite sheets read the flag, the parts and the time.
    AnimateSkin(f64, f64),
    /// `game.removeChild(mc)` (frame2.js:37820): the clip of this
    /// character index leaves the display list after its corpse faded.
    RemoveCharacterClip(f64),
    /// `ReportCaughtError(e)` and `spawn_level_logic_error_if_needed(e,
    /// "Some level objects or logic have caused error within game loop")`
    /// (frame2.js:42077–42078, 14840–14851): the error is logged and
    /// shown; they write only the error list `$pТоAеА` the error screen
    /// reads.
    FrameError,
    /// `ReportCaughtError(e)` and `spawn_level_logic_error_if_needed(e,
    /// "In-game Timeout callback error: "+e)` (frame2.js:42135–42137,
    /// 14840–14851): a call of the timer lists threw
    /// ([`crate::timeouts::run_timeouts`]); they write only the error
    /// list `$pТоAеА` the error screen reads.
    TimeoutError,
    /// `talkerch.stop()` (frame2.js:42973): the talker's sound channel
    /// stops; only sound code reads it.
    StopTalker,
    /// `ExternalInterface.call(text)` (frame2.js:43011): a call to the
    /// page; nothing in the game reads its result.
    CallPage(&'static str),
    /// `chat.item<line>.txt.htmlText=text` (frame2.js:19832): display
    /// only.
    ChatLineText(f64, alloc::string::String),
    /// The box on the stage that `ChatNewMsg` shows without the chat clip
    /// (frame2.js:19790–19809): its number, its text, and the time in
    /// milliseconds after which the host calls
    /// [`crate::chat_message::remove_chat_box`].
    ChatBox(f64, alloc::string::String, f64),
    /// `trace(text)`: debug output.
    Trace(alloc::string::String),
    /// `save_game()` (`$IеOАT`, frame2.js:3434–3598): every saved
    /// setting is written to the browser's storage. It writes no global
    /// the simulation reads unless the storage fails, where it sets
    /// `last_error` and shows a screen.
    SaveGame,
    /// `$сМTОс0(mens[i])` (frame2.js:16955–17035) of this character
    /// index: a copy of its clip stays behind and fades; display only.
    CopyCharacterClip(f64),
    /// The blood overlays `pb0` to `pb4` are set to the blood mode's
    /// frame and hidden (frame2.js:20532–20566); display only.
    BloodOverlaysReset,
    /// Network message `RELIABLE_RESPAWN` (frame2.js:42923): the respawn
    /// point and the local player's health.
    SendRespawn(f64, f64, f64),
    /// `mp_get()`: ask the server for its state (frame2.js:38322).
    MpGet,
    /// `setTimeout` of `play_sound_full` (frame2.js:4468–4471): the sound
    /// plays after this many milliseconds.
    PlaySoundFullLater(Sound, f64),
    /// `play_sound` of a vehicle's sound at this point
    /// (frame2.js:38834–39902, 17439–17462); sound only.
    PlayVehicleSound(crate::vehicle_kinds::VehicleSound, f64, f64),
    /// `gotoAndStop(frame)` of the clip of this vehicle index
    /// (frame2.js:38833, 39380, 39511, 39895); [`crate::atom::Vehicle::current_frame`]
    /// keeps the frame the simulation reads, the shown frame is display
    /// only.
    VehicleFrame(f64, f64),
    /// `rotation` of the clip of this vehicle index (frame2.js:39509,
    /// 39682); display only.
    VehicleRotation(f64, f64),
    /// `carbody.scaleY` of this vehicle index (frame2.js:38836, 39047,
    /// 39862, 39897); display only.
    VehicleBodyScale(f64, f64),
    /// `carbody.rotation` of this vehicle index in degrees
    /// (frame2.js:38962, 39336, 39919); display only.
    VehicleBodyTurn(f64, f64),
    /// `carbody.y` of this vehicle index (frame2.js:39916); display only.
    VehicleBodyLift(f64, f64),
    /// The wheel clips `w1` and `w2` of this car index: position and
    /// rotation of each (frame2.js:38940–38958); display only.
    PlaceCarWheels(f64, [f64; 6]),
    /// The leg clips `leg1` and `leg2` of this walker index placed at
    /// (0, 0) and the `scaleX` of `leg1`, `leg2`, `leg1b` and `leg2b` set
    /// to its side as it dies (frame2.js:39036–39045); display only.
    WalkerLegsSide(f64, f64),
    /// The leg and foot clips of this walker index
    /// (frame2.js:39338–39362); display only.
    PlaceWalkerLegs(f64, crate::vehicle_kinds::walker::WalkerLegs),
    /// The cap clips `cap_b`, `cap_t`, `cap_l` and `cap_r` of this
    /// capsule index: position and rotation of each
    /// (frame2.js:39477–39495); display only.
    PlaceCapsuleCaps(f64, [[f64; 3]; 4]),
    /// The segment clip `"ch"+n` of this rope index: segment number,
    /// then its position, rotation and `scaleY` (frame2.js:39938–39947);
    /// display only.
    PlaceRopeSegment(f64, f64, [f64; 4]),
    /// `gui.txt1.textColor` of this vehicle index (frame2.js:14770,
    /// 14775–14778, 14815); display only.
    VehicleNameColor(f64, crate::vehicle_kinds::NameColor),
    /// `vehhp.visible`, the HUD's vehicle health bar
    /// (frame2.js:14772, 14799); display only.
    VehicleHealthShown(bool),
    /// A looping sound's channel of `update_gravitator_vol`
    /// (frame2.js:43213–43522) stops, plays or takes a mix.
    LoopSound(
        crate::gravitator_sound::LoopSound,
        crate::gravitator_sound::LoopSoundAction,
    ),
    /// The debug screen `debug_screen` takes the position of `game`
    /// (frame2.js:42034–42045); display only.
    PlaceDebugScreen(f64, f64),
    /// The team buttons of a multiplayer HUD show or hide
    /// (game/scripts/screens/GameScene.js:1053–1054); display only.
    ShowTeamButtons(bool),
    /// `_onEndReached()` of the clip in this effect slot (frame2.js:33021):
    /// `$АAp0O` hides it and takes it off its parent (32994–33000);
    /// display only.
    EffectEndReached(f64),
    /// `gotoAndStop(frame)` of the clip in this effect slot
    /// (frame2.js:33029); the clip's `current_frame` is state, the shown
    /// frame display only.
    EffectFrame(f64, f64),
    /// The child `expl` of the clip in this effect slot steps this many
    /// frames, at most to its last (frame2.js:33044); display only.
    AdvanceEffectExpl(f64, f64),
    /// `SetMCInterpolationData(time)` of the clip in this effect slot
    /// (frame2.js:33263): slot, time; display only.
    InterpolateEffect(f64, f64),
    /// `play_sound(t_door1_stop, x, y, door)` (frame2.js:28217–28220) for
    /// this door index at this point: the sound stops the door's last
    /// one and becomes its channel; sound only.
    DoorStopSound(f64, f64, f64),
    /// `timeshiftch=s_slow_up.play(0,0,vol)` (frame2.js:38424): the time
    /// shift's end sound; only sound code reads the channel.
    TimeshiftEnd,
    /// `$оll0рА` (frame2.js:28274–28305) for this region index with this
    /// `gspeed`: the region's button clip counts its animation timer and
    /// steps its frame; only display code reads the clip.
    AnimateRegionButton(f64, f64),
    /// `$oIeeol()` (game/scripts/libs/tools.js:140–155): the integrity
    /// check refreshes its copies of the protected arrays; it writes only
    /// its own flag and map, which only the integrity checks read.
    TamperSnapshot,
    /// `gui.txt1.textColor=nick_color` (frame2.js:24124) of this player
    /// index, at the end of [`crate::spawn::update_team_color`], with
    /// the color it sets; display only.
    UpdateTeamColor(f64, crate::spawn::NameColor),
    /// `myCursor` placed at this stage position; display only.
    PlaceCursor(f64, f64),
    /// `new_active` placed at this stage position while it is shown
    /// (frame2.js:38667–38671); display only.
    PlaceNewActive(f64, f64),
    /// The heal hint `$oOeAо` shown at this stage position
    /// (frame2.js:38700–38702); display only.
    ShowHealHint(f64, f64),
    /// The heal hint `$oOeAо` hidden (frame2.js:38709); display only.
    HideHealHint,
    /// `graphics_3d` and `graphics_3d_front` scaled to this zoom
    /// (frame2.js:38725–38726); display only.
    ScaleLayers(f64),
    /// Each interpolated clip forgets its samples
    /// (frame2.js:38733–38737); display only.
    ClearInterpolatedClips,
    /// `graphics_3d` and `graphics_3d_front` placed at `game`'s position
    /// and the three take an interpolation sample at this time
    /// (frame2.js:38740–38745); display only.
    PlaceLayers(f64, f64, f64),
    /// `SetMCInterpolationData(time)` of the five ghosts of this flare
    /// index (frame2.js:41242–41246); display only.
    FlareInterpolation(f64, f64),
    /// `SetMCInterpolationData(time)` of each clip a trigger asked to
    /// interpolate, then the set emptied (frame2.js:41266–41270); display
    /// only.
    InterpolateTriggerClips(f64),
    /// `$0oоАlc(gspeed)` (frame2.js:17036–17052): the clip copies fade and
    /// are removed at no opacity; display only.
    FadeClipCopies(f64),
    /// Surface link `surf_lnk[i]` placed at its door's position and
    /// sampled at this time (frame2.js:38749–38751): index, position,
    /// time; display only.
    PlaceSurfaceLink(f64, f64, f64, f64),
    /// The health bar of this vehicle index (frame2.js:40476–40495) with
    /// its `hea`, `hmax` and the tick speed `gspeed`: while the bar is
    /// shown it sits 150 units above the vehicle and its fill is the share
    /// of health, else it fades by 0.1 times `gspeed` until hidden. Only
    /// the display reads the bar.
    UpdateVehicleHealthBar(f64, f64, f64, f64),
    /// The clips of this vehicle index take an interpolation sample at
    /// this time (frame2.js:40503); display only.
    SampleVehicleClips(f64, f64),
    /// `vehicles[i].visible` set to this value when it differs
    /// (frame2.js:40518–40519); only the display and the tooltip read it.
    VehicleVisible(f64, bool),
    /// The clips `gui`, `body`, `head`, `toe`, `arm1`, `arm2`, `leg1` and
    /// `leg2` of this character index moved by this offset as it climbs a
    /// ledge (frame2.js:40361–40383); display only.
    ShiftCharacterClips(f64, f64, f64),
    /// The weapon slot icon `gi<wep>` of the HUD goes to this frame
    /// (frame2.js:15120); display only.
    WeaponSlotFrame(f64, f64),
    /// The `riflestatus` lamp of this gun index goes to this frame
    /// (frame2.js:40994, 41052); display only.
    RifleStatusFrame(f64, f64),
    /// `trace("timer", i, enabledd, maxcalls, ticknew, ddelay,
    /// actions_target)` of this timer index in debug mode
    /// (frame2.js:41078); only the debug output reads it.
    TraceTimer(f64),
    /// The `riflestatus` lamp of this gun index is shown or hidden by a
    /// frame script of its class; display only.
    RifleStatusVisible(f64, bool),
    /// The clip of this gun index leaves the scene, `game.removeChild`
    /// (frame2.js:8290); display only.
    RemoveGunClip(f64),
    /// The laser `ray` of this gun index is shown with this length `u`,
    /// for the holder's aim angle `ang` (frame2.js:41058–41065): placed
    /// at 43 units, scaled by `(u-43)/100` and turned by
    /// `((90-rotation)-ang/PI*180)*sign(scaleY)` of the gun; display only.
    ShowGunRay(f64, f64, f64),
    /// The laser `ray` of this gun index is hidden (frame2.js:41068).
    HideGunRay(f64),
    /// Damage of the April 2025 ray to this character index, `4` times
    /// this tick speed, by this gun index, added to the network damage
    /// report `$АсM10` (frame2.js:41000–41029); only the network reads
    /// the report.
    AprilRayDamage(f64, f64, f64),
    /// What the main timeline's frame change shows, plays or asks of the
    /// page (game/scripts/flash.js:3423–3559 and its callees).
    Screen(crate::main_timeline::events::ScreenEvent),
    /// What `LoadMap` showed, played or asked of the page when the level
    /// start called it (game/scripts/frame18.js:1109), in order.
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
    pub(crate) fn send_exec_trigger(&mut self, target: UseTarget, region: f64) {
        self.0.push(Event::SendExecTrigger(target, region));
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
    pub(crate) fn redraw_clip_scales(&mut self, player_index: f64) {
        self.0.push(Event::RedrawClipScales(player_index));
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

/// What `lock_camera_region` (`$OcIOО`) holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraLock {
    /// `null`.
    #[default]
    Null,
    /// `undefined`: case 245 with an index no region has
    /// (`regions[parseFloat(A)]`, actions.js:3349).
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
    /// Character size multiplier.
    pub scale: f64,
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
    /// spawn function made (frame2.js:7283–8238 does not set it) until
    /// frame2.js:8254, 12442 or 26333 writes a boolean. The original only
    /// tests its truthiness (no `==` or `===` on it in game/scripts), for
    /// which `undefined` and `false` agree.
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
    /// original writes when it removes a corpse (frame2.js:37805–37814).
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
    /// The part models `mdl_leg1_upper` to `mdl_head` (frame2.js:7841–7858);
    /// the redraw reads `mdl_leg1_upper` (frame2.js:7940).
    pub models: crate::map_load::character::PartModels,
    /// `incar` when it holds text: the `#` name of a vehicle as the map
    /// gives it (frame2.js:12301–12303), which a multiplayer player
    /// keeps when `put_in_car` returns early (14745). While it is set,
    /// `incar` is that text and [`Player::incar`] is not read.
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
    /// `nick_color` (`$o0oоI`), the color of the name: `undefined`,
    /// here `None`, until the map loader or
    /// [`crate::spawn::update_team_color`] writes one; read only by the
    /// health bar's text color.
    pub nick_color: Option<crate::spawn::NameColor>,
    /// Ticks since the last hit, counted up to the regeneration limit.
    pub regentim: f64,
    /// Health limit of regeneration.
    pub hmax: f64,
    /// Body split in two at the waist.
    pub brk_body: bool,
    /// Waiting for `spawn_player_immediately`.
    pub notspawned: bool,
    /// `$еТр1O`: the entry stands for a player without a character in the
    /// player list (set at frame2.js:8247); `false` for a character
    /// (7536). `spawn_player_immediately` leaves such an entry alone.
    pub list_only: bool,
    /// Health as the local game last confirmed it.
    pub real_hea: f64,
    /// A network position update is still being applied. Set `false` by
    /// the spawn function (frame2.js:7594); set `true` only by the network
    /// handlers at frame2.js:21562 and 21888, which in the same block write
    /// [`Player::mp_time`] and parse every `mp_*` position and speed.
    pub mp_controlled: bool,
    /// Network toe position, horizontal. A number: the spawn function sets
    /// 0 (frame2.js:7599) and the network handlers `parseFloat` (21565).
    pub mp_x: f64,
    /// Network toe position, vertical; a number as [`Player::mp_x`].
    pub mp_y: f64,
    /// Network body position, horizontal. `undefined` until the first
    /// network update (the spawn function does not set it; the player
    /// snapshots have no such property in single player), then
    /// `parseFloat` (frame2.js:21570, 21895).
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
    /// network update sets 0 (frame2.js:21563, 21889).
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
    /// sets it 64 ms after the dying line (frame2.js:16689).
    pub voice_quiet_until: f64,
    /// `last_say_sound` (`$pсНoТ`): the `getTimer()` of the character's
    /// last line, `undefined` before it says one ([`crate::positioned_sound::say`]).
    pub last_say_sound: crate::script_value::ScriptValue,
    /// Number of pain lines of the character's voice, `voice.hurt.length`.
    pub voice_hurt_lines: f64,
    /// Character model number, the property `char`.
    pub char: f64,
    /// Fire held this tick. A boolean: the spawn function sets `false`
    /// (frame2.js:7746) and every write stores a boolean, so the original's
    /// `act_fire==false` (33886) is a boolean test.
    pub act_fire: bool,
    /// The gun of each weapon slot from `0` to `9` that this character
    /// owns, the data properties `_slot0` to `_slot9` (frame2.js:7473):
    /// the gun's `idd`, `None` for `$ММ.$pTcHМ`, `-1`, the only other
    /// value the game stores there.
    pub weapon_slots: [Option<f64>; 10],
    /// Aim point, horizontal, in world units; 0 from the spawn function
    /// (frame2.js:7714).
    pub tarx: f64,
    /// Aim point, vertical; as [`Player::tarx`].
    pub tary: f64,
    /// Number of lines of the voice's `enemy_spotted` list.
    pub voice_enemy_spotted_lines: f64,
    /// Number of lines of the voice's `enemy_down` list.
    pub voice_enemy_down_lines: f64,
    /// The voice's `enemy_down_sp_chance`, `undefined` for the voices of
    /// frame2.js:4183–4363 that leave it out.
    pub voice_enemy_down_chance: ScriptValue,
    /// The head is cut off.
    pub brk_head: bool,
    /// An arm is cut off.
    pub brk_arms: bool,
    /// A leg is cut off.
    pub brk_legs: bool,
    /// Constraint of the first leg's length, `ch_leg1_max`: 31 times the
    /// scale while whole, 20 times broken (frame2.js:16320, 16358).
    pub ch_leg1_max: f64,
    /// Constraint of the second leg's length, `ch_leg2_max`.
    pub ch_leg2_max: f64,
    /// Constraint that stiffens the first leg, `ch_leg1_damp`; removed
    /// while the legs are broken (frame2.js:16323).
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
    /// `ch_brk1`; the spine while whole (frame2.js:16503, 16552).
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
    /// First random number of a bot's aim, drawn at frame2.js:34077.
    pub rand: f64,
    /// Second random number of a bot's aim, drawn at frame2.js:34078.
    pub rand2: f64,
    /// Third random number of a bot's aim, drawn at frame2.js:34079.
    pub rand3: f64,
    /// Direction of a bot's idle look, `1`, `-1` or `0` before the first.
    pub randtim: f64,
    /// The psi blade of the first arm is shown: `arm1.lower.psi.visible`.
    /// The bot logic reads it (frame2.js:34276, 34286, 34871), so it is
    /// simulation state although it lives on a display clip.
    pub arm1_psi_visible: bool,
    /// The psi blade of the second arm is shown: `arm2.lower.psi.visible`.
    pub arm2_psi_visible: bool,
    /// Ticks before the gun may fire after a change of weapon.
    pub wep_pause: f64,
    /// The character never shows the psi blade: the property `$сllсl`,
    /// Flash `no_psi` (`RedrawPsi`, MainTimeline.as:18218).
    pub no_psi: bool,
    /// Horizontal position at the last step of a walking bot; `undefined`
    /// until frame2.js:34946 first sets it.
    pub walk_x: ScriptValue,
    /// Time a walking bot has not moved; `undefined` until frame2.js:34936
    /// or 34945 sets a number.
    pub walk_bug: ScriptValue,
    /// Number of lines of the voice's `death` list.
    pub voice_death_lines: f64,
    /// Player index of the last shooter, `-1` for none.
    pub lastshotby: f64,
    /// `getTimer()` of the last hit, 0 from the spawn function
    /// (frame2.js:7618).
    pub whenlastshot: f64,
    /// Trigger run when the character dies, `-1` for none; read from the
    /// map like a region's target (frame2.js:12278–12281, 12760).
    pub ondeath: UseTarget,
    /// Atom of the grenade held in the hand, the property `$ОMIНlA`.
    /// `undefined` until a grenade is taken (frame2.js:23482, 32130): the
    /// spawn function does not set it.
    pub arm_nade: ScriptValue,
    /// Aim angle in radians, 0 from the spawn function (frame2.js:7753).
    pub ang: f64,
    /// A shot waits for the hand to be empty, the property `$pо1НО`;
    /// only ever set `false` (frame2.js:7312, 8903, 35431).
    pub fire_pending: bool,
    /// The character may still shoot after its health ran out; `false`
    /// from the spawn function (frame2.js:7534), `true` at 21473.
    pub last_shoot_chance: bool,
    /// The character may drop its gun; `true` from the spawn function
    /// (frame2.js:7549).
    pub can_drop_guns: bool,
    /// Strength of the next sword swing, 1 from the spawn function
    /// (frame2.js:7557).
    pub sword_spam_strength: f64,
    /// `getTimer()` of a shot the server announced, `undefined` from the
    /// spawn function (frame2.js:7611) and after the shot.
    pub mp_must_shoot_once: ScriptValue,
    /// Shot correction the server sent for this remote player,
    /// `mp_shot_correct`; `undefined` from the spawn function
    /// (frame2.js:7605) and set at 23185.
    pub mp_shot_correct: Option<ShotCorrection>,
    /// Horizontal network offset of the character's drawing,
    /// `mp_offset_x`; 0 from the spawn function (frame2.js:7608).
    pub mp_offset_x: f64,
    /// Vertical network offset, `mp_offset_y`.
    pub mp_offset_y: f64,
    /// Charge of the psi blade's boost, `boost`; 0 from the spawn
    /// function (frame2.js:7539).
    pub boost: f64,
    /// Phase of the melee animation in radians, `melee_ani`.
    pub melee_ani: f64,
    /// Time since the last sword swing in radians, `melee_tim`.
    pub melee_tim: f64,
    /// Lifetime of the character's sword swings, `sword_life`; `-1` for
    /// the default (frame2.js:7310).
    pub sword_life: f64,
    /// Effects on the character, `effects` (frame2.js:8231).
    pub effects: Vec<StatusEffect>,
    /// Revivals by defibrillator in this match, `defih`.
    pub defih: f64,
    /// Other characters' defibrillators reach this one, `can_be_hit`.
    pub can_be_hit: bool,
    /// Number of dying lines of the character's voice, `voice.dying.length`.
    pub voice_dying_lines: f64,
    /// Respawns in this match, the property `respawns`, sent with a heal.
    pub respawns: f64,
    /// Phase of the body's sway, `waiting`: 0 at creation
    /// (frame2.js:7760), advanced by 0.1 per tick and wrapped at 2π while
    /// the character stands (36616–36618).
    pub waiting: f64,
    /// Phase of the legs' cycle, the property `$AА11с` (Flash
    /// `idle_phase`): 0 at creation (7696), moved by the walk (36746,
    /// 36800).
    pub idle_phase: f64,
    /// Walking speed of the keys, the property `$еМIMО` (Flash
    /// `moving_speed`): 0 at creation (7697), set every tick the
    /// character is stable (36712–36734).
    pub moving_speed: f64,
    /// Phase of the step sounds, the property `$сlОI0` (Flash
    /// `step_sound_phase`): 0 at creation (7688), moved by the walk and
    /// wrapped at ±π with a step sound (36804–36846).
    pub step_sound_phase: f64,
    /// Vehicle index of the ledge or rope the character hangs on,
    /// `$ОMррe`, `-1` for none (frame2.js:7756, 15535, 15551, 39963).
    pub holding_vehicle: f64,
    /// The fall key holds this character down, the property `$ОeНIpo`:
    /// `false` at creation (frame2.js:7749) and when it leaves a vehicle
    /// (40135); the local player copies the global `key_fall` into it
    /// every living tick (37376). Read at 37382, 37431, 40037 and 40198.
    pub key_fall: bool,
    /// Strength of the antigravity field around the character, the
    /// property `antigravity`: 0 at creation (frame2.js:7545), set by
    /// triggers; a nonzero value pushes nearby characters and projectiles
    /// away (37650–37750).
    pub antigravity: f64,
    /// Reach of the antigravity field, the property `antigravity_radius`:
    /// 200 at creation (frame2.js:7546), set by triggers
    /// (actions.js:3597, 6070).
    pub antigravity_radius: f64,
}

/// The shot position and angle the server sent for a remote player,
/// with the `getTimer()` it arrived at (frame2.js:23185–23190).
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
/// type `"DOT"` (`$1oMс`, frame2.js:22183, 32805, 32807 and
/// actions.js:3734).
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
    /// Effect power, `power`.
    pub power: f64,
    /// Ticks left, `duration`.
    pub duration: f64,
}

/// What the global `mc2` names: a character or a gun. The bot logic
/// stores a gun in it while it looks for a gun to pick up
/// (frame2.js:34462) and then reads properties a gun does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// An element of `mens`.
    Character(usize),
    /// An element of `guns`.
    Gun(usize),
    /// An element of `barrels`: the barrel contacts of `PlayerLogic` store
    /// each barrel in it (frame2.js:36114). A barrel has no `isplayer`,
    /// `io`, `dying`, `dead` or `incar`, which read `undefined`.
    Barrel(usize),
    /// An element of `vehicles`: the gun loop stores the vehicle that
    /// holds a vehicle gun (frame2.js:40842). A vehicle has no `dying` or
    /// `incar`, which read `undefined`.
    Vehicle(usize),
    /// An element of `decors`: trigger cases 466 and 467 store the
    /// decoration they scale in `mcc` (actions.js:5189, 5197).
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
    /// profile reads them (game/scripts/actions.js:133, 6464).
    pub performance_reads: VecDeque<f64>,
    /// The time each action type took, the profile the trigger runner
    /// fills (`$АТII1`).
    pub action_times: crate::trigger::ActionTimes,
    /// Left side was pressed against. `pres_*` are declared without a
    /// value (frame2.js:1221) and `undefined` before the first physics
    /// tick; physics assigns `false` (25559, 25561) before every read
    /// (25669–25679) and `phys_hit` only assigns `true`, so they are
    /// booleans wherever read.
    pub pres_left: bool,
    /// Right side was pressed against.
    pub pres_right: bool,
    /// Top side was pressed against.
    pub pres_top: bool,
    /// Bottom side was pressed against.
    pub pres_bottom: bool,
    /// Some side was pressed against.
    pub pres_ok: bool,
    /// The badge globals (frame2.js:1287–1325).
    pub badges: crate::badge::Badges,
    /// The campaign globals (frame2.js:1289, 2371–2397, 2485–2486).
    pub campaign: crate::campaign::Campaign,
    /// The setting `censoreship` (`$OOсlM`, Flash `CENSORESHIP`): the chat
    /// hides [`State::bad_words`]; `false` where it is declared
    /// (frame2.js:2414), set by the menu (frame18.js:887–888).
    pub censoreship: bool,
    /// The global `bad_words` (`$оpeМH`, frame2.js:1224–1225).
    pub bad_words: crate::censor::BadWords,
    /// The global `c_i` (`$ссМcМ`, frame2.js:1187): the filter's word.
    pub c_i: Option<f64>,
    /// The global `c_i2` (`$c0cHH`, frame2.js:1188): where the filter
    /// found its word, -1 for nowhere.
    pub c_i2: Option<f64>,
    /// The global `c_str` (`$ТОоНc`, frame2.js:1186): the filtered text
    /// in lower case.
    pub c_str: Option<alloc::string::String>,
    /// The global `trans` (`$еlIpcO`, frame2.js:20415): the share of the
    /// limb's bend part a leg or arm bone last reached; `None` while
    /// `undefined`, before the first bone.
    pub trans: Option<f64>,
    /// The global `minus_trans` (`$el0eOc`, frame2.js:20416): one minus
    /// [`State::trans`].
    pub minus_trans: Option<f64>,
    /// The global `xx` (frame2.js:4725): an impact speed, a trace step
    /// factor, or the toe correction length of `PlayerLogic` (33520).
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
    /// Multiplayer match state.
    pub mp_gamestate: f64,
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
    /// No box under the atom. Declared without a value (frame2.js:24997);
    /// physics assigns `true` at 25565 before its reads at 25580.
    pub f_ok: bool,
    /// Largest downward step that keeps the atom above the boxes. Declared
    /// without a value (frame2.js:24999); physics assigns a number at
    /// 25566 before its reads at 25581 and 25588.
    pub f_min: f64,
    /// Box list of the current atom's grid cell; `None` while `undefined`.
    pub atom_near_boxes: Option<Vec<usize>>,
    /// The global `mc` (declared at frame2.js:1004): the clip `LoadMap`
    /// made last, then the character, vehicle, gun, barrel or flare the
    /// per-tick loops name.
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
    /// The level's variables `level_variables` (`$ррAН`, frame2.js:14880),
    /// emptied by the map loader (10572) and read by
    /// [`crate::level_variables::set_hint`].
    pub level_variables: crate::level_variables::LevelVariables,
    /// What the trigger runner's stores into [`State::level_variables`]
    /// have cached, which decides whether V8 keeps a NaN's bits there;
    /// kept for the whole page.
    pub variable_store_caches: crate::level_variables::StoreCaches,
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
    /// (`$НIеMe`, declared without a value at frame2.js:4114):
    /// [`crate::weapon_bar::update_weps`] and the bar's setup
    /// (frame18.js:364) assign it before they read it. `NaN` stands for
    /// `undefined` before its first assignment.
    pub upd_weps_i: f64,
    /// Inner loop variable of the weapon bar, the global `upd_weps_i2`
    /// (`$Hp11I`, frame2.js:4114), as [`State::upd_weps_i`].
    pub upd_weps_i2: f64,
    /// `fps_now`, the time stamp the rifle status lamp blinks by.
    pub fps_now: f64,
    /// A dying bot may drop its gun: the map flag `no_dying_weapon_drop`
    /// clears it (frame2.js:16, 12080).
    pub dying_weapon_drop: bool,
    /// An unstable bot may drop its gun: the map flag
    /// `no_unstable_weapon_drop` clears it (frame2.js:17, 12083).
    pub unstable_weapon_drop: bool,
    /// The setting `auto_pick_new_weps` (frame2.js:2408, 2981): the local
    /// player takes a picked gun in hand.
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
    /// global `$eОeМо` (frame2.js:4725). `undefined` until `PlayerLogic`
    /// assigns a difference at 33461, before its reads.
    pub u2: f64,
    /// Body correction toward the network position, vertical; the global
    /// `v2` (frame2.js:4725), `undefined` in the player snapshots until
    /// `PlayerLogic` assigns a difference at 33462, before its reads.
    pub v2: f64,
    /// Apply pain jolts to characters other clients control; never set
    /// in this build (declared `false` at frame2.js:2225).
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
    /// `$Осрcр` (frame2.js:4851): the loop index of the trigger actions
    /// that visit every character (actions.js:203, 947, 980).
    pub action_loop_index: f64,
    /// `$еТМ0O`, never declared: the loop index over the atoms of trigger
    /// actions 429 to 432 (actions.js:4896–4920), an implicit global,
    /// `undefined` until the first of them runs.
    pub action_atom_index: crate::script_value::ScriptValue,
    /// `$cpОlТ` (frame2.js:4851): the loop index of a completed level's
    /// characters (actions.js:252).
    pub action_player_loop: f64,
    /// `$НOoАO` (actions.js:7): the action types the trigger runner
    /// traced as unknown, in the order it met them.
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
    /// The fire button is held: the global `$IlMНM`, set `true` by the
    /// mouse-down handler (frame2.js:27859) and `false` by the mouse-up
    /// handler (28110) and on start (8904).
    pub is_fire_held: bool,
    /// A quick save is being loaded, `$ОcHесl.$рMl0IН`
    /// (game/scripts/quicksave.js): the `picken_by` setter then skips its
    /// ownership test (frame2.js:8884).
    pub quicksave_loading: bool,
    /// Shots are announced by the shooter's own messages.
    pub mp_favor_the_shooter: bool,
    /// A bot stands in an enemy's bug swarm this tick: the global `$0сТсp`.
    pub bugs: bool,
    /// A bot is reviving or helping a fallen teammate this tick: the global
    /// `$ОMНlI`.
    pub injured: bool,
    /// Easy difficulty.
    pub easy_mode: bool,
    /// Highest projectile slot.
    pub pulsmax: f64,
    /// Casual rules.
    pub casual_mode: bool,
    /// Bots revive fallen teammates: the global `$оОTоo`, Flash
    /// `AUTO_REVIVE` (MainTimeline.as:30167); `true` at frame2.js:2360, set
    /// `false` by a map setting at 12009.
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
    /// Half the screen width, the global `$АOTIl` (400 at frame2.js:2158).
    pub hscreen_x: f64,
    /// Half the screen height.
    pub hscreen_y: f64,
    /// Screen width, the global `screenX` (800 at frame2.js:2161).
    pub screen_x: f64,
    /// Screen height, the global `screenY` (400 at frame2.js:2162).
    pub screen_y: f64,
    /// No character shows the psi blade: the global `$ToTTT`, Flash
    /// `NO_PSI` (`RedrawPsi`, MainTimeline.as:18218); `false` at
    /// frame2.js:19679.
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
    /// Vehicle count, `vehiclestotal` (0 at frame2.js:4719).
    pub vehiclestotal: f64,
    /// Collision resolves the contact it tests: the global `ok3`
    /// (declared without a value at frame2.js:4730), passed as
    /// `Collision`'s ninth argument; the contacts of `PlayerLogic` assign
    /// it before every call (36057, 36133, 36140, 36180).
    pub ok3: bool,
    /// Horizontal surface speed passed to `Collision`, the global `x4`
    /// (declared without a value at frame2.js:4814); the contacts of
    /// `PlayerLogic` assign it before every call (36049 and below). `NaN`
    /// stands for `undefined` before its first assignment.
    pub x4: f64,
    /// Vertical surface speed passed to `Collision`, the global `y4`, as
    /// [`State::x4`].
    pub y4: f64,
    /// Height passed to `Collision`, the global `yy2` (declared without a
    /// value at frame2.js:4814); the contacts of `PlayerLogic` assign it
    /// before every call (36068 and below).
    pub yy2: f64,
    /// A teammate stands near the barrel in `trace_ally_line`.
    pub tracer_ok: bool,
    /// Player loop variable of `trace_ally_line`.
    pub tracer_i5: f64,
    /// The global `APRIL_2025` (frame2.js:4758): `false`, set `true` at
    /// 14559 when the date list names today.
    pub april_2025: bool,
    /// The local player waits for its first spawn in multiplayer.
    pub spawn: bool,
    /// How the level ends; read by the trigger runner (actions.js:249)
    /// and the main loop (frame2.js:27200, 42173).
    pub level_end_force: LevelEnd,
    /// The death screen `darkness` (`$Hl1AА`) is shown.
    pub darkness_visible: bool,
    /// Opacity of the death screen, which the main loop reads to end a
    /// level (frame2.js:42199).
    pub darkness_alpha: f64,
    /// Next effect slot, `nextef` (`$НM0МТ`); 0 at frame2.js:4832 and at
    /// each level start (game/scripts/frame18.js:331).
    pub nextef: f64,
    /// Effect slots `ef` (frame2.js:4831): `None` for `null` or a slot
    /// past the end; emptied at each level start (frame18.js:231).
    pub ef: Vec<Option<crate::effect::EffectClip>>,
    /// Number of effect slots, `maxef` (`$MOcеМ`); 64 at frame2.js:4833,
    /// 224 or 128 by the quality setting (frame18.js:405, 407).
    pub maxef: f64,
    /// Share of the given speed a new drop keeps, `eftemp` (`$OIсоI`,
    /// frame2.js:6620); `undefined` until then.
    pub eftemp: f64,
    /// Angle of a new drop's push, `ef_xx` (`$роО0р`, frame2.js:6622).
    pub ef_xx: f64,
    /// Speed of a new drop's push, `ef_yy` (`$ТОTрM`, frame2.js:6623).
    pub ef_yy: f64,
    /// `$oepМ1[0]`: the text a trigger asked to show over a character, or
    /// `None` for -1 (game/scripts/actions.js:5279, 6161).
    pub spawn_text: Option<String>,
    /// `$oepМ1[1]`: the character of that text, or -1.
    pub spawn_text_target: f64,
    /// Character of the last spawn text, `spawn_text_for` (`$MIНоо`,
    /// frame2.js:1099); `undefined` until a text names one.
    pub spawn_text_for: f64,
    /// The global `str`: a text where `effect` (frame2.js:6498) and the
    /// tooltip (41700–41900) set it, a number where `bullet_logic` stores
    /// a limb part in it (30339 and below); `None` while `undefined`.
    pub str_value: Option<StrValue>,
    /// Limbs may break, `limb_breaking_allowed` (`$oАlоO`); `true` at
    /// frame2.js:10506 and 10530, set by a trigger action
    /// (game/scripts/actions.js:5205).
    pub limb_breaking_allowed: bool,
    /// A teammate's broken limb fails the level, `strict_mode`.
    pub strict_mode: bool,
    /// Middle of the toe and the body when a body breaks, `hurt_x4`
    /// (`$МlHММ`, frame2.js:16489); `undefined` until then.
    pub hurt_x4: f64,
    /// Vertical middle of the toe and the body, `hurt_y4` (`$1еAIH`).
    pub hurt_y4: f64,
    /// Mean horizontal speed of the toe and the body, `hurt_xx2`
    /// (`$lMIеТ`).
    pub hurt_xx2: f64,
    /// Mean vertical speed of the toe and the body, `hurt_yy2`
    /// (`$MO1pе`).
    pub hurt_yy2: f64,
    /// Hints are shown: the global `HINTS` (frame2.js:4067).
    pub hints: bool,
    /// Deaths counted for the death report, `-1` once one was not sent.
    pub mp_enc_deaths: f64,
    /// Deaths the server confirmed, `$рpТcо` (frame2.js:1106, 22747).
    pub mp_real_deaths: f64,
    /// Gun held at the last death, `$0IОее`, Flash `MP_gbd`.
    pub mp_gbd: f64,
    /// Kills since the last death.
    pub mp_kills_in_a_row: f64,
    /// Enemies eliminated, `$Мe00о`, Flash `FUN_ELEMINATED`; read by the
    /// trigger runner (actions.js:333–349).
    pub fun_eliminated: f64,
    /// Shooter of the character whose death runs a trigger.
    pub trigger_player_killer: f64,
    /// Projectile slot the next projectile takes.
    pub pulscur: f64,
    /// No free projectile slot was found by `nextpul`.
    pub nextpulf: bool,
    /// Loop variable of `nextpul`.
    pub nextpuli: f64,
    /// `match_details.netcode` of the multiplayer session.
    pub netcode: f64,
    /// Slot of `mp_myspecials` a new special is assigned to.
    pub mp_assigning_special: f64,
    /// Next network id of a projectile, `$рМAсOp` (frame2.js:31575).
    pub projectile_sync_counter: f64,
    /// Seconds played, `fun_time_spend`; time stamp of ignore entries.
    pub fun_time_spend: f64,
    /// Free atom found by `create_point`.
    pub cr_i4: f64,
    /// Atom loop variable of `create_point`.
    pub i5: f64,
    /// `i7` (`$cеНlН`, declared at frame2.js:1090): the index
    /// `link_surface` writes at, the door count `LoadMap` keeps while
    /// it counts the doors again (frame2.js:13145, lighting) and the
    /// loop variable of `bullet_logic`'s inner loop (28411).
    pub i7: f64,
    /// Water loop variable of `create_point`.
    pub crjoint_cycle: f64,
    /// The drop key is held: the global `$lo0Тр`, Flash `key_grab`.
    pub key_grab: bool,
    /// Guns the local player dropped, `$1pTМc`, Flash
    /// `temp_ignore_gun_pick`.
    pub temp_ignore_gun_pick: Vec<crate::gun_drop::IgnoredGunPick>,
    /// Ping to the server in milliseconds, `$сеpМ0`, Flash `MP_ping2`.
    pub mp_ping2: f64,
    /// Milliseconds per simulation tick, `$АТO1o`, Flash `c_sim_rt2`.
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
    /// Playing in the multiplayer app, `$IHТcc`, Flash `MP_app`; `false`
    /// at frame2.js:2459.
    pub mp_app: bool,
    /// Names are hidden, `anonymous_mode`.
    pub anonymous_mode: bool,
    /// The Plazma Burst 2 game itself rather than another game on its
    /// engine, `plazma_game` (`$HAАсА`); `true` at frame2.js:2359, `false`
    /// at 11997.
    pub plazma_game: bool,
    /// The server lets clients kill, `mp_allow_client_side_kills`.
    pub mp_allow_client_side_kills: bool,
    /// `$ММ.$eA0рc.$сеOcН`: `None` while `$ММ.$eA0рc` is `null`
    /// (game/scripts/libs/flash.js:155). The connection sets it `false`
    /// (game/scripts/connection.js:246) and nothing sets it `true`.
    pub connection_flag: Option<bool>,
    /// Health floors kept for characters until the server confirms,
    /// `temp_keep_dmg_belows` (`$о0MTр`), filled by `apply_lowered_hp`.
    pub temp_keep_dmg_belows: Vec<crate::heal::KeptHealth>,
    /// The map has no top edge, `open_top`.
    pub open_top: bool,
    /// Top edge of the map, `g_miny`.
    pub g_miny: f64,
    /// Left edge of the map, `g_minx`.
    pub g_minx: f64,
    /// Right edge of the map, `g_maxx`.
    pub g_maxx: f64,
    /// Characters push each other apart, `$рOНpе` (Flash
    /// `global_collision`): `true` from the map loader (frame2.js:10529)
    /// until a trigger of kind 453 sets it (actions.js:5011).
    pub global_collision: bool,
    /// Length from toe to body of a character of scale 1, `$1ерТc` (Flash
    /// `normal_spine_length`), 23 where it is declared (frame2.js:363)
    /// and never assigned again.
    pub normal_spine_length: f64,
    /// Length from body to head of a character of scale 1, `$TОOАН`
    /// (Flash `normal_shoulder_length`), 4 where it is declared
    /// (frame2.js:364) and never assigned again.
    pub normal_shoulder_length: f64,
    /// The kinetic key is held: the global `$1oOоI`, Flash `key_kinetic`;
    /// `false` where it is declared (frame2.js:4744), set `true` while the
    /// local player grabs an atom (27497) and `false` on release (27826,
    /// 28183, frame18.js:320, quicksave.js:485).
    pub key_kinetic: bool,
    /// Atom the local player holds with the kinetic key, `-1` for none:
    /// the global `$TpОcA`, Flash `cinetic_target`; `-1` where it is
    /// declared (frame2.js:4747), set to the grabbed atom at 27545 and back
    /// to `-1` at 27499, 37230 and 37235.
    pub cinetic_target: f64,
    /// Farthest reach of the kinetic pull: the global `$c0TMO`, Flash
    /// `kinetic_range`; 0 where it is declared (frame2.js:10503), 750 from
    /// the map loader (10527).
    pub kinetic_range: f64,
    /// The kinetic pull needs no clear line: the global `$ocTAТ`, Flash
    /// `kinetic_through_walls`; `false` from the map loader
    /// (frame2.js:10526), set by a trigger of kind 441 (actions.js:4971).
    pub kinetic_through_walls: bool,
    /// The fall key is held: the global `key_fall`; `false` where it is
    /// declared (frame2.js:4745), `true` while the key is down (27403),
    /// `false` on release and reset (27807, 28184, 38621, 40138, 40272).
    pub key_fall: bool,
    /// The fastest graphics setting, `SUPER_COMPUTER`: `false` where it is
    /// declared (frame2.js:2400), set from the settings menu
    /// (frame18.js:666–667).
    pub super_computer: bool,
    /// High quality graphics, `HQ`: `true` where it is declared
    /// (frame2.js:2422).
    pub hq: bool,
    /// The simulation is behind, `c_sim_stress`: `false` where it is
    /// declared (frame2.js:4125), set each frame from the time the
    /// simulation takes (41632–41634).
    pub c_sim_stress: bool,
    /// A map setting, Flash `MEAT_MODE` (MainTimeline.as:33747): `false`
    /// where it is declared (frame2.js:2362) and on reset (frame18.js:242),
    /// `true` from the map (frame2.js:12013). Dead bots count `deadtim`
    /// under it on every quality setting (37761).
    pub meat_mode: bool,
    /// The fire button went down since the last frame: the global
    /// `$AMAеМ`, `false` where it is declared (frame2.js:34), set `true`
    /// with the fire button by the mouse-down handler (27860) and `false`
    /// by the game loop (38285, 42094).
    pub fire_press_pending: bool,
    /// The jump key went down since the last frame: the global `$1p0pМ`,
    /// `false` where it is declared (frame2.js:35), set `true` with
    /// `key_up` by the key-down handler (27216) and `false` by the game
    /// loop (38293, 42100).
    pub key_up_pending: bool,
    /// Frame of the main timeline, the root's `currentFrame`: 18 while a
    /// level plays.
    pub main_timeline_frame: f64,
    /// The protected values were just stored, `vc_fresh` (`$рАIpН`):
    /// `true` where it is declared (frame2.js:8561), set by the level start
    /// (frame18.js:32) and `$TpоМНp` (frame2.js:38257), cleared at 38024.
    pub vc_fresh: bool,
    /// The frame handler may be restarted to unlag, `allow_unlag_fps`
    /// (`$oсclТ`, frame2.js:1042); set every frame (38300), read and
    /// cleared by `$ooloе` (1045–1047).
    pub allow_unlag_fps: bool,
    /// A server answer waits to be applied, `mp_get_done_hap`.
    pub mp_get_done_hap: bool,
    /// The connection was dropped on purpose, `mp_force_disconnect`.
    pub mp_force_disconnect: bool,
    /// Flash `RECONNECT_ON_LOST_CONNECTION`, the global `$TOрОT`, read only
    /// inside `if(false)` (frame2.js:38316–38317).
    pub reconnect_on_lost_connection: bool,
    /// `getTimer()` of the last server answer, `mp_ping1`.
    pub mp_ping1: f64,
    /// `getTimer()` when the simulation of the frame started, then the
    /// milliseconds it took, `c_sim_rt` (`$НlOpO`, frame2.js:38338, 41628).
    pub c_sim_rt: f64,
    /// The level has not drawn its first frame yet, Flash `firstframe`
    /// (`$TАeр1`): `true` where it is declared (frame2.js:4174) and at a
    /// level start (10626, frame18.js:294), `false` at the end of the
    /// first frame (41604).
    pub firstframe: bool,
    /// Left edge of the screen in world units, `$1oOАA` (frame2.js:4895),
    /// read by the on-screen test `$eМорН` (4900–4906).
    pub screen_min_x: f64,
    /// Top edge of the screen in world units, `$Mc0Tc` (frame2.js:4896).
    pub screen_min_y: f64,
    /// Right edge of the screen in world units, `$Ocpp0` (frame2.js:4897).
    pub screen_max_x: f64,
    /// Bottom edge of the screen in world units, `$АААTo` (frame2.js:4898).
    pub screen_max_y: f64,
    /// Flash `FREEZE_OFFSCREEN_ENTITIES`, the global `$оМОlо`: `true`
    /// where it is declared (frame2.js:382).
    pub freeze_offscreen_entities: bool,
    /// Smoothed frame time in ticks of 1/30 s, `WSPEED` (`$cAATе`): 0.5
    /// where it is declared (frame2.js:2441), set by `get_fps` (5551).
    pub wspeed: f64,
    /// Time shift may be used, `ALLOW_TIMESHIFT` (`$ОopеH`, frame2.js:4756).
    pub allow_timeshift: bool,
    /// Time shift running, `timeshift` (`$1НeOO`, frame2.js:4753).
    pub timeshift: f64,
    /// Time shift energy, `energy` (`$еO1Оl`, frame2.js:4755).
    pub energy: f64,
    /// Most time shift energy, `energy_max` (`$сlIоO`, frame2.js:4754).
    pub energy_max: f64,
    /// Flash `SCREEN_EFFECTS`, the global `$00МeI`: `true` where it is
    /// declared (frame2.js:2410), set from the settings (frame18.js:742–743).
    pub screen_effects: bool,
    /// The globals of `hurt_my_player`.
    pub hurt_feedback: crate::hurt_feedback::HurtFeedback,
    /// The health and energy bars the game loop reads back.
    pub hud: crate::hud::Hud,
    /// The local player's grenade throw.
    pub held_grenade: crate::held_grenade::HeldGrenade,
    /// The globals of `get_fps` besides the time stamps and the speeds.
    pub frame_rate: crate::fps::FrameRate,
    /// Opacity of the white screen flash `whitness` (`$eMpсp`); display.
    pub whitness_alpha: f64,
    /// The white screen flash is shown.
    pub whitness_visible: bool,
    /// Opacity of the overlay `globalThis.$OTIoMc`, which
    /// game/scripts/libs/flash.js:1219–1222 shows from 0; display.
    pub overlay_alpha: f64,
    /// The overlay `globalThis.$OTIoMc` is shown.
    pub overlay_visible: bool,
    /// Flake count, `flakes_total` (`$lАeАo`).
    pub flakes_total: f64,
    /// Pull of the camera toward a region, `lock_camera_intensity`
    /// (`$ННOlе`): 0 where it is declared (frame2.js:2165).
    pub lock_camera_intensity: f64,
    /// The region the camera is pulled to, `lock_camera_region`
    /// (`$OcIOО`): `null` where it is declared (frame2.js:2164) and after
    /// case 246 (actions.js:3355), a region by reference after case 245.
    pub lock_camera_region: CameraLock,
    /// `game.scaleX` and `game.scaleY`, set to `game_scale` when it
    /// changes (frame2.js:38722–38723).
    pub game_clip_scale: (f64, f64),
    /// Zoom applied to the clips, `lgame_scale` (`$ОТоM1`): 1 where it is
    /// declared (frame2.js:2156).
    pub lgame_scale: f64,
    /// Screen shake, `SHAKEAMMOUT` (`$МТАеМ`): 0 where it is declared
    /// (frame2.js:1345).
    pub shakeammout: f64,
    /// Player the camera follows after death or as a spectator,
    /// `death_cam` (`$ОMOTе`): -1 where it is declared (frame1.js:622).
    pub death_cam: f64,
    /// The camera eases toward its target, Flash `SOFT_SCREEN`
    /// (`$рpHсH`): `true` where it is declared (frame2.js:2409).
    pub soft_screen: bool,
    /// Speed of the spectator's free camera, the globals `$lHеeе` and
    /// `$0оНеc`: 0 where they are declared (frame2.js:4749–4750).
    pub spectator_speed: (f64, f64),
    /// Shift is held, the global `$НT1оl`: `true` on key down
    /// (frame2.js:27488), `false` on key up and reset (27814, 28181).
    pub key_shift: bool,
    /// The grenade key is down, the global `key_grenade` (`$MрAОО`):
    /// `false` where it is declared (frame2.js:4741) and at a level start
    /// (frame18.js:315).
    pub key_grenade: bool,
    /// A slow motion key is down, so holding it toggles once: the global
    /// `key_alt` (`$eO1Мс`), `false` at a level start (frame18.js:317).
    pub key_alt: bool,
    /// The gun the local player held before the last weapon switch,
    /// `last_gun_b4_psi` (`$ТОoc1`): -1 where it is declared
    /// (frame2.js:4135); Q switches back to it.
    pub last_gun_b4_psi: f64,
    /// `$OНАo1`: the weapon slots in the order the local player last chose
    /// them, at most 20; `[0]` where it is declared (frame2.js:4136),
    /// kept by `$AeАIр` (4137–4147) and read by Q (27318–27332).
    pub weapon_slot_order: Vec<f64>,
    /// The setting `Q_KEY_ACTION`: 1 makes Q go through the last chosen
    /// slots, anything else swaps with
    /// [`State::last_gun_b4_psi`] (frame2.js:27308).
    pub q_key_action: f64,
    /// Position of the cursor clip `myCursor` on the stage.
    pub cursor_position: (f64, f64),
    /// Vehicle the local player grabbed last in multiplayer,
    /// `mp_last_linked` (`$МоТMO`, frame2.js:40225).
    pub mp_last_linked: f64,
    /// Door each surface link follows, `surf_lnk_to` (`$сHрОT`); the
    /// links `surf_lnk` are pushed with it (frame2.js:5715–5717).
    pub surf_lnk_to: Vec<f64>,
    /// Loop variable `n2` of the barrel loop and `hurt_barrel`
    /// (frame2.js:41161, 17623).
    pub n2: f64,
    /// Loop variable `i6` (`$сI0рp`) where it is not declared with `let`
    /// (frame2.js:17416, 17431, 17467).
    pub i6: f64,
    /// Loop variable `is2` (`$0ОAНIр`) of the shield grenades in
    /// `physics_explosion_no_sprite` (frame2.js:17183).
    pub is2: f64,
    /// `allow`: no shield grenade covers the atom (frame2.js:17182).
    pub allow: bool,
    /// `expl_hurt_full` (`$оT1Te`): an explosion hurts its own team, set
    /// around a barrel's explosion (frame2.js:17640–17642).
    pub expl_hurt_full: bool,
    /// `dist_to_face` (`$ТТMpo`): 600 where it is declared
    /// (frame2.js:3650).
    pub dist_to_face: f64,
    /// `ALLOW_LIGHT_BREAK` (`$IHОIT`): `true` where it is declared
    /// (frame2.js:374).
    pub allow_light_break: bool,
    /// Lamp count, `lampstotal`.
    pub lampstotal: f64,
    /// Power of each lamp, `lamps_power2`; a lamp that is out has 0.
    pub lamps_power2: Vec<f64>,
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
    /// The globals of `handle_respawn_and_level_end` (frame2.js:42163–43096)
    /// and its callees that no other field holds.
    pub respawn: crate::respawn::Respawn,
    /// Flash `TOOLTIPS`, a setting: `true` where it is declared
    /// (frame2.js:4066), set from the settings menu (frame18.js:678–679);
    /// a [`State::default`] has it `false`.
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
    /// The hit sounds of `damage_sound_logic`.
    pub hit_sound: crate::hit_sound::HitSounds,
    /// The globals of the frame's last statements.
    pub frame_close: crate::frame_close::FrameClose,
    /// The globals of the main timeline's frame change and its callees.
    pub main_timeline: crate::main_timeline::MainTimeline,
    /// Damage the local player made, `$АTсре`, Flash `FUN_DAMAGE_MADE`:
    /// 0 where it is declared (frame2.js:43632).
    pub fun_damage_made: f64,
    /// Damage the local player took, `$I0рce`, Flash `FUN_DAMAGE_TAKEN`:
    /// 0 where it is declared (frame2.js:43634).
    pub fun_damage_taken: f64,
    /// Headshots the local player made, `$р0ТoI`, Flash
    /// `FUN_HEADSHOTS_MADE`: 0 where it is declared (frame2.js:43633).
    pub fun_headshots_made: f64,
    /// Projectiles of the local player that hit, `$poTMc`, Flash
    /// `FUN_NICE_BULLETS`: 0 where it is declared (frame2.js:43628).
    pub fun_nice_bullets: f64,
    /// `$НАоoO`, Flash `weapon_penetration_factor`: how far a bullet
    /// goes through a wall (frame2.js:29439–29441); 0 where it is declared
    /// (frame2.js:4663), 1 at each level start (frame18.js:49), set by a
    /// trigger action (actions.js:1982).
    pub weapon_penetration_factor: f64,
    /// `$MppHI`, Flash `TRIGGER_PROJECTILE_POWER`: the power of the
    /// projectile that runs a door's `onshot` trigger (frame2.js:29311);
    /// -1 where it is declared (frame2.js:368), read by trigger actions
    /// (actions.js:3285, 3292).
    pub trigger_projectile_power: f64,
    /// `possible_bullet_data` (`$MOI1А`, frame2.js:31429): where other
    /// players' projectiles were in the last 3 seconds, filled by
    /// `register_possible_bullet` (31543–31574) and read by
    /// `is_bullet_here_possible` (32273–32290); emptied at each level
    /// start (frame18.js:92).
    pub possible_bullet_data: Vec<PossibleBullet>,
    /// The global `mcc` (`$Т0TpА`, frame2.js:1005): the character a
    /// teleport grenade moves (frame2.js:30875); `None` until set.
    pub mcc: Option<Subject>,
    /// `$1еоHA` (frame2.js:38274), the Set of clips the frame loop
    /// interpolates with the atoms and then empties (41266–41270): the
    /// decorations case 300 follows a gun with (actions.js:3941), by
    /// index, in the order they were added, each once.
    pub interpolated_decors: Vec<f64>,
    /// Loop variable `a_int` (`$АeМАН`, frame2.js:1003) of the flare loops
    /// of `$О1ОOA` and `$TTОpс` (frame2.js:10236, 10253, 15888).
    pub a_int: f64,
    /// `optimalupd` (`$АelееO`): the light map is redrawn when a lamp
    /// breaks; `true` where it is declared (frame2.js:10149) and at each
    /// level load (10561), `false` once a redraw took too long (10212) or
    /// with light physics (10215–10216); a [`State::default`] has it
    /// `false`.
    pub optimalupd: bool,
    /// `naive_hit_confirmation` (`$НccрМ`): the server takes every hit;
    /// `false` where it is declared (frame2.js:375) and at each level
    /// start (frame18.js:69), `true` when the map loader finds a mark
    /// named `naive_hit_confirmation` (frame2.js:12070–12072); read by
    /// `is_bullet_here_possible` (32195).
    pub naive_hit_confirmation: bool,
    /// The anti-tamper copies `vc_cache` (`$pс1oМ`, frame2.js:8560), one
    /// hash per protected value (see
    /// [`crate::var_change_cache::store_protected_values`]).
    pub vc_cache: Vec<crate::var_change_cache::CachedValue>,
    /// The salt of the text hashes, `$TolHМA` (Flash `vs_salt`): a digit
    /// drawn when the script loads (frame2.js:8565).
    pub vs_salt: f64,
    /// Scale and position of the `game` clip's parent, `game.parent`.
    pub game_parent: crate::var_change_cache::ClipPlacement,
    /// `KINETIC_MODULE_ENABLED` (`$lесlА`).
    pub kinetic_module_enabled: bool,
    /// `mp_let_alive_players_hear_dead` (`$0cT11`).
    pub mp_let_alive_players_hear_dead: bool,
    /// `mp_allow_leaderboard_details` (`$lеIIр`).
    pub mp_allow_leaderboard_details: bool,
    /// `GUEST_ACCESS` (`$есeA`).
    pub guest_access: bool,
    /// The login of the saved account, `def_login` (`$Oeо0`).
    pub def_login: String,
    /// The multiplayer room's name, `MP_room_name` (`$I0Iср`).
    pub mp_room_name: String,
    /// `user_says_id` (`$p0Аос`): who said the line that ran the chat
    /// trigger; `undefined` where it is declared (frame2.js:10474), set
    /// only by `$AH01cр` (10476–10483), which the chat calls and this
    /// crate does not translate.
    pub user_says_id: crate::level_variables::VariableValue,
    /// `user_says_text` (`$ТсерО`): the line that ran the chat trigger;
    /// `undefined` where it is declared (frame2.js:10475), set only by
    /// `$AH01cр` (10481).
    pub user_says_text: crate::level_variables::VariableValue,
    /// `$ее1оАТ` holds a bitmap: the finished light map kept for the map
    /// text in [`crate::map_load::lighting::Lighting::lightmap_cache_key`]
    /// (frame2.js:10196–10200), which a redraw that does not use it lets go
    /// (10164).
    pub lightmap_cache: bool,
    /// `color_filter` (`$lI1ol`), the implicit global the color filter
    /// cases make (actions.js:4573, 4704, 4796): `undefined` (`None`) until
    /// one runs.
    pub color_filter: Option<crate::trigger::filters::ColorFilter>,
    /// The multiplayer map's name, `MP_map_name` (`$OМMО`).
    pub mp_map_name: String,
    /// The debug switch of the menus, `$lIТI11` (game/scripts/main.js:6,
    /// ui.js:117).
    pub main_debug_mode: bool,
    /// `match_details` of the multiplayer session (`$ММ[$OpНpp]`) is
    /// set: then [`State::netcode`] is its `netcode`.
    pub match_details_present: bool,
}

/// One entry of [`State::possible_bullet_data`]: `{x, y, currentFrame,
/// master, timer}` (frame2.js:31564–31572).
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
    /// Index of the grenade projectile that made the shield, `parentish`
    /// (frame2.js:28897).
    pub parentish: f64,
}

impl State {
    pub(crate) fn random(&mut self) -> Option<f64> {
        self.draws.pop_front()
    }
    /// The next `performance.now()` value, `None` when the caller supplied
    /// none.
    pub(crate) fn performance_now(&mut self) -> Option<f64> {
        self.performance_reads.pop_front()
    }
}

/// The NaN `Math.min` and `Math.max` return when an argument is NaN: the
/// pinned V8's x64 default NaN, whatever NaN came in (`minOfNaNFirst`,
/// `maxOfNaN` and `optimizedMin` of `tools/oracle/nan-bits.ts`, and a
/// heal of `parseFloat` of a text, actions.js:3431, in
/// target/custom-trigger49).
pub(crate) const MIN_MAX_NAN: f64 = f64::from_bits(0xFFF8_0000_0000_0000);

/// `Math.min(first, second)`: NaN where either is NaN
/// ([`MIN_MAX_NAN`]), -0 below +0.
pub(crate) fn js_min(first: f64, second: f64) -> f64 {
    if first.is_nan() || second.is_nan() {
        return MIN_MAX_NAN;
    }
    if first == 0.0 && second == 0.0 {
        return f64::from_bits(first.to_bits() | second.to_bits());
    }
    first.min(second)
}
/// `Math.max(first, second)`: NaN where either is NaN
/// ([`MIN_MAX_NAN`]), +0 above -0.
pub(crate) fn js_max(first: f64, second: f64) -> f64 {
    if first.is_nan() || second.is_nan() {
        return MIN_MAX_NAN;
    }
    if first == 0.0 && second == 0.0 {
        return f64::from_bits(first.to_bits() & second.to_bits());
    }
    first.max(second)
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
/// original's `i`, which every caller passes as `mc.idd`
/// (frame2.js:36071–36286). `clock` is passed to [`hurt`], and is the
/// `getTimer()` of [`crate::badge::inc_badge`] at the wall jump. Missing
/// characters, atoms, geometry or random draws return `None`.
///
/// Original: Collision, game/scripts/frame2.js:23609–24107
/// Flash: Collision, `flash/pb2_re34_fla/MainTimeline.as:21919`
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
                if player.position_vertical >= contact.bottom - state.sitmax * player.scale {
                    if player.position_vertical
                        <= contact.bottom + player.sit * state.sitmax * player.scale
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
                            < contact.left + state.player_width * player.scale
                            || player.position_horizontal
                                > contact.right - state.player_width * player.scale
                        {
                            if player.position_horizontal > (contact.left + contact.right) / 2.0 {
                                if !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        - state.player_width * player.scale
                                        - 5.0,
                                    contact.top - 75.0 * player.scale,
                                    &mut state.tracep,
                                )? || !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        - state.player_width * player.scale
                                        - 5.0,
                                    contact.top - 35.0 * player.scale,
                                    &mut state.tracep,
                                )? {
                                    state.horizontal_contact = -1.0;
                                    state.vertical_contact = 0.0;
                                }
                            } else {
                                if !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        + state.player_width * player.scale
                                        + 5.0,
                                    contact.top - 75.0 * player.scale,
                                    &mut state.tracep,
                                )? || !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        + state.player_width * player.scale
                                        + 5.0,
                                    contact.top - 35.0 * player.scale,
                                    &mut state.tracep,
                                )? {
                                    state.horizontal_contact = 1.0;
                                    state.vertical_contact = 0.0;
                                }
                            }
                        }
                        if state.vertical_contact != 0.0 {
                            if player.position_vertical > contact.top + 15.0 * player.scale {
                                player.tox *= 0.8;
                            }
                        }
                    } else {
                        if player.position_vertical > contact.bottom - 100.0 * player.scale {
                            state.horizontal_contact = 0.0;
                            state.vertical_contact = -1.0;
                            if player.position_horizontal > contact.right - 20.0 * player.scale {
                                state.horizontal_contact = -1.0;
                                state.vertical_contact = 0.0;
                            }
                            if player.position_horizontal < contact.left + 20.0 * player.scale {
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
                                            - 41.0 * player.scale
                                            - player.toy * state.gspeed,
                                    ),
                                );
                            }
                            state.horizontal_contact = state.horizontal_contact
                                - (player.position_horizontal - player.tox * state.gspeed);
                            state.vertical_contact = state.vertical_contact
                                - (player.position_vertical
                                    - 41.0 * player.scale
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
                                        - 5.0 * player.scale,
                                    player.position_vertical,
                                );
                                turn_bone(state, world, leg, target, character, 1.0)?;
                                player = world.mens.get_mut(character)?;
                                let leg = player.b_leg2;
                                let target = (
                                    player.position_horizontal - player.tox * 2.0
                                        + 5.0 * player.scale,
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
                                    - player.tox / 6.0 / player.scale)
                                    * state.thispulspeed
                                    * player.scale;
                                if player.tox
                                    > contact.surface_horizontal
                                        + 1.5 * state.thispulspeed * player.scale
                                {
                                    player.tox -= 1.5 * state.thispulspeed * player.scale;
                                } else {
                                    if player.tox
                                        < contact.surface_horizontal
                                            - 1.5 * state.thispulspeed * player.scale
                                    {
                                        player.tox += 1.5 * state.thispulspeed * player.scale;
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
