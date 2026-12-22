//! The frames of a gun's clip. A gun clip runs the frame script of its
//! class whenever its frame changes (`InstallFrameChangeLogic`,
//! game/scripts/spritesheets.js:321–420), and the class's `looped` script
//! when it reaches its end (spritesheets.js:1782–1786). The scripts are
//! the text of `Guns.gun_class_scripts` in game/scripts/guns.js, which
//! `$АpННAA` (guns.js:6814–6880) turns into functions.
//!
//! # Incomplete
//! The frame scripts with statements besides function declarations,
//! [`UNTRANSLATED_FRAME_SCRIPTS`], are not translated: where a gun clip
//! enters one of those frames, its frame change returns `None`. The
//! first frame of every class declares its functions again, which
//! changes nothing this crate models.
use crate::atom::World;
use crate::contact::{Event, Events, js_max, js_min};
use crate::integration::Gun;

/// The `(class, frame)` pairs of the frame scripts of game/scripts/guns.js
/// that hold statements besides function declarations: none is
/// translated. `tools/oracle/gun-scripts.test.ts` checks the list against
/// guns.js.
pub const UNTRANSLATED_FRAME_SCRIPTS: [(&str, u32); 78] = [
    ("gun_gl", 14),
    ("gun_oicw", 4),
    ("gun_oicw", 15),
    ("gun_glock", 8),
    ("gun_glock", 17),
    ("gun_glock", 19),
    ("gun_glock", 23),
    ("gun_glock", 25),
    ("gun_glock", 27),
    ("gun_glock", 29),
    ("gun_pixel_rl", 15),
    ("gun_pixel_rl", 23),
    ("gun_pixel_rl", 25),
    ("gun_railgun", 6),
    ("gun_railgun", 15),
    ("gun_railgun", 18),
    ("gun_real_shotgun", 5),
    ("gun_real_shotgun", 13),
    ("gun_rl", 15),
    ("gun_rl", 23),
    ("gun_rl", 25),
    ("gun_rl0", 15),
    ("gun_rl0", 23),
    ("gun_rl0", 25),
    ("gun_sniper", 6),
    ("gun_sniper", 15),
    ("gun_sniper", 18),
    ("gun_sniper", 25),
    ("gun_sniper", 34),
    ("gun_sniper", 37),
    ("gun_sniper", 45),
    ("gun_sniper", 54),
    ("gun_sniper", 57),
    ("gun_sp_sh", 3),
    ("gun_sp_sh", 25),
    ("gun_vehgun", 1),
    ("gun_vehgun", 5),
    ("gun_vehgun", 30),
    ("darkstar_1_usniper", 6),
    ("lostmydollar_rpg", 10),
    ("lostmydollar_rpg", 15),
    ("lostmydollar_rpg", 30),
    ("lostmydollar_rpg", 40),
    ("lazyrain_alien_laser_rifle", 3),
    ("lazyrain_alien_laser_rifle2", 3),
    ("roxxar_marksman_rifle", 6),
    ("roxxar_marksman_rifle", 13),
    ("roxxar_rifle", 4),
    ("roxxar_rifle", 15),
    ("mrjaksnes_android_sniper", 5),
    ("mrjaksnes_android_sniper", 20),
    ("incompetence_cr30", 4),
    ("incompetence_cr30", 10),
    ("darkstar_1_cs_ragequit", 6),
    ("darkstar_1_cs_ragequit", 15),
    ("darkstar_1_cs_ragequit", 18),
    ("darkstar_1_cs_ragequit", 25),
    ("darkstar_1_cs_ragequit", 34),
    ("darkstar_1_cs_ragequit", 37),
    ("darkstar_1_cs_ragequit", 45),
    ("darkstar_1_cs_ragequit", 58),
    ("darkstar_1_cs_ragequit", 61),
    ("thetoppestkek_shotgun_nxs25", 5),
    ("thetoppestkek_shotgun_nxs25", 23),
    ("darkstar_1_owo_rl", 6),
    ("darkstar_1_nade_c9", 6),
    ("darkstar_1_nade_c9", 60),
    ("darkstar_1_nade_c9b", 6),
    ("darkstar_1_nade_c9b", 60),
    ("ditzy_focus_beam", 3),
    ("thetoppestkek_scavenger_sg", 5),
    ("gun_m4a1", 4),
    ("gun_m4a1", 13),
    ("gun_m4a1", 15),
    ("gun_m4a1", 23),
    ("gun_m4a1", 25),
    ("gun_m4a1", 36),
    ("gun_m4a1", 38),
];

/// First frame of a clip.
///
/// Original: literal in `MovieClip.gotoAndStop`, game/scripts/flash.js:1011–1011
const FIRST_FRAME: f64 = 1.0;

/// Frame a ready gun shows.
///
/// Original: literal in `$0TlIcM`, game/scripts/frame2.js:9081–9081
pub const READY_FRAME: f64 = 2.0;

/// Reach of the front hand of `gun_glock` once its clip loops.
///
/// Original: literal in `looped` of `gun_glock`, game/scripts/guns.js:941–941
const GLOCK_LOOPED_XPOS1: f64 = 0.9;

/// Reach of the back hand of `gun_glock` and `gun_m4a1` once their clip
/// loops.
///
/// Original: literal in `looped` of `gun_glock`, game/scripts/guns.js:942–942
const LOOPED_XPOS2: f64 = 1.0;

