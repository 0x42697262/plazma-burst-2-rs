//! The frame scripts of the original with statements besides function
//! declarations: the text a gun class keeps for a frame, which
//! `frame_scripts` turns into a function after removing
//! `MovieClip(root).` and `if(MovieClip(root)!=null)`, so `currentLabel`
//! is the stage's frame label and the other names are the page's globals.
//! The clip's frame change runs the script of its new frame
//! ([`crate::gun_frame`]). One Rust function stands for one script;
//! `tools/oracle/gun-scripts.test.ts` checks that every such script of
//! the original is cited here. A `this.riflestatus.visible` write is the
//! display's [`Event::RifleStatusVisible`]; a sound is
//! [`Events::play_sound`].
use crate::atom::{World, index_value, slot};
use crate::contact::{Event, Events, Sound, State};
use crate::gun_frame::{READY_FRAME, goto_and_stop};
use crate::integration::Gun;
use crate::main_timeline::FrameLabel;

/// `picken_by` of a gun nobody holds.
const NOBODY: f64 = -1.0;

/// Reach of the hands while a rocket launcher reloads, then once loaded.
const ROCKET_HANDS: (f64, f64, f64) = (0.6, 0.6, 1.0);

/// Reach of the back hand while the pump moves, and once it is back.
const PUMP_HAND: (f64, f64) = (0.8, 1.0);

/// Reach of the hands of `gun_glock` as its slide moves back (frame 19)
/// and returns (frame 25).
const GLOCK_HANDS: (f64, f64, f64, f64) = (1.0, 0.2, 0.9, 0.7);

/// Reach of the hands of `gun_glock` when it is ready again after a
/// round.
const GLOCK_READY: (f64, f64) = (0.9, 1.0);

/// Reach of the hands of `gun_m4a1` as its magazine moves (frames 15
/// and 25) and once it loops (frame 4).
const M4A1_HANDS: (f64, f64, f64, f64) = (0.4, 0.3, 0.7, 1.0);

/// The frames `gun_glock` goes back to while not held: the reload start
/// (frame 8), and frames 15, 21 and 25.
const GLOCK_FRAMES: (f64, f64, f64, f64) = (14.0, 15.0, 21.0, 25.0);

/// The frames `gun_m4a1` goes back to: the reload start (frame 4), and
/// frames 11, 20 and 35.
const M4A1_FRAMES: (f64, f64, f64, f64) = (10.0, 11.0, 20.0, 35.0);

/// The frame a pump gun goes back to while not held: `gun_railgun`,
/// `gun_sniper` and `darkstar_1_cs_ragequit` (10), `gun_real_shotgun`
/// and `thetoppestkek_shotgun_nxs25` (6), a rocket launcher (23) and
/// `lostmydollar_rpg` (7).
const BACK_FRAMES: (f64, f64, f64, f64) = (10.0, 6.0, 23.0, 7.0);

/// Ticks until the next shot of a two-shot gun after its first, and of
/// the alien laser rifles, `darkstar_1_owo_rl` and `ditzy_focus_beam`.
const FIRE_TIMES: (f64, f64, f64, f64) = (15.0, 60.0, 45.0, 20.0);

/// Shots a gun is refilled with: two for `gun_oicw`, `roxxar_rifle` and
/// `incompetence_cr30`, one for `mrjaksnes_android_sniper` and the C9
/// grenade launchers, three for `gun_vehgun`.
const REFILLS: (f64, f64, f64) = (2.0, 1.0, 3.0);

/// `command` of a `gun_sp_sh` that gives itself away.
const GIVEN_AWAY: f64 = -10.0;

/// The frame `gun_sp_sh` loops from.
const SP_SH_LOOP: f64 = 10.0;

fn gun_mut(world: &mut World, gun: usize) -> Option<&mut Gun> {
    world.guns.get_mut(gun)
}

/// `currentLabel=="gaming"`: the stage shows the level.
fn is_gaming(state: &State) -> bool {
    FrameLabel::from_frame(state.main_timeline_frame) == Some(FrameLabel::Gaming)
}

