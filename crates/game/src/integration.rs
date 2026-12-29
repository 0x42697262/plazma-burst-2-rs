//! Atom integration: gravity, pushers, water, atom-atom collisions, world
//! contacts and sleep, followed by the constraint solver.
use crate::atom::{ElementKey, World, at, element, slot};
use crate::atom_hash::{AtomHash, CellRef, NO_ATOM};
use crate::atom_life::{SleepTimer, force_atom_sleep, get_atom_original_position, wake_up_atom};
use crate::constraint::{ALWAYS_ACTIVE, physics2};
use crate::contact::{Events, State, js_max, js_min};
use crate::effect::{METAL_EFFECT, SPLASH_EFFECT, effect};
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::map_load::level::ClipRef;
use crate::phys_hit::{Obstacle, phys_hit};
use crate::physics::{dist2_d, get_lite_phys, vector_dist2_d};
use crate::script_value::{ScriptValue, read, read_optional};
use crate::site::Site;
use crate::spatial::NEAR_BOX_COLUMN_LINE;
use crate::trace::{ThinRectangles, trace_line_f_nopushers, trace_point_no_ragdolls};
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::{js_ceil, js_pow};

/// The `new Object()` a thrown grenade leaves in a gun's slot, whose
/// only property is `io`, `false` (the gun's [`Gun::io`]), until a
/// trigger adds one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlainObject {
    /// `len2`, which case 306 adds; `None` while the object does not
    /// have it.
    pub len2: Option<f64>,
    /// `stat_cursor`, which case 355 adds; `None` while the object does
    /// not have it.
    pub stat_cursor: Option<f64>,
    /// `upg`, which case 377 adds; `None` while the object does not
    /// have it.
    pub upg: Option<f64>,
    /// `picken_by`, a data property here: `make_gun_by_class` sets it to
    /// -1 when a trigger rebuilds the object; `None` while the object
    /// does not have it.
    pub picken_by: Option<f64>,
    /// `rotation`, which case 469 adds, a level variable's value as it
    /// is; `None` while the object does not have it.
    pub rotation: Option<GunRotation>,
}

/// A gun clip's `rotation`: a number of degrees, 0 for a new clip, or
/// any value case 469 gives it from a level variable (the clip's
/// `rotation` is a plain property).
#[derive(Debug, Clone, PartialEq)]
pub struct GunRotation(pub crate::level_variables::VariableValue);

impl Default for GunRotation {
    fn default() -> Self {
        Self(crate::level_variables::VariableValue::Number(0.0))
    }
}

impl GunRotation {
    /// The rotation in degrees as arithmetic reads it, `Number(rotation)`.
    #[must_use]
    pub fn to_number(&self, arrays: &[crate::level_variables::ScriptArray]) -> f64 {
        self.0.to_number(arrays)
    }
}

/// Gun fields read by atom collisions.
#[derive(Debug, Default, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent gun flags from the original object"
)]
pub struct Gun {
    /// Player index holding the gun, `-1` for none.
    pub picken_by: f64,
    /// Slot in use.
    pub io: bool,
    /// Vehicle weapon flag.
    pub forcars: bool,
    /// Weapon class: `7` is the defibrillator, `2` a shotgun.
    pub stat_class: f64,
    /// Weapon slot of the gun; positive for a gun a bot may choose.
    pub wep: f64,
    /// Ready to fire.
    pub ready: bool,
    /// Horizontal position, the property `x`.
    pub position_horizontal: f64,
    /// Vertical position, the property `y`.
    pub position_vertical: f64,
    /// Team that may pick the gun up, `-1` for any; `undefined` where the
    /// constructor was given none (case 179).
    pub command: crate::script_value::ScriptValue,
    /// Damage per bullet.
    pub stat_power: f64,
    /// Bullets per shot.
    pub stat_count: f64,
    /// Frame count of the gun's clip, its reload length.
    pub total_frames: f64,
    /// Current frame of the gun's clip.
    pub current_frame: f64,
    /// Base spread.
    pub stat_averange: f64,
    /// Added spread.
    pub av: f64,
    /// Front atom of the gun, the property `b_p1`; `None` for the
    /// `undefined` that `destroy_gun` writes.
    pub b_p1: Option<f64>,
    /// Rear atom of the gun, where shots start, the property `b_p2`;
    /// `None` for `undefined`.
    pub b_p2: Option<f64>,
    /// Gun index sent to the server, the property `idd`.
    pub idd: f64,
    /// Trigger run when the gun fires, `onshot`; `-1` for none.
    pub onshot: crate::region::UseTarget,
    /// Spread added to `av` by each shot, `stat_averange_add`.
    pub stat_averange_add: f64,
    /// Display rotation in degrees; the shot follows it while the holder
    /// is unstable. Case 469 gives it a level variable's value as it is.
    pub rotation: GunRotation,
    /// Projectile frame, `stat_bullets`: `9` is a fast rocket, `14` a
    /// bouncing grenade, `19` a sticky grenade. Case 175 gives it a
    /// target as it is and case 176 a level variable's value as it is
    /// (`undefined`, a text, an array or a plain object too), which the
    /// shot compares loosely and hands to the clip's `gotoAndStop`.
    pub stat_bullets: crate::level_variables::VariableValue,
    /// Multiplier of the recoil, `recoil_multiplier`.
    pub recoil_multiplier: f64,
    /// Scale of the projectile clip and of a grenade's atom radius,
    /// `projectile_scale`.
    pub projectile_scale: f64,
    /// Multiplier of the projectile lifetime, `custom_life`; `-1` for none.
    pub custom_life: f64,
    /// Multiplier of the projectile speed, `custom_speed`; `-1` for none.
    pub custom_speed: f64,
    /// Push multiplier given to its projectiles, `knockback_multiplier`;
    /// case 218 gives it a number, case 219 a level variable's value as it
    /// is (`undefined`, a text, an array or a plain object too), which the
    /// projectiles carry and multiply by as `Number(value)`.
    pub knockback_multiplier: crate::level_variables::VariableValue,
    /// Model name, the property `model` (such as `gun_pistol`).
    pub model: alloc::string::String,
    /// Reload speed multiplier, `speed_multiplier`.
    pub speed_multiplier: f64,
    /// Frame the gun's clip is driven to, `floatframe`.
    pub floatframe: f64,
    /// The gun has a firing sound: its `sou` is not `null` or `undefined`.
    pub has_sound: bool,
    /// The current `sou` after a trigger changed it; `None` uses the gun
    /// class's source.
    pub sound: Option<String>,
    /// The `CanShoot` script of the gun's class, `None` where the class
    /// defines none.
    pub can_shoot: Option<crate::gun_script::CanShootScript>,
    /// Shots before the gun cools down, `shots_left`, which only the
    /// classes with a `CanShoot` script set and read.
    pub shots_left: f64,
    /// Reach of the front hand along the aim, as a share of 30 units of
    /// the scale, `xpos1`: set by the gun's class and a trigger; read by
    /// the arm pose of `PlayerLogic`.
    pub xpos1: f64,
    /// Reach of the back hand along the aim, as [`Gun::xpos1`], `xpos2`:
    /// set by the gun's class and a trigger; read.
    pub xpos2: f64,
    /// The fields the gun loop of the game loop reads and writes.
    pub clip: GunClip,
    /// The slot holds the `new Object()` that a thrown grenade leaves for
    /// the gun it took, with the properties a trigger adds to it: `io`,
    /// `false`, is set and every other property reads `undefined`; `None`
    /// for a gun clip. The loops over the guns test `io` first (for
    /// example 4959, 27574, 40525).
    pub plain_object: Option<PlainObject>,
    /// The front atom's offset along the gun, `len1`: set by the gun's
    /// class and read by the constructor and a trigger.
    pub len1: f64,
    /// Length of the gun from its grip to its muzzle atom, `len2`: set by
    /// the gun's class and a trigger and read by the constructor and by
    /// the vehicles that aim it.
    pub len2: f64,
}

