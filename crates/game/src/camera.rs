//! The camera and the view of the game loop (frame2.js:38504–38752): the
//! camera follows a locked region, a dead player's or spectator's target,
//! or the local player toward the cursor; then the shake decays, the
//! banners and the heal hint are placed, a zoom change is applied and the
//! display layers follow `game`.
use crate::atom::{World, element, index_value, slot};
use crate::bone::morph_with_time_scale;
use crate::contact::{CameraLock, Event, Events, Player, State};
use crate::frame::FrameLocals;
use crate::map_load::level::ClipRef;
use crate::physics::{dist2_d, min_max};
use pb2_js_number::{js_round, js_sin};

/// Factor of `getTimer()` in the shake's sine.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38513–38513
const SHAKE_RATE: f64 = 0.05;

/// Ticks of `GSPEED2` the soft camera keeps of its position.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38574–38575
const SOFT_KEEP: f64 = 10.0;

/// Keep of the spectator camera's speed per tick of `WSPEED`.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38601–38602
const SPECTATOR_KEEP: f64 = 0.8;

/// Spectator camera acceleration with and without Shift.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38604–38604
const SPECTATOR_ACCELERATION: (f64, f64) = (18.0, 6.0);

/// Spectator zooms toggled by the fall key.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38616–38619
const SPECTATOR_ZOOM: (f64, f64) = (1.0, 0.25);

/// Opacity of the death screen from which a click moves the death camera.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38624–38624
const DEATH_CAM_DARKNESS: f64 = 0.25;

/// Shake below which it stops, its decay factor and its limit.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38655–38660
const SHAKE_DECAY: (f64, f64, f64) = (0.05, 0.93, 30.0);

/// Height of the team switch banner above the local player.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38670–38670
const NEW_ACTIVE_HEIGHT: f64 = 90.0;

/// Distance within which a fallen teammate can be revived.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38688–38688
const REVIVE_RANGE: f64 = 350.0;

/// Weapon class of the defibrillator.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38681–38681
const DEFIBRILLATOR_CLASS: f64 = 7.0;

/// Height of the heal hint above the teammate's body.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38702–38702
const HEAL_HINT_HEIGHT: f64 = 41.0;

fn character(world: &World, index: f64) -> Option<&Player> {
    world.mens.get(slot(index)?)
}

/// `Math.sin(getTimer()*0.05)*SHAKEAMMOUT*game_scale`.
fn shake(state: &State, clock: &mut impl FnMut() -> f64) -> f64 {
    js_sin(clock() * SHAKE_RATE) * state.shakeammout * state.game_scale
}

/// Move the camera: toward the locked region, with the death camera in
/// multiplayer or as a spectator, or with the local player.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38504–38653
pub fn update_camera(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.lock_camera_intensity > 0.0 {
        return lock_camera(state, world, clock);
    }
    let is_watching =
        (state.mp_mode && character(world, state.mp_myid)?.dead) || state.mp_spectator;
    if is_watching {
        watch(state, world, events, locals, clock)
    } else {
        follow_local_player(state, world, clock)
    }
}

/// The line that reads the locked region's `x`, which throws where
/// `lock_camera_region` is `null` or `undefined`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38512–38512
const LOCK_READ_LINE: u32 = 38512;

