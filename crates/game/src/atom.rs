//! Atom arrays and the objects that own atoms.
use crate::atom_hash::AtomHash;
use crate::atom_life::{PositionCorrection, Special};
use crate::constraint::Chains;
use crate::contact::Player;
use crate::integration::{Gun, Pushers, Water};
use crate::interpolation::InterpolationSample;
use crate::region::{Region, Timer, Trigger};
use crate::script_value::ScriptValue;
use alloc::vec::Vec;
use pb2_js_number::to_int32;

/// Parallel per-atom arrays, indexed by atom.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Atoms {
    /// Horizontal positions.
    pub ax: Vec<f64>,
    /// Vertical positions.
    pub ay: Vec<f64>,
    /// Horizontal speeds.
    pub atox: Vec<f64>,
    /// Vertical speeds.
    pub atoy: Vec<f64>,
    /// Radii.
    pub arad: Vec<f64>,
    /// Round atoms roll instead of sliding.
    pub around: Vec<bool>,
    /// Materials selecting the impact response.
    pub amat: Vec<f64>,
    /// Collision flags. The original array can be shorter than the atom count,
    /// so a missing slot reads as `undefined`.
    pub acollided: Vec<Option<f64>>,
    /// Owner indices: a player, or an owner base plus a barrel, vehicle or projectile.
    pub aof: Vec<f64>,
    /// Previous horizontal positions.
    pub lax: Vec<f64>,
    /// Previous vertical positions.
    pub lay: Vec<f64>,
    /// State: `true` awake, `false` asleep, `-1` disposed, `2` held.
    pub aio: Vec<ScriptValue>,
    /// Activity by atom or by owner index: `true`, `1000` or a hole.
    pub aactive: Vec<ScriptValue>,
    /// Ticks spent slow, counted toward sleep.
    pub atim: Vec<f64>,
    /// Submerged flags.
    pub ainwater: Vec<bool>,
    /// Water shape index of the last submersion, `-1` before any.
    pub ainwater_shape: Vec<f64>,
    /// Blood left to emit.
    pub ablood: Vec<f64>,
}

/// Barrel fields accessed by atom contact.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Barrel {
    /// Health.
    pub hea: f64,
    /// Horizontal position, the property `x`.
    pub position_horizontal: f64,
    /// Vertical position, the property `y`.
    pub position_vertical: f64,
    /// Top left atom, `b_left_top`, made by `create_barrel`
    /// (frame2.js:15138).
    pub b_left_top: f64,
    /// Bottom right atom, `b_right_bottom` (frame2.js:15140).
    pub b_right_bottom: f64,
    /// Bottom left atom, `b_left_bottom` (frame2.js:15141).
    pub b_left_bottom: f64,
    /// Right atom of the upper half of a broken barrel, `b_right1`, made
    /// when it breaks (frame2.js:17595); `undefined`, here NaN, before.
    pub b_right1: f64,
    /// Right atom of the lower half of a broken barrel, `b_right2`
    /// (frame2.js:17601); as [`Barrel::b_right1`].
    pub b_right2: f64,
    /// Top right atom, `b_right_top` (frame2.js:15139).
    pub b_right_top: f64,
    /// Left atom of the upper half of a broken barrel, `b_left1`
    /// (frame2.js:17583); as [`Barrel::b_right1`].
    pub b_left1: f64,
    /// Left atom of the lower half of a broken barrel, `b_left2`
    /// (frame2.js:17589); as [`Barrel::b_right1`].
    pub b_left2: f64,
    /// Rotation of the clip in degrees.
    pub rotation: f64,
    /// The clip is shown.
    pub visible: bool,
    /// Who hurt it last, `master` (`$OOHAТ`): a player index or -1.
    pub master: f64,
    /// Size factor, `dist` (`$НlТlО`).
    pub dist: f64,
    /// Model, `mdl`: `bar_blue`, `bar_orange` or `bar_red`.
    pub mdl: alloc::string::String,
    /// Constraints of the whole barrel, `ch_left`, `ch_right`,
    /// `ch_cross1` and `ch_cross2`, that a broken barrel joins anew.
    pub ch_left: f64,
    /// See [`Barrel::ch_left`].
    pub ch_right: f64,
    /// See [`Barrel::ch_left`].
    pub ch_cross1: f64,
    /// See [`Barrel::ch_left`].
    pub ch_cross2: f64,
    /// Constraints of the lower half of a broken barrel, Flash
    /// `ch_left2`, `ch_right2`, `ch_cross3`, `ch_cross4`, `ch_mid1` and
    /// `ch_mid2` (frame2.js:17613–17620); NaN before it breaks.
    pub broken_chains: [f64; 6],
    /// The upper half's clip `b1`.
    pub b1: BarrelClip,
    /// The lower half's clip `b2`.
    pub b2: BarrelClip,
    /// The debris clips `g0` to `g9`.
    pub debris: [BarrelClip; 10],
    /// The debris atoms `b_g0` to `b_g9`; `None` while `undefined`.
    pub debris_atoms: [Option<f64>; 10],
}