impl Gun {
    /// The current firing sound's name, or `None` when the gun is silent.
    #[must_use]
    pub fn sound_name<'name>(&'name self, class_sound: &'name str) -> Option<&'name str> {
        if !self.has_sound {
            return None;
        }
        self.sound.as_deref().or(Some(class_sound))
    }
}

/// Fields of a gun read and written by the gun loop of
/// `onEnterFrame`, its pickup and its removal.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct GunClip {
    /// Opacity of the clip, `alpha`: it follows the holder's and fades a
    /// dropped gun out until it is removed.
    pub alpha: f64,
    /// Vertical scale of the clip, `scaleY`: the holder's side, or what
    /// a level variable held where case 473 copied it as it is (a text
    /// stays a text).
    pub scale_y: crate::level_variables::VariableValue,
    /// The clip is shown, `visible`.
    pub visible: bool,
    /// Ticks the gun lay unheld, `deadtim`.
    pub deadtim: f64,
    /// Upgrade level, `upg`; `undefined` where the constructor was given
    /// none (case 179).
    pub upg: crate::script_value::ScriptValue,
    /// Offset of the gun beside the arm, `zpos` (Flash name).
    pub zpos: f64,
    /// Where a gun not in hand hangs on its holder, `attachment`: 0 the
    /// toe and leg, 1 along the back, 2 the head, 3 the head start, 4 the
    /// body.
    pub attachment: f64,
    /// Constraint between the gun's two atoms, `ch_ch1`.
    pub ch_ch1: f64,
    /// Trigger run when the gun has reloaded, `onreload`; `-1` for none.
    pub onreload: crate::region::UseTarget,
    /// Largest spread, `stat_averange_max`.
    pub stat_averange_max: f64,
    /// Least spread, `stat_averange_min`.
    pub stat_averange_min: f64,
    /// Which crosshair lines the gun shows, `stat_cursor`, set by its
    /// class: 0 two lines, 1 the third, 2 the fourth.
    pub stat_cursor: f64,
    /// Spread lost per tick, `stat_averange_substract`.
    pub stat_averange_substract: f64,
    /// Grenade kind of a grenade (`wep` of `-2`), `nadekind`: 1 frag, 2
    /// portal, 3 shield.
    pub nadekind: f64,
    /// Ticks until the class's `ThinkNow` reloads, `fire_tim` (Flash
    /// name).
    pub fire_tim: f64,
    /// The `ThinkNow` script of the gun's class, `None` where the class
    /// defines none and the property reads `undefined`.
    pub think_now: Option<crate::gun_script::ThinkNowScript>,
    /// The gun has a laser `ray` clip; `ray` reads `undefined` otherwise.
    pub has_ray: bool,
    /// The gun has a `riflestatus` clip.
    pub has_rifle_status: bool,
    /// Horizontal position of the front atom when the clip was last
    /// placed from its atoms; a trigger reads it.
    pub atom_horizontal: f64,
    /// Vertical position of the front atom then.
    pub atom_vertical: f64,
    /// Rotation of the atoms then, in degrees; `None` while it is
    /// `undefined`: only `place_from_atoms` sets it, not the gun's
    /// constructor.
    pub atom_rotation: Option<f64>,
    /// The character that owns the gun in its weapon slot, `owner` of the
    /// `picken_by` setter's closure; `None` for `null`.
    pub owner: Option<usize>,
    /// The weapon slot the owner keeps the gun in, `owner_slot` of the
    /// same closure; `-1` with no owner.
    pub owner_slot: f64,
    /// Magazine size, `maxbullets`: set by the `onmade` scripts of
    /// `gun_glock` and `gun_m4a1`; their frame scripts refill
    /// [`GunClip::curbullets`] from it.
    pub maxbullets: f64,
    /// Rounds left in the magazine, `curbullets`: set with
    /// [`GunClip::maxbullets`], one taken per shot by the frame scripts.
    pub curbullets: f64,
    /// Horizontal scale of the clip, `scaleX`: 1 when it is made, set to
    /// 1 again and copied to the clip that rebuilds the gun, or what a
    /// level variable held where case 470 copied it as it is.
    pub scale_x: crate::level_variables::VariableValue,
}

/// Pusher regions by pusher index.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Pushers {
    /// Left edges.
    pub pushx: Vec<f64>,
    /// Top edges.
    pub pushy: Vec<f64>,
    /// Right edges.
    pub pushw: Vec<f64>,
    /// Bottom edges.
    pub pushh: Vec<f64>,
    /// Horizontal acceleration.
    pub pushtox: Vec<f64>,
    /// Vertical acceleration.
    pub pushtoy: Vec<f64>,
    /// Stability taken per tick, in hundredths, `pushstab`.
    pub pushstab: Vec<f64>,
    /// Damage per tick, `pushdamage`; below zero it also bleeds.
    pub pushdamage: Vec<f64>,
}