/// `this.picken_by==-1||mens[this.picken_by][curwea]!=this.idd`: nobody
/// holds the gun in hand. `None` where `mens[picken_by]` is missing, on
/// which the original throws.
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn is_not_in_hand(world: &World, gun: usize) -> Option<bool> {
    let current = world.guns.get(gun)?;
    if current.picken_by == NOBODY {
        return Some(true);
    }
    let holder = world.mens.get(slot(current.picken_by)?)?;
    Some(holder.curwea != current.idd)
}

/// `this.gotoAndPlay(frame); this.floatframe=frame;`.
fn go_back(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
    frame: f64,
) -> Option<()> {
    goto_and_stop(state, world, events, gun, frame)?;
    gun_mut(world, gun)?.floatframe = frame;
    Some(())
}

/// `this.ready=true; this.gotoAndStop(2); this.floatframe=2;`.
fn ready_again(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    gun_mut(world, gun)?.ready = true;
    goto_and_stop(state, world, events, gun, READY_FRAME)?;
    gun_mut(world, gun)?.floatframe = READY_FRAME;
    Some(())
}

/// The sound `sound` at the gun's clip.
fn sound_at(
    state: &mut State,
    world: &World,
    events: &mut Events,
    gun: usize,
    sound: Sound,
) -> Option<()> {
    let current = world.guns.get(gun)?;
    crate::positioned_sound::play_sound(
        state,
        events,
        sound,
        current.position_horizontal,
        current.position_vertical,
    )?;
    Some(())
}

/// The `riflestatus` clip shows or hides.
fn show_rifle_status(events: &mut Events, gun: usize, is_visible: bool) -> Option<()> {
    events.push(Event::RifleStatusVisible(index_value(gun)?, is_visible));
    Some(())
}

/// Run the frame script of `class` for `frame` on gun `gun`, if the class
/// has one with statements.
///
/// The original compiles a class's frame texts once, at the first clip of
/// the class: it removes the type annotations `:void`, `:Number` and
/// `:Boolean`, `MovieClip(root).` and `if(MovieClip(root)!=null)` (so the
/// statement after that test always runs), makes the declarations of
/// `onmade`, `CanShoot` and `ThinkNow` methods of the clip, turns
/// `gun_invisgun`'s hiding of its vector drawing into `graphics.clear()`,
/// and wraps each text in a `try` that reports a throw and throws it
/// again. Each Rust script here, in [`crate::gun_script`] and in the
/// `onmade` modules of [`crate::map_load`] is one compiled text with these
/// changes applied, and a throw in it stops with `None`. The fallback the
/// compiler puts in place of an empty text is never used: no frame text is
/// empty (`tools/oracle/gun-scripts.test.ts`).
#[expect(clippy::float_cmp, reason = "A frame number matches exactly")]
pub(crate) fn run(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
    class: &str,
    frame: f64,
) -> Option<()> {
    let found = SCRIPTS
        .iter()
        .find(|(name, number, _)| *name == class && f64::from(*number) == frame);
    match found {
        Some((_, _, script)) => script(state, world, events, gun),
        None => Some(()),
    }
}

/// Whether `class` has a frame script with statements on `frame`.
#[expect(clippy::float_cmp, reason = "A frame number matches exactly")]
pub(crate) fn has_script(class: &str, frame: f64) -> bool {
    SCRIPTS
        .iter()
        .any(|(name, number, _)| *name == class && f64::from(*number) == frame)
}

/// A frame script: the state, the world, the events and the gun.
type Script = fn(&mut State, &mut World, &mut Events, usize) -> Option<()>;

