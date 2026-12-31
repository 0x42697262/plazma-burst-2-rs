//! Making and removing projectiles and their atoms: `create_point`, the
//! projectile slot functions and the held grenade of
//! `spawn_held_grenade`.
use crate::atom::{ElementKey, IgnoredTarget, Projectile, World, element, slot};
use crate::atom_life::dispose_atom;
use crate::contact::{Event, Events, Sound, State};
use crate::level_variables::{ScriptArray, VariableValue};
use crate::script_value::{ScriptValue, read, write};
use crate::site::Site;
use alloc::vec::Vec;
use core::f64::consts::PI;
use pb2_js_number::{js_round, parse_float_of_number, parse_int_of_number};

/// Kind text of an ignored character.
pub(crate) const PLAYER_KIND: &str = "player";

/// `aactive` of an atom that is always active.
const ALWAYS_ACTIVE: f64 = 1000.0;

/// Lowest `netcode` at which projectiles are numbered and synchronized.
const SYNCED_NETCODE: f64 = 3.0;

/// Debug text of `nextpul` when every slot is in use.
const BULLETS_INCREASED: &str = "bullets inc";

/// The display layer a projectile's clip `lazer` is added to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipLayer {
    /// `game`.
    Game,
    /// `graphics_3d_front`.
    Front,
}

/// Where among a layer's children a new projectile clip goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildPlace {
    /// `addChildAt(clip, numChildren)`: above every child.
    Top,
    /// `addChildAt(clip, 0)`: below every child.
    Bottom,
}

/// Set `list[index]`, growing the array as a script array grows; a
/// growth beyond one element leaves NaN in the holes, which the callers
/// never make because they write at most at `atotal`.
pub(crate) fn put<Item: Clone>(
    list: &mut Vec<Item>,
    index: usize,
    hole: Item,
    value: Item,
) -> Option<()> {
    if index >= list.len() {
        list.resize(index.checked_add(1)?, hole);
    }
    *list.get_mut(index)? = value;
    Some(())
}

fn put_number(list: &mut Vec<f64>, index: usize, value: f64) -> Option<()> {
    put(list, index, f64::NAN, value)
}

/// The parameters of `create_point` after the position.
#[derive(Debug, Clone, Copy)]
pub struct PointShape {
    /// Horizontal speed, `sx`.
    pub speed_horizontal: f64,
    /// Vertical speed, `sy`.
    pub speed_vertical: f64,
    /// Radius, `rad`.
    pub radius: f64,
    /// Rolls, `round`.
    pub round: bool,
    /// Material, `mat`.
    pub material: f64,
    /// Owner index, `of`.
    pub owner: f64,
}