/// Water regions by water index.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Water {
    /// Left edges.
    pub wax: crate::number_array::NumberArray,
    /// Top edges.
    pub way: crate::number_array::NumberArray,
    /// Widths.
    pub waw: Vec<f64>,
    /// Heights.
    pub wah: Vec<f64>,
    /// Friction flags; read at `ainwater_shape`, which can be `-1`.
    pub wa_friction: Vec<ScriptValue>,
    /// Damage per tick to a character whose toe is in the water,
    /// `wadamage`.
    pub wadamage: crate::number_array::NumberArray,
}

/// Milliseconds an emptied hash cell is kept after its last lookup.
const EMPTIED_CELL_LIFETIME: f64 = 300.0;

/// Ticks between blood emissions.
const BLOOD_EFFECT_INTERVAL: f64 = 2.0;

/// Vertical speed of the metal sparks an armored atom bleeds.
const METAL_BLEED_SPEED: f64 = -2.0;

/// `mp_gamestate` in which atoms do not collide with each other in
/// multiplayer.
const NO_RAGDOLL_COLLIDE_GAMESTATE: f64 = 2.0;

/// Advance every atom by one tick, then solve the constraints with
/// [`physics2`]. `time` is the tick's time stamp; `clock` is
/// `Date.now()`, which the callees read where the original reads it,
/// [`hurt`] among them. `None` where the original
/// would read a property of `undefined` or `null`, or where geometry or
/// random draws are missing.
#[expect(clippy::float_cmp, reason = "Preserve the original exact comparisons")]
pub fn physics(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    time: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let _: f64 = time;
    state.blood_effect_timer -= state.gspeed;
    let mut is_blood_due = false;
    if state.blood_effect_timer < 0.0 {
        state.blood_effect_timer = BLOOD_EFFECT_INTERVAL;
        is_blood_due = true;
    }
    if get_lite_phys(state.lite_phys) {
        if state.lite_phys_tim {
            state.lite_phys_from = 0.0;
        } else {
            state.lite_phys_from = 1.0;
        }
        state.extra_low_mult = 2.0;
    } else {
        state.lite_phys_from = 0.0;
        state.extra_low_mult = 1.0;
    }
    let oldest_touch = state.fps_last - EMPTIED_CELL_LIFETIME;
    prune_emptied_cells(&mut world.atom_hash, oldest_touch)?;
    if state.unlimited_screen_refresh_rate {
        let length = slot(state.atotal)?;
        world.atom_interpolation_samples.resize(length, None);
    }
    let mut index = 0.0;
    while index < state.atotal {
        if !read(&world.atoms.aio, index).loosely_equals_number(-1.0) {
            let atom = slot(index)?;
            let key = world
                .atom_hash
                .atom_hash_key(at(&world.atoms.ax, atom)?, at(&world.atoms.ay, atom)?);
            let current = element(&world.atom_hash.atom_hash_keys, index);
            if current.is_none_or(|stored| key != stored) {
                let cell = match current {
                    Some(stored) => {
                        world
                            .atom_hash
                            .atom_hash_cell(stored, NO_ATOM, state.fps_last)?
                    }
                    None => CellRef::SharedEmpty,
                };
                world.atom_hash.delete(cell, index)?;
                let held = world.atom_hash.held_key(key);
                *world.atom_hash.atom_hash_keys.get_mut(atom)? = held;
                let stored = element(&world.atom_hash.atom_hash_keys, index)?;
                world
                    .atom_hash
                    .atom_hash_cell(stored, index, state.fps_last)?;
            }
        }
        let is_skipped_tick = get_lite_phys(state.lite_phys) && state.lite_phys_from == 0.0;
        if is_skipped_tick {
            if read(&world.atoms.aio, index).loosely_equals_boolean(true) {
                let atom = slot(index)?;
                let atoms = &world.atoms;
                let reaches = !state.mp_mode || {
                    let (horizontal, vertical) = (at(&atoms.ax, atom)?, at(&atoms.ay, atom)?);
                    let target_horizontal = at(&atoms.lax, atom)? + at(&atoms.atox, atom)?;
                    let target_vertical = at(&atoms.lay, atom)? + at(&atoms.atoy, atom)?;
                    trace_line_f_nopushers(
                        state,
                        horizontal,
                        vertical,
                        target_horizontal,
                        target_vertical,
                        ThinRectangles::Test,
                    )?
                };
                if reaches {
                    let atoms = &mut world.atoms;
                    *atoms.ax.get_mut(atom)? =
                        at(&atoms.lax, atom)? + at(&atoms.atox, atom)? * state.gspeed;
                    *atoms.ay.get_mut(atom)? =
                        at(&atoms.lay, atom)? + at(&atoms.atoy, atom)? * state.gspeed;
                }
            }
        } else if !read(&world.atoms.aio, index).loosely_equals_number(-1.0) {
            step_atom(state, world, events, index, is_blood_due, clock)?;
        }
        index += 1.0;
    }
    physics2(state, world)
}

/// Drop emptied cells that hold atoms again, and forget cells not looked
/// up since `oldest_touch`.
fn prune_emptied_cells(hash: &mut AtomHash, oldest_touch: f64) -> Option<()> {
    let mut position = 0;
    while position < hash.emptied_atom_hash_cells.len() {
        let cell_index = *hash.emptied_atom_hash_cells.get(position)?;
        let cell = hash.cells.get(cell_index)?;
        if !cell.atoms.is_empty() {
            hash.emptied_atom_hash_cells.remove(position);
            continue;
        } else if cell.last_touched < oldest_touch {
            let cell_hash = cell.hash;
            if hash.get(cell_hash) == Some(cell_index) {
                hash.remove(cell_hash);
            }
            hash.emptied_atom_hash_cells.remove(position);
            continue;
        }
        position += 1;
    }
    Some(())
}