/// Every frame script with statements, by class and frame.
///
/// # Incomplete
/// The original registers the table, each class and each class's frames
/// with its integrity scan, which keeps a copy of each and reads nothing
/// else of them: the scan is not translated.
const SCRIPTS: [(&str, u32, Script); 78] = [
    ("gun_gl", 14, gun_gl_14),
    ("gun_oicw", 4, gun_oicw_4),
    ("gun_oicw", 15, gun_oicw_15),
    ("gun_glock", 8, gun_glock_8),
    ("gun_glock", 17, gun_glock_17),
    ("gun_glock", 19, gun_glock_19),
    ("gun_glock", 23, gun_glock_23),
    ("gun_glock", 25, gun_glock_25),
    ("gun_glock", 27, gun_glock_27),
    ("gun_glock", 29, gun_glock_29),
    ("gun_pixel_rl", 15, gun_pixel_rl_15),
    ("gun_pixel_rl", 23, gun_pixel_rl_23),
    ("gun_pixel_rl", 25, gun_pixel_rl_25),
    ("gun_railgun", 6, gun_railgun_6),
    ("gun_railgun", 15, gun_railgun_15),
    ("gun_railgun", 18, gun_railgun_18),
    ("gun_real_shotgun", 5, gun_real_shotgun_5),
    ("gun_real_shotgun", 13, gun_real_shotgun_13),
    ("gun_rl", 15, gun_rl_15),
    ("gun_rl", 23, gun_rl_23),
    ("gun_rl", 25, gun_rl_25),
    ("gun_rl0", 15, gun_rl0_15),
    ("gun_rl0", 23, gun_rl0_23),
    ("gun_rl0", 25, gun_rl0_25),
    ("gun_sniper", 6, gun_sniper_6),
    ("gun_sniper", 15, gun_sniper_15),
    ("gun_sniper", 18, gun_sniper_18),
    ("gun_sniper", 25, gun_sniper_25),
    ("gun_sniper", 34, gun_sniper_34),
    ("gun_sniper", 37, gun_sniper_37),
    ("gun_sniper", 45, gun_sniper_45),
    ("gun_sniper", 54, gun_sniper_54),
    ("gun_sniper", 57, gun_sniper_57),
    ("gun_sp_sh", 3, gun_sp_sh_3),
    ("gun_sp_sh", 25, gun_sp_sh_25),
    ("gun_vehgun", 1, gun_vehgun_1),
    ("gun_vehgun", 5, gun_vehgun_5),
    ("gun_vehgun", 30, gun_vehgun_30),
    ("darkstar_1_usniper", 6, darkstar_1_usniper_6),
    ("lostmydollar_rpg", 10, lostmydollar_rpg_10),
    ("lostmydollar_rpg", 15, lostmydollar_rpg_15),
    ("lostmydollar_rpg", 30, lostmydollar_rpg_30),
    ("lostmydollar_rpg", 40, lostmydollar_rpg_40),
    (
        "lazyrain_alien_laser_rifle",
        3,
        lazyrain_alien_laser_rifle_3,
    ),
    (
        "lazyrain_alien_laser_rifle2",
        3,
        lazyrain_alien_laser_rifle2_3,
    ),
    ("roxxar_marksman_rifle", 6, roxxar_marksman_rifle_6),
    ("roxxar_marksman_rifle", 13, roxxar_marksman_rifle_13),
    ("roxxar_rifle", 4, roxxar_rifle_4),
    ("roxxar_rifle", 15, roxxar_rifle_15),
    ("mrjaksnes_android_sniper", 5, mrjaksnes_android_sniper_5),
    ("mrjaksnes_android_sniper", 20, mrjaksnes_android_sniper_20),
    ("incompetence_cr30", 4, incompetence_cr30_4),
    ("incompetence_cr30", 10, incompetence_cr30_10),
    ("darkstar_1_cs_ragequit", 6, darkstar_1_cs_ragequit_6),
    ("darkstar_1_cs_ragequit", 15, darkstar_1_cs_ragequit_15),
    ("darkstar_1_cs_ragequit", 18, darkstar_1_cs_ragequit_18),
    ("darkstar_1_cs_ragequit", 25, darkstar_1_cs_ragequit_25),
    ("darkstar_1_cs_ragequit", 34, darkstar_1_cs_ragequit_34),
    ("darkstar_1_cs_ragequit", 37, darkstar_1_cs_ragequit_37),
    ("darkstar_1_cs_ragequit", 45, darkstar_1_cs_ragequit_45),
    ("darkstar_1_cs_ragequit", 58, darkstar_1_cs_ragequit_58),
    ("darkstar_1_cs_ragequit", 61, darkstar_1_cs_ragequit_61),
    (
        "thetoppestkek_shotgun_nxs25",
        5,
        thetoppestkek_shotgun_nxs25_5,
    ),
    (
        "thetoppestkek_shotgun_nxs25",
        23,
        thetoppestkek_shotgun_nxs25_23,
    ),
    ("darkstar_1_owo_rl", 6, darkstar_1_owo_rl_6),
    ("darkstar_1_nade_c9", 6, darkstar_1_nade_c9_6),
    ("darkstar_1_nade_c9", 60, darkstar_1_nade_c9_60),
    ("darkstar_1_nade_c9b", 6, darkstar_1_nade_c9b_6),
    ("darkstar_1_nade_c9b", 60, darkstar_1_nade_c9b_60),
    ("ditzy_focus_beam", 3, ditzy_focus_beam_3),
    (
        "thetoppestkek_scavenger_sg",
        5,
        thetoppestkek_scavenger_sg_5,
    ),
    ("gun_m4a1", 4, gun_m4a1_4),
    ("gun_m4a1", 13, gun_m4a1_13),
    ("gun_m4a1", 15, gun_m4a1_15),
    ("gun_m4a1", 23, gun_m4a1_23),
    ("gun_m4a1", 25, gun_m4a1_25),
    ("gun_m4a1", 36, gun_m4a1_36),
    ("gun_m4a1", 38, gun_m4a1_38),
];

