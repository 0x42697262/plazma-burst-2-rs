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
    /// `arad.undefined`: the property `"undefined"` of the radii, which a
    /// trigger's rebuild of the plain object a thrown grenade leaves
    /// writes (frame2.js:9095–9098, [`crate::map_load::gun::rebuild_gun_by_class`]);
    /// `None` until then. No code reads the radii at `undefined`.
    pub arad_at_undefined: Option<f64>,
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
    /// Ticks spent slow, counted toward sleep: a number, or `true` where
    /// a rope's holder swings (frame2.js:40033); every reader converts it
    /// to a number or compares it strictly with 0.
    pub atim: Vec<ScriptValue>,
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
    /// Atom `b_c` of kinds 0, 3, 4 and 7. This and every other atom id
    /// of a vehicle is `None` for `undefined`: never set for the kinds
    /// that lack it, and `b_c` written by a dead box when it disposes its
    /// atoms (frame2.js:39540).
    pub b_c: Option<f64>,
    /// Atom `b_c1` of kinds 4 and 7.
    pub b_c1: Option<f64>,
    /// Atom `b_c2` of kind 0.
    pub b_c2: Option<f64>,
    /// Atom `b_c3` of kind 0.
    pub b_c3: Option<f64>,
    /// Atom `b_w1` of kinds 0 and 1.
    pub b_w1: Option<f64>,
    /// Atom `b_w2` of kinds 0 and 1.
    pub b_w2: Option<f64>,
    /// Atom `b_w1b` of kinds 0 and 1.
    pub b_w1b: Option<f64>,
    /// Atom `b_w2b` of kinds 0 and 1.
    pub b_w2b: Option<f64>,
    /// Atom `b_p1` of kind 1.
    pub b_p1: Option<f64>,
    /// Atom `b_p2` of kind 1.
    pub b_p2: Option<f64>,
    /// Atom `b_p3` of kind 1.
    pub b_p3: Option<f64>,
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
    /// Gun index of the first gun, `wep0` (`$рeО0pA`), `-1` for none:
    /// the gun of kinds 0, 1, 4 and 7 and the first of the box (kind 3).
    pub wep0: f64,
    /// The driver's gun when it got in, `lastgun` (`$pОMTOo`), given back
    /// when it gets out (frame2.js:14760, 14808).
    pub lastgun: f64,
    /// Frame of the vehicle's clip, `currentFrame`: `gotoAndStop` of the
    /// kinds sets it; the box (kind 3) reads it (frame2.js:39675).
    pub current_frame: f64,
    /// Opacity of the vehicle's clip, `alpha`: a dead walker fades and is
    /// removed below 0.3 (frame2.js:39086–39091).
    pub alpha: f64,
    /// Ticks since a walker died, `deadtim` (`$ОрОAA`), counted by 10 per
    /// tick (frame2.js:39031, 39105).
    pub deadtim: f64,
    /// Phase of a walker's stride, `move_state` (`$1АНlAс`).
    pub move_state: f64,
    /// Height of a walker's stride, `move_height` (`$opсТcр`).
    pub move_height: f64,
    /// Height of a walker's body above its feet, `corpse_h` (`$o1oМеH`).
    pub corpse_h: f64,
    /// Phase of a walker's first step sound, `jump_state` (`$сMpОoo`).
    pub jump_state: f64,
    /// Phase of a walker's second step sound, `jump_state2` (`$IсНIeе`).
    pub jump_state2: f64,
    /// `ch_cross` (`$lМMТАТ`): the last constraint kinds 0, 1, 2, 3 and 7
    /// made in their loops (frame2.js:15205–15496).
    pub ch_cross: f64,
    /// Constraint of a walker that lengthens to 70 when it dies,
    /// `ch_cross2` (`$роеpрН`).
    pub ch_cross2: f64,
    /// Constraints of a walker's legs, `ch_leg1upper` (`$cpAАр`),
    /// `ch_leg1lower` (`$HeрoI1`), `ch_leg2upper` (`$l0ТMМ1`) and
    /// `ch_leg2lower` (`$ое0ОlМ`), in this order.
    pub ch_legs: [f64; 4],
    /// Corner atoms of the capsule (kind 2) and of the box (kind 3):
    /// `b_lt` (`$oIHАHc`), `b_rt` (`$Арс0ce`), `b_lb` (`$МрII1А`) and
    /// `b_rb` (`$TоТpAе`), in this order; `None` once a dead box sets
    /// them to `undefined` (frame2.js:39541–39544).
    pub corners: [Option<f64>; 4],
    /// Second corner atoms of the capsule: `b_lt2` (`$оOО1HТ`), `b_rt2`
    /// (`$00АoOН`), `b_lb2` (`$oОTТTp`) and `b_rb2` (`$ОOAT0l`), in this
    /// order.
    pub corners2: [Option<f64>; 4],
    /// Constraints `ch_t0` to `ch_t7` of the capsule, which break when it
    /// dies (frame2.js:39383–39391).
    pub ch_t: [f64; 8],
    /// Gun index of the box's second gun, `wep1` (`$АoОcIT`), `-1` for
    /// none.
    pub wep1: f64,
    /// Gun index of the box's third gun, `wep2` (`$TОpHер`), `-1` for
    /// none.
    pub wep2: f64,
    /// Ticks the box still grabs guns, `grabtim` (`$AMeeре`).
    pub grabtim: f64,
    /// Number of debris clips of the box, the property `$Т1cоO1`.
    pub debris_count: f64,
    /// The box's debris clips `g0`, `g1`, … (`"g"+n2`), by number.
    pub debris: Vec<BarrelClip>,
    /// The box's debris atoms `b_g0`, `b_g1`, … (`"b_g"+n2`), by number;
    /// `None` while `undefined`.
    pub debris_atoms: Vec<Option<f64>>,
    /// The rope's atoms `b_c0` and `b_c4` to `b_c9` (`"b_c"+n`); `b_c1`
    /// to `b_c3` are [`Vehicle::b_c1`] to [`Vehicle::b_c3`].
    pub rope_atoms: [Option<f64>; 7],
    /// Where along the rope its holder hangs, the property `$ОI0eOО`:
    /// the number of the rope atom it grabbed, then a fraction between
    /// 0.5 and 8 (frame2.js:39959, 40029).
    pub grab_position: f64,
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
    /// The properties `bullet_logic` adds to a projectile as it flies.
    pub flight: crate::bullet_logic::flight::Flight,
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
    /// `guns.undefined`: the clip a trigger makes from the plain object a
    /// thrown grenade leaves, which `make_gun_by_class` stores at that
    /// object's `idd`, `undefined` (frame2.js:9103); `None` until then.
    /// Its record is [`crate::map_load::level::Level::gun_record_at_undefined`].
    pub gun_at_undefined: Option<alloc::boxed::Box<Gun>>,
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

