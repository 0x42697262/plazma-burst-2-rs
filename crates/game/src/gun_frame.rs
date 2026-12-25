//! The frames of a gun's clip. A gun clip runs the frame script of its
//! class whenever its frame changes (`InstallFrameChangeLogic`,
//! game/scripts/spritesheets.js:321–420), and the class's `looped` script
//! when it reaches its end (spritesheets.js:1782–1786). The scripts are
//! the text of `Guns.gun_class_scripts` in game/scripts/guns.js, which
//! `$АpННAA` (guns.js:6814–6880) turns into functions.
//!
//! The frame scripts with statements besides function declarations are
//! [`crate::gun_frame_script`].
use crate::atom::World;
use crate::contact::{Event, Events, State, js_max, js_min};
use crate::integration::Gun;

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
pub fn goto_and_stop(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
    frame: f64,
) -> Option<()> {
    let clip = gun_mut(world, gun)?;
    clip.current_frame = js_max(FIRST_FRAME, js_min(clip.total_frames, frame));
    frame_changed(state, world, events, gun)
}

/// `gotoAndStop(frame)` of a gun clip that no element of `guns` holds
/// (frame2.js:9103): `None` where its class has a script on the frame it
/// shows, which reaches its clip through `guns`.
///
/// Original: `MovieClip.gotoAndStop`, game/scripts/flash.js:996–1017
pub(crate) fn goto_and_stop_unlisted(clip: &mut Gun, frame: f64) -> Option<()> {
    clip.current_frame = js_max(FIRST_FRAME, js_min(clip.total_frames, frame));
    let Some(class) = crate::map_load::gun_class::class_of(&clip.model) else {
        return Some(());
    };
    if crate::gun_frame_script::has_script(class, clip.current_frame) {
        return None;
    }
    Some(())
}

/// `nextFrame()` of the clip of gun `gun`: past its last frame it goes
/// back to the first and runs the class's `looped` script, then the
/// frame script.
///
/// Original: `MovieClip.nextFrame`, game/scripts/flash.js:970–984
pub fn next_frame(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    let clip = gun_mut(world, gun)?;
    clip.current_frame += 1.0;
    if clip.current_frame > clip.total_frames {
        clip.current_frame = FIRST_FRAME;
        end_reached(state, world, events, gun)?;
    }
    frame_changed(state, world, events, gun)
}

/// `SetMCFrame` of a gun clip: a clip never plays, so it goes to `frame`
/// when it shows another.
///
/// Original: `$еcoсТ`, game/scripts/frame2.js:347–353
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub fn set_mc_frame(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
    frame: f64,
) -> Option<()> {
    if world.guns.get(gun)?.current_frame != frame {
        goto_and_stop(state, world, events, gun, frame)?;
    }
    Some(())
}

/// The frame change of a gun clip: the frame script of its class for the
/// new frame ([`crate::gun_frame_script`]). No class has a
/// `beforeFrameChange`, `default` or `afterFrameChange` script; the
/// class is the one `make_gun_by_class` made the clip of
/// ([`crate::map_load::gun_class::class_of`]).
///
/// Original: `mc.onFrameChanged` of `InstallFrameChangeLogic`, game/scripts/spritesheets.js:409–419
fn frame_changed(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    let clip = world.guns.get(gun)?;
    let Some(class) = crate::map_load::gun_class::class_of(&clip.model) else {
        return Some(());
    };
    let frame = clip.current_frame;
    crate::gun_frame_script::run(state, world, events, gun, class, frame)
}

/// The end of a gun clip: the `looped` script of its class.
///
/// Original: `mc.onEndReached` of `AssembleGunMovieClip`, game/scripts/spritesheets.js:1782–1786
pub fn end_reached(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    let index = crate::atom::index_value(gun)?;
    match world.guns.get(gun)?.model.as_str() {
        "gun_glock" => looped_gun_glock(gun_mut(world, gun)?),
        "gun_sniper" => looped_gun_sniper(events, index),
        "darkstar_1_usniper" => looped_darkstar_1_usniper(events, index),
        "mrjaksnes_android_sniper" => looped_mrjaksnes_android_sniper(events, index),
        "darkstar_1_cs_ragequit" => looped_darkstar_1_cs_ragequit(events, index),
        "gun_m4a1" => looped_gun_m4a1(state, world, events, gun)?,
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
fn looped_gun_m4a1(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
) -> Option<()> {
    let clip = gun_mut(world, gun)?;
    clip.xpos1 = M4A1_LOOPED_XPOS1;
    clip.xpos2 = LOOPED_XPOS2;
    clip.ready = true;
    goto_and_stop(state, world, events, gun, READY_FRAME)
}
