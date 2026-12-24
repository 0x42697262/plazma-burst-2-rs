//! Atom moves that pull one character atom toward a target: network
//! corrections and the time-scaled blend they use.
use crate::atom::{ElementKey, World, element, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::contact::State;
use crate::physics::get_lite_phys;
use crate::trace::{ThinRectangles, trace_line_f_nopushers};
use pb2_js_number::js_pow;

/// Blend from `current` toward `target`, keeping `base` to the power of
/// `exponent` of `current`.
///
/// Original: `$TTМсcН`, game/scripts/frame2.js:23593–23597
#[must_use]
pub fn morph_with_time_scale(current: f64, target: f64, base: f64, exponent: f64) -> f64 {
    let kept = js_pow(base, exponent);
    target * (1.0 - kept) + current * kept
}

/// Zero the position and speed of an atom whose position or speed is NaN.
/// `position` is the caller's checkpoint number, unread here. `None` where
/// the atom does not name an array element.
///
/// Original: `$ОHe1AO`, game/scripts/frame2.js:17682–17711
/// Flash: `VeriftMP`
pub fn verift_mp(world: &mut World, atom: impl ElementKey, position: f64) -> Option<()> {
    let _ = position;
    let atoms = &mut world.atoms;
    let is_broken = element(&atoms.ax, atom)?.is_nan()
        || element(&atoms.ay, atom)?.is_nan()
        || element(&atoms.atox, atom)?.is_nan()
        || element(&atoms.atoy, atom)?.is_nan();
    if is_broken {
        let index = slot(atom)?;
        *atoms.ax.get_mut(index)? = 0.0;
        *atoms.ay.get_mut(index)? = 0.0;
        *atoms.atox.get_mut(index)? = 0.0;
        *atoms.atoy.get_mut(index)? = 0.0;
    }
    Some(())
}

/// Correction of one atom toward a network position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NetworkPull {
    /// Horizontal distance to the network position, the original `dx`.
    pub offset_horizontal: f64,
    /// Vertical distance, the original `dy`.
    pub offset_vertical: f64,
    /// Network speed, horizontal, the original `sx`.
    pub speed_horizontal: f64,
    /// Network speed, vertical, the original `sy`.
    pub speed_vertical: f64,
    /// Blend exponent per tick.
    pub power: f64,
}

/// Move an atom toward its network position where the path is clear, else
/// steer its speed toward it; then blend its speed toward the network
/// speed and wake it. `None` where the atom or geometry is missing.
///
/// Original: `$сMccТс`, game/scripts/frame2.js:17742–17781
pub fn turn_mp_bone2(
    state: &mut State,
    world: &mut World,
    atom: impl ElementKey,
    pull: &NetworkPull,
) -> Option<()> {
    let index = slot(atom)?;
    let radius = element(&world.atoms.arad, atom)?;
    let reach_horizontal = if pull.offset_horizontal > 0.0 {
        radius
    } else {
        -radius
    };
    let reach_vertical = if pull.offset_vertical > 0.0 {
        radius
    } else {
        -radius
    };
    let horizontal = element(&world.atoms.ax, atom)?;
    let vertical = element(&world.atoms.ay, atom)?;
    let target_horizontal = morph_with_time_scale(
        horizontal,
        horizontal + pull.offset_horizontal,
        0.5,
        pull.power * 4.0,
    ) + reach_horizontal;
    let target_vertical = morph_with_time_scale(
        vertical,
        vertical + pull.offset_vertical,
        0.5,
        pull.power * 4.0,
    ) + reach_vertical;
    let is_clear = trace_line_f_nopushers(
        state,
        horizontal + reach_horizontal,
        vertical + reach_vertical,
        target_horizontal,
        target_vertical,
        ThinRectangles::Test,
    )?;
    let atoms = &mut world.atoms;
    if is_clear {
        let current = element(&atoms.ax, atom)?;
        *atoms.ax.get_mut(index)? = morph_with_time_scale(
            current,
            current + pull.offset_horizontal,
            0.5,
            pull.power * 4.0,
        );
        let current = element(&atoms.ay, atom)?;
        *atoms.ay.get_mut(index)? = morph_with_time_scale(
            current,
            current + pull.offset_vertical,
            0.5,
            pull.power * 4.0,
        );
        if get_lite_phys(state.lite_phys) {
            let current = element(&atoms.lax, atom)?;
            *atoms.lax.get_mut(index)? = morph_with_time_scale(
                current,
                current + pull.offset_horizontal,
                0.5,
                pull.power * 4.0,
            );
            let current = element(&atoms.lay, atom)?;
            *atoms.lay.get_mut(index)? = morph_with_time_scale(
                current,
                current + pull.offset_vertical,
                0.5,
                pull.power * 4.0,
            );
        }
    } else {
        let current = element(&atoms.atox, atom)?;
        *atoms.atox.get_mut(index)? =
            morph_with_time_scale(current, pull.offset_horizontal, 0.95, pull.power);
        let current = element(&atoms.atoy, atom)?;
        *atoms.atoy.get_mut(index)? =
            morph_with_time_scale(current, pull.offset_vertical, 0.95, pull.power);
    }
    let current = element(&atoms.atox, atom)?;
    *atoms.atox.get_mut(index)? =
        morph_with_time_scale(current, pull.speed_horizontal, 0.95, pull.power);
    let current = element(&atoms.atoy, atom)?;
    *atoms.atoy.get_mut(index)? =
        morph_with_time_scale(current, pull.speed_vertical, 0.95, pull.power);
    wake_up_atom(world, atom, SleepTimer::Reset)
}

