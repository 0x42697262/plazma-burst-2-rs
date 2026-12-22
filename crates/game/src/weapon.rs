//! A character's choice of weapon: the priority bots rank guns by, and
//! the change of the held gun with the psi blade it shows or hides.
use crate::atom::{World, slot};
use crate::contact::{Events, State};
use crate::physics::dist2_d;

/// Priority of gun `gun` for its holder's choice, in the global `cwp`:
/// damage per frame and per shot, less the spread, weighted by class, cut
/// while reloading, raised for an idle holder and adjusted for the
/// holder's aim distance `cwp_d`. A gun without a holder keeps `cwp_d`
/// from an earlier call. `None` where the original reads a missing object.
///
/// Original: `$еTорl`, game/scripts/frame2.js:5153–5218
/// Flash: `CalcWepPriority`, `flash/pb2_re34_fla/MainTimeline.as:8296`
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub fn calc_wep_priority(state: &mut State, world: &World, gun: f64) -> Option<f64> {
    let weapon = world.guns.get(slot(gun)?)?;
    state.cwp = 0.0;
    if weapon.picken_by != -1.0 {
        let holder = world.mens.get(slot(weapon.picken_by)?)?;
        state.cwp_d = dist2_d(
            holder.position_horizontal,
            holder.position_vertical,
            holder.tarx,
            holder.tary,
        );
    }
    state.cwp += weapon.stat_power * weapon.stat_count / weapon.total_frames * 100.0;
    state.cwp += weapon.stat_power * weapon.stat_count * 6.0;
    state.cwp /= 2.0;
    state.cwp -= (weapon.stat_averange + weapon.av) * (weapon.total_frames / weapon.stat_count);
    if weapon.stat_class == 2.0 {
        state.cwp *= 1.1;
    }
    if weapon.stat_class == 1.0 {
        state.cwp *= 1.7;
    }
    if weapon.stat_class == 5.0 {
        state.cwp *= 1.8;
    }
    if weapon.stat_class == 4.0 {
        state.cwp *= 0.9;
    }
    if weapon.stat_class == 6.0 {
        state.cwp *= 1.0;
    }
    if weapon.stat_class == 7.0 {
        state.cwp = 0.0;
    }
    if weapon.current_frame < weapon.total_frames - 10.0 && !weapon.ready {
        state.cwp *= 0.1;
    }
    if weapon.picken_by != -1.0 {
        if world.mens.get(slot(weapon.picken_by)?)?.hunt == -1.0 {
            if !weapon.ready {
                state.cwp += 100.0;
            }
        }
        if state.cwp_d < 130.0 {
            if weapon.stat_class == 1.0 || weapon.stat_class == 5.0 || weapon.stat_class == 4.0 {
                state.cwp *= 0.4;
            }
        }
        let spread = weapon.stat_averange + weapon.av;
        if 80.0 / spread > state.cwp_d || spread == 0.0 {
            state.cwp *= 1.5;
        }
        if 90.0 / spread > state.cwp_d || spread == 0.0 {
            state.cwp *= 1.5;
        }
    }
    Some(state.cwp)
}

/// Player `index` changed its gun: a living character waits one tick to
/// fire, the local player's weapon bar is redrawn, and the psi blade is
/// shown or hidden.
///
/// Original: `$o0MIс`, game/scripts/frame2.js:19739–19755
/// Flash: `ChangedGun`, `flash/pb2_re34_fla/MainTimeline.as:18257`
#[expect(
    clippy::float_cmp,
    reason = "The original compares the index loosely, both numbers"
)]
pub fn changed_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    if index >= 0.0 {
        let character = world.mens.get_mut(slot(index)?)?;
        if character.hea > 0.0 {
            character.wep_pause = 1.0;
            if index == state.mp_myid {
                crate::weapon_bar::update_weps(state, world, events)?;
            }
        }
        redraw_psi(state, world, events, index)?;
    }
    Some(())
}

/// Show the psi blade of a living, unarmed player `index` unless psi is
/// off for everyone or for it, or it is a dying enemy bot in easy mode;
/// hide it otherwise. Then set the clip scales, a display event.
///
/// Original: `$о1eНp`, game/scripts/frame2.js:19680–19738
/// Flash: `RedrawPsi`, `flash/pb2_re34_fla/MainTimeline.as:18206`
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "The original compares numbers loosely and nests its tests"
)]
pub fn redraw_psi(state: &State, world: &mut World, events: &mut Events, index: f64) -> Option<()> {
    let character = world.mens.get(slot(index)?)?;
    if character.notspawned {
        return Some(());
    }
    if !character.io {
        return Some(());
    }
    if index >= 0.0 {
        let mut is_shown = false;
        if character.hea > 0.0 {
            if character.curwea == -1.0 {
                let me = slot(state.mp_myid).and_then(|me| world.mens.get(me));
                let is_hidden_enemy = state.easy_mode
                    && !character.isplayer
                    && me.is_none_or(|me| character.team != me.team)
                    && character.dying;
                is_shown = !(is_hidden_enemy || state.no_psi || character.no_psi);
            }
        }
        let character = world.mens.get_mut(slot(index)?)?;
        character.arm1_psi_visible = is_shown;
        character.arm2_psi_visible = is_shown;
        events.redraw_clip_scales(index);
    }
    Some(())
}