/// One live atom in a full tick: its step speed, then the active-atom
/// update or, for an inactive owner, damping while unsupported and
/// sleep once resting.
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Preserve the original exact comparisons"
)]
fn step_atom(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    is_blood_due: bool,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let atom = slot(index)?;
    if at(&world.atoms.aof, atom)? == state.mp_myid {
        state.thispulspeed = state.gspeed2;
    } else {
        state.thispulspeed = state.gspeed;
    }
    if get_lite_phys(state.lite_phys) {
        state.thispulspeed *= 2.0;
        let atoms = &mut world.atoms;
        *atoms.lax.get_mut(atom)? = at(&atoms.ax, atom)?;
        *atoms.lay.get_mut(atom)? = at(&atoms.ay, atom)?;
    }
    let is_active = read(&world.atoms.aactive, index).loosely_equals_number(ALWAYS_ACTIVE)
        || read_optional(&world.atoms.aactive, element(&world.atoms.aof, index)).is_truthy();
    if is_active {
        let may_collide = state.ragdoll_collide
            && (state.mp_gamestate != NO_RAGDOLL_COLLIDE_GAMESTATE || !state.mp_mode);
        if may_collide {
            if at(&world.atoms.arad, atom)? > 1.0 {
                if !read(&world.atoms.aio, index).loosely_equals_number(-1.0) {
                    if at(&world.atoms.amat, atom)? != -1.0 {
                        collide_with_neighbours(state, world, index)?;
                    }
                }
            }
        }
        if read(&world.atoms.aio, index).loosely_equals_boolean(true) {
            move_awake_atom(state, world, events, index, is_blood_due, clock)?;
        } else if read(&world.atoms.aio, index).loosely_equals_boolean(false) {
            *world.atoms.atox.get_mut(atom)? = 0.0;
            *world.atoms.atoy.get_mut(atom)? = 0.0;
        }
    } else {
        let probe_vertical = at(&world.atoms.ay, atom)? + at(&world.atoms.arad, atom)? + 3.0;
        let probe_horizontal = at(&world.atoms.ax, atom)?;
        if trace_point_no_ragdolls(state, probe_horizontal, probe_vertical)? {
            *world.atoms.atox.get_mut(atom)? *= 0.98;
            *world.atoms.atoy.get_mut(atom)? *= 0.98;
        } else {
            force_atom_sleep(world, index)?;
        }
    }
    Some(())
}

/// Whether an owner index lies in the block that starts at `base`.
fn owned_by(owner: f64, base: f64, range: f64) -> bool {
    owner >= base && owner < base + range
}

/// Shooter recorded on the projectile that owns an atom.
fn projectile_master(world: &World, owner: f64, base: f64) -> Option<f64> {
    world
        .puls
        .get(slot(owner - base)?)?
        .as_ref()
        .map(|projectile| projectile.master)
}

/// `owner >= owner_base_players + owner_range || mens[owner].incar == -1`.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn is_on_foot_or_not_player(state: &State, world: &World, owner: f64) -> Option<bool> {
    if owner >= state.owner_base_players + state.owner_range {
        return Some(true);
    }
    Some(world.mens.get(slot(owner)?)?.incar == -1.0)
}