/// Outside multiplayer the gun is ready again at its second frame.
fn gun_gl_14(state: &mut State, world: &mut World, events: &mut Events, gun: usize) -> Option<()> {
    if !state.mp_mode {
        gun_mut(world, gun)?.ready = true;
        goto_and_stop(state, world, events, gun, READY_FRAME)?;
    }
    Some(())
}

/// The first shot of two: with a shot left, one is taken and the gun is
/// ready again after [`FIRE_TIMES`]`.0` ticks.
fn take_second_shot(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    if gun_mut(world, gun)?.shots_left >= 1.0 {
        let current = gun_mut(world, gun)?;
        current.shots_left -= 1.0;
        current.clip.fire_tim = FIRE_TIMES.0;
        ready_again(state, world, events, gun)?;
    }
    Some(())
}

/// Frame 4 of `gun_oicw`.
fn gun_oicw_4(state: &mut State, world: &mut World, events: &mut Events, gun: usize) -> Option<()> {
    take_second_shot(state, world, events, gun)
}

/// The shots are refilled to `shots` and the gun is ready.
fn refill(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
    shots: f64,
) -> Option<()> {
    gun_mut(world, gun)?.shots_left = shots;
    ready_again(state, world, events, gun)
}

/// Frame 15 of `gun_oicw`.
fn gun_oicw_15(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    refill(state, world, events, gun, REFILLS.0)
}

/// `curbullets<=0||(curbullets<maxbullets/2&&picken_by!=-1&&
/// !mens[picken_by].dead&&mens[picken_by][curwea]==idd&&
/// !mens[picken_by].act_fire)`: the magazine is empty, or under half
/// full while its living holder has it in hand and does not fire. `None`
/// where the holder is missing, on which the original throws.
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn must_reload(world: &World, gun: usize) -> Option<bool> {
    let current = world.guns.get(gun)?;
    if current.clip.curbullets <= 0.0 {
        return Some(true);
    }
    if !(current.clip.curbullets < current.clip.maxbullets / 2.0 && current.picken_by != NOBODY) {
        return Some(false);
    }
    let holder = world.mens.get(slot(current.picken_by)?)?;
    Some(!holder.dead && holder.curwea == current.idd && !holder.act_fire)
}

/// Frame 8 of `gun_glock`.
fn gun_glock_8(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    gun_mut(world, gun)?.clip.curbullets -= 1.0;
    if is_gaming(state) {
        if must_reload(world, gun)? {
            go_back(state, world, events, gun, GLOCK_FRAMES.0)?;
        } else {
            let (front, back) = GLOCK_READY;
            let current = gun_mut(world, gun)?;
            current.xpos1 = front;
            current.xpos2 = back;
            current.ready = true;
            goto_and_stop(state, world, events, gun, READY_FRAME)?;
        }
    }
    Some(())
}

/// While the stage shows the level and nobody has the gun in hand, it
/// goes back to `frame`.
fn back_unless_in_hand(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
    frame: f64,
) -> Option<()> {
    if is_gaming(state) && is_not_in_hand(world, gun)? {
        go_back(state, world, events, gun, frame)?;
    }
    Some(())
}

