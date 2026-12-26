//! A lamp's break: `shot_light`, the lamp going out with its flares,
//! and the redraw of the light map it asks for.
use crate::atom::{World, slot};
use crate::barrel::number_at;
use crate::bullet_logic::events::BulletEvent;
use crate::contact::{Event, Events, Sound, State};
use crate::effect::{METAL_EFFECT, SPARK_EFFECT, effect};
use crate::swim::TEAM_MODE;
use alloc::vec::Vec;

/// Spread of the speed of `shot_light`'s sparks around 0.
const SPARK_SPREAD: f64 = 0.5;

/// Number of metal sparks of `shot_light`.
const SHOT_LIGHT_SPARKS: usize = 3;

/// A draw above this plays the first glass sound.
const SOUND_CHOICE: f64 = 0.5;

/// `shot_light(lamp)`: with lamps breakable, a spark and three metal
/// sparks of random speeds at the lamp, a glass sound, and the lamp goes
/// out. `None` where the original throws: a failing effect, a missing
/// draw, or a missing flare.
pub(crate) fn shot_light(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    lamp: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if state.allow_light_break {
        let horizontal = number_at(&state.lamps_x, lamp);
        let vertical = number_at(&state.lamps_y, lamp);
        effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            SPARK_EFFECT,
            0.0,
            0.0,
        )?;
        for _ in 0..SHOT_LIGHT_SPARKS {
            let horizontal = number_at(&state.lamps_x, lamp);
            let vertical = number_at(&state.lamps_y, lamp);
            let first = state.random()? - SPARK_SPREAD;
            let second = state.random()? - SPARK_SPREAD;
            effect(
                state,
                world,
                events,
                horizontal,
                vertical,
                METAL_EFFECT,
                first,
                second,
            )?;
        }
        let horizontal = number_at(&state.lamps_x, lamp);
        let vertical = number_at(&state.lamps_y, lamp);
        if state.random()? > SOUND_CHOICE {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::Glass1,
                horizontal,
                vertical,
            )?;
        } else {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::Glass2,
                horizontal,
                vertical,
            )?;
        }
        turn_off_lamp(state, world, events, lamp, clock)?;
    }
    Some(())
}

/// A lamp's power once `turn_off_lamp` switches it off.
const LAMP_OFF_POWER: f64 = 0.0;

/// `turn_off_lamp(lamp)`: the lamp's power drops to 0, each flare at
/// the lamp hides and shrinks to nothing (the loop variable is the
/// global `a_int`), and the light map is redrawn outside multiplayer
/// or in a team match. `None` where the original throws, a missing
/// flare, and where the power cannot be kept ([`set_lamp_power`]).
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::nonminimal_bool,
    reason = "Keep the original exact comparisons, nested tests and conditions"
)]
pub(crate) fn turn_off_lamp(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    lamp: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    set_lamp_power(state, lamp, LAMP_OFF_POWER)?;
    state.a_int = 0.0;
    while state.a_int < world.flares.flarestotal {
        let flare = world.flares.flare.get(slot(state.a_int)?)?;
        if flare.position_horizontal == number_at(&state.lamps_x, lamp) {
            if flare.position_vertical == number_at(&state.lamps_y, lamp) {
                world.flares.flare.get_mut(slot(state.a_int)?)?.visible = false;
                events.push(Event::Bullet(BulletEvent::HideFlare(state.a_int)));
            }
        }
        state.a_int += 1.0;
    }
    if !state.mp_mode || (state.mp_mode && state.game_mode == TEAM_MODE) {
        update_lightmap(state, events, clock)?;
    }
    Some(())
}

/// `lamps_power2[lamp]=power`: the element past the last one is added;
/// `None` for an index that is no array index or further out, which
/// would add a property or holes.
fn set_lamp_power(state: &mut State, lamp: f64, power: f64) -> Option<()> {
    let at = slot(lamp)?;
    if at == state.lamps_power2.len() {
        state.lamps_power2.push(power);
        return Some(());
    }
    *state.lamps_power2.get_mut(at)? = power;
    Some(())
}

/// A lamp's power once `turn_on_lamp` switches it on.
const LAMP_ON_POWER: f64 = 1.0;

/// `turn_on_lamp(lamp)`: the lamp's power goes back to 1, each flare at
/// the lamp grows back to its size (`scaleX` written twice, as
/// `turn_off_lamp` does; `visible` stays as a break left it; the loop
/// variable is the global `a_int`), and the light map is redrawn
/// outside multiplayer or in a team match. `None` where the original
/// throws, a missing flare, and where the power cannot be kept
/// ([`set_lamp_power`]).
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::nonminimal_bool,
    reason = "Keep the original exact comparisons, nested tests and conditions"
)]
pub(crate) fn turn_on_lamp(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    lamp: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    set_lamp_power(state, lamp, LAMP_ON_POWER)?;
    state.a_int = 0.0;
    while state.a_int < world.flares.flarestotal {
        let flare = world.flares.flare.get(slot(state.a_int)?)?;
        if flare.position_horizontal == number_at(&state.lamps_x, lamp) {
            if flare.position_vertical == number_at(&state.lamps_y, lamp) {
                events.push(Event::Bullet(BulletEvent::ShowFlare(state.a_int)));
            }
        }
        state.a_int += 1.0;
    }
    if !state.mp_mode || (state.mp_mode && state.game_mode == TEAM_MODE) {
        update_lightmap(state, events, clock)?;
    }
    Some(())
}

/// `update_lightmap(false)`, its other two arguments at their default
/// `null`, as `turn_off_lamp` and `turn_on_lamp` call it: the light map's
/// update ([`crate::map_load::lightmap::update_lightmap`]) on `clock`,
/// whose display steps go out as one [`Event::LoadMap`]. `None` where the
/// update throws, with the exception recorded ([`crate::thrown::throw`])
/// for the `catch` that takes it, or where it stops.
fn update_lightmap(state: &mut State, events: &mut Events, clock: &dyn Fn() -> f64) -> Option<()> {
    let mut drawn = Vec::new();
    let updated = crate::map_load::lightmap::update_lightmap(
        state,
        (crate::map_load::lightmap::LightmapUpdate::WhileFast, None),
        (None, &mut || clock()),
        &mut drawn,
    );
    if !drawn.is_empty() {
        events.push(Event::LoadMap(drawn));
    }
    match updated {
        Ok(()) => Some(()),
        Err(crate::map_load::LoadError::Thrown(site)) => crate::thrown::throw(state, site),
        Err(
            crate::map_load::LoadError::Xml(_)
            | crate::map_load::LoadError::Untranslated(_)
            | crate::map_load::LoadError::Trigger(..)
            | crate::map_load::LoadError::Unrepresentable(_),
        ) => None,
    }
}