/// The camera moves toward the locked region by its intensity, one unit
/// of the scale more when the rounded position would not move. The
/// region is read where it is now; `null` or `undefined` throws at its
/// `x`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38506–38533
#[expect(
    clippy::float_cmp,
    reason = "The original compares the rounded position strictly"
)]
fn lock_camera(state: &mut State, world: &World, clock: &mut impl FnMut() -> f64) -> Option<()> {
    if state.lock_camera_intensity > 1.0 {
        state.lock_camera_intensity = 1.0;
    }
    state.xx2 = state.game_horizontal;
    state.yy2 = state.game_vertical;
    let region = match state.lock_camera_region {
        CameraLock::Region(at) => world.regions.get(at)?,
        CameraLock::Null | CameraLock::Undefined => {
            return crate::thrown::throw(state, crate::thrown::FRAME_SCRIPT, LOCK_READ_LINE);
        }
    };
    let (region_horizontal, region_vertical) =
        (region.position_horizontal, region.position_vertical);
    let (scale_horizontal, scale_vertical) = state.game_clip_scale;
    let intensity = state.lock_camera_intensity;
    state.xx = -region_horizontal * scale_horizontal * intensity
        + state.game_horizontal * (1.0 - intensity);
    state.yy = -region_vertical * scale_vertical * intensity
        + state.game_vertical * (1.0 - intensity)
        + shake(state, clock);
    if js_round(state.xx) == state.xx2 {
        if state.xx > -region_horizontal * scale_horizontal {
            state.xx -= scale_horizontal;
        }
        if state.xx < -region_horizontal * scale_horizontal {
            state.xx += scale_horizontal;
        }
    }
    if js_round(state.yy) == state.yy2 {
        if state.yy > -region_vertical * scale_vertical {
            state.yy -= scale_vertical;
        }
        if state.yy < -region_vertical * scale_vertical {
            state.yy += scale_vertical;
        }
    }
    state.game_horizontal = js_round(state.xx);
    state.game_vertical = js_round(state.yy);
    Some(())
}

/// The camera of a dead player or a spectator: it follows the watched
/// player, or a spectator's free camera moves with the arrow keys; the
/// fall key toggles a spectator's zoom and a click moves to the next
/// living player.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38539–38638
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::if_not_else,
    reason = "Keep the original comparisons of numbers, nested tests and branch order"
)]
fn watch(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.death_cam >= 0.0 && state.death_cam < state.playerstotal {
        follow_watched(state, world, events, locals, clock)?;
    } else {
        move_free_camera(state);
    }
    if state.mp_spectator {
        if state.key_fall {
            let (near, far) = SPECTATOR_ZOOM;
            if state.game_scale != near {
                state.game_scale = near;
            } else {
                state.game_scale = far;
            }
            state.key_fall = false;
        }
    }
    let can_switch = state.darkness_alpha >= DEATH_CAM_DARKNESS
        || state.mp_spectator
        || state.death_cam == -1.0
        || state.death_cam != state.mp_myid;
    if can_switch {
        if state.is_fire_held {
            state.is_fire_held = false;
            state.death_cam += 1.0;
            while state.death_cam < state.playerstotal
                && state.death_cam >= 0.0
                && state.death_cam != state.mp_myid
                && (character(world, state.death_cam)?.dead
                    || !character(world, state.death_cam)?.isplayer)
            {
                state.death_cam += 1.0;
            }
            if state.death_cam >= state.playerstotal {
                state.death_cam = -1.0;
            }
        }
    }
    Some(())
}

