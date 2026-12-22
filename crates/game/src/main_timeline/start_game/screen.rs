//! The part of `StartGame` between the counts and the map
//! (game/scripts/frame18.js:343–1099): the cursor, the panels, the screen
//! overlays, the settings screen, the volumes, the statistics and the
//! multiplayer specials.
use crate::atom::World;
use crate::contact::{Event, Events, LevelEnd, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::screens::{CursorFrame, cursor_go_to_and_stop};
use crate::main_timeline::start_game::StartError;

/// `$М0AНс`, a getter of `globalThis` that always returns 30.
///
/// Original: anonymous getter, game/scripts/frame2.js:2443–2451
const DEFAULT_FPS: f64 = 30.0;

/// Effect slots with `HQ` and without.
///
/// Original: literals in `StartGame`, game/scripts/frame18.js:404–407
const EFFECT_SLOTS: (f64, f64) = (224.0, 128.0);

/// Blood overlays `stage["pb"+i4]` the level start hides.
///
/// Original: literal in `StartGame`, game/scripts/frame18.js:409–409
const OVERLAYS: f64 = 4.0;

/// Weapon icons of the weapon bar.
///
/// Original: literal in `StartGame`, game/scripts/frame18.js:364–364
const WEAPON_ICONS: f64 = 10.0;

/// Lines of the chat clip.
///
/// Original: literal in `StartGame`, game/scripts/frame18.js:415–415
const CHAT_ITEMS: f64 = 11.0;

/// The cursor, the frame rate, the panels and the level end.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:343–373
pub(crate) fn show_level_screen(state: &mut State, events: &mut Events) {
    cursor_go_to_and_stop(state, events, CursorFrame::Gaming);
    if !state.mp_mode {
        state.mp_myid = 0.0;
    }
    state.frame_rate.mp_fps = DEFAULT_FPS;
    state.main_timeline.level_start.mouse_down_seen = false;
    state.frame_close.menu_shown = false;
    state.frame_close.panel_shown = false;
    state.level_end_force = LevelEnd::Continue;
    state.upd_weps_i = 0.0;
    while state.upd_weps_i < WEAPON_ICONS {
        events.push(Event::Screen(ScreenEvent::RewindWeaponIcon(
            state.upd_weps_i,
        )));
        state.upd_weps_i += 1.0;
    }
    if state.mp_mode {
        state.easy_mode = false;
        state.hud.energy_visible = false;
    }
    state.expl_hurt_full = false;
}

/// The vehicle, pause and lag panels hide, the stage's quality follows
/// `HQ`, the zoom is reset, the darkness covers the screen, the white
/// flash hides, and the effect slots follow `HQ`.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:375–397
/// Original: block in `StartGame`, game/scripts/frame18.js:404–407
pub(crate) fn reset_overlays(state: &mut State, events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::HideVehicleBar));
    events.push(Event::Screen(ScreenEvent::HidePauseAndLagPanels));
    events.push(Event::Screen(ScreenEvent::StageQualityMedium(state.hq)));
    state.game_scale = 1.0;
    state.lgame_scale = 1.0;
    state.darkness_visible = true;
    state.darkness_alpha = 1.0;
    events.push(Event::Screen(ScreenEvent::DarknessFullSize));
    state.whitness_visible = false;
    state.whitness_alpha = 0.0;
    events.push(Event::Screen(ScreenEvent::HideJoint));
    let (high, low) = EFFECT_SLOTS;
    let slots = if state.hq {
        high
    } else {
        low
    };
    state.maxef = slots;
}

/// The blood overlays fade out and hide, then the chat lines, each with
/// its timer at 0; the stage takes the keyboard's focus.
///
/// # Errors
/// [`StartError::Thrown`] where an overlay or a chat line is missing.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:409–434
pub(crate) fn hide_overlays_and_chat(
    state: &mut State,
    events: &mut Events,
) -> Result<(), StartError> {
    state.i4 = 0.0;
    while state.i4 < OVERLAYS {
        let edge = crate::atom::slot(state.i4)
            .and_then(|index| state.screen_edges.edges.get_mut(index))
            .ok_or(StartError::Thrown("frame18.js", 411))?;
        edge.alpha = 0.0;
        edge.visible = false;
        state.i4 += 1.0;
    }
    state.loop_index = 0.0;
    while state.loop_index < CHAT_ITEMS {
        let line = crate::atom::slot(state.loop_index)
            .and_then(|index| state.chat.lines.get_mut(index))
            .ok_or(StartError::Thrown("frame18.js", 417))?;
        line.alpha = 0.0;
        line.visible = false;
        line.timer = 0.0;
        state.loop_index += 1.0;
    }
    events.push(Event::Screen(ScreenEvent::StageFocus));
    Ok(())
}

/// The settings screen's buttons show the settings and get their
/// handlers.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:442
pub(crate) fn show_settings(events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::SettingsScreenShown));
}

/// The volumes take the settings, the screen stops shaking, the
/// statistics start over, the fade clip hides, badges are on, the
/// multiplayer grenades and specials are forgotten and two HUD buttons
/// rewind.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:1047–1099
pub(crate) fn reset_statistics(state: &mut State, world: &mut World, events: &mut Events) {
    state.sound_mix.master_volume = state.sound_mix.fx_volume;
    state.sound_mix.vol2_volume = state.sound_mix.music_volume;
    state.shakeammout = 0.0;
    if !state.tooltips {
        events.push(Event::Screen(ScreenEvent::ClearCursorText));
    }
    state.fun_nice_bullets = 0.0;
    state.fun_spent_bullets = 0.0;
    state.fun_damage_made = 0.0;
    state.fun_headshots_made = 0.0;
    state.fun_damage_taken = 0.0;
    state.fun_time_spend = 0.0;
    state.fun_eliminated = 0.0;
    state.respawn.fade_visible = false;
    state.respawn.fade_alpha = 0.0;
    state.main_timeline.level_start.badges_enabled = true;
    state.respawn.mp_start_grenades_count = 0.0;
    state.respawn.mp_start_grenades_port_count = 0.0;
    state.respawn.mp_start_grenades_sh_count = 0.0;
    world.mp_myspecials.clear();
    state.mp_myspecials_total = 0.0;
    state.mp_assigning_special = -1.0;
    world.mp_specials.clear();
    state.main_timeline.level_start.mp_specials_total = 0.0;
    events.push(Event::Screen(ScreenEvent::RewindHudButtons));
}