/// Make an atom in the first disposed slot, dropping the chains that
/// still name it, or in a new slot; returns its index. `None` where the
/// original throws on a negative owner.
///
/// # Quirk
/// A point made in water stores its own index as its water shape, not
/// the index of the water; Flash does the same.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparisons and nested tests"
)]
pub fn create_point(
    state: &mut State,
    world: &mut World,
    horizontal: f64,
    vertical: f64,
    shape: PointShape,
) -> Option<f64> {
    state.cr_i4 = state.atotal;
    state.i5 = 0.0;
    while state.i5 < state.atotal {
        if read(&world.atoms.aio, state.i5).strictly_equals_number(-1.0) {
            state.cr_i4 = state.i5;
            let mut chain = 0.0;
            while chain < world.chains.chtotal {
                if element(&world.chains.ch_p, chain)? == state.i5
                    || element(&world.chains.ch_c, chain)? == state.i5
                {
                    write(&mut world.chains.chio, chain, ScriptValue::Number(-1.0))?;
                }
                chain += 1.0;
            }
            break;
        }
        state.i5 += 1.0;
    }
    let point = slot(state.cr_i4)?;
    let atoms = &mut world.atoms;
    put_number(&mut atoms.aof, point, parse_int_of_number(shape.owner))?;
    if element(&atoms.aof, state.cr_i4)? < 0.0 {
        return None;
    }
    put_number(&mut atoms.ax, point, parse_float_of_number(horizontal))?;
    put_number(&mut atoms.ay, point, parse_float_of_number(vertical))?;
    put_number(&mut atoms.lax, point, parse_float_of_number(horizontal))?;
    put_number(&mut atoms.lay, point, parse_float_of_number(vertical))?;
    put_number(
        &mut atoms.atox,
        point,
        parse_float_of_number(shape.speed_horizontal),
    )?;
    put_number(
        &mut atoms.atoy,
        point,
        parse_float_of_number(shape.speed_vertical),
    )?;
    let key = world.atom_hash.atom_hash_key(
        element(&world.atoms.ax, state.cr_i4)?,
        element(&world.atoms.ay, state.cr_i4)?,
    );
    let held = world.atom_hash.held_key(key);
    put_number(&mut world.atom_hash.atom_hash_keys, point, held)?;
    let stored = element(&world.atom_hash.atom_hash_keys, state.cr_i4)?;
    world
        .atom_hash
        .atom_hash_cell(stored, state.cr_i4, state.fps_last)?;
    let atoms = &mut world.atoms;
    write(&mut atoms.aio, state.cr_i4, ScriptValue::Boolean(true))?;
    put_number(&mut atoms.amat, point, parse_int_of_number(shape.material))?;
    put_number(&mut atoms.arad, point, parse_float_of_number(shape.radius))?;
    put(&mut atoms.around, point, false, shape.round)?;
    put(&mut world.atom_interpolation_samples, point, None, None)?;
    put_number(&mut atoms.ablood, point, 0.0)?;
    let owner = element(&atoms.aof, state.cr_i4)?;
    write(&mut atoms.aactive, owner, ScriptValue::Boolean(false))?;
    put(
        &mut atoms.atim,
        point,
        ScriptValue::Undefined,
        ScriptValue::Number(0.0),
    )?;
    put(&mut atoms.ainwater, point, false, false)?;
    put_number(&mut atoms.ainwater_shape, point, -1.0)?;
    state.crjoint_cycle = 0.0;
    while state.crjoint_cycle < state.watertotal && !*world.atoms.ainwater.get(point)? {
        let water = &world.water;
        let atoms = &world.atoms;
        let left = element(&water.wax, state.crjoint_cycle)?;
        let top = element(&water.way, state.crjoint_cycle)?;
        if element(&atoms.ax, state.cr_i4)? > left {
            if element(&atoms.ax, state.cr_i4)? < left + element(&water.waw, state.crjoint_cycle)? {
                if element(&atoms.ay, state.cr_i4)? > top {
                    if element(&atoms.ay, state.cr_i4)?
                        < top + element(&water.wah, state.crjoint_cycle)?
                    {
                        *world.atoms.ainwater.get_mut(point)? = true;
                        *world.atoms.ainwater_shape.get_mut(point)? = state.cr_i4;
                    }
                }
            }
        }
        state.crjoint_cycle += 1.0;
    }
    if state.cr_i4 == state.atotal {
        state.atotal += 1.0;
    }
    Some(state.cr_i4)
}

/// `puls[index]` as an object; `None` for `null`, `undefined` or a
/// missing slot.
pub(crate) fn projectile(world: &World, index: f64) -> Option<&Projectile> {
    world.puls.get(slot(index)?)?.as_ref()
}

pub(crate) fn projectile_mut(world: &mut World, index: f64) -> Option<&mut Projectile> {
    world.puls.get_mut(slot(index)?)?.as_mut()
}

/// The local player owns this projectile and numbers it for the server.
/// `None` where the original throws: a match without its details.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn is_synced(state: &State, bullet: &Projectile) -> Option<bool> {
    Some(
        state.mp_mode
            && bullet.master == state.mp_myid
            && !state.mp_spectator
            && state.multiplayer.netcode()? >= SYNCED_NETCODE,
    )
}

/// Tell the server a numbered projectile of the local player is gone,
/// rounding its position first.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn send_projectile_remove(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let bullet = projectile_mut(world, index)?;
    if is_synced(state, bullet)? {
        if let ScriptValue::Number(network_id) = bullet.network_id {
            bullet.position_horizontal = tracked(state, js_round(bullet.position_horizontal))?;
            bullet.position_vertical = tracked(state, js_round(bullet.position_vertical))?;
            let (horizontal, vertical) = (bullet.position_horizontal, bullet.position_vertical);
            events.push(Event::SendProjectileRemove(
                network_id, horizontal, vertical,
            ));
            let mut date_now = || clock();
            crate::multiplayer::event(
                state,
                &[
                    crate::multiplayer::SendPart::Number(
                        crate::multiplayer::MessageType::ProjectileRemove.number(),
                    ),
                    crate::multiplayer::encoded(network_id),
                    crate::multiplayer::encoded(horizontal),
                    crate::multiplayer::encoded(vertical),
                ],
                &mut crate::multiplayer::SendClock(&mut date_now),
            )
            .ok()?;
        }
    }
    Some(())
}