/// Follow the watched player: a spectator looks at its aim and takes its
/// view, a dead player looks at the cursor; a spectator's cursor follows.
/// The loop of the team colors uses the frame's local `i`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38543–38588
#[expect(
    clippy::float_cmp,
    clippy::manual_midpoint,
    reason = "The original compares the player indices strictly and halves a sum"
)]
fn follow_watched(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let old_horizontal = state.game_horizontal;
    let old_vertical = state.game_vertical;
    locals.old_horizontal = Some(old_horizontal);
    locals.old_vertical = Some(old_vertical);
    let look_horizontal;
    let look_vertical;
    if state.mp_spectator {
        if state.mp_myid != state.death_cam {
            state.mp_myid = state.death_cam;
            let mut index = 0.0;
            locals.loop_index = Some(index);
            while index < state.playerstotal {
                crate::spawn::update_team_color(state, world, events, index)?;
                index += 1.0;
                locals.loop_index = Some(index);
            }
        }
        let watched = character(world, state.death_cam)?;
        look_horizontal = watched.tarx * state.game_scale + state.game_horizontal;
        look_vertical = watched.tary * state.game_scale + state.game_vertical;
    } else {
        look_horizontal = min_max(0.0, state.mouse_x, state.screen_x);
        look_vertical = min_max(0.0, state.mouse_y, state.screen_y);
    }
    locals.look_horizontal = Some(look_horizontal);
    locals.look_vertical = Some(look_vertical);
    let discretion_horizontal = 1.0;
    let discretion_vertical = 1.0;
    locals.discretion_horizontal = Some(discretion_horizontal);
    locals.discretion_vertical = Some(discretion_vertical);
    let toe = character(world, state.death_cam)?.b_toe;
    let toe_horizontal = element(&world.atoms.ax, toe)?;
    let toe_vertical = element(&world.atoms.ay, toe)?;
    if state.soft_screen || state.mp_spectator {
        let keep = SOFT_KEEP / state.gspeed2;
        state.game_horizontal = js_round(
            discretion_horizontal
                * (((-toe_horizontal * state.game_scale + state.hscreen_x - look_horizontal
                    + state.hscreen_x)
                    + state.game_horizontal * SOFT_KEEP / state.gspeed2)
                    / (1.0 + keep)),
        ) / discretion_horizontal;
        state.game_vertical = js_round(
            discretion_vertical
                * (((-toe_vertical * state.game_scale + state.hscreen_y - look_vertical
                    + state.hscreen_y)
                    + state.game_vertical * SOFT_KEEP / state.gspeed2)
                    / (1.0 + keep)
                    + shake(state, clock)),
        ) / discretion_vertical;
    } else {
        state.game_horizontal = js_round(
            discretion_horizontal
                * ((-toe_horizontal * state.game_scale + state.hscreen_x - look_horizontal
                    + state.hscreen_x
                    + state.game_horizontal)
                    / 2.0),
        ) / discretion_horizontal;
        state.game_vertical = js_round(
            discretion_vertical
                * ((-toe_vertical * state.game_scale + state.hscreen_y - look_vertical
                    + state.hscreen_y
                    + state.game_vertical)
                    / 2.0
                    + shake(state, clock)),
        ) / discretion_vertical;
    }
    if state.mp_spectator {
        let (cursor_horizontal, cursor_vertical) = state.cursor_position;
        state.cursor_position = (
            (cursor_horizontal + look_horizontal) / 2.0 - state.game_horizontal + old_horizontal,
            (cursor_vertical + look_vertical) / 2.0 - state.game_vertical + old_vertical,
        );
        let (placed_horizontal, placed_vertical) = state.cursor_position;
        events.push(Event::PlaceCursor(placed_horizontal, placed_vertical));
    }
    Some(())
}

/// `(flag ? 1 : 0)`.
fn key_value(is_held: bool) -> f64 {
    if is_held {
        1.0
    } else {
        0.0
    }
}

/// The spectator's free camera slows down and moves with the arrow keys,
/// faster with Shift.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38590–38611
fn move_free_camera(state: &mut State) {
    let (speed_horizontal, speed_vertical) = state.spectator_speed;
    let mut horizontal = morph_with_time_scale(speed_horizontal, 0.0, SPECTATOR_KEEP, state.wspeed);
    let mut vertical = morph_with_time_scale(speed_vertical, 0.0, SPECTATOR_KEEP, state.wspeed);
    let (fast, slow) = SPECTATOR_ACCELERATION;
    let acceleration = if state.key_shift {
        fast
    } else {
        slow
    };
    let speed = acceleration * state.wspeed;
    horizontal -= (key_value(state.key_right) - key_value(state.key_left)) * speed;
    vertical -= (key_value(state.key_down) - key_value(state.key_up)) * speed;
    state.spectator_speed = (horizontal, vertical);
    state.game_horizontal += horizontal * state.wspeed;
    state.game_vertical += vertical * state.wspeed;
}

