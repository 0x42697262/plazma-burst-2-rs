//! The health and energy bars of the game loop (frame2.js:41276–41341).
//!
//! The bars are clips `HUD.$1TTeсМ` makes (game/scripts/screens/HUD.js:
//! 111–259): the health box `$1оIlOр`, the vehicle's `$MТcTH` and the
//! energy's `$M1МТ1` (game/scripts/screens/GameScene.js:29–55). A bar's
//! `scaleX` is an accessor that keeps a new value only when it changes the
//! bar's width in whole pixels (HUD.js:107–110, 198–243), and the loop
//! reads back what it kept. Only the display reads the bars; the loop
//! leaves the global `xx` at the health or the energy share.
use crate::atom::{World, slot};
use crate::contact::{EffectKind, State, js_max, js_min};
use crate::frame::FrameLocals;
use crate::script_value::ScriptValue;
use pb2_js_number::js_ceil;

/// Width of a full bar in pixels before the render scale.
///
/// Original: literal in `HUD.$1TTeсМ`, game/scripts/screens/HUD.js:156–156
const BAR_WIDTH: f64 = 200.0;

/// The share a bar's width stops growing at.
///
/// Original: literal in `HUD.$001AeT`, game/scripts/screens/HUD.js:109–109
const BAR_SHARE_LIMIT: f64 = 1.1;

/// Frame of the health box without a damage over time, and with one.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41285–41287
const HEALTH_FRAMES: (f64, f64) = (1.0, 2.0);

/// Step by which the trailing health bar shrinks each tick.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41315–41315
const TRAIL_STEP: f64 = 0.01;

/// Vehicle index of a character on foot.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41331–41331
const ON_FOOT: f64 = -1.0;

/// The render scale `$Мoeрсc` where it is declared.
///
/// Original: literal in game/scripts/main.js:43–43
const DECLARED_RENDER_SCALE: f64 = 2.0;

/// The bars, as far as the loop reads and writes them.
#[derive(Debug, Clone, PartialEq)]
pub struct Hud {
    /// Flash `SCREEN_FADE_EFFECTS`, a setting: `true` where it is declared
    /// (frame2.js:2431), set from the menu (frame18.js:837, 841).
    pub screen_fade_effects: bool,
    /// The page's render scale `$Мoeрсc` (main.js:43, set on resize at
    /// 859–868), an input.
    pub render_scale: f64,
    /// The health box's `currentFrame`: 2 while a damage over time runs.
    pub health_frame: f64,
    /// What the health bar's `scaleX` accessor kept, `hp`.
    pub health_scale: f64,
    /// The health bar's `x`: the accessor object `hp` has none.
    pub health_horizontal: ScriptValue,
    /// What the trailing bar's `scaleX` accessor kept, `hp_over`.
    pub health_trail_scale: f64,
    /// The trailing bar's `x`, a plain property of its accessor object:
    /// `None` until the loop first writes it (frame2.js:41316), as the
    /// object has no such property before.
    pub health_trail_horizontal: Option<ScriptValue>,
    /// The number in the health box's text, `hp_txt`.
    pub health_text: f64,
    /// What the vehicle bar's `scaleX` accessor kept.
    pub vehicle_scale: f64,
    /// The number in the vehicle bar's text.
    pub vehicle_text: f64,
    /// The energy bar is shown: from its creation, until a trigger hides
    /// it (actions.js:3517) or multiplayer starts (frame18.js:370).
    pub energy_visible: bool,
    /// The number in the energy bar's text.
    pub energy_text: f64,
    /// What the energy bar's `scaleX` accessor kept, `en` (the same
    /// accessor as its `hp`).
    pub energy_scale: f64,
}

impl Default for Hud {
    fn default() -> Self {
        Self {
            screen_fade_effects: true,
            render_scale: DECLARED_RENDER_SCALE,
            health_frame: HEALTH_FRAMES.0,
            health_scale: 1.0,
            health_horizontal: ScriptValue::Undefined,
            health_trail_scale: 1.0,
            health_trail_horizontal: None,
            health_text: 0.0,
            vehicle_scale: 1.0,
            vehicle_text: 0.0,
            energy_visible: true,
            energy_text: 0.0,
            energy_scale: 1.0,
        }
    }
}