/// Push an atom apart from overlapping atoms of other owners in the nine
/// hash cells around it, and wake or sleep both.
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    clippy::needless_continue,
    reason = "Preserve the original nested tests and exact comparisons"
)]
fn collide_with_neighbours(state: &mut State, world: &mut World, index: f64) -> Option<()> {
    let atom = slot(index)?;
    let mut column = -1.0;
    while column <= 1.0 {
        let mut row = -1.0;
        while row <= 1.0 {
            let size = world.atom_hash.atom_hash_cell_size;
            let hash = world.atom_hash.atom_hash_key(
                at(&world.atoms.ax, atom)? + size * column,
                at(&world.atoms.ay, atom)? + size * row,
            );
            let cell = world
                .atom_hash
                .atom_hash_cell(hash, NO_ATOM, state.fps_last)?;
            let mut position = 0;
            let mut is_first_pass = true;
            loop {
                if !is_first_pass {
                    position += 1;
                }
                is_first_pass = false;
                if position >= world.atom_hash.atoms(cell)?.len() {
                    break;
                }
                let other_index = *world.atom_hash.atoms(cell)?.get(position)?;
                if other_index > index {
                    if other_index < state.atotal {
                        if element(&world.atoms.aof, index)?
                            != element(&world.atoms.aof, other_index)?
                        {
                            let other = slot(other_index)?;
                            let atoms = &world.atoms;
                            let reach = at(&atoms.arad, atom)? + at(&atoms.arad, other)?;
                            if at(&atoms.ax, atom)? > at(&atoms.ax, other)? - reach {
                                if at(&atoms.ax, atom)? < at(&atoms.ax, other)? + reach {
                                    if at(&atoms.ay, atom)? > at(&atoms.ay, other)? - reach {
                                        if at(&atoms.ay, atom)? < at(&atoms.ay, other)? + reach {
                                            let outcome =
                                                push_pair(state, world, index, other_index, reach)?;
                                            if outcome == Pair::Skipped {
                                                continue;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            row += 1.0;
        }
        column += 1.0;
    }
    Some(())
}

/// Whether [`push_pair`] reached the end of its body or left it through
/// the original `continue`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pair {
    /// The pair was handled or not touching.
    Done,
    /// A projectile met its shooter or its shooter's gun.
    Skipped,
}

/// Body of the overlap test of [`collide_with_neighbours`] for one pair.
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Preserve the original nested tests and exact comparisons"
)]
fn push_pair(
    state: &mut State,
    world: &mut World,
    index: f64,
    other_index: f64,
    reach: f64,
) -> Option<Pair> {
    let atom = slot(index)?;
    let other = slot(other_index)?;
    {
        let atoms = &world.atoms;
        state.xx = dist2_d(
            at(&atoms.ax, atom)?,
            at(&atoms.ay, atom)?,
            at(&atoms.ax, other)?,
            at(&atoms.ay, other)?,
        );
    }
    if state.xx > 1.0 {
        if state.xx < reach {
            if read(&world.atoms.aio, other_index).loosely_equals_boolean(true)
                || read(&world.atoms.aio, index).loosely_equals_boolean(true)
            {
                if read_optional(&world.atoms.aactive, element(&world.atoms.aof, other_index))
                    .is_truthy()
                    || read(&world.atoms.aactive, other_index).loosely_equals_number(ALWAYS_ACTIVE)
                {
                    if !read(&world.atoms.aio, other_index).loosely_equals_number(-1.0) {
                        if at(&world.atoms.amat, other)? != -1.0 {
                            if at(&world.atoms.arad, other)? > 1.0 {
                                let owner = at(&world.atoms.aof, atom)?;
                                if is_on_foot_or_not_player(state, world, owner)? {
                                    let other_owner = at(&world.atoms.aof, other)?;
                                    if is_on_foot_or_not_player(state, world, other_owner)? {
                                        return resolve_pair(state, world, index, other_index);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Some(Pair::Done)
}

/// Push and blend the speeds of two touching atoms unless a projectile
/// meets its own shooter.
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Preserve the original nested tests and exact comparisons"
)]
fn resolve_pair(
    state: &mut State,
    world: &mut World,
    index: f64,
    other_index: f64,
) -> Option<Pair> {
    let atom = slot(index)?;
    let other = slot(other_index)?;
    let range = state.owner_range;
    let owner = at(&world.atoms.aof, atom)?;
    let other_owner = at(&world.atoms.aof, other)?;
    if owned_by(owner, state.owner_base_players, range)
        && owned_by(other_owner, state.owner_base_projectiles, range)
    {
        if projectile_master(world, other_owner, state.owner_base_projectiles)? == owner {
            return Some(Pair::Skipped);
        }
    } else if owned_by(other_owner, state.owner_base_players, range)
        && owned_by(owner, state.owner_base_projectiles, range)
    {
        if projectile_master(world, owner, state.owner_base_projectiles)? == other_owner {
            return Some(Pair::Skipped);
        }
    }
    if owned_by(owner, state.owner_base_guns, range)
        && owned_by(other_owner, state.owner_base_projectiles, range)
    {
        let holder = world
            .guns
            .get(slot(owner - state.owner_base_guns)?)?
            .picken_by;
        if projectile_master(world, other_owner, state.owner_base_projectiles)? == holder {
            return Some(Pair::Skipped);
        }
    } else if owned_by(other_owner, state.owner_base_guns, range)
        && owned_by(owner, state.owner_base_projectiles, range)
    {
        let holder = world
            .guns
            .get(slot(other_owner - state.owner_base_guns)?)?
            .picken_by;
        if projectile_master(world, owner, state.owner_base_projectiles)? == holder {
            return Some(Pair::Skipped);
        }
    }
    let atoms = &mut world.atoms;
    state.cx = (at(&atoms.ax, atom)? + at(&atoms.ax, other)?) * 0.5;
    state.cy = (at(&atoms.ay, atom)? + at(&atoms.ay, other)?) * 0.5;
    let offset_balance =
        at(&atoms.arad, other)? / (at(&atoms.arad, atom)? + at(&atoms.arad, other)?);
    state.offset_balance = Some(offset_balance);
    let speed_cap = if state.gspeed < 2.0 {
        state.gspeed
    } else {
        2.0
    };
    let temp_coef =
        20.0 / state.xx * speed_cap * (at(&atoms.arad, atom)? + at(&atoms.arad, other)? - state.xx)
            / (at(&atoms.arad, atom)? + at(&atoms.arad, other)?);
    state.temp_coef = Some(temp_coef);
    state.yy = offset_balance * temp_coef;
    *atoms.atox.get_mut(atom)? += (at(&atoms.ax, atom)? - state.cx) * state.yy;
    *atoms.atoy.get_mut(atom)? += (at(&atoms.ay, atom)? - state.cy) * state.yy;
    *atoms.ax.get_mut(atom)? += (at(&atoms.ax, atom)? - state.cx) * state.yy;
    *atoms.ay.get_mut(atom)? += (at(&atoms.ay, atom)? - state.cy) * state.yy;
    state.yy = (1.0 - offset_balance) * temp_coef;
    *atoms.atox.get_mut(other)? += (at(&atoms.ax, other)? - state.cx) * state.yy;
    *atoms.atoy.get_mut(other)? += (at(&atoms.ay, other)? - state.cy) * state.yy;
    *atoms.ax.get_mut(other)? += (at(&atoms.ax, other)? - state.cx) * state.yy;
    *atoms.ay.get_mut(other)? += (at(&atoms.ay, other)? - state.cy) * state.yy;
    if owned_by(owner, state.owner_base_projectiles, range)
        && owned_by(other_owner, state.owner_base_projectiles, range)
    {
    } else {
        state.cx = (at(&atoms.atox, atom)? + at(&atoms.atox, other)?) * 0.5;
        state.cy = (at(&atoms.atoy, atom)? + at(&atoms.atoy, other)?) * 0.5;
        *atoms.atox.get_mut(atom)? = (at(&atoms.atox, atom)? * 3.0 + state.cx) * 0.25;
        *atoms.atoy.get_mut(atom)? = (at(&atoms.atoy, atom)? * 3.0 + state.cy) * 0.25;
        *atoms.atox.get_mut(other)? = (at(&atoms.atox, other)? * 3.0 + state.cx) * 0.25;
        *atoms.atoy.get_mut(other)? = (at(&atoms.atoy, other)? * 3.0 + state.cy) * 0.25;
    }
    if at(&atoms.arad, other)? > 25.0 && at(&atoms.arad, atom)? > 25.0 {
        set_collided(&mut atoms.acollided, atom, 1.0)?;
        set_collided(&mut atoms.acollided, other, 1.0)?;
        if at(&atoms.amat, atom)? == 6.0 {
            *atoms.atoy.get_mut(atom)? -= 0.2;
        }
        if at(&atoms.amat, other)? == 6.0 {
            *atoms.atoy.get_mut(other)? -= 0.2;
        }
    }
    let fast_speed = if state.gspeed > 1.0 {
        state.gspeed
    } else {
        1.0
    };
    let lite_factor = if get_lite_phys(state.lite_phys) {
        2.0
    } else {
        1.0
    };
    let is_moving = sleep_time(&atoms.atim, atom)?.strictly_equals_number(0.0)
        || sleep_time(&atoms.atim, other)?.strictly_equals_number(0.0)
        || vector_dist2_d(at(&atoms.atox, atom)?, at(&atoms.atoy, atom)?)
            + vector_dist2_d(at(&atoms.atox, other)?, at(&atoms.atoy, other)?)
            > 2.0 * fast_speed * lite_factor;
    if is_moving {
        wake_up_atom(world, other_index, SleepTimer::Reset)?;
        wake_up_atom(world, index, SleepTimer::Reset)?;
    } else {
        force_atom_sleep(world, other_index)?;
        force_atom_sleep(world, index)?;
    }
    Some(Pair::Done)
}

/// `acollided[atom] = value`, growing the array with holes.
fn set_collided(list: &mut Vec<Option<f64>>, atom: usize, value: f64) -> Option<()> {
    if atom >= list.len() {
        list.resize(atom.checked_add(1)?, None);
    }
    *list.get_mut(atom)? = Some(value);
    Some(())
}

/// Integrate an awake atom: speed, pushers, the floor of the map, sleep,
/// water, blood, contacts with boxes and doors, and crushing.
#[expect(
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::float_cmp,
    reason = "Preserve the original nested tests and exact comparisons"
)]
fn move_awake_atom(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    is_blood_due: bool,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let atom = slot(index)?;
    {
        let atoms = &mut world.atoms;
        *atoms.ax.get_mut(atom)? += at(&atoms.atox, atom)? * state.thispulspeed;
        *atoms.ay.get_mut(atom)? += at(&atoms.atoy, atom)? * state.thispulspeed;
    }
    state.i2 = 0.0;
    while state.i2 < state.pushstotal {
        let pusher = slot(state.i2)?;
        let pushers = &world.pushers;
        let atoms = &mut world.atoms;
        if at(&atoms.ax, atom)? > at(&pushers.pushx, pusher)? {
            if at(&atoms.ax, atom)? < at(&pushers.pushw, pusher)? {
                if at(&atoms.ay, atom)? > at(&pushers.pushy, pusher)? {
                    if at(&atoms.ay, atom)? < at(&pushers.pushh, pusher)? {
                        *atoms.atox.get_mut(atom)? +=
                            at(&pushers.pushtox, pusher)? * state.thispulspeed;
                        *atoms.atoy.get_mut(atom)? +=
                            at(&pushers.pushtoy, pusher)? * state.thispulspeed;
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    {
        let atoms = &mut world.atoms;
        if at(&atoms.ay, atom)? > state.g_maxy {
            *atoms.atox.get_mut(atom)? *= 0.5;
            *atoms.atoy.get_mut(atom)? *= 0.5;
            *atoms.atoy.get_mut(atom)? -= state.gravity * 2.0;
        }
        state.xx = vector_dist2_d(at(&atoms.atox, atom)?, at(&atoms.atoy, atom)?);
        if *atoms.ainwater.get(atom)? {
            state.xx *= 2.0;
        }
    }
    if state.gspeed > 1.0 {
        state.xx /= state.gspeed;
    }
    if get_lite_phys(state.lite_phys) {
        state.xx /= 2.0;
    }
    if state.xx < state.gravity * 2.5 {
        add_sleep_time(&mut world.atoms.atim, atom, state.gspeed)?;
        if sleep_time(&world.atoms.atim, atom)?.to_number() > 10.0 {
            force_atom_sleep(world, index)?;
        }
    } else {
        let atoms = &world.atoms;
        let is_on_screen = at(&atoms.ax, atom)? > state.render_min_x
            && at(&atoms.ax, atom)? < state.render_max_x
            && at(&atoms.ay, atom)? > state.render_min_y
            && at(&atoms.ay, atom)? < state.render_max_y;
        if is_on_screen {
            *world.atoms.atim.get_mut(atom)? = ScriptValue::Number(0.0);
        } else {
            if state.xx < state.gravity * 3.0 {
                add_sleep_time(&mut world.atoms.atim, atom, state.gspeed)?;
                if sleep_time(&world.atoms.atim, atom)?.to_number() > 20.0 {
                    force_atom_sleep(world, index)?;
                }
            }
        }
    }
    let was_collided = world
        .atoms
        .acollided
        .get(atom)
        .copied()
        .flatten()
        .is_some_and(|value| value == 1.0);
    if was_collided {
        set_collided(&mut world.atoms.acollided, atom, 2.0)?;
    } else {
        set_collided(&mut world.atoms.acollided, atom, 0.0)?;
    }
    float_in_water(state, world, events, index)?;
    let owner = at(&world.atoms.aof, atom)?;
    let is_player_on_foot = owner < state.owner_base_players + state.owner_range
        && world.mens.get(slot(owner)?)?.incar == -1.0;
    if is_player_on_foot {
        bleed(state, world, events, index, is_blood_due)?;
    }
    state.pres_ok = false;
    state.pres_bottom = false;
    state.pres_top = false;
    state.pres_right = false;
    state.pres_left = false;
    let (mut column, mut row) = (at(&world.atoms.ax, atom)?, at(&world.atoms.ay, atom)?);
    let Some(near) = state.spatial.get_near_box_bsp_at(&mut column, &mut row) else {
        return crate::thrown::throw(state, NEAR_BOX_COLUMN_LINE);
    };
    state.atom_near_boxes = near.map(<[usize]>::to_vec);
    state.f_ok = true;
    state.f_min = state.gravity * state.thispulspeed;
    let mut position = 0;
    while position < near_box_count(state)? {
        let wall = *state.atom_near_boxes.as_ref()?.get(position)?;
        let spatial = &state.spatial;
        let atoms = &world.atoms;
        let is_on_box = at(&atoms.ax, atom)? >= at(&spatial.boxx, wall)?
            && at(&atoms.ax, atom)? <= at(&spatial.boxx, wall)? + at(&spatial.boxw, wall)?
            && at(&atoms.ay, atom)? + at(&atoms.arad, atom)? + state.thispulspeed
                >= at(&spatial.boxy, wall)?
            && at(&atoms.ay, atom)? <= at(&spatial.boxy, wall)? + at(&spatial.boxh, wall)?;
        if is_on_box {
            state.f_ok = false;
            state.f_min = js_min(
                at(&spatial.boxy, wall)? - (at(&atoms.ay, atom)? + at(&atoms.arad, atom)?),
                state.f_min,
            );
            break;
        }
        position += 1;
    }
    if state.f_ok {
        *world.atoms.atoy.get_mut(atom)? += state.f_min;
    }
    touch_world(state, world, events, index, clock)?;
    if state.pres_ok {
        crush(state, world, events, index, clock)?;
    }
    Some(())
}

/// `atom_near_boxes.length` when the cell lookup read `undefined` (a NaN
/// row): it throws a `TypeError`.
const NEAR_BOX_LENGTH_LINE: Site = Site::NearBoxLength;

/// `atom_near_boxes.length`, the loop test the original reads anew at
/// each step: it throws where the cell lookup read `undefined`.
fn near_box_count(state: &mut State) -> Option<usize> {
    match state.atom_near_boxes.as_ref() {
        Some(near) => Some(near.len()),
        None => crate::thrown::throw(state, NEAR_BOX_LENGTH_LINE),
    }
}

/// Find the water region holding an atom, splash on entry and exit, and
/// apply buoyancy and drag or plain gravity.
#[expect(
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::float_cmp,
    reason = "Preserve the original nested tests and exact comparisons"
)]
fn float_in_water(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let atom = slot(index)?;
    state.ok = false;
    state.i2 = 0.0;
    while state.i2 < state.watertotal && !state.ok {
        let region = slot(state.i2)?;
        let water = &world.water;
        let atoms = &mut world.atoms;
        if at(&atoms.ax, atom)? > at(&water.wax, region)? {
            if at(&atoms.ax, atom)? < at(&water.wax, region)? + at(&water.waw, region)? {
                if at(&atoms.ay, atom)? > at(&water.way, region)? {
                    if at(&atoms.ay, atom)? < at(&water.way, region)? + at(&water.wah, region)? {
                        state.ok = true;
                        state.horizontal_contact = at(&water.way, region)?;
                        *atoms.ainwater_shape.get_mut(atom)? = state.i2;
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    let has_friction = |world: &World| -> Option<bool> {
        let shape = at(&world.atoms.ainwater_shape, atom)?;
        Some(read(&world.water.wa_friction, shape).is_truthy())
    };
    if state.ok {
        if !*world.atoms.ainwater.get(atom)? {
            if has_friction(world)? {
                if state.xx > 4.0 {
                    let horizontal = at(&world.atoms.ax, atom)?;
                    let vertical = state.horizontal_contact;
                    let speed = at(&world.atoms.atoy, atom)?;
                    effect(
                        state,
                        world,
                        events,
                        horizontal,
                        vertical,
                        SPLASH_EFFECT,
                        0.0,
                        speed,
                    )?;
                }
            }
            *world.atoms.ainwater.get_mut(atom)? = true;
        }
        if has_friction(world)? {
            let owner = at(&world.atoms.aof, atom)?;
            if owner < state.owner_base_players + state.owner_range {
                if world.mens.get(slot(owner)?)?.hea > 0.0 {
                    *world.atoms.atoy.get_mut(atom)? -= state.gravity * state.thispulspeed;
                } else {
                    *world.atoms.atoy.get_mut(atom)? -= state.gravity * 1.5 * state.thispulspeed;
                }
            } else {
                *world.atoms.atoy.get_mut(atom)? -= state.gravity * 0.5 * state.thispulspeed;
            }
            let atoms = &mut world.atoms;
            if at(&atoms.amat, atom)? == 4.0 || at(&atoms.amat, atom)? == 5.0 {
                *atoms.atoy.get_mut(atom)? -= state.gravity * state.thispulspeed;
            }
            *atoms.atox.get_mut(atom)? *= js_pow(0.9, state.thispulspeed);
            *atoms.atoy.get_mut(atom)? *= js_pow(0.9, state.thispulspeed);
        } else {
            *world.atoms.atoy.get_mut(atom)? -= state.gravity * state.thispulspeed;
        }
    } else {
        if *world.atoms.ainwater.get(atom)? {
            if has_friction(world)? {
                if state.xx > 4.0 {
                    let horizontal = at(&world.atoms.ax, atom)?;
                    let vertical = at(&world.atoms.ay, atom)?;
                    let speed = at(&world.atoms.atoy, atom)?;
                    effect(
                        state,
                        world,
                        events,
                        horizontal,
                        vertical,
                        SPLASH_EFFECT,
                        0.0,
                        speed,
                    )?;
                }
            }
            *world.atoms.ainwater.get_mut(atom)? = false;
        }
    }
    Some(())
}

/// Count down an atom's blood and emit it on blood ticks.
fn bleed(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    is_blood_due: bool,
) -> Option<()> {
    let atom = slot(index)?;
    let owner = at(&world.atoms.aof, atom)?;
    let player = slot(owner)?;
    if at(&world.atoms.ablood, atom)? > 0.0 {
        if at(&world.atoms.ablood, atom)? > 10.0 {
            *world.atoms.ablood.get_mut(atom)? = 10.0;
        } else if world.mens.get(player)?.dead || !world.mens.get(player)?.dying {
            *world.atoms.ablood.get_mut(atom)? -= 0.2 * state.thispulspeed;
        }
        if !state.violence {
            if world.mens.get(player)?.dying && !world.mens.get(player)?.dead {
            } else {
                *world.atoms.ablood.get_mut(atom)? = 0.0;
            }
        }
        if is_blood_due {
            let atoms = &world.atoms;
            if world.mens.get(player)?.armored < 2.0 {
                state.effcolor = Some(owner);
                let origin = (at(&atoms.ax, atom)?, at(&atoms.ay, atom)?);
                let speed = (at(&atoms.atox, atom)?, at(&atoms.atoy, atom)?);
                crate::flow::flow_at(
                    state,
                    world,
                    events,
                    origin,
                    0.0,
                    speed,
                    1.0,
                    crate::flow::FlowSync::Quiet,
                )?;
            } else {
                let (horizontal, vertical) = (at(&atoms.ax, atom)?, at(&atoms.ay, atom)?);
                effect(
                    state,
                    world,
                    events,
                    horizontal,
                    vertical,
                    METAL_EFFECT,
                    0.0,
                    METAL_BLEED_SPEED,
                )?;
            }
        }
    }
    Some(())
}

/// Resolve an atom against the boxes of its grid cell and every door when
/// its material and owner allow.
#[expect(clippy::float_cmp, reason = "Preserve the original exact comparisons")]
fn touch_world(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let atom = slot(index)?;
    let correction = get_atom_original_position(world, index);
    let owner = at(&world.atoms.aof, atom)?;
    let is_gun_atom = owned_by(owner, state.owner_base_guns, state.owner_range);
    let material = at(&world.atoms.amat, atom)?;
    let is_loose_object = material != 1.0 && material != 0.0 && (material != -1.0 || !is_gun_atom);
    if is_loose_object
        || is_free_gun(state, world, material, is_gun_atom, owner)?
        || is_body_on_foot(world, material, owner)?
    {
        let previous_horizontal;
        let previous_vertical;
        match &correction {
            None => {
                let atoms = &world.atoms;
                previous_horizontal = at(&atoms.ax, atom)?
                    - at(&atoms.atox, atom)? * state.thispulspeed * state.extra_low_mult;
                previous_vertical = at(&atoms.ay, atom)?
                    - at(&atoms.atoy, atom)? * state.thispulspeed * state.extra_low_mult;
            }
            Some(position) => {
                previous_horizontal = position.position_horizontal;
                previous_vertical = position.position_vertical;
            }
        }
        let atoms = &world.atoms;
        let uses_sweep = owner == state.mp_myid
            || owner == -1.0
            || read(&atoms.aactive, index).loosely_equals_number(ALWAYS_ACTIVE);
        let radius = at(&atoms.arad, atom)?;
        let horizontal = at(&atoms.ax, atom)?;
        let vertical = at(&atoms.ay, atom)?;
        let mut obstacle = Obstacle {
            atom_index: index,
            left: 0.0,
            top: 0.0,
            width: 0.0,
            height: 0.0,
            surface_horizontal: 0.0,
            surface_vertical: 0.0,
            anchor: correction
                .as_ref()
                .map(|position| (position.position_horizontal, position.position_vertical)),
            previous_horizontal,
            previous_vertical,
            uses_sweep,
            atom_left: horizontal - radius,
            atom_top: vertical - radius,
            atom_right: horizontal + radius,
            atom_bottom: vertical + radius + 1.0,
            sweep_left: js_min(horizontal, previous_horizontal) - radius,
            sweep_top: js_min(vertical, previous_vertical) - radius,
            sweep_right: js_max(horizontal, previous_horizontal) + radius,
            sweep_bottom: js_max(vertical, previous_vertical) + radius + 1.0,
        };
        let mut position = 0;
        while position < state.atom_near_boxes.as_ref()?.len() {
            let wall = *state.atom_near_boxes.as_ref()?.get(position)?;
            let spatial = &state.spatial;
            obstacle.left = at(&spatial.boxx, wall)?;
            obstacle.top = at(&spatial.boxy, wall)?;
            obstacle.width = at(&spatial.boxw, wall)?;
            obstacle.height = at(&spatial.boxh, wall)?;
            obstacle.surface_horizontal = 0.0;
            obstacle.surface_vertical = 0.0;
            phys_hit(state, world, &obstacle, events, clock)?;
            position += 1;
        }
        let mut door_index = 0.0;
        while door_index < state.doorstotal {
            let door = state.doors.get(slot(door_index)?)?;
            obstacle.left = door.position_horizontal;
            obstacle.top = door.position_vertical;
            obstacle.width = door.width;
            obstacle.height = door.height;
            obstacle.surface_horizontal = door.tox;
            obstacle.surface_vertical = door.toy;
            phys_hit(state, world, &obstacle, events, clock)?;
            door_index += 1.0;
        }
    }
    Some(())
}

/// A dropped gun, a gun on the ground or the gun its holder is using.
#[expect(clippy::float_cmp, reason = "Preserve the original strict comparisons")]
fn is_free_gun(
    state: &State,
    world: &World,
    material: f64,
    is_gun_atom: bool,
    owner: f64,
) -> Option<bool> {
    if !(material == -1.0 && is_gun_atom) {
        return Some(false);
    }
    let gun = world.guns.get(slot(owner - state.owner_base_guns)?)?;
    if !gun.io {
        return Some(false);
    }
    Some(
        gun.picken_by == -1.0
            || gun.forcars
            || world.mens.get(slot(gun.picken_by)?)?.curwea == owner - state.owner_base_guns,
    )
}

/// A body atom of a character on foot.
#[expect(clippy::float_cmp, reason = "Preserve the original strict comparisons")]
fn is_body_on_foot(world: &World, material: f64, owner: f64) -> Option<bool> {
    if !(material == 1.0 || material == 0.0) {
        return Some(false);
    }
    Some(world.mens.get(slot(owner)?)?.incar == -1.0)
}

/// Crush a character pressed from two opposite sides: lose balance, then
/// lose health once crushed long enough; ease off otherwise. A crushed
/// enemy counts badge 8 through [`crate::badge::inc_badge`], which reads
/// `getTimer()` from `clock`.
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    clippy::unnecessary_semicolon,
    reason = "Preserve the original nested tests, exact comparisons and statement ends"
)]
fn crush(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let atom = slot(index)?;
    let owner = at(&world.atoms.aof, atom)?;
    if owner < state.owner_base_players + state.owner_range {
        let player_index = slot(owner)?;
        if world.mens.get(player_index)?.io {
            state.mc = ClipRef::Character(player_index);
            let player = world.mens.get_mut(player_index)?;
            if !state.mp_mode || !player.isplayer || owner == state.mp_myid {
                if player.stability <= 0.0 {
                    if (state.pres_left && state.pres_right)
                        || (state.pres_top && state.pres_bottom)
                    {
                        player.stability = js_min(player.stability, -0.1);
                        if player.pressure > 10.0 {
                            if player.b_body.equals_number(index)
                                || player.b_toe.equals_number(index)
                            {
                                player.hp_body = 0.0;
                                player.hea = 0.0;
                                hurt(state, world, events, owner, DEFAULT_HURT_POWER, clock)?;
                            }
                            let player = world.mens.get(player_index)?;
                            if player.dying || player.dead {
                                let player = world.mens.get_mut(player_index)?;
                                if player.b_leg1.equals_number(index)
                                    || player.b_leg2.equals_number(index)
                                {
                                    player.hp_legs = 0.0;
                                    hurt(state, world, events, owner, DEFAULT_HURT_POWER, clock)?;
                                }
                                let player = world.mens.get_mut(player_index)?;
                                if player.b_head_end.equals_number(index) {
                                    player.hp_head = 0.0;
                                    hurt(state, world, events, owner, DEFAULT_HURT_POWER, clock)?;
                                }
                                let player = world.mens.get_mut(player_index)?;
                                if player.b_arm1.equals_number(index)
                                    || player.b_arm2.equals_number(index)
                                {
                                    player.hp_arms = 0.0;
                                    hurt(state, world, events, owner, DEFAULT_HURT_POWER, clock)?;
                                }
                            }
                            let team = world.mens.get(player_index)?.team;
                            if team != world.mens.get(slot(state.mp_myid)?)?.team {
                                crate::badge::inc_badge(state, events, clock, 8.0)?;
                            }
                        } else {
                            if player.pressure == 0.0 {
                                hurt(state, world, events, owner, DEFAULT_HURT_POWER, clock)?;
                            }
                            let player = world.mens.get_mut(player_index)?;
                            player.pressure += js_ceil(4.0 * state.gspeed);
                        };
                    } else if !player.dead {
                        if player.pressure > 0.0 {
                            player.pressure -= js_ceil(2.0 * state.gspeed);
                        }
                    };
                }
            }
        }
    }
    Some(())
}

/// `atim[atom]`, a number or `true`.
fn sleep_time(list: &[ScriptValue], atom: usize) -> Option<ScriptValue> {
    list.get(atom).copied()
}

/// `atim[atom]+=step`: `true` adds as 1 and leaves a number.
fn add_sleep_time(list: &mut [ScriptValue], atom: usize, step: f64) -> Option<()> {
    let time = list.get_mut(atom)?;
    *time = ScriptValue::Number(time.to_number() + step);
    Some(())
}
