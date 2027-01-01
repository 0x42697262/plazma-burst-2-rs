//! The level's HUD, `HUD.build_game_screen`, which the level start calls
//! first. It makes the HUD's clips ([`ScreenEvent::CreateGameHud`]); of what
//! it does this module writes what the simulation and the translated HUD
//! code read: the `game` clip's transform, the bars, the menu, log and hero
//! panels, the sticker panel, the hint bar and the chat lines, and the
//! multiplayer buttons of `HUD.make_coop_timer`.
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::start_game::StartError;

/// The `game` clip's `x`, `y`, `scaleX` and `scaleY` after
/// `removeAllChildrenGraphicsAndResetTransform`.
fn reset_game_clip(state: &mut State) {
    state.game_clip_scale = (1.0, 1.0);
    state.game_horizontal = 0.0;
    state.game_vertical = 0.0;
}

/// Make the level's HUD; `clock` is `Date.now()`, which the co-op timer
/// reads.
///
/// # Errors
/// As [`crate::hud_buttons::make_coop_timer`], which makes the co-op
/// timer and the team buttons.
pub fn create_game_hud(
    state: &mut State,
    world: &crate::atom::World,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Result<(), StartError> {
    events.push(Event::Screen(ScreenEvent::CreateGameHud));
    reset_game_clip(state);
    create_bars(state);
    crate::hud_buttons::make_coop_timer(state, world, events, clock).map_err(
        |stop| match stop {
            crate::hud_buttons::HudStop::Thrown(site) => StartError::Thrown(site),
            crate::hud_buttons::HudStop::Untranslated(site) => StartError::Untranslated(site),
        },
    )?;
    crate::esc_menu::create_menu_panel(state);
    state.main_timeline.sticker_panel = Some(false);
    create_hint_bar(state);
    state.frame_close.panel_shown = true;
    state.main_timeline.mp_logs_shown = Some(false);
    create_chat_lines(state);
    create_chat_input_box(state);
    create_pause_panels(state);
    Ok(())
}

/// The chat input box is a new clip, shown, and its label a new text
/// field at its first frame.
fn create_chat_input_box(state: &mut State) {
    state.chat_input.box_shown = true;
    state
        .chat_input
        .set_label_frame(crate::chat_input::LABEL_FIRST_FRAME);
}

/// `hud_root` and the pause panel are new clips: shown.
fn create_pause_panels(state: &mut State) {
    state.esc_menu.hud_root_shown = true;
    state.esc_menu.pause_panel_shown = true;
}

/// The health, vehicle and energy bars are new clips: shown, at full
/// width, with no text and the plain frame. The settings
/// `SCREEN_FADE_EFFECTS` and the render scale stay.
fn create_bars(state: &mut State) {
    let fresh = crate::hud::Hud {
        screen_fade_effects: state.hud.screen_fade_effects,
        render_scale: state.hud.render_scale,
        ..crate::hud::Hud::default()
    };
    state.hud = fresh;
}

/// The hint bar `hint_bar` is a new clip: shown and opaque, its text
/// field given a plain text, so its `_htmlText` is `null`.
fn create_hint_bar(state: &mut State) {
    state.hint.visible = true;
    state.hint.alpha = crate::script_value::ScriptValue::Number(1.0);
    state.hint.text_alpha = 1.0;
    state.hint.text = None;
}

/// The chat clip's eleven lines are new clips: shown, opaque, at the
/// clip's top. A new clip has no `timer`; the level start sets it to 0
/// before anything reads it, so the old value stays here.
fn create_chat_lines(state: &mut State) {
    for line in &mut state.chat.lines {
        line.visible = true;
        line.alpha = 1.0;
        line.position_vertical = 0.0;
    }
}