/// Whether a bar's width in whole pixels differs between the share it
/// shows and a new one.
///
/// Original: `HUD.$001AeT`, game/scripts/screens/HUD.js:107–110
#[expect(clippy::float_cmp, reason = "The original compares with `!==`")]
fn changes_width(shown: f64, new: f64, render_scale: f64) -> bool {
    js_max(
        0.0,
        js_ceil(BAR_WIDTH * render_scale * js_min(shown, BAR_SHARE_LIMIT)),
    ) != js_ceil(BAR_WIDTH * render_scale * js_min(new, BAR_SHARE_LIMIT))
}

/// The `scaleX` setter of a bar: it keeps the new share only when the
/// width changes, then redraws.
///
/// Original: anonymous setter in `HUD.$1TTeсМ`,
/// game/scripts/screens/HUD.js:223–230
fn set_bar_scale(kept: &mut f64, new: f64, render_scale: f64) {
    if changes_width(*kept, new, render_scale) {
        *kept = new;
    }
}

/// The health box's frame, the health and trailing bars, the vehicle's
/// bar and the energy bar of the local player. `None` where the original
/// reads a missing character or vehicle and throws.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41276–41341
/// Flash: `onEnterFrame`, `flash/pb2_re34_fla/MainTimeline.as:36848–36906`
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and exact comparisons"
)]
pub fn update_bars(state: &mut State, world: &World, locals: &mut FrameLocals) -> Option<()> {
    let mut has_damage_over_time = false;
    locals.effect_index = Some(0.0);
    loop {
        let effect = locals.effect_index?;
        let player = world.mens.get(slot(state.mp_myid)?)?;
        let count = f64::from(u32::try_from(player.effects.len()).ok()?);
        if effect >= count {
            break;
        }
        let is_dot = match player.effects.get(slot(effect)?)?.kind {
            EffectKind::Dot => true,
        };
        if is_dot {
            has_damage_over_time = true;
            break;
        }
        locals.effect_index = Some(effect + 1.0);
    }
    let (plain_frame, damage_frame) = HEALTH_FRAMES;
    let mut target_frame = plain_frame;
    if has_damage_over_time {
        target_frame = damage_frame;
    }
    let hud = &mut state.hud;
    if hud.health_frame != target_frame {
        hud.health_frame = target_frame;
    }
    let player = world.mens.get(slot(state.mp_myid)?)?;
    state.xx = js_max(player.hea / player.hmax, 0.0);
    set_bar_scale(&mut hud.health_scale, state.xx, hud.render_scale);
    if hud.health_trail_scale < state.xx {
        set_bar_scale(&mut hud.health_trail_scale, state.xx, hud.render_scale);
    } else if hud.health_trail_scale > state.xx {
        let shrunk = hud.health_trail_scale - TRAIL_STEP;
        set_bar_scale(&mut hud.health_trail_scale, shrunk, hud.render_scale);
    }
    hud.health_trail_horizontal = Some(hud.health_horizontal);
    if !hud.screen_fade_effects {
        if state.darkness_visible {
            if state.mp_mode {
                set_bar_scale(
                    &mut hud.health_trail_scale,
                    state.darkness_alpha,
                    hud.render_scale,
                );
            }
        }
    }
    hud.health_text = js_ceil(js_ceil(state.xx * player.hmax));
    if player.incar != ON_FOOT {
        let vehicle = world.vehicles.get(slot(player.incar)?)?;
        let share = js_max(vehicle.hea / vehicle.hmax, 0.0);
        set_bar_scale(&mut hud.vehicle_scale, share, hud.render_scale);
        let vehicle = world.vehicles.get(slot(player.incar)?)?;
        hud.vehicle_text = js_ceil(js_max(vehicle.hea, 0.0));
    }
    if hud.energy_visible {
        state.xx = js_max(state.energy / state.energy_max, 0.0);
        hud.energy_text = js_ceil(js_ceil(state.xx * state.energy_max));
        set_bar_scale(&mut hud.energy_scale, state.xx, hud.render_scale);
    }
    Some(())
}