/// Frame 17 of `gun_glock`.
fn gun_glock_17(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, GLOCK_FRAMES.1)
}

/// Frame 19 of `gun_glock`.
fn gun_glock_19(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    let (front, back, _, _) = GLOCK_HANDS;
    let current = gun_mut(world, gun)?;
    current.xpos1 = front;
    current.xpos2 = back;
    Some(())
}

/// Frame 23 of `gun_glock`.
fn gun_glock_23(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, GLOCK_FRAMES.2)
}

/// Frame 25 of `gun_glock`.
fn gun_glock_25(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    let (_, _, front, back) = GLOCK_HANDS;
    let current = gun_mut(world, gun)?;
    current.xpos1 = front;
    current.xpos2 = back;
    Some(())
}

/// Frame 27 of `gun_glock`.
fn gun_glock_27(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, GLOCK_FRAMES.3)
}

/// The magazine is full again.
fn refill_magazine(world: &mut World, gun: usize) -> Option<()> {
    let current = gun_mut(world, gun)?;
    current.clip.curbullets = current.clip.maxbullets;
    Some(())
}

/// Frame 29 of `gun_glock`.
fn gun_glock_29(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    refill_magazine(world, gun)
}

/// The hands of a rocket launcher as it reloads.
fn rocket_reloading(world: &mut World, gun: usize) -> Option<()> {
    let (front, back, _) = ROCKET_HANDS;
    let current = gun_mut(world, gun)?;
    current.xpos1 = front;
    current.xpos2 = back;
    Some(())
}

/// The hands of a rocket launcher once loaded.
fn rocket_loaded(world: &mut World, gun: usize) -> Option<()> {
    let (front, _, back) = ROCKET_HANDS;
    let current = gun_mut(world, gun)?;
    current.xpos1 = front;
    current.xpos2 = back;
    Some(())
}

/// A rocket launcher loads: not in hand, it goes back to `frame`;
/// otherwise its hands are loaded and the reload sound plays.
fn rocket_load(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
    frame: f64,
) -> Option<()> {
    if is_gaming(state) {
        if is_not_in_hand(world, gun)? {
            go_back(state, world, events, gun, frame)?;
        } else {
            rocket_loaded(world, gun)?;
            sound_at(state, world, events, gun, Sound::RlReload)?;
        }
    }
    Some(())
}

/// Frame 15 of `gun_pixel_rl`.
fn gun_pixel_rl_15(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    rocket_reloading(world, gun)
}

/// Frame 23 of `gun_pixel_rl`.
fn gun_pixel_rl_23(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    rocket_loaded(world, gun)
}

/// Frame 25 of `gun_pixel_rl`.
fn gun_pixel_rl_25(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    rocket_load(state, world, events, gun, BACK_FRAMES.2)
}

/// The back hand moves with the pump.
fn pump_moves(world: &mut World, gun: usize) -> Option<()> {
    gun_mut(world, gun)?.xpos2 = PUMP_HAND.0;
    Some(())
}

/// The back hand is back on the pump.
fn pump_back(world: &mut World, gun: usize) -> Option<()> {
    gun_mut(world, gun)?.xpos2 = PUMP_HAND.1;
    Some(())
}

/// Frame 6 of `gun_railgun`.
fn gun_railgun_6(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_moves(world, gun)
}

/// Frame 15 of `gun_railgun`.
fn gun_railgun_15(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, BACK_FRAMES.0)
}

/// Frame 18 of `gun_railgun`.
fn gun_railgun_18(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    if is_gaming(state) {
        sound_at(state, world, events, gun, Sound::Reload)?;
        pump_back(world, gun)?;
    }
    Some(())
}

/// Frame 5 of `gun_real_shotgun`.
fn gun_real_shotgun_5(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_moves(world, gun)
}

/// A pump shotgun's pump returns: not in hand it goes back to `frame`,
/// otherwise its sound plays; the hand is back either way.
fn shotgun_pump(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
    frame: f64,
) -> Option<()> {
    if is_gaming(state) {
        if is_not_in_hand(world, gun)? {
            go_back(state, world, events, gun, frame)?;
        } else {
            sound_at(state, world, events, gun, Sound::WeaRealShotgunR)?;
        }
        pump_back(world, gun)?;
    }
    Some(())
}