/// The camera follows the local player toward the cursor, eased by
/// `SOFT_SCREEN`; the death camera is the local player.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38641–38651
fn follow_local_player(
    state: &mut State,
    world: &World,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let toe = character(world, state.mp_myid)?.b_toe;
    let toe_horizontal = element(&world.atoms.ax, toe)?;
    let toe_vertical = element(&world.atoms.ay, toe)?;
    if state.soft_screen {
        state.game_horizontal = js_round(
            ((-toe_horizontal * state.game_scale + state.hscreen_x
                - min_max(0.0, state.mouse_x, state.screen_x)
                + state.hscreen_x)
                + state.game_horizontal * SOFT_KEEP / state.gspeed2)
                / (1.0 + SOFT_KEEP / state.gspeed2),
        );
        state.game_vertical = js_round(
            ((-toe_vertical * state.game_scale + state.hscreen_y
                - min_max(0.0, state.mouse_y, state.screen_y)
                + state.hscreen_y)
                + state.game_vertical * SOFT_KEEP / state.gspeed2)
                / (1.0 + SOFT_KEEP / state.gspeed2)
                + shake(state, clock),
        );
    } else {
        state.game_horizontal = js_round(
            (-toe_horizontal * state.game_scale + state.hscreen_x
                - min_max(0.0, state.mouse_x, state.screen_x)
                + state.hscreen_x
                + state.game_horizontal)
                / 2.0,
        );
        state.game_vertical = js_round(
            (-toe_vertical * state.game_scale + state.hscreen_y
                - min_max(0.0, state.mouse_y, state.screen_y)
                + state.hscreen_y
                + state.game_vertical)
                / 2.0
                + shake(state, clock),
        );
    }
    state.death_cam = state.mp_myid;
    Some(())
}

/// The shake decays; the banner, the heal hint, the zoom and the display
/// layers follow.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38655–38752
pub fn update_view(
    state: &mut State,
    world: &World,
    events: &mut Events,
    locals: &mut FrameLocals,
    frame_time: f64,
) -> Option<()> {
    decay_shake(state);
    let local = character(world, state.mp_myid)?;
    events.push(Event::PlaceNewActive(
        local.position_horizontal + state.game_horizontal,
        local.position_vertical - NEW_ACTIVE_HEIGHT + state.game_vertical,
    ));
    if !state.mp_spectator {
        show_heal_hint(state, world, events, locals)?;
    }
    apply_zoom(state, world, events)?;
    events.push(Event::PlaceLayers(
        state.game_horizontal,
        state.game_vertical,
        frame_time,
    ));
    place_surface_links(state, events, locals, frame_time)
}

/// Original: block in `$cHIIH`, game/scripts/frame2.js:38655–38663
fn decay_shake(state: &mut State) {
    let (least, keep, most) = SHAKE_DECAY;
    if state.shakeammout > least {
        state.shakeammout -= least;
        state.shakeammout *= keep;
        if state.shakeammout > most {
            state.shakeammout = most;
        }
    } else {
        state.shakeammout = 0.0;
    }
}

/// A living local player without a hunt, or holding a defibrillator,
/// sees a heal hint over the first fallen teammate within 350 units with
/// no broken limb while it holds a defibrillator. `mc` is the local
/// player and `ok` whether the hint is shown; the teammate loop uses the
/// frame's local `i2`, the gun loop the global `i3`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38673–38711
#[expect(clippy::float_cmp, reason = "The original compares numbers loosely")]
fn show_heal_hint(
    state: &mut State,
    world: &World,
    events: &mut Events,
    locals: &mut FrameLocals,
) -> Option<()> {
    let local_slot = slot(state.mp_myid)?;
    state.mc = ClipRef::Character(local_slot);
    let local = world.mens.get(local_slot)?;
    state.ok = false;
    if !local.dead {
        let mut may_revive = local.hunt == -1.0;
        if !may_revive && local.curwea != -1.0 {
            may_revive = world.guns.get(slot(local.curwea)?)?.stat_class == DEFIBRILLATOR_CLASS;
        }
        if may_revive {
            let mut teammate = 0.0;
            locals.second_loop_index = Some(teammate);
            while teammate < state.playerstotal && !state.ok {
                if teammate != state.mp_myid {
                    look_at_teammate(state, world, events, local_slot, teammate)?;
                }
                teammate += 1.0;
                locals.second_loop_index = Some(teammate);
            }
        }
    }
    if !state.ok {
        events.push(Event::HideHealHint);
    }
    Some(())
}