/// Move an atom a share of the way toward a point and slow it by the same
/// share, then blend its speed with its owner's. The share is squared and
/// halved, scaled by the owner's tick speed and capped at 1. Returns that
/// share, the value the original leaves in its `power` parameter; `None`
/// where the atom or the owner is missing.
///
/// Original: `$ОOАTрА`, game/scripts/frame2.js:17783–17849
/// Flash: `TurnBone`
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::misrefactored_assign_op,
    reason = "Keep the original strict index comparison, nested tests and `p*=p*0.5`"
)]
pub fn turn_bone(
    state: &State,
    world: &mut World,
    atom: impl ElementKey,
    target: (f64, f64),
    owner: usize,
    power: f64,
) -> Option<f64> {
    let (target_horizontal, target_vertical) = target;
    let mut share = power;
    if share > 0.5 {
        share = 1.0;
    }
    share *= share * 0.5;
    let character = world.mens.get(owner)?;
    let speed = if character.idd == state.mp_myid {
        state.gspeed2
    } else {
        state.gspeed
    };
    share *= speed;
    if share > 1.0 {
        share = 1.0;
    }
    let index = slot(atom)?;
    let atoms = &mut world.atoms;
    *atoms.ax.get_mut(index)? -= (element(&atoms.ax, atom)? - target_horizontal) * share;
    *atoms.ay.get_mut(index)? -= (element(&atoms.ay, atom)? - target_vertical) * share;
    if get_lite_phys(state.lite_phys) {
        if share > 0.2 {
            *atoms.lax.get_mut(index)? -= (element(&atoms.ax, atom)? - target_horizontal) * share;
            *atoms.lay.get_mut(index)? -= (element(&atoms.ay, atom)? - target_vertical) * share;
        }
    }
    *atoms.atox.get_mut(index)? -= (element(&atoms.ax, atom)? - target_horizontal) * share;
    *atoms.atoy.get_mut(index)? -= (element(&atoms.ay, atom)? - target_vertical) * share;
    let character = world.mens.get(owner)?;
    let (owner_horizontal, owner_vertical) = (character.tox, character.toy);
    let atoms = &mut world.atoms;
    *atoms.atox.get_mut(index)? = (element(&atoms.atox, atom)? * 4.0 + owner_horizontal) * 0.2;
    *atoms.atoy.get_mut(index)? = (element(&atoms.atoy, atom)? * 4.0 + owner_vertical) * 0.2;
    Some(share)
}