/// Empty projectile slot `index`: report it, dispose its atom, hide it
/// and clear the slot. A slot that holds no object is left alone.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub fn dispose_projectile(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if projectile(world, index).is_some() {
        send_projectile_remove(state, world, events, index, clock)?;
        let attached = projectile(world, index)?.attached;
        if attached != -1.0 {
            dispose_atom(state, world, attached)?;
            projectile_mut(world, index)?.attached = -1.0;
        }
        projectile_mut(world, index)?.visible = false;
        events.push(Event::RemoveProjectileClip(index));
        *world.puls.get_mut(slot(index)?)? = None;
    }
    Some(())
}

/// Advance `pulscur` to the next empty slot, emptying the first hidden
/// one on the way; with none, grow the slot count.
pub fn nextpul(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    state.pulscur += 1.0;
    if state.pulscur > state.pulsmax {
        state.pulscur = 0.0;
    }
    state.nextpulf = true;
    state.nextpuli = 0.0;
    while state.nextpuli <= state.pulsmax {
        match projectile(world, state.pulscur) {
            None => {
                state.nextpulf = false;
                break;
            }
            Some(bullet) => {
                if !bullet.visible {
                    let index = state.pulscur;
                    dispose_projectile(state, world, events, index, clock)?;
                    state.nextpulf = false;
                    break;
                }
            }
        }
        state.pulscur += 1.0;
        if state.pulscur > state.pulsmax {
            state.pulscur = 0.0;
        }
        state.nextpuli += 1.0;
    }
    if state.nextpulf {
        events.debug_trace(BULLETS_INCREASED);
        state.pulsmax += 1.0;
        state.pulscur = state.pulsmax;
    }
    Some(())
}

/// The message of one shot's bullets, `shot_message`:
/// `[RELIABLE_PROJECTILE_CREATE, curwea]` and then the network id,
/// position and angle of each numbered bullet. `values` holds what
/// follows the message name, which is there when `is_named` holds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProjectileBatch {
    /// The message name is the array's first element.
    pub is_named: bool,
    /// The elements after the message name.
    pub values: Vec<f64>,
}

impl ProjectileBatch {
    /// The script array's `length`.
    fn length(&self) -> usize {
        let name = usize::from(self.is_named);
        self.values.len().saturating_add(name)
    }
}

/// Number the projectile and tell the server about it when the local
/// player owns it in a synchronized match and `is_synced` holds: in
/// `batch` when there is one, else in its own message. `angle` is in
/// radians. `None` where the original throws on a projectile without a
/// network kind.
#[expect(
    clippy::collapsible_if,
    clippy::unnecessary_semicolon,
    reason = "Keep the original nested tests; the semicolon marks a statement"
)]
pub(crate) fn sync_projectile_create(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    shot: (f64, f64, f64),
    sending: (Option<&mut ProjectileBatch>, bool),
) -> Option<()> {
    let (angle, horizontal, vertical) = shot;
    let (batch, is_synced_shot) = sending;
    projectile_mut(world, index)?.network_id = ScriptValue::Undefined;
    if is_synced(state, projectile(world, index)?)? {
        if is_synced_shot {
            let network_id = state.projectile_sync_counter;
            state.projectile_sync_counter += 1.0;
            let bullet = projectile_mut(world, index)?;
            bullet.network_id = ScriptValue::Number(network_id);
            let ScriptValue::Number(kind) = bullet.network_kind else {
                return None;
            };
            let values = [kind, network_id, horizontal, vertical, angle * 1000.0];
            if let Some(batch) = batch {
                if batch.length() == 0 {
                    batch.is_named = true;
                    batch.values.extend_from_slice(&values);
                } else {
                    batch.values.extend_from_slice(values.get(1..)?);
                };
            } else {
                events.push(Event::SendProjectileCreate(
                    kind,
                    network_id,
                    horizontal,
                    vertical,
                    angle * 1000.0,
                ));
            }
        }
    }
    Some(())
}

/// `ainwater[atom]&&wa_friction[ainwater_shape[atom]]`: `undefined` for
/// an atom out of range, `false` out of water, else the friction value.
pub(crate) fn inwater_at(world: &World, atom: impl ElementKey) -> Option<ScriptValue> {
    let atoms = &world.atoms;
    match slot(atom).and_then(|index| atoms.ainwater.get(index)) {
        None => Some(ScriptValue::Undefined),
        Some(false) => Some(ScriptValue::Boolean(false)),
        Some(true) => Some(read(
            &world.water.wa_friction,
            element(&atoms.ainwater_shape, atom)?,
        )),
    }
}