/// One teammate of the heal hint's loop.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38684–38705
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons of numbers and nested tests"
)]
fn look_at_teammate(
    state: &mut State,
    world: &World,
    events: &mut Events,
    local_slot: usize,
    teammate: f64,
) -> Option<()> {
    let local = world.mens.get(local_slot)?;
    let other = character(world, teammate)?;
    if other.io {
        if other.team == local.team {
            if other.dead || other.dying {
                if !other.brk_head && !other.brk_arms && !other.brk_legs && !other.brk_body {
                    let body_horizontal = element(&world.atoms.ax, other.b_body)?;
                    let body_vertical = element(&world.atoms.ay, other.b_body)?;
                    let distance = dist2_d(
                        body_horizontal,
                        body_vertical,
                        local.position_horizontal,
                        local.position_vertical,
                    );
                    if distance < REVIVE_RANGE {
                        find_defibrillator(state, world, events, other)?;
                    }
                }
            }
        }
    }
    Some(())
}

/// The gun loop of the heal hint, over the global `i3`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38692–38703
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons of numbers and nested tests"
)]
fn find_defibrillator(
    state: &mut State,
    world: &World,
    events: &mut Events,
    teammate: &Player,
) -> Option<()> {
    state.i3 = 0.0;
    while state.i3 < state.gunstotal && !state.ok {
        let gun = world.guns.get(slot(state.i3)?)?;
        if gun.io {
            if !gun.forcars {
                if gun.stat_class == DEFIBRILLATOR_CLASS {
                    if gun.picken_by == state.mp_myid {
                        state.ok = true;
                        let body_horizontal = element(&world.atoms.ax, teammate.b_body)?;
                        let body_vertical = element(&world.atoms.ay, teammate.b_body)?;
                        events.push(Event::ShowHealHint(
                            body_horizontal * state.game_scale + state.game_horizontal,
                            (body_vertical - HEAL_HINT_HEIGHT) * state.game_scale
                                + state.game_vertical,
                        ));
                    }
                }
            }
        }
        state.i3 += 1.0;
    }
    Some(())
}

/// A new zoom scales `game` and the layers and moves `game` to the local
/// player's toe against the cursor.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38715–38738
#[expect(
    clippy::float_cmp,
    reason = "The original compares the zooms loosely, both numbers"
)]
fn apply_zoom(state: &mut State, world: &World, events: &mut Events) -> Option<()> {
    if state.game_scale != state.lgame_scale {
        state.game_clip_scale = (state.game_scale, state.game_scale);
        events.push(Event::ScaleLayers(state.game_scale));
        state.lgame_scale = state.game_scale;
        let toe = character(world, state.mp_myid)?.b_toe;
        state.game_horizontal = js_round(
            -element(&world.atoms.ax, toe)? * state.game_scale + state.hscreen_x - state.mouse_x
                + state.hscreen_x,
        );
        state.game_vertical = js_round(
            -element(&world.atoms.ay, toe)? * state.game_scale + state.hscreen_y - state.mouse_y
                + state.hscreen_y,
        );
        if state.unlimited_screen_refresh_rate {
            events.push(Event::ClearInterpolatedClips);
        }
    }
    Some(())
}

/// Each surface link follows its door; the loop uses the frame's local
/// `i`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38747–38752
fn place_surface_links(
    state: &State,
    events: &mut Events,
    locals: &mut FrameLocals,
    frame_time: f64,
) -> Option<()> {
    let mut link = 0;
    locals.loop_index = Some(0.0);
    while link < state.surf_lnk_to.len() {
        let door = state.doors.get(slot(*state.surf_lnk_to.get(link)?)?)?;
        events.push(Event::PlaceSurfaceLink(
            index_value(link)?,
            door.position_horizontal,
            door.position_vertical,
            frame_time,
        ));
        link += 1;
        locals.loop_index = Some(index_value(link)?);
    }
    Some(())
}