/// A part clip of a barrel: a half or a piece of debris.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct BarrelClip {
    /// Horizontal position relative to the barrel, the property `x`.
    pub position_horizontal: f64,
    /// Vertical position relative to the barrel, the property `y`.
    pub position_vertical: f64,
    /// Rotation in degrees.
    pub rotation: f64,
    /// Opacity.
    pub alpha: f64,
    /// The clip is shown.
    pub visible: bool,
}

/// Vehicle fields accessed by atom contact.
#[derive(Debug, Default, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent vehicle flags from the original object"
)]
pub struct Vehicle {
    /// Health.
    pub hea: f64,
    /// Destroyed.
    pub dead: bool,
    /// Slot in use.
    pub io: bool,
    /// The property `$МАMНMМ`, read as `ecosystem` by the naming tool: a
    /// bot in a vehicle without it turns toward its hunted enemy
    /// (frame2.js:34561).
    pub ecosystem: bool,
    /// Kind, the property `typ`; the characters' contacts
    /// (frame2.js:36178–36287) test for 0, 1, 2, 3, 4 and 7.
    pub typ: f64,
    /// Atom `b_c` of kinds 0, 3, 4 and 7.
    pub b_c: f64,
    /// Atom `b_c1` of kinds 4 and 7.
    pub b_c1: f64,
    /// Atom `b_c2` of kind 0.
    pub b_c2: f64,
    /// Atom `b_c3` of kind 0.
    pub b_c3: f64,
    /// Atom `b_w1` of kinds 0 and 1.
    pub b_w1: f64,
    /// Atom `b_w2` of kinds 0 and 1.
    pub b_w2: f64,
    /// Atom `b_w1b` of kinds 0 and 1.
    pub b_w1b: f64,
    /// Atom `b_w2b` of kinds 0 and 1.
    pub b_w2b: f64,
    /// Atom `b_p1` of kind 1.
    pub b_p1: f64,
    /// Atom `b_p2` of kind 1.
    pub b_p2: f64,
    /// Atom `b_p3` of kind 1.
    pub b_p3: f64,
    /// Horizontal position, the property `x`.
    pub position_horizontal: f64,
    /// Vertical position, the property `y`.
    pub position_vertical: f64,
    /// Player index of the driver, `master` (`$OOHAТ`), `-1` for none.
    pub master: f64,
    /// Facing, `side` (`$ееоАН`): 1 or -1.
    pub side: f64,
    /// Door a ledge (kind 6) rides on, `attached` (`$TAесс`), `-1` for
    /// none.
    pub attached: f64,
    /// Ticks before a ledge grabs again, `resttim` (`$Ae0lTр`).
    pub resttim: f64,
    /// `lastgun` (`$pОMTOo`): the gun its driver held when getting in
    /// (frame2.js:14758).
    pub lastgun: f64,
    /// Players hanging on a ledge, `$TIcоAe` (frame2.js:15509), by slot
    /// in `mens`, in the list's order.
    pub riders: Vec<usize>,
    /// The clip is shown while in view, `$peрНo`.
    pub shown: bool,
    /// Vehicle index, `$MeсНе`, which a hanging player's
    /// [`Player::holding_vehicle`] holds.
    pub idd: f64,
    /// Most health, `hmax`.
    pub hmax: f64,
    /// Top left atom `b_lt` (`$oIHАHc`) of kinds 2 and 3
    /// (frame2.js:15303, 15348); NaN while `undefined`.
    pub b_lt: f64,
    /// Top right atom `b_rt` (`$Арс0ce`) of kinds 2 and 3.
    pub b_rt: f64,
    /// Bottom left atom `b_lb` (`$МрII1А`) of kinds 2 and 3.
    pub b_lb: f64,
    /// Bottom right atom `b_rb` (`$TоТpAе`) of kinds 2 and 3.
    pub b_rb: f64,
    /// Second top left atom `b_lt2` (`$оOО1HТ`) of kind 2
    /// (frame2.js:15308).
    pub b_lt2: f64,
    /// Second top right atom `b_rt2` (`$00АoOН`) of kind 2.
    pub b_rt2: f64,
    /// Second bottom left atom `b_lb2` (`$oОTТTp`) of kind 2.
    pub b_lb2: f64,
    /// Second bottom right atom `b_rb2` (`$ОOAT0l`) of kind 2.
    pub b_rb2: f64,
    /// Atom `b_c0` of kind 5, the first of the rope's `"b_c"+i`
    /// (frame2.js:15420); [`Vehicle::b_c1`] to [`Vehicle::b_c3`] are the
    /// same properties as the other kinds' atoms.
    pub b_c0: f64,
    /// Atom `b_c4` of kind 5.
    pub b_c4: f64,
    /// Atom `b_c5` of kind 5.
    pub b_c5: f64,
    /// Atom `b_c6` of kind 5.
    pub b_c6: f64,
    /// Atom `b_c7` of kind 5.
    pub b_c7: f64,
    /// Atom `b_c8` of kind 5.
    pub b_c8: f64,
    /// Atom `b_c9` of kind 5.
    pub b_c9: f64,
    /// `ch_cross` (`$lМMТАТ`): the last constraint kinds 0, 1, 2, 3 and 7
    /// made in their loops (frame2.js:15205–15496).
    pub ch_cross: f64,
    /// `ch_cross2` (`$роеpрН`) of kind 1, between its feet (15275).
    pub ch_cross2: f64,
    /// `ch_leg1upper` (`$cpAАр`) of kind 1 (15269).
    pub ch_leg1upper: f64,
    /// `ch_leg1lower` (`$HeрoI1`) of kind 1 (15270).
    pub ch_leg1lower: f64,
    /// `ch_leg2upper` (`$l0ТMМ1`) of kind 1 (15272).
    pub ch_leg2upper: f64,
    /// `ch_leg2lower` (`$ое0ОlМ`) of kind 1 (15273).
    pub ch_leg2lower: f64,
    /// `ch_t0` (`$cTTсос`) of kind 2 (15321).
    pub ch_t0: f64,
    /// `ch_t1` (`$0АMeТТ`) of kind 2.
    pub ch_t1: f64,
    /// `ch_t2` (`$Не0срО`) of kind 2.
    pub ch_t2: f64,
    /// `ch_t3` (`$eсoМ1M`) of kind 2.
    pub ch_t3: f64,
    /// `ch_t4` (`$MНоТ0О`) of kind 2.
    pub ch_t4: f64,
    /// `ch_t5` (`$I0IIАl`) of kind 2.
    pub ch_t5: f64,
    /// `ch_t6` (`$оpсcМТ`) of kind 2.
    pub ch_t6: f64,
    /// `ch_t7` (`$1МНОIе`) of kind 2.
    pub ch_t7: f64,
    /// `move_state` (`$1АНlAс`) of kind 1, 0 when made (15230).
    pub move_state: f64,
    /// `move_height` (`$opсТcр`) of kind 1.
    pub move_height: f64,
    /// `jump_state` (`$сMpОoo`) of kind 1.
    pub jump_state: f64,
    /// `jump_state2` (`$IсНIeе`) of kind 1, π/2 when made (15233).
    pub jump_state2: f64,
    /// `corpse_h` (`$o1oМеH`) of kind 1, 80 when made (15234).
    pub corpse_h: f64,
    /// `deadtim` (`$ОрОAA`) of kind 1.
    pub deadtim: f64,
    /// `grabtim` (`$AMeeре`) of kind 3, 10 when made (15342).
    pub grabtim: f64,
}