/// The line where a guarded property's setter throws.
const TRACKED_THROW_LINE: Site = Site::TrackedThrow;

/// A write to a property `TrackNaNProperty` guards: `None` where its
/// setter throws because the value is NaN or not finite, with the
/// exception recorded ([`crate::thrown`]); the property keeps its value.
/// The setter's first throw also warns in the console, which is the
/// page's.
pub(crate) fn tracked(state: &mut State, value: f64) -> Option<f64> {
    if value.is_finite() {
        return Some(value);
    }
    crate::thrown::throw(state, TRACKED_THROW_LINE)
}

/// `ignore_target(kind, index)`: the projectile ignores character
/// `index`. `None` where the original throws on a missing character.
pub(crate) fn ignore_character(
    state: &State,
    world: &mut World,
    index: f64,
    target: f64,
) -> Option<()> {
    world.mens.get(slot(target)?)?;
    projectile_mut(world, index)?.ignored.push(IgnoredTarget {
        kind: PLAYER_KIND,
        index: target,
        time: state.fun_time_spend,
    });
    Some(())
}

/// The part a projectile's `lazer` clip shows.
const PROJECTILE_PART: &str = "lazer copy";

/// `gotoAndStop(frame)` of a projectile's `lazer` clip for a number: the
/// frame within 1 and the clip's frame count, which
/// `AssembleProjectileMovieClip` sets by installing the frame logic of its
/// part. The frame handler it installs with it, which draws the frame
/// and runs the frame's script (the animated children, the base), is the
/// display's: the clip of slot `index` tells it
/// ([`Event::ProjectileFrameChanged`]). `None` where the part is not
/// loaded, on which the original throws.
pub(crate) fn go_to_and_stop(
    events: &mut Events,
    index: f64,
    bullet: &mut Projectile,
    frame: f64,
) -> Option<()> {
    let total_frames = crate::sprite_sheet::part_frames(PROJECTILE_PART)?;
    bullet.current_frame = crate::contact::js_max(1.0, crate::contact::js_min(total_frames, frame));
    events.push(Event::ProjectileFrameChanged(index, bullet.current_frame));
    Some(())
}

/// `gotoAndStop(frame)` of a projectile's `lazer` clip for any value: a
/// text names a frame label, and the clip has no labels (its
/// `label_to_frame` stays `null`), so the frame is left as it is, the
/// page writes a warning and the frame handler runs; any other value goes
/// through `Math.min` as a number ([`go_to_and_stop`]): `undefined` and a
/// plain object give NaN, an array the number of its text. `None` where
/// that number's part is not loaded.
pub(crate) fn go_to_and_stop_value(
    events: &mut Events,
    index: f64,
    bullet: &mut Projectile,
    (frame, arrays): (&VariableValue, &[ScriptArray]),
) -> Option<()> {
    match frame {
        VariableValue::Text(_) => {
            events.push(Event::ProjectileFrameChanged(index, bullet.current_frame));
            Some(())
        }
        VariableValue::Undefined
        | VariableValue::Number(_)
        | VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(_) => {
            go_to_and_stop(events, index, bullet, frame.to_number(arrays))
        }
    }
}

/// The fields a new `lazer` clip and `new_bullet` give a projectile. The
/// `TrackNaNProperty` calls make a later write of a value that is NaN or
/// not finite to `x`, `y`, `nx`, `ny` and four more properties throw;
/// [`tracked`] checks those writes. The closure `is_ignored` is only
/// stored here.
pub(crate) fn new_bullet() -> Projectile {
    Projectile {
        current_frame: 1.0,
        visible: true,
        glow_visible: false,
        server_position: None,
        attached: -1.0,
        water_ticks: 0.0,
        ignored: Vec::new(),
        ignore_checked_horizontal: 0.0,
        ignore_checked_vertical: 0.0,
        network_id: ScriptValue::Undefined,
        network_kind: ScriptValue::Undefined,
        inwater: ScriptValue::Undefined,
        scale: 1.0,
        ..Projectile::default()
    }
}