/// Frame 13 of `gun_real_shotgun`.
fn gun_real_shotgun_13(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    shotgun_pump(state, world, events, gun, BACK_FRAMES.1)
}

/// Frame 15 of `gun_rl`.
fn gun_rl_15(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    rocket_reloading(world, gun)
}

/// Frame 23 of `gun_rl`.
fn gun_rl_23(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    rocket_loaded(world, gun)
}

/// Frame 25 of `gun_rl`.
fn gun_rl_25(state: &mut State, world: &mut World, events: &mut Events, gun: usize) -> Option<()> {
    rocket_load(state, world, events, gun, BACK_FRAMES.2)
}

/// Frame 15 of `gun_rl0`.
fn gun_rl0_15(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    rocket_reloading(world, gun)
}

/// Frame 23 of `gun_rl0`.
fn gun_rl0_23(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    rocket_loaded(world, gun)
}

/// Frame 25 of `gun_rl0`.
fn gun_rl0_25(state: &mut State, world: &mut World, events: &mut Events, gun: usize) -> Option<()> {
    rocket_load(state, world, events, gun, BACK_FRAMES.2)
}

/// The pump moves and the status lamp hides.
fn pump_moves_unlit(world: &mut World, events: &mut Events, gun: usize) -> Option<()> {
    pump_moves(world, gun)?;
    show_rifle_status(events, gun, false)
}

/// While the stage shows the level the back hand is back on the pump.
fn pump_back_in_level(state: &mut State, world: &mut World, gun: usize) -> Option<()> {
    if is_gaming(state) {
        pump_back(world, gun)?;
    }
    Some(())
}

/// Frame 6 of `gun_sniper`.
fn gun_sniper_6(
    _state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_moves_unlit(world, events, gun)
}

/// Frame 15 of `gun_sniper`.
fn gun_sniper_15(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, BACK_FRAMES.0)
}

/// Frame 18 of `gun_sniper`.
fn gun_sniper_18(
    state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_back_in_level(state, world, gun)
}

/// Frame 25 of `gun_sniper`.
fn gun_sniper_25(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_moves(world, gun)
}

/// Frame 34 of `gun_sniper`.
fn gun_sniper_34(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, BACK_FRAMES.0)
}

/// Frame 37 of `gun_sniper`.
fn gun_sniper_37(
    state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_back_in_level(state, world, gun)
}

/// Frame 45 of `gun_sniper`.
fn gun_sniper_45(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_moves(world, gun)
}

/// Frame 54 of `gun_sniper`.
fn gun_sniper_54(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, BACK_FRAMES.0)
}

/// Frame 57 of `gun_sniper`.
fn gun_sniper_57(
    state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_back_in_level(state, world, gun)
}

/// A held special shotgun gives itself away: its holder's hand empties,
/// it loses its power, the `picken_by` setter frees it and it is
/// destroyed.
fn gun_sp_sh_3(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    if is_gaming(state) && world.guns.get(gun)?.picken_by != NOBODY {
        let holder = slot(world.guns.get(gun)?.picken_by)?;
        world.mens.get_mut(holder)?.curwea = NOBODY;
        let current = gun_mut(world, gun)?;
        current.stat_power = 0.0;
        current.command = crate::script_value::ScriptValue::Number(GIVEN_AWAY);
        crate::gun_pickup::set_picken_by(state, world, events, gun, NOBODY)?;
        let idd = world.guns.get(gun)?.idd;
        crate::gun_pickup::destroy_gun(state, world, events, idd)?;
    }
    Some(())
}

/// Frame 25 of `gun_sp_sh`.
fn gun_sp_sh_25(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    goto_and_stop(state, world, events, gun, SP_SH_LOOP)
}

/// The vehicle gun's first frame: three shots; its function declarations
/// change nothing this crate holds.
fn gun_vehgun_1(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    gun_mut(world, gun)?.shots_left = REFILLS.2;
    Some(())
}

/// Frame 5 of `gun_vehgun`.
fn gun_vehgun_5(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    if gun_mut(world, gun)?.shots_left > 0.0 {
        gun_mut(world, gun)?.shots_left -= 1.0;
        ready_again(state, world, events, gun)?;
    }
    Some(())
}