/// A value the original puts between the brackets of `list[key]`: a
/// number, or an atom id property that may hold `undefined`
/// (`Option<f64>`, `None` for `undefined`, as a removed corpse's
/// `b_toe` after frame2.js:37805). `undefined` names no element, so the
/// lookup reads `undefined`.
pub trait ElementKey: Copy {
    /// The array slot the key names, `None` where the original property
    /// lookup would not address an array element.
    fn element_slot(self) -> Option<usize>;

    /// `Number(key)`, as arithmetic and relational comparisons convert
    /// it: NaN for `undefined`.
    fn key_number(self) -> f64;

    /// `key === number`, which here is also `key == number`: `undefined`
    /// equals no number, NaN equals nothing.
    fn equals_number(self, number: f64) -> bool;
}

impl ElementKey for f64 {
    fn key_number(self) -> f64 {
        self
    }

    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    fn equals_number(self, number: f64) -> bool {
        self == number
    }

    #[expect(
        clippy::float_cmp,
        reason = "Only an exact integer names an array element"
    )]
    fn element_slot(self) -> Option<usize> {
        let whole = u32::try_from(to_int32(self)).ok()?;
        if f64::from(whole) == self {
            return usize::try_from(whole).ok();
        }
        None
    }
}

impl ElementKey for Option<f64> {
    fn element_slot(self) -> Option<usize> {
        self?.element_slot()
    }

    fn key_number(self) -> f64 {
        id_number(self)
    }

    fn equals_number(self, number: f64) -> bool {
        self.is_some_and(|value| value.equals_number(number))
    }
}

/// Array slot named by a key, or `None` where the original property
/// lookup would not address an array element.
#[must_use]
pub fn slot(key: impl ElementKey) -> Option<usize> {
    key.element_slot()
}

/// Element of a number array; `None` where the original would read
/// `undefined`.
#[must_use]
pub fn element(list: &[f64], key: impl ElementKey) -> Option<f64> {
    list.get(slot(key)?).copied()
}

/// `Number(id)` of an atom id property, as arithmetic and relational
/// comparisons convert it: NaN for `undefined`.
#[must_use]
pub fn id_number(id: Option<f64>) -> f64 {
    id.unwrap_or(crate::script_value::UNDEFINED_NUMBER)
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