/// Give character `holder` a grenade of kind `nadekind` in its hand: a
/// projectile in slot `pulscur` riding a new atom at the second arm.
/// `None` where the original throws.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "The original compares strictly and nests its tests"
)]
pub(crate) fn spawn_held_grenade(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    nadekind: f64,
    holder: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let index = state.pulscur;
    dispose_projectile(state, world, events, index, clock)?;
    events.push(Event::AddProjectileClip(
        index,
        ClipLayer::Game,
        ChildPlace::Top,
    ));
    put(&mut world.puls, slot(index)?, None, Some(new_bullet()))?;
    let mover = world.mens.get(slot(holder)?)?.clone();
    let turn = mover.ang + PI;
    projectile_mut(world, index)?.lag = 0.0;
    crate::positioned_sound::play_sound(
        state,
        events,
        Sound::NadeThrow,
        mover.position_horizontal,
        mover.position_vertical - 50.0,
    )?;
    let atoms = &world.atoms;
    let arm_horizontal = element(&atoms.ax, mover.b_arm2)?;
    let arm_vertical = element(&atoms.ay, mover.b_arm2)?;
    let body_horizontal = element(&atoms.ax, mover.b_body)?;
    let body_vertical = element(&atoms.ay, mover.b_body)?;
    let inwater = match slot(mover.b_arm2).and_then(|arm| atoms.ainwater.get(arm)) {
        None => ScriptValue::Undefined,
        Some(false) => ScriptValue::Boolean(false),
        Some(true) => read(
            &world.water.wa_friction,
            element(&atoms.ainwater_shape, mover.b_arm2)?,
        ),
    };
    let bullet = projectile_mut(world, index)?;
    bullet.thisis = -nadekind;
    bullet.cclass = 6.0;
    bullet.notbliped = true;
    bullet.position_horizontal = tracked(state, arm_horizontal)?;
    bullet.position_vertical = tracked(state, arm_vertical)?;
    bullet.nx = tracked(state, body_horizontal)?;
    bullet.ny = tracked(state, body_vertical)?;
    bullet.power = 3.0;
    bullet.maxpower = 3.0;
    bullet.knockback_multiplier = VariableValue::Number(1.0);
    bullet.inwater = inwater;
    ignore_character(state, world, index, mover.idd)?;
    let boxes = state.boxestotal;
    let bullet = projectile_mut(world, index)?;
    bullet.lastinbox = boxes;
    bullet.master = mover.idd;
    bullet.nadekind = nadekind;
    bullet.maxbulletlife = 60.0;
    if nadekind == 1.0 {
        go_to_and_stop(events, index, bullet, 11.0)?;
    }
    if nadekind == 2.0 {
        go_to_and_stop(events, index, bullet, 17.0)?;
    }
    if nadekind == 3.0 {
        go_to_and_stop(events, index, bullet, 19.0)?;
        bullet.maxbulletlife = 60.0 + 30.0 * 60.0;
        bullet.hasexploded = false;
        bullet.radius = 0.0;
        bullet.hea = 10.0;
        bullet.heapo = 90.0;
        bullet.losthea = 0.0;
    }
    bullet.rotation = 90.0 - turn / PI * 180.0;
    bullet.life = 0.0;
    bullet.spx = 0.0;
    bullet.spy = 0.0;
    let shape = PointShape {
        speed_horizontal: bullet.spx,
        speed_vertical: bullet.spy,
        radius: 3.0,
        round: true,
        material: 8.0,
        owner: state.owner_base_projectiles + index,
    };
    let (horizontal, vertical) = (bullet.position_horizontal, bullet.position_vertical);
    let attached = create_point(state, world, horizontal, vertical, shape)?;
    projectile_mut(world, index)?.attached = attached;
    write(
        &mut world.atoms.aactive,
        attached,
        ScriptValue::Number(ALWAYS_ACTIVE),
    )?;
    write(
        &mut world.atoms.aactive,
        index + state.owner_base_projectiles,
        ScriptValue::Boolean(true),
    )?;
    if mover.idd == state.mp_myid && !state.mp_spectator {
        world.mens.get_mut(slot(holder)?)?.arm_nade = ScriptValue::Number(attached);
    }
    if state.mp_mode {
        if state.multiplayer.netcode()? < SYNCED_NETCODE {
            let special = world
                .mp_myspecials
                .get_mut(slot(state.mp_assigning_special)?)?
                .as_mut()?;
            special.pul = index;
            special.atom = attached;
            special.stat = 3.0;
        }
    }
    projectile_mut(world, index)?.network_kind = ScriptValue::Number(-nadekind);
    sync_projectile_create(
        state,
        world,
        events,
        index,
        (0.0, horizontal, vertical),
        (None, true),
    )?;
    nextpul(state, world, events, clock)
}