/// Projectile fields accessed by atom contact.
#[derive(Debug, Default, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent projectile flags from the original object"
)]
pub struct Projectile {
    /// Display frame that identifies the projectile kind.
    pub current_frame: f64,
    /// Ticks lived.
    pub life: f64,
    /// Lifetime limit.
    pub maxbulletlife: f64,
    /// Owner index of the shooter.
    pub master: f64,
    /// Display flag; a hidden slot is free.
    pub visible: bool,
    /// Horizontal position, the property `x`.
    pub position_horizontal: f64,
    /// Vertical position, the property `y`.
    pub position_vertical: f64,
    /// Kind, the property `"cclass"`: one of the numbers declared at
    /// frame2.js:4779–4786.
    pub cclass: f64,
    /// Horizontal speed.
    pub spx: f64,
    /// Vertical speed.
    pub spy: f64,
    /// Ticks of network lag to catch up, the property `$оAeОe1`.
    pub lag: f64,
    /// Kind number, the property `thisis`: a grenade stores minus its
    /// `nadekind`.
    pub thisis: f64,
    /// Not yet drawn on the radar.
    pub notbliped: bool,
    /// Previous horizontal position, the property `nx`.
    pub nx: f64,
    /// Previous vertical position, the property `ny`.
    pub ny: f64,
    /// Damage.
    pub power: f64,
    /// Damage at full charge.
    pub maxpower: f64,
    /// Multiplier of the push on hit.
    pub knockback_multiplier: f64,
    /// `ainwater[atom]&&wa_friction[...]` of the atom it started at: a
    /// boolean or the friction value.
    pub inwater: ScriptValue,
    /// Characters the projectile does not hit, `$Аp0ре0`, filled by
    /// `$сOо01Т` (frame2.js:31521–31528) and emptied by `new_bullet`.
    pub ignored: Vec<IgnoredTarget>,
    /// Box count when it was made, the property `lastinbox`.
    pub lastinbox: f64,
    /// Grenade kind: 1, 2 or 3.
    pub nadekind: f64,
    /// A sticky grenade went off.
    pub hasexploded: bool,
    /// Blast radius.
    pub radius: f64,
    /// Health of a sticky grenade.
    pub hea: f64,
    /// Health a sticky grenade starts to lose from, the property `heapo`.
    pub heapo: f64,
    /// Health lost, the property `losthea`.
    pub losthea: f64,
    /// Display rotation in degrees.
    pub rotation: f64,
    /// Atom the projectile rides, `-1` for none.
    pub attached: f64,
    /// Network id, `$еTМТ0О`: `undefined` until `$ссссol` numbers it.
    pub network_id: ScriptValue,
    /// Kind sent in `RELIABLE_PROJECTILE_CREATE`, `$есAеАе`;
    /// `undefined` until set (frame2.js:31584 throws on it).
    pub network_kind: ScriptValue,
    /// Server position to move to, `$НОеppТ`; `null` from `new_bullet`
    /// (frame2.js:31446), read at 30593.
    pub server_position: Option<(f64, f64)>,
    /// Water ticks, `$cсl1О` (frame2.js:28409, 28448); 0 from `new_bullet`.
    pub water_ticks: f64,
    /// Horizontal position at the last ignore check, `$0ТТHеl`.
    pub ignore_checked_horizontal: f64,
    /// Vertical position at the last ignore check, `$сelMеH`.
    pub ignore_checked_vertical: f64,
    /// Clip scale, `scaleX` and `scaleY`, which a shot sets to its gun's
    /// `projectile_scale` (frame2.js:31883).
    pub scale: f64,
    /// A bouncing grenade went off, `dead`; `false` when thrown
    /// (frame2.js:31962).
    pub dead: bool,
}