/// Reach of the front hand of `gun_m4a1` once its clip loops.
///
/// Original: literal in `looped` of `gun_m4a1`, game/scripts/guns.js:6797–6797
const M4A1_LOOPED_XPOS1: f64 = 0.4;

fn gun_mut(world: &mut World, gun: usize) -> Option<&mut Gun> {
    world.guns.get_mut(gun)
}

/// `gotoAndStop(frame)` of the clip of gun `gun`, then its frame script.
///
/// Original: `MovieClip.gotoAndStop`, game/scripts/flash.js:996–1017
pub fn goto_and_stop(world: &mut World, events: &mut Events, gun: usize, frame: f64) -> Option<()> {
    let clip = gun_mut(world, gun)?;
    clip.current_frame = js_max(FIRST_FRAME, js_min(clip.total_frames, frame));
    frame_changed(world, events, gun)
}

/// `nextFrame()` of the clip of gun `gun`: past its last frame it goes
/// back to the first and runs the class's `looped` script, then the
/// frame script.
///
/// Original: `MovieClip.nextFrame`, game/scripts/flash.js:970–984
pub fn next_frame(world: &mut World, events: &mut Events, gun: usize) -> Option<()> {
    let clip = gun_mut(world, gun)?;
    clip.current_frame += 1.0;
    if clip.current_frame > clip.total_frames {
        clip.current_frame = FIRST_FRAME;
        end_reached(world, events, gun)?;
    }
    frame_changed(world, events, gun)
}

/// `SetMCFrame` of a gun clip: a clip never plays, so it goes to `frame`
/// when it shows another.
///
/// Original: `$еcoсТ`, game/scripts/frame2.js:347–353
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub fn set_mc_frame(world: &mut World, events: &mut Events, gun: usize, frame: f64) -> Option<()> {
    if world.guns.get(gun)?.current_frame != frame {
        goto_and_stop(world, events, gun, frame)?;
    }
    Some(())
}

/// The frame change of a gun clip: the frame script of its class for the
/// new frame. No class has a `beforeFrameChange`, `default` or
/// `afterFrameChange` script.
///
/// Original: `mc.onFrameChanged` of `InstallFrameChangeLogic`, game/scripts/spritesheets.js:409–419
fn frame_changed(world: &mut World, _events: &mut Events, gun: usize) -> Option<()> {
    let clip = world.guns.get(gun)?;
    let is_untranslated = UNTRANSLATED_FRAME_SCRIPTS.iter().any(|(class, frame)| {
        *class == clip.model && f64::from(*frame).total_cmp(&clip.current_frame).is_eq()
    });
    if is_untranslated {
        return None;
    }
    Some(())
}

/// The end of a gun clip: the `looped` script of its class.
///
/// Original: `mc.onEndReached` of `AssembleGunMovieClip`, game/scripts/spritesheets.js:1782–1786
pub fn end_reached(world: &mut World, events: &mut Events, gun: usize) -> Option<()> {
    let index = crate::atom::index_value(gun)?;
    match world.guns.get(gun)?.model.as_str() {
        "gun_glock" => looped_gun_glock(gun_mut(world, gun)?),
        "gun_sniper" => looped_gun_sniper(events, index),
        "darkstar_1_usniper" => looped_darkstar_1_usniper(events, index),
        "mrjaksnes_android_sniper" => looped_mrjaksnes_android_sniper(events, index),
        "darkstar_1_cs_ragequit" => looped_darkstar_1_cs_ragequit(events, index),
        "gun_m4a1" => looped_gun_m4a1(world, events, gun)?,
        _ => {}
    }
    Some(())
}

/// The hands move back once the clip loops.
///
/// Original: `looped` of `gun_glock`, game/scripts/guns.js:941–942
fn looped_gun_glock(gun: &mut Gun) {
    gun.xpos1 = GLOCK_LOOPED_XPOS1;
    gun.xpos2 = LOOPED_XPOS2;
}

/// The status lamp shows again.
///
/// Original: `looped` of `gun_sniper`, game/scripts/guns.js:2251–2251
fn looped_gun_sniper(events: &mut Events, gun: f64) {
    events.push(Event::RifleStatusVisible(gun, true));
}

/// The status lamp shows again.
///
/// Original: `looped` of `darkstar_1_usniper`, game/scripts/guns.js:3079–3079
fn looped_darkstar_1_usniper(events: &mut Events, gun: f64) {
    events.push(Event::RifleStatusVisible(gun, true));
}

/// The status lamp shows again.
///
/// Original: `looped` of `mrjaksnes_android_sniper`, game/scripts/guns.js:4336–4336
fn looped_mrjaksnes_android_sniper(events: &mut Events, gun: f64) {
    events.push(Event::RifleStatusVisible(gun, true));
}

/// The status lamp shows again.
///
/// Original: `looped` of `darkstar_1_cs_ragequit`, game/scripts/guns.js:4632–4632
fn looped_darkstar_1_cs_ragequit(events: &mut Events, gun: f64) {
    events.push(Event::RifleStatusVisible(gun, true));
}

/// The hands move back and the gun is ready at its second frame.
///
/// Original: `looped` of `gun_m4a1`, game/scripts/guns.js:6797–6802
fn looped_gun_m4a1(world: &mut World, events: &mut Events, gun: usize) -> Option<()> {
    let clip = gun_mut(world, gun)?;
    clip.xpos1 = M4A1_LOOPED_XPOS1;
    clip.xpos2 = LOOPED_XPOS2;
    clip.ready = true;
    goto_and_stop(world, events, gun, READY_FRAME)
}