/// Frame 30 of `gun_vehgun`.
fn gun_vehgun_30(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    gun_mut(world, gun)?.shots_left = REFILLS.2;
    sound_at(state, world, events, gun, Sound::TestSound)?;
    ready_again(state, world, events, gun)
}

/// Frame 6 of `darkstar_1_usniper`.
fn darkstar_1_usniper_6(
    _state: &mut State,
    _world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    show_rifle_status(events, gun, false)
}

/// Frame 10 of `lostmydollar_rpg`.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn lostmydollar_rpg_10(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    if is_gaming(state) {
        if is_not_in_hand(world, gun)? {
            go_back(state, world, events, gun, BACK_FRAMES.3)?;
        }
    }
    Some(())
}

/// Frame 15 of `lostmydollar_rpg`.
fn lostmydollar_rpg_15(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    rocket_reloading(world, gun)
}

/// Frame 30 of `lostmydollar_rpg`.
fn lostmydollar_rpg_30(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    rocket_loaded(world, gun)
}

/// Frame 40 of `lostmydollar_rpg`.
fn lostmydollar_rpg_40(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    rocket_load(state, world, events, gun, BACK_FRAMES.3)
}

/// A shot is taken and the gun is ready again after `ticks`.
fn shot_taken(world: &mut World, gun: usize, ticks: f64) -> Option<()> {
    let current = gun_mut(world, gun)?;
    current.shots_left -= 1.0;
    current.clip.fire_tim = ticks;
    current.ready = true;
    Some(())
}

/// Frame 3 of `lazyrain_alien_laser_rifle`.
fn lazyrain_alien_laser_rifle_3(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    shot_taken(world, gun, FIRE_TIMES.1)
}

/// Frame 3 of `lazyrain_alien_laser_rifle2`.
fn lazyrain_alien_laser_rifle2_3(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    shot_taken(world, gun, FIRE_TIMES.1)
}

/// Frame 6 of `roxxar_marksman_rifle`.
fn roxxar_marksman_rifle_6(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_moves(world, gun)
}

/// Frame 13 of `roxxar_marksman_rifle`.
fn roxxar_marksman_rifle_13(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_back(world, gun)
}

/// Frame 4 of `roxxar_rifle`.
fn roxxar_rifle_4(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    take_second_shot(state, world, events, gun)
}

/// Frame 15 of `roxxar_rifle`.
fn roxxar_rifle_15(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    refill(state, world, events, gun, REFILLS.0)
}

/// Frame 5 of `mrjaksnes_android_sniper`.
fn mrjaksnes_android_sniper_5(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    if gun_mut(world, gun)?.shots_left >= 1.0 {
        let current = gun_mut(world, gun)?;
        current.shots_left -= 1.0;
        current.clip.fire_tim = FIRE_TIMES.0;
        show_rifle_status(events, gun, false)?;
        ready_again(state, world, events, gun)?;
    }
    Some(())
}

/// Frame 20 of `mrjaksnes_android_sniper`.
fn mrjaksnes_android_sniper_20(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    gun_mut(world, gun)?.shots_left = REFILLS.1;
    show_rifle_status(events, gun, true)?;
    ready_again(state, world, events, gun)
}

/// Frame 4 of `incompetence_cr30`.
fn incompetence_cr30_4(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    take_second_shot(state, world, events, gun)
}

/// Frame 10 of `incompetence_cr30`.
fn incompetence_cr30_10(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    refill(state, world, events, gun, REFILLS.0)
}

/// Frame 6 of `darkstar_1_cs_ragequit`.
fn darkstar_1_cs_ragequit_6(
    _state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_moves_unlit(world, events, gun)
}

/// Frame 15 of `darkstar_1_cs_ragequit`.
fn darkstar_1_cs_ragequit_15(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, BACK_FRAMES.0)
}

/// Frame 18 of `darkstar_1_cs_ragequit`.
fn darkstar_1_cs_ragequit_18(
    state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_back_in_level(state, world, gun)
}

/// Frame 25 of `darkstar_1_cs_ragequit`.
fn darkstar_1_cs_ragequit_25(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_moves(world, gun)
}