/// Pull atom `atom` toward `target` by a quarter of `power` times the
/// tick speed, moving its position and its speed (and its previous
/// position with reduced physics when the share is above 0.2). `None`
/// where the atom does not name an array element.
///
/// Original: `$АННМlН`, game/scripts/frame2.js:17850–17867
/// Flash: `TurnBone4`
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn turn_bone4(
    state: &State,
    world: &mut World,
    atom: impl ElementKey,
    target: (f64, f64),
    power: f64,
) -> Option<()> {
    let (target_horizontal, target_vertical) = target;
    let mut share = power;
    share *= 0.25 * state.gspeed;
    let index = slot(atom)?;
    let atoms = &mut world.atoms;
    *atoms.ax.get_mut(index)? -= (element(&atoms.ax, atom)? - target_horizontal) * share;
    *atoms.ay.get_mut(index)? -= (element(&atoms.ay, atom)? - target_vertical) * share;
    if get_lite_phys(state.lite_phys) {
        if share > 0.2 {
            *atoms.lax.get_mut(index)? -= (element(&atoms.ax, atom)? - target_horizontal) * share;
            *atoms.lay.get_mut(index)? -= (element(&atoms.ay, atom)? - target_vertical) * share;
        }
    }
    *atoms.atox.get_mut(index)? -= (element(&atoms.ax, atom)? - target_horizontal) * share;
    *atoms.atoy.get_mut(index)? -= (element(&atoms.ay, atom)? - target_vertical) * share;
    Some(())
}

/// Put atom `atom` at `target` with the speed of atom `anchor`, and shift
/// its previous position by the same move, so its own speed is kept by
/// reduced physics. `None` where an atom does not name an array element.
///
/// Original: `$ММеOlI`, game/scripts/frame2.js:17868–17881
pub fn snap_bone(
    world: &mut World,
    atom: impl ElementKey,
    target: (f64, f64),
    anchor: impl ElementKey,
) -> Option<()> {
    let (target_horizontal, target_vertical) = target;
    let index = slot(atom)?;
    let atoms = &mut world.atoms;
    let horizontal_move = target_horizontal - element(&atoms.ax, atom)?;
    let vertical_move = target_vertical - element(&atoms.ay, atom)?;
    *atoms.ax.get_mut(index)? = target_horizontal;
    *atoms.ay.get_mut(index)? = target_vertical;
    let anchor_horizontal = element(&atoms.atox, anchor)?;
    *atoms.atox.get_mut(index)? = anchor_horizontal;
    let anchor_vertical = element(&atoms.atoy, anchor)?;
    *atoms.atoy.get_mut(index)? = anchor_vertical;
    *atoms.lax.get_mut(index)? += horizontal_move;
    *atoms.lay.get_mut(index)? += vertical_move;
    Some(())
}

/// Put atom `atom` at `target` with speed `speed`, and its previous
/// position there too with reduced physics. `power` is unread. `None`
/// where the atom does not name an array element.
///
/// Original: `$1еTАIM`, game/scripts/frame2.js:17918–17931
/// Flash: `TurnBone3`
pub fn turn_bone3(
    state: &State,
    world: &mut World,
    atom: impl ElementKey,
    target: (f64, f64),
    speed: (f64, f64),
    power: f64,
) -> Option<()> {
    let _ = power;
    let (target_horizontal, target_vertical) = target;
    let (speed_horizontal, speed_vertical) = speed;
    let index = slot(atom)?;
    let atoms = &mut world.atoms;
    *atoms.atox.get_mut(index)? = speed_horizontal;
    *atoms.atoy.get_mut(index)? = speed_vertical;
    *atoms.ax.get_mut(index)? = target_horizontal;
    *atoms.ay.get_mut(index)? = target_vertical;
    if get_lite_phys(state.lite_phys) {
        *atoms.lax.get_mut(index)? = target_horizontal;
        *atoms.lay.get_mut(index)? = target_vertical;
    }
    Some(())
}
