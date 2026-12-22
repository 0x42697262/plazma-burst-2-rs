//! The level's HUD, `HUD.$АAорI` (game/scripts/screens/GameScene.js:19–866),
//! which the level start calls first (game/scripts/frame18.js:36). It
//! makes the HUD's clips ([`ScreenEvent::CreateGameHud`]); of what it does
//! this module writes what the simulation and the translated HUD code
//! read: the `game` clip's transform, the bars, the menu, log and hero
//! panels, the sticker panel, the hint bar and the chat lines, and the
//! multiplayer buttons of `HUD.$ТНООH`.
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::start_game::StartError;

/// The `game` clip's `x`, `y`, `scaleX` and `scaleY` after
/// `removeAllChildrenGraphicsAndResetTransform`.
///
/// Original: `removeAllChildrenGraphicsAndResetTransform`, game/scripts/flash.js:917–928
fn reset_game_clip(state: &mut State) {
    state.game_clip_scale = (1.0, 1.0);
    state.game_horizontal = 0.0;
    state.game_vertical = 0.0;
}

/// Make the level's HUD.
///
/// # Errors
/// [`StartError::Untranslated`] in multiplayer, where `HUD.$ТНООH` makes
/// the co-op timer and the team buttons (GameScene.js:1071–1201), which
/// are not translated.
///
/// Original: block in `HUD.$АAорI`, game/scripts/screens/GameScene.js:21–23
/// Original: block in `HUD.$АAорI`, game/scripts/screens/GameScene.js:25–247
/// Original: block in `HUD.$АAорI`, game/scripts/screens/GameScene.js:248–259
/// Original: block in `HUD.$АAорI`, game/scripts/screens/GameScene.js:260–339
/// Original: block in `HUD.$АAорI`, game/scripts/screens/GameScene.js:340–636
/// Original: block in `HUD.$АAорI`, game/scripts/screens/GameScene.js:637–866
pub fn create_game_hud(state: &mut State, events: &mut Events) -> Result<(), StartError> {
    events.push(Event::Screen(ScreenEvent::CreateGameHud));
    reset_game_clip(state);
    create_bars(state);
    rebuild_team_buttons(state)?;
    state.frame_close.menu_shown = true;
    state.main_timeline.sticker_panel = Some(false);
    create_hint_bar(state);
    state.frame_close.panel_shown = true;
    state.main_timeline.mp_logs_shown = Some(false);
    create_chat_lines(state);
    Ok(())
}

/// The health, vehicle and energy bars are new clips: shown, at full
/// width, with no text and the plain frame. The settings
/// `SCREEN_FADE_EFFECTS` and the render scale stay.
///
/// Original: block in `HUD.$АAорI`, game/scripts/screens/GameScene.js:29–55
fn create_bars(state: &mut State) {
    let fresh = crate::hud::Hud {
        screen_fade_effects: state.hud.screen_fade_effects,
        render_scale: state.hud.render_scale,
        ..crate::hud::Hud::default()
    };
    state.hud = fresh;
}

/// `HUD.$ТНООH()`: the multiplayer button box loses its children and the
/// co-op timer is gone; in single player it returns there.
///
/// # Errors
/// [`StartError::Untranslated`] in multiplayer, at the first statement
/// past the return (GameScene.js:1071).
///
/// Original: block in `HUD.$ТНООH`, game/scripts/screens/GameScene.js:1057–1070
fn rebuild_team_buttons(state: &mut State) -> Result<(), StartError> {
    state.frame_close.has_coop_timer = false;
    if !state.mp_mode {
        return Ok(());
    }
    Err(StartError::Untranslated("screens/GameScene.js", 1071))
}

/// The hint bar `$Oc0TT` is a new clip: shown and opaque, its text field
/// given a plain text, so its `_htmlText` is `null`.
///
/// Original: block in `HUD.$АAорI`, game/scripts/screens/GameScene.js:314–328
fn create_hint_bar(state: &mut State) {
    state.hint.visible = true;
    state.hint.alpha = crate::script_value::ScriptValue::Number(1.0);
    state.hint.text_alpha = 1.0;
    state.hint.text = None;
}

/// The chat clip's eleven lines are new clips: shown, opaque, at the
/// clip's top. A new clip has no `timer`; the level start sets it to 0
/// before anything reads it (frame18.js:419), so the old value stays here.
///
/// Original: block in `HUD.$АAорI`, game/scripts/screens/GameScene.js:599–636
fn create_chat_lines(state: &mut State) {
    for line in &mut state.chat.lines {
        line.visible = true;
        line.alpha = 1.0;
        line.position_vertical = 0.0;
    }
}