/// Frame 34 of `darkstar_1_cs_ragequit`.
fn darkstar_1_cs_ragequit_34(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, BACK_FRAMES.0)
}

/// Frame 37 of `darkstar_1_cs_ragequit`.
fn darkstar_1_cs_ragequit_37(
    state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_back_in_level(state, world, gun)
}

/// Frame 45 of `darkstar_1_cs_ragequit`.
fn darkstar_1_cs_ragequit_45(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_moves(world, gun)
}

/// Frame 58 of `darkstar_1_cs_ragequit`.
fn darkstar_1_cs_ragequit_58(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, BACK_FRAMES.0)
}

/// Frame 61 of `darkstar_1_cs_ragequit`.
fn darkstar_1_cs_ragequit_61(
    state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_back_in_level(state, world, gun)
}

/// Frame 5 of `thetoppestkek_shotgun_nxs25`.
fn thetoppestkek_shotgun_nxs25_5(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_moves(world, gun)
}

/// Frame 23 of `thetoppestkek_shotgun_nxs25`.
fn thetoppestkek_shotgun_nxs25_23(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    shotgun_pump(state, world, events, gun, BACK_FRAMES.1)
}

/// Frame 6 of `darkstar_1_owo_rl`.
fn darkstar_1_owo_rl_6(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    shot_taken(world, gun, FIRE_TIMES.2)
}

/// Frame 6 of `darkstar_1_nade_c9`.
fn darkstar_1_nade_c9_6(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    take_second_shot(state, world, events, gun)
}

/// Frame 60 of `darkstar_1_nade_c9`.
fn darkstar_1_nade_c9_60(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    refill(state, world, events, gun, REFILLS.1)
}

/// Frame 6 of `darkstar_1_nade_c9b`.
fn darkstar_1_nade_c9b_6(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    take_second_shot(state, world, events, gun)
}

/// Frame 60 of `darkstar_1_nade_c9b`.
fn darkstar_1_nade_c9b_60(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    refill(state, world, events, gun, REFILLS.1)
}

/// Frame 3 of `ditzy_focus_beam`.
fn ditzy_focus_beam_3(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    shot_taken(world, gun, FIRE_TIMES.3)
}

/// Frame 5 of `thetoppestkek_scavenger_sg`.
fn thetoppestkek_scavenger_sg_5(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    pump_moves(world, gun)
}

/// Frame 4 of `gun_m4a1`.
fn gun_m4a1_4(state: &mut State, world: &mut World, events: &mut Events, gun: usize) -> Option<()> {
    gun_mut(world, gun)?.clip.curbullets -= 1.0;
    if is_gaming(state) {
        if must_reload(world, gun)? {
            goto_and_stop(state, world, events, gun, M4A1_FRAMES.0)?;
        } else {
            let (front, _, _, back) = M4A1_HANDS;
            let current = gun_mut(world, gun)?;
            current.xpos1 = front;
            current.xpos2 = back;
            current.ready = true;
            goto_and_stop(state, world, events, gun, READY_FRAME)?;
        }
    }
    Some(())
}

/// Frame 13 of `gun_m4a1`.
fn gun_m4a1_13(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, M4A1_FRAMES.1)
}

/// Frame 15 of `gun_m4a1`.
fn gun_m4a1_15(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    let (_, front, back, _) = M4A1_HANDS;
    let current = gun_mut(world, gun)?;
    current.xpos1 = front;
    current.xpos2 = back;
    Some(())
}

/// Frame 23 of `gun_m4a1`.
fn gun_m4a1_23(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, M4A1_FRAMES.2)
}

/// Frame 25 of `gun_m4a1`.
fn gun_m4a1_25(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    let (_, front, _, back) = M4A1_HANDS;
    let current = gun_mut(world, gun)?;
    current.xpos1 = front;
    current.xpos2 = back;
    Some(())
}

/// Frame 36 of `gun_m4a1`.
fn gun_m4a1_36(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    back_unless_in_hand(state, world, events, gun, M4A1_FRAMES.3)
}

/// Frame 38 of `gun_m4a1`.
fn gun_m4a1_38(
    _state: &mut State,
    world: &mut World,
    _events: &mut Events,
    gun: usize,
) -> Option<()> {
    refill_magazine(world, gun)
}