/// One entry of [`Projectile::ignored`]: `{kind, index, object, time}`.
#[derive(Debug, Clone, PartialEq)]
pub struct IgnoredTarget {
    /// The kind text, `"player"` for a character.
    pub kind: &'static str,
    /// Index of the target.
    pub index: f64,
    /// `fun_time_spend` when added.
    pub time: f64,
}

/// Atoms and the objects that own them.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct World {
    /// Atom arrays.
    pub atoms: Atoms,
    /// Characters by player index.
    pub mens: Vec<Player>,
    /// Barrels by barrel index.
    pub barrels: Vec<Barrel>,
    /// The lens flares.
    pub flares: crate::flare::Flares,
    /// Vehicles by vehicle index.
    pub vehicles: Vec<Vehicle>,
    /// Projectile slots; empty slots hold `null` in the original.
    pub puls: Vec<Option<Projectile>>,
    /// Guns by gun index.
    pub guns: Vec<Gun>,
    /// Distance constraints between atoms.
    pub chains: Chains,
    /// Spatial hash of atom positions.
    pub atom_hash: AtomHash,
    /// `atom_interpolation_samples`: the last two positions of each atom;
    /// `None` for `undefined`.
    pub atom_interpolation_samples: Vec<Option<Vec<InterpolationSample>>>,
    /// `atom_first_position_corrections`, in insertion order.
    pub atom_first_position_corrections: Vec<PositionCorrection>,
    /// `mp_myspecials`; `None` for `undefined` or `null`.
    pub mp_myspecials: Vec<Option<Special>>,
    /// `mp_specials`; `None` for `undefined` or `null`.
    pub mp_specials: Vec<Option<Special>>,
    /// Pusher regions.
    pub pushers: Pushers,
    /// Water regions.
    pub water: Water,
    /// Map regions in slot order.
    pub regions: Vec<Region>,
    /// Triggers by index; `None` for an `undefined` or `null` slot.
    pub triggers: Vec<Option<Trigger>>,
    /// Timers by index; `None` for an `undefined` slot.
    pub timers: Vec<Option<Timer>>,
    /// `atom_pos_buffer` (`$TОlIАс`, frame2.js:18054): the last two
    /// positions of each atom and when they were taken; `None` for
    /// `undefined`.
    pub atom_pos_buffer: Vec<Option<AtomPosition>>,
}

/// An element of `atom_pos_buffer`, `{x, y, lx, ly, time}`
/// (frame2.js:18035).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct AtomPosition {
    /// Horizontal position, the property `x`.
    pub position_horizontal: f64,
    /// Vertical position, the property `y`.
    pub position_vertical: f64,
    /// Previous horizontal position, `lx` (`$oIОMeТ`).
    pub lx: f64,
    /// Previous vertical position, `ly` (`$1рМоОМ`).
    pub ly: f64,
    /// `getTimer()` when it was taken.
    pub time: f64,
}

/// Array slot named by a number, or `None` where the original property
/// lookup would not address an array element.
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "Only an exact integer names an array element"
)]
pub fn slot(value: f64) -> Option<usize> {
    let whole = u32::try_from(to_int32(value)).ok()?;
    if f64::from(whole) == value {
        return usize::try_from(whole).ok();
    }
    None
}

/// Element of a number array; `None` where the original would read
/// `undefined`.
#[must_use]
pub fn element(list: &[f64], key: f64) -> Option<f64> {
    list.get(slot(key)?).copied()
}

/// Element of a number array at a resolved index.
pub(crate) fn at(list: &[f64], index: usize) -> Option<f64> {
    list.get(index).copied()
}

/// Number value of an array index, as the original loop variables hold it.
#[must_use]
pub fn index_value(index: usize) -> Option<f64> {
    u32::try_from(index).ok().map(f64::from)
}
