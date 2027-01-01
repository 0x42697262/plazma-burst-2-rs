//! A player's body in the state the server sends (the fields after a
//! slot's count): its stability, place and speed, its limbs' atoms, the
//! vehicle it holds, its aim, the guns it is reloading and the keys it
//! holds, its gun's frame, its limbs' health, its sitting, falling and
//! dying. The client of that player sent them ([`crate::multiplayer::outgoing`]).
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State, js_min};
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::map_load::level::Level;
use crate::multiplayer::codec::PART_SEPARATOR;
use crate::multiplayer::outgoing::{NETWORK_SPEED_SCALE, OWNED_SLOTS};
use crate::multiplayer::{NetworkClock, NetworkStop, StopKind, decode_field};
use crate::physics::math_abs;
use crate::placeholder_player::{
    CURWEA_KEY, HEALTH_KEY, HORIZONTAL_KEY, PlaceholderPlayer, SCALE_KEY, SIT_KEY, TARX_KEY,
    TARY_KEY, TOX_KEY, TOY_KEY, VERTICAL_KEY,
};
use crate::script_value::ScriptValue;
use crate::site::Site;
use alloc::format;
use alloc::vec::Vec;
use pb2_js_number::to_int32;

/// The stability sent as a whole percent.
const FULL_STABILITY: f64 = 100.0;

/// The atoms whose offsets a body sends at most.
const LIMB_ATOMS: usize = 10;

/// The offsets each atom sends: place and speed.
const ATOM_FIELDS: usize = 4;

/// The stability above which a body with no limbs sent keeps its atoms in
/// a box around it.
const STANDING_STABILITY: f64 = 0.5;

/// The box a standing body's atoms are kept in, over its scale: left and
/// right, above and below its place.
const BODY_BOX: (f64, f64, f64, f64) = (80.0, 80.0, 100.0, 40.0);

/// A move of a sleeping atom past which it wakes.
const WAKE_MOVE: f64 = 2.0;

/// The frame a gun shows ready.
const READY_FRAME: f64 = crate::gun_frame::READY_FRAME;

/// The highest frame a reloading gun shows.
const RELOAD_FRAME_CAP: f64 = 6.0;

/// The frames a gun's sent frame may differ from its own.
const FRAME_SLACK: f64 = 10.0;

/// The divisor of the sit value.
const SIT_SCALE: f64 = 35.0;

/// The fall codes: key down while dying, key down, dying.
const FALL_CODES: (&str, &str, &str) = ("3", "2", "1");

/// Offsets within the body, shared by regular players and stand-ins.
/// Field six is not read in either branch.
mod field {
    pub(super) const STABILITY: usize = 0;
    pub(super) const HORIZONTAL: usize = 1;
    pub(super) const VERTICAL: usize = 2;
    pub(super) const HORIZONTAL_SPEED: usize = 3;
    pub(super) const VERTICAL_SPEED: usize = 4;
    pub(super) const LIMBS: usize = 5;
    pub(super) const AIM_HORIZONTAL: usize = 7;
    pub(super) const AIM_VERTICAL: usize = 8;
    pub(super) const FLAGS: usize = 9;
    pub(super) const GUN_FRAME: usize = 10;
    pub(super) const VEHICLE: usize = 11;
    pub(super) const SIT: usize = 16;
    pub(super) const FALL: usize = 17;
    pub(super) const PROJECTILES: usize = 18;
}

/// The limb health fields, in the order the receiver applies them.
const LIMB_FIELDS: [(Limb, usize); 4] = [
    (Limb::Head, 12),
    (Limb::Body, 13),
    (Limb::Arms, 14),
    (Limb::Legs, 15),
];

/// Empty vehicle and projectile attachment slots use this index.
const NO_ATTACHMENT: f64 = -1.0;

/// The fields of a body: field `at` of `extra`, `None` past its end.
struct Fields<'sent>(&'sent [Option<alloc::string::String>]);

impl Fields<'_> {
    /// The text of field `at`; its `length` throws when it is missing.
    fn text(&self, at: usize) -> Result<&str, NetworkStop> {
        self.0
            .get(at)
            .and_then(Option::as_deref)
            .ok_or(NetworkStop::new(StopKind::Throws, Site::SyncMissingField))
    }

    /// Field `at` read from the base; throws when it is missing.
    fn number(&self, at: usize) -> Result<f64, NetworkStop> {
        decode_field(self.0.get(at).and_then(Option::as_deref))
    }

    /// Field `at` compared strictly with `wanted`: a missing field equals
    /// no text.
    fn is(&self, at: usize, wanted: &str) -> bool {
        self.0.get(at).and_then(Option::as_deref) == Some(wanted)
    }
}

/// The body of player `player_slot` (its place `player_index` in `mens`)
/// from the fields `extra`, statement by statement as the handler of the
/// server's state applies them.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a missing field, a gun of a
/// slot that does not exist) or a translated callee stops; where an atom
/// written is `-1` or `undefined`.
///
/// # Quirk
/// The connection class's debug state recording is off (its static is
/// never set), so its trace of the body is not made.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn apply_remote_body(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Events,
    (player_slot, player_index): (f64, usize),
    (health, extra): (f64, &[Option<alloc::string::String>]),
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::SyncBody);
    let fields = Fields(extra);
    let scale = NETWORK_SPEED_SCALE;
    let stability = if fields.text(field::STABILITY)?.is_empty() {
        1.0
    } else {
        fields.number(field::STABILITY)? / FULL_STABILITY
    };
    world.mens.get_mut(player_index).ok_or(callee)?.stability = stability;
    let horizontal = fields.number(field::HORIZONTAL)?;
    world
        .mens
        .get_mut(player_index)
        .ok_or(callee)?
        .position_horizontal = horizontal;
    let vertical = fields.number(field::VERTICAL)?;
    world
        .mens
        .get_mut(player_index)
        .ok_or(callee)?
        .position_vertical = vertical;
    let tox = fields.number(field::HORIZONTAL_SPEED)? / scale;
    world.mens.get_mut(player_index).ok_or(callee)?.tox = tox;
    let toy = fields.number(field::VERTICAL_SPEED)? / scale;
    world.mens.get_mut(player_index).ok_or(callee)?.toy = toy;
    if fields.text(field::LIMBS)?.is_empty() {
        keep_in_box(state, world, player_index)?;
    } else {
        let limbs: Vec<&str> = fields.text(field::LIMBS)?.split(PART_SEPARATOR).collect();
        let mut local = 0;
        while local < LIMB_ATOMS {
            if local * ATOM_FIELDS < limbs.len() {
                place_atom(world, player_index, local, &limbs)?;
            }
            local += 1;
        }
    }
    let vehicle = if fields.text(field::VEHICLE)?.is_empty() {
        NO_ATTACHMENT
    } else {
        fields.number(field::VEHICLE)?
    };
    let held = world.mens.get(player_index).ok_or(callee)?.holding_vehicle;
    if vehicle != held {
        if has_holder_methods(world, level, held) {
            crate::vehicle::remove_rider(world, held, player_index).ok_or(callee)?;
        }
        if has_holder_methods(world, level, vehicle) {
            crate::vehicle::add_rider(world, vehicle, player_index).ok_or(callee)?;
        }
    }
    let player = world.mens.get(player_index).ok_or(callee)?;
    let (place_horizontal, place_vertical) = (player.position_horizontal, player.position_vertical);
    let aim_horizontal = place_horizontal + fields.number(field::AIM_HORIZONTAL)?;
    world.mens.get_mut(player_index).ok_or(callee)?.tarx = aim_horizontal;
    let aim_vertical = place_vertical + fields.number(field::AIM_VERTICAL)?;
    let player = world.mens.get_mut(player_index).ok_or(callee)?;
    player.tary = aim_vertical;
    player.act_movex = 0.0;
    player.act_movey = 0.0;
    apply_flags(
        state,
        world,
        events,
        player_index,
        fields.0.get(field::FLAGS),
    )?;
    let curwea = world.mens.get(player_index).ok_or(callee)?.curwea;
    let held_gun = slot(curwea).filter(|found| *found < world.guns.len());
    if let Some(gun) = held_gun
        && !fields.text(field::GUN_FRAME)?.is_empty()
    {
        let frame = fields.number(field::GUN_FRAME)?;
        if math_abs(world.guns.get(gun).ok_or(callee)?.floatframe - frame) > FRAME_SLACK {
            world.guns.get_mut(gun).ok_or(callee)?.floatframe = frame;
            crate::gun_frame::goto_and_stop(state, world, events, gun, frame).ok_or(callee)?;
            if frame <= READY_FRAME && !world.guns.get(gun).ok_or(callee)?.ready {
                world.guns.get_mut(gun).ok_or(callee)?.ready = true;
                crate::gun_frame::end_reached(state, world, events, gun).ok_or(callee)?;
            }
        }
    }
    apply_limb_health(
        state,
        world,
        events,
        (player_slot, player_index),
        &fields,
        clock,
    )?;
    if health > 0.0 {
        events.push(Event::ShowGui(player_slot));
    }
    let sit = if fields.text(field::SIT)?.is_empty() {
        0.0
    } else {
        fields.number(field::SIT)? / SIT_SCALE
    };
    world.mens.get_mut(player_index).ok_or(callee)?.sit = sit;
    let (falling_dying, falling, dying) = FALL_CODES;
    let key_fall = fields.is(field::FALL, falling_dying) || fields.is(field::FALL, falling);
    world.mens.get_mut(player_index).ok_or(callee)?.key_fall = key_fall;
    let is_dying = fields.is(field::FALL, falling_dying) || fields.is(field::FALL, dying);
    if world.mens.get(player_index).ok_or(callee)?.dying != is_dying {
        if is_dying {
            let clock = core::cell::RefCell::new(&mut *clock);
            let read = || clock.borrow_mut().date_now();
            crate::heal::make_dying(state, world, events, player_slot, &read).ok_or(callee)?;
        } else {
            world.mens.get_mut(player_index).ok_or(callee)?.dying = is_dying;
        }
    }
    if !fields.text(field::PROJECTILES)?.is_empty() {
        let owner = world.mens.get(player_index).ok_or(callee)?.idd;
        move_projectiles(world, Some(owner), fields.text(field::PROJECTILES)?)?;
    }
    Ok(())
}

/// The projectiles' field: each entry (number, place, speed, turn and
/// power) moves the shown projectile of that number the player fired
/// (its atom for one riding an atom, and its stay of a shield grenade),
/// at most 16 entries; an entry with a part that is not a number ends
/// the list. `owner` is `None` when a stand-in player's `idd` is not a
/// number: the entries are decoded and match no projectile.
fn move_projectiles(world: &mut World, owner: Option<f64>, field: &str) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::SyncProjectiles);
    let entries: Vec<&str> = field.split(PART_SEPARATOR).collect();
    let mut count = 0.0;
    let mut offset = 0;
    while offset < entries.len() {
        let mut next = || {
            let part = entries.get(offset).copied();
            offset += 1;
            decode_field(part)
        };
        let number = next()?;
        let horizontal = next()?;
        let vertical = next()?;
        let speed_horizontal = next()? / NETWORK_SPEED_SCALE;
        let speed_vertical = next()? / NETWORK_SPEED_SCALE;
        let rotation = next()?;
        let power = next()? / crate::multiplayer::outgoing::POWER_SCALE;
        let has_nan = horizontal.is_nan()
            || vertical.is_nan()
            || speed_horizontal.is_nan()
            || speed_vertical.is_nan()
            || rotation.is_nan()
            || power.is_nan();
        if has_nan {
            break;
        }
        let mut found = None;
        for (index, projectile) in world.puls.iter().enumerate() {
            let Some(projectile) = projectile else {
                continue;
            };
            let is_it = owner.is_some_and(|master| same(projectile.master, master))
                && projectile.network_id == ScriptValue::Number(number)
                && !number.is_nan();
            if is_it {
                found = Some(index);
                break;
            }
        }
        if let Some(index) = found {
            let projectile = world
                .puls
                .get(index)
                .and_then(Option::as_ref)
                .ok_or(callee)?;
            if projectile.visible {
                let attached = projectile.attached;
                if same(attached, NO_ATTACHMENT) {
                    let projectile = world
                        .puls
                        .get_mut(index)
                        .and_then(Option::as_mut)
                        .ok_or(callee)?;
                    projectile.position_horizontal = horizontal;
                    projectile.position_vertical = vertical;
                    projectile.spx = speed_horizontal;
                    projectile.spy = speed_vertical;
                } else {
                    let Some(atom) = slot(attached).filter(|found| *found < world.atoms.ax.len())
                    else {
                        return Err(NetworkStop::new(
                            StopKind::Untranslated,
                            Site::SyncProjectileAtom,
                        ));
                    };
                    let atoms = &mut world.atoms;
                    *atoms.ax.get_mut(atom).ok_or(callee)? = horizontal;
                    *atoms.ay.get_mut(atom).ok_or(callee)? = vertical;
                    *atoms.atox.get_mut(atom).ok_or(callee)? = speed_horizontal;
                    *atoms.atoy.get_mut(atom).ok_or(callee)? = speed_vertical;
                }
                let projectile = world
                    .puls
                    .get_mut(index)
                    .and_then(Option::as_mut)
                    .ok_or(callee)?;
                projectile.rotation = rotation;
                projectile.power = power;
                if projectile.flight.stuckx.is_some() {
                    projectile.flight.stuckx = Some(horizontal);
                    projectile.flight.stucky = Some(vertical);
                }
            }
        }
        count += 1.0;
        if count >= crate::multiplayer::outgoing::PROJECTILE_ENTRIES {
            break;
        }
    }
    Ok(())
}

/// `first === second` of two numbers.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn same(first: f64, second: f64) -> bool {
    first == second
}

/// A vehicle of `index` exists and has the hand holder's methods.
fn has_holder_methods(world: &World, level: &Level, index: f64) -> bool {
    let Some(found) = slot(index).filter(|found| *found < world.vehicles.len()) else {
        return false;
    };
    level
        .vehicles
        .get(found)
        .is_some_and(|record| record.holder_methods)
}

/// A standing body with no limbs sent keeps its ten atoms in the box
/// around it; an atom that is `-1` or `undefined` reads `undefined`,
/// which no test passes.
fn keep_in_box(state: &State, world: &mut World, player_index: usize) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::SyncBody);
    let player = world.mens.get(player_index).ok_or(callee)?;
    if player.stability <= STANDING_STABILITY || player.stability.is_nan() {
        return Ok(());
    }
    let body_scale = player.scale_number(&state.level_variables.arrays);
    let (left, right, above, below) = BODY_BOX;
    let left_edge = player.position_horizontal - left * body_scale;
    let right_edge = player.position_horizontal + right * body_scale;
    let top_edge = player.position_vertical - above * body_scale;
    let bottom_edge = player.position_vertical + below * body_scale;
    let mut local = 0.0;
    while local < crate::atom::index_value(LIMB_ATOMS).ok_or(callee)? {
        let atom =
            crate::wave_damage::player_local_atom_id_toglobal_atom_id(world, local, player_index)
                .ok_or(callee)?;
        if let Some(index) = atom.and_then(slot) {
            clamp(&mut world.atoms.ax, index, left_edge, right_edge);
            clamp(&mut world.atoms.ay, index, top_edge, bottom_edge);
        }
        local += 1.0;
    }
    Ok(())
}

/// `if(list[index]<low) list[index]=low; else if(list[index]>high)
/// list[index]=high;` on an element that exists (a missing one reads
/// `undefined`, which neither test passes).
fn clamp(list: &mut [f64], index: usize, low: f64, high: f64) {
    if let Some(value) = list.get_mut(index) {
        if *value < low {
            *value = low;
        } else if *value > high {
            *value = high;
        }
    }
}

/// Atom `local` of the body takes the place and speed the limbs' field
/// sends, relative to the body; a sleeping atom moved more than 2 wakes.
fn place_atom(
    world: &mut World,
    player_index: usize,
    local: usize,
    limbs: &[&str],
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::SyncBody);
    let local_number = crate::atom::index_value(local).ok_or(callee)?;
    let atom = crate::wave_damage::player_local_atom_id_toglobal_atom_id(
        world,
        local_number,
        player_index,
    )
    .ok_or(callee)?;
    let Some(index) = atom
        .and_then(slot)
        .filter(|found| *found < world.atoms.ax.len())
    else {
        return Err(NetworkStop::new(StopKind::Untranslated, Site::SyncBodyAtom));
    };
    let offset = |at: usize| decode_field(limbs.get(local * ATOM_FIELDS + at).copied());
    let player = world.mens.get(player_index).ok_or(callee)?;
    let (horizontal, vertical, tox, toy) = (
        player.position_horizontal,
        player.position_vertical,
        player.tox,
        player.toy,
    );
    let atoms = &mut world.atoms;
    let old_horizontal = atoms.ax.get(index).copied().ok_or(callee)?;
    let old_vertical = atoms.ay.get(index).copied().ok_or(callee)?;
    *atoms.ax.get_mut(index).ok_or(callee)? = horizontal + offset(0)?;
    *atoms.ay.get_mut(index).ok_or(callee)? = vertical + offset(1)?;
    *atoms.atox.get_mut(index).ok_or(callee)? = tox + offset(2)? / NETWORK_SPEED_SCALE;
    *atoms.atoy.get_mut(index).ok_or(callee)? = toy + offset(3)? / NETWORK_SPEED_SCALE;
    if atoms.aio.get(index) == Some(&ScriptValue::Boolean(false)) {
        let moved_horizontal =
            math_abs(atoms.ax.get(index).copied().ok_or(callee)? - old_horizontal);
        let moved_vertical = math_abs(atoms.ay.get(index).copied().ok_or(callee)? - old_vertical);
        if moved_horizontal > WAKE_MOVE || moved_vertical > WAKE_MOVE {
            *atoms.atim.get_mut(index).ok_or(callee)? = ScriptValue::Number(0.0);
            *atoms.aio.get_mut(index).ok_or(callee)? = ScriptValue::Boolean(true);
        }
    }
    Ok(())
}

/// The flags field: each owned slot's gun but the one in hand is made
/// ready or reloading as sent, then fire and the four move keys.
fn apply_flags(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: usize,
    field: Option<&Option<alloc::string::String>>,
) -> Result<(), NetworkStop> {
    let Some(Some(text)) = field else {
        return Err(NetworkStop::new(StopKind::Throws, Site::DecodeUndefined));
    };
    let (first_slot, last_slot) = OWNED_SLOTS;
    let slot_count = last_slot - first_slot + 1.0;
    let mut stop = None;
    let mut each = |flag: f64, is_set: bool| -> Option<()> {
        let result = apply_flag(
            state,
            world,
            events,
            player_index,
            (flag, is_set),
            slot_count,
        );
        if let Err(found) = result {
            stop = Some(found);
            return None;
        }
        Some(())
    };
    let finished = crate::multiplayer::codec::unpack_flags(text, &mut each, slot_count + 5.0);
    if let Some(found) = stop {
        return Err(found);
    }
    finished.ok_or(NetworkStop::new(StopKind::Throws, Site::SyncBody))
}

/// One flag of [`apply_flags`].
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn apply_flag(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: usize,
    (flag, is_set): (f64, bool),
    slot_count: f64,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::SyncBody);
    let (first_slot, _) = OWNED_SLOTS;
    if flag < slot_count {
        let owned = slot(first_slot + flag).ok_or(callee)?;
        let player = world.mens.get(player_index).ok_or(callee)?;
        let gun_number = player.weapon_slots.get(owned).copied().flatten();
        if let Some(gun_number) = gun_number {
            if gun_number == player.curwea {
                return Ok(());
            }
            let Some(gun) = slot(gun_number).filter(|found| *found < world.guns.len()) else {
                return Err(NetworkStop::new(StopKind::Throws, Site::SyncBody));
            };
            let wants_ready = !is_set;
            if wants_ready != world.guns.get(gun).ok_or(callee)?.ready {
                if wants_ready {
                    let found = world.guns.get_mut(gun).ok_or(callee)?;
                    found.ready = true;
                    found.floatframe = READY_FRAME;
                    crate::gun_frame::goto_and_stop(state, world, events, gun, READY_FRAME)
                        .ok_or(callee)?;
                    crate::gun_frame::end_reached(state, world, events, gun).ok_or(callee)?;
                } else {
                    let found = world.guns.get_mut(gun).ok_or(callee)?;
                    found.ready = false;
                    let half = f64::from(to_int32(found.total_frames / 2.0));
                    found.floatframe = js_min(RELOAD_FRAME_CAP, half);
                    let frame = found.floatframe;
                    crate::gun_frame::goto_and_stop(state, world, events, gun, frame)
                        .ok_or(callee)?;
                }
            }
        }
    }
    let player = world.mens.get_mut(player_index).ok_or(callee)?;
    if flag == slot_count {
        player.act_fire = is_set;
    }
    if flag == slot_count + 1.0 && is_set {
        player.act_movex = 1.0;
    }
    if flag == slot_count + 2.0 && is_set {
        player.act_movex = -1.0;
    }
    if flag == slot_count + 3.0 && is_set {
        player.act_movey = 1.0;
    }
    if flag == slot_count + 4.0 && is_set {
        player.act_movey = -1.0;
    }
    Ok(())
}

/// The four limbs' health: a limb sent above its own is kept while the
/// player has a kept health; a dead or broken limb sent alive spawns the
/// player again (once) and mends its limbs; a living limb sent dead hurts
/// the player after all four.
fn apply_limb_health(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (player_slot, player_index): (f64, usize),
    fields: &Fields<'_>,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::SyncBody);
    let clock = core::cell::RefCell::new(clock);
    let read = || clock.borrow_mut().timer();
    let allowed =
        crate::heal::get_player_allow_limb_hp_stab_change(state, world, player_slot, &read)
            .ok_or(callee)?;
    let mut change = LimbChange::None;
    let mut spawned = false;
    for (limb, at) in LIMB_FIELDS {
        let sent = fields.number(at)?;
        let player = world.mens.get(player_index).ok_or(callee)?;
        let (own, broken) = limb.read(player);
        if sent > own && !allowed {
            continue;
        }
        if (own <= 0.0 || broken) && sent > 0.0 {
            change = LimbChange::Mended;
            if !spawned {
                spawned = true;
                crate::spawn::spawn_player_immediately(state, world, events, player_slot)
                    .ok_or(callee)?;
                crate::limb_break::hurt_nopain(state, world, events, player_slot, &read)
                    .ok_or(callee)?;
            }
        }
        let player = world.mens.get_mut(player_index).ok_or(callee)?;
        let (own, _) = limb.read(player);
        if own > 0.0 && sent <= 0.0 {
            change = LimbChange::Lost;
        }
        limb.write(player, sent);
    }
    if change == LimbChange::Lost {
        crate::hurt::hurt(
            state,
            world,
            events,
            player_slot,
            crate::hurt::DEFAULT_HURT_POWER,
            &read,
        )
        .ok_or(callee)?;
    }
    Ok(())
}

/// What the limbs' health did: the original's state 0, 1 or 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LimbChange {
    /// No limb came back or was lost.
    None,
    /// The last change was a limb coming back.
    Mended,
    /// The last change was a limb lost.
    Lost,
}

/// A limb whose health the state sends.
#[derive(Debug, Clone, Copy)]
enum Limb {
    /// `hp_head` and `brk_head`.
    Head,
    /// `hp_body` and `brk_body`.
    Body,
    /// `hp_arms` and `brk_arms`.
    Arms,
    /// `hp_legs` and `brk_legs`.
    Legs,
}

impl Limb {
    /// The limb's health and whether it is broken.
    fn read(self, player: &crate::contact::Player) -> (f64, bool) {
        match self {
            Self::Head => (player.hp_head, player.brk_head),
            Self::Body => (player.hp_body, player.brk_body),
            Self::Arms => (player.hp_arms, player.brk_arms),
            Self::Legs => (player.hp_legs, player.brk_legs),
        }
    }

    /// Set the limb's health.
    fn write(self, player: &mut crate::contact::Player, value: f64) {
        match self {
            Self::Head => player.hp_head = value,
            Self::Body => player.hp_body = value,
            Self::Arms => player.hp_arms = value,
            Self::Legs => player.hp_legs = value,
        }
    }

    /// The obfuscated health and broken keys of this limb on a stand-in.
    const fn stand_in_keys(self) -> (&'static str, &'static str) {
        match self {
            Self::Head => (
                crate::original_names::HP_HEAD_KEY,
                crate::original_names::BRK_HEAD_KEY,
            ),
            Self::Body => (
                crate::original_names::HP_BODY_KEY,
                crate::original_names::BRK_BODY_KEY,
            ),
            Self::Arms => (
                crate::original_names::HP_ARMS_KEY,
                crate::original_names::BRK_ARMS_KEY,
            ),
            Self::Legs => (
                crate::original_names::HP_LEGS_KEY,
                crate::original_names::BRK_LEGS_KEY,
            ),
        }
    }
}

/// The ten atom index keys of a player in the order
/// `player_local_atom_id_toglobal_atom_id` reads them.
const STAND_IN_ATOM_KEYS: [&str; LIMB_ATOMS] = [
    crate::original_names::ATOM_TOE_KEY,
    crate::original_names::ATOM_LEG1_KEY,
    crate::original_names::ATOM_LEG2_KEY,
    crate::original_names::ATOM_ARM1_KEY,
    crate::original_names::ATOM_ARM2_KEY,
    crate::original_names::ATOM_BODY_KEY,
    crate::original_names::ATOM_HEAD_START_KEY,
    crate::original_names::ATOM_HEAD_END_KEY,
    crate::original_names::ATOM_BRK1_KEY,
    crate::original_names::ATOM_BRK2_KEY,
];

/// The stand-in at `placeholder_players[at]`.
fn stand_in_mut(state: &mut State, at: usize) -> Result<&mut PlaceholderPlayer, NetworkStop> {
    state
        .main_timeline
        .level_start
        .placeholder_players
        .get_mut(at)
        .and_then(Option::as_mut)
        .ok_or(NetworkStop::new(StopKind::Callee, Site::SyncBody))
}

/// Set `key` on `placeholder_players[at]`.
fn set_stand_in(
    state: &mut State,
    at: usize,
    key: &str,
    value: SkinValue,
) -> Result<(), NetworkStop> {
    stand_in_mut(state, at)?
        .set(key, value)
        .map_err(|_| NetworkStop::new(StopKind::Untranslated, Site::SyncBody))
}

/// [`apply_remote_body`] on a stand-in player `placeholder_players[at]`,
/// a plain object: every field is read and written through the stand-in's
/// own properties in the same order as a regular character.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a missing field, a missing
/// gun, `spawn_player_immediately` on a non-list-only stand-in, `hurt` or
/// `hurt_nopain` on a slot past `mens`, or `make_dying` on a living
/// stand-in without a voice) or an untranslated vehicle holder call is
/// reached.
pub(crate) fn apply_stand_in_body(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Events,
    (player_slot, at): (f64, usize),
    (health, extra): (f64, &[Option<alloc::string::String>]),
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let fields = Fields(extra);
    let scale = NETWORK_SPEED_SCALE;
    let stability = if fields.text(field::STABILITY)?.is_empty() {
        1.0
    } else {
        fields.number(field::STABILITY)? / FULL_STABILITY
    };
    set_stand_in(
        state,
        at,
        crate::original_names::STABILITY_KEY,
        SkinValue::Number(stability),
    )?;
    let horizontal = fields.number(field::HORIZONTAL)?;
    set_stand_in(state, at, HORIZONTAL_KEY, SkinValue::Number(horizontal))?;
    let vertical = fields.number(field::VERTICAL)?;
    set_stand_in(state, at, VERTICAL_KEY, SkinValue::Number(vertical))?;
    let tox = fields.number(field::HORIZONTAL_SPEED)? / scale;
    set_stand_in(state, at, TOX_KEY, SkinValue::Number(tox))?;
    let toy = fields.number(field::VERTICAL_SPEED)? / scale;
    set_stand_in(state, at, TOY_KEY, SkinValue::Number(toy))?;
    if fields.text(field::LIMBS)?.is_empty() {
        keep_stand_in_in_box(state, world, at, (stability, horizontal, vertical))?;
    } else {
        let limbs: Vec<&str> = fields.text(field::LIMBS)?.split(PART_SEPARATOR).collect();
        let mut local = 0;
        while local < LIMB_ATOMS {
            if local * ATOM_FIELDS < limbs.len() {
                place_stand_in_atom(
                    state,
                    world,
                    at,
                    local,
                    &limbs,
                    (horizontal, vertical, tox, toy),
                )?;
            }
            local += 1;
        }
    }
    let vehicle = if fields.text(field::VEHICLE)?.is_empty() {
        NO_ATTACHMENT
    } else {
        fields.number(field::VEHICLE)?
    };
    let held = stand_in_mut(state, at)?.get(crate::original_names::HOLDING_VEHICLE_KEY);
    let matches_held = matches!(held, Some(SkinValue::Number(found)) if same(found, vehicle));
    if !matches_held {
        let held_number = match held {
            Some(SkinValue::Number(found)) => Some(found),
            _ => None,
        };
        if held_number.is_some_and(|index| has_holder_methods(world, level, index))
            || has_holder_methods(world, level, vehicle)
        {
            return Err(NetworkStop::new(StopKind::Untranslated, Site::SyncBody));
        }
    }
    let place_horizontal = stand_in_mut(state, at)?.number(HORIZONTAL_KEY);
    let place_vertical = stand_in_mut(state, at)?.number(VERTICAL_KEY);
    let aim_horizontal = place_horizontal + fields.number(field::AIM_HORIZONTAL)?;
    set_stand_in(state, at, TARX_KEY, SkinValue::Number(aim_horizontal))?;
    let aim_vertical = place_vertical + fields.number(field::AIM_VERTICAL)?;
    set_stand_in(state, at, TARY_KEY, SkinValue::Number(aim_vertical))?;
    set_stand_in(
        state,
        at,
        crate::original_names::ACT_MOVEX_KEY,
        SkinValue::Number(0.0),
    )?;
    set_stand_in(
        state,
        at,
        crate::original_names::ACT_MOVEY_KEY,
        SkinValue::Number(0.0),
    )?;
    apply_stand_in_flags(state, world, events, at, fields.0.get(field::FLAGS))?;
    let curwea = stand_in_mut(state, at)?.get(CURWEA_KEY);
    let held_gun = match curwea {
        Some(SkinValue::Number(number)) => slot(number).filter(|found| *found < world.guns.len()),
        _ => None,
    };
    let callee = NetworkStop::new(StopKind::Callee, Site::SyncBody);
    if let Some(gun) = held_gun
        && !fields.text(field::GUN_FRAME)?.is_empty()
    {
        let frame = fields.number(field::GUN_FRAME)?;
        if math_abs(world.guns.get(gun).ok_or(callee)?.floatframe - frame) > FRAME_SLACK {
            world.guns.get_mut(gun).ok_or(callee)?.floatframe = frame;
            crate::gun_frame::goto_and_stop(state, world, events, gun, frame).ok_or(callee)?;
            if frame <= READY_FRAME && !world.guns.get(gun).ok_or(callee)?.ready {
                world.guns.get_mut(gun).ok_or(callee)?.ready = true;
                crate::gun_frame::end_reached(state, world, events, gun).ok_or(callee)?;
            }
        }
    }
    apply_stand_in_limb_health(state, world, events, (player_slot, at), &fields, clock)?;
    if health > 0.0 {
        stand_in_mut(state, at)?.show_gui();
    }
    let sit = if fields.text(field::SIT)?.is_empty() {
        0.0
    } else {
        fields.number(field::SIT)? / SIT_SCALE
    };
    set_stand_in(state, at, SIT_KEY, SkinValue::Number(sit))?;
    let (falling_dying, falling, dying) = FALL_CODES;
    let key_fall = fields.is(field::FALL, falling_dying) || fields.is(field::FALL, falling);
    set_stand_in(
        state,
        at,
        crate::original_names::KEY_FALL_KEY,
        SkinValue::Boolean(key_fall),
    )?;
    let is_dying = fields.is(field::FALL, falling_dying) || fields.is(field::FALL, dying);
    let current_dying = stand_in_mut(state, at)?.get(crate::original_names::DYING_KEY);
    if current_dying != Some(SkinValue::Boolean(is_dying)) {
        if is_dying {
            stand_in_make_dying(state, at)?;
        } else {
            set_stand_in(
                state,
                at,
                crate::original_names::DYING_KEY,
                SkinValue::Boolean(false),
            )?;
        }
    }
    if !fields.text(field::PROJECTILES)?.is_empty() {
        let owner = match stand_in_mut(state, at)?.get(crate::original_names::IDD_KEY) {
            Some(SkinValue::Number(number)) => Some(number),
            _ => None,
        };
        move_projectiles(world, owner, fields.text(field::PROJECTILES)?)?;
    }
    Ok(())
}

/// The atom index key `local` on `placeholder_players[at]`: `Some(index)`
/// where the property holds a valid atom slot, `None` where it is
/// `undefined`.
fn stand_in_atom_slot(
    stand_in: &PlaceholderPlayer,
    local: usize,
    atom_count: usize,
) -> Result<Option<usize>, NetworkStop> {
    let Some(key) = STAND_IN_ATOM_KEYS.get(local) else {
        return Err(NetworkStop::new(StopKind::Callee, Site::SyncBody));
    };
    match stand_in.get(key) {
        Some(SkinValue::Undefined) => Ok(None),
        Some(SkinValue::Number(number)) => match slot(number).filter(|found| *found < atom_count) {
            Some(found) => Ok(Some(found)),
            None => Err(NetworkStop::new(StopKind::Untranslated, Site::SyncBodyAtom)),
        },
        _ => Err(NetworkStop::new(StopKind::Untranslated, Site::SyncBodyAtom)),
    }
}

/// Box clamp on a stand-in with no limbs sent: when `scale` is
/// `undefined` (`NaN`), the box bounds are `NaN` and every comparison is
/// false; when finite, each atom slot (or the `"undefined"` key) is
/// clamped.
fn keep_stand_in_in_box(
    state: &mut State,
    world: &mut World,
    at: usize,
    (stability, horizontal, vertical): (f64, f64, f64),
) -> Result<(), NetworkStop> {
    if stability <= STANDING_STABILITY || stability.is_nan() {
        return Ok(());
    }
    let body_scale = stand_in_mut(state, at)?.number(SCALE_KEY);
    if body_scale.is_nan() {
        return Ok(());
    }
    let (left, right, above, below) = BODY_BOX;
    let left_edge = horizontal - left * body_scale;
    let right_edge = horizontal + right * body_scale;
    let top_edge = vertical - above * body_scale;
    let bottom_edge = vertical + below * body_scale;
    for local in 0..LIMB_ATOMS {
        let stand_in = stand_in_mut(state, at)?;
        let atom = stand_in_atom_slot(stand_in, local, world.atoms.ax.len())?;
        if let Some(index) = atom {
            clamp(&mut world.atoms.ax, index, left_edge, right_edge);
            clamp(&mut world.atoms.ay, index, top_edge, bottom_edge);
        } else {
            if let Some(value) = &mut world.atoms.ax_at_undefined {
                if *value < left_edge {
                    *value = left_edge;
                } else if *value > right_edge {
                    *value = right_edge;
                }
            }
            if let Some(value) = &mut world.atoms.ay_at_undefined {
                if *value < top_edge {
                    *value = top_edge;
                } else if *value > bottom_edge {
                    *value = bottom_edge;
                }
            }
        }
    }
    Ok(())
}

/// Place atom `local` of a stand-in player: when the stand-in's atom
/// property is `undefined`, writes the `"undefined"` key of `ax`, `ay`,
/// `atox` and `atoy` (`aio["undefined"]` is not `false`, so no wake);
/// when a valid slot, updates the atom and wakes it if moved past
/// [`WAKE_MOVE`].
fn place_stand_in_atom(
    state: &mut State,
    world: &mut World,
    at: usize,
    local: usize,
    limbs: &[&str],
    (horizontal, vertical, tox, toy): (f64, f64, f64, f64),
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::SyncBody);
    let offset = |index: usize| decode_field(limbs.get(local * ATOM_FIELDS + index).copied());
    let stand_in = stand_in_mut(state, at)?;
    let atom = stand_in_atom_slot(stand_in, local, world.atoms.ax.len())?;
    let next_horizontal = horizontal + offset(0)?;
    let next_vertical = vertical + offset(1)?;
    let next_speed_horizontal = tox + offset(2)? / NETWORK_SPEED_SCALE;
    let next_speed_vertical = toy + offset(3)? / NETWORK_SPEED_SCALE;
    let Some(index) = atom else {
        world.atoms.ax_at_undefined = Some(next_horizontal);
        world.atoms.ay_at_undefined = Some(next_vertical);
        world.atoms.atox_at_undefined = Some(next_speed_horizontal);
        world.atoms.atoy_at_undefined = Some(next_speed_vertical);
        return Ok(());
    };
    let atoms = &mut world.atoms;
    let old_horizontal = atoms.ax.get(index).copied().ok_or(callee)?;
    let old_vertical = atoms.ay.get(index).copied().ok_or(callee)?;
    *atoms.ax.get_mut(index).ok_or(callee)? = next_horizontal;
    *atoms.ay.get_mut(index).ok_or(callee)? = next_vertical;
    *atoms.atox.get_mut(index).ok_or(callee)? = next_speed_horizontal;
    *atoms.atoy.get_mut(index).ok_or(callee)? = next_speed_vertical;
    if atoms.aio.get(index) == Some(&ScriptValue::Boolean(false)) {
        let moved_horizontal = math_abs(next_horizontal - old_horizontal);
        let moved_vertical = math_abs(next_vertical - old_vertical);
        if moved_horizontal > WAKE_MOVE || moved_vertical > WAKE_MOVE {
            *atoms.atim.get_mut(index).ok_or(callee)? = ScriptValue::Number(0.0);
            *atoms.aio.get_mut(index).ok_or(callee)? = ScriptValue::Boolean(true);
        }
    }
    Ok(())
}

/// [`apply_flags`] on a stand-in player `placeholder_players[at]`.
fn apply_stand_in_flags(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    at: usize,
    field: Option<&Option<alloc::string::String>>,
) -> Result<(), NetworkStop> {
    let Some(Some(text)) = field else {
        return Err(NetworkStop::new(StopKind::Throws, Site::DecodeUndefined));
    };
    let (first_slot, last_slot) = OWNED_SLOTS;
    let slot_count = last_slot - first_slot + 1.0;
    let mut stop = None;
    let mut each = |flag: f64, is_set: bool| -> Option<()> {
        let result = apply_stand_in_flag(state, world, events, at, (flag, is_set), slot_count);
        if let Err(found) = result {
            stop = Some(found);
            return None;
        }
        Some(())
    };
    let finished = crate::multiplayer::codec::unpack_flags(text, &mut each, slot_count + 5.0);
    if let Some(found) = stop {
        return Err(found);
    }
    finished.ok_or(NetworkStop::new(StopKind::Throws, Site::SyncBody))
}

/// One flag of [`apply_stand_in_flags`]: when `slot<n>` and `curwea` are
/// both `undefined`, `gun_id === curwea` returns early before touching
/// `guns[gun_id]`.
fn apply_stand_in_flag(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    at: usize,
    (flag, is_set): (f64, bool),
    slot_count: f64,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::SyncBody);
    let (first_slot, _) = OWNED_SLOTS;
    if flag < slot_count {
        let owned = slot(first_slot + flag).ok_or(callee)?;
        let slot_key = format!("slot{owned}");
        let stand_in = stand_in_mut(state, at)?;
        let gun_value = stand_in.get(&slot_key);
        let is_empty_slot = matches!(gun_value, Some(SkinValue::Number(number)) if same(number, crate::gun_pickup::NOBODY));
        if !is_empty_slot {
            let curwea = stand_in.get(CURWEA_KEY);
            let is_held = match (&gun_value, &curwea) {
                (Some(SkinValue::Number(left)), Some(SkinValue::Number(right))) => {
                    same(*left, *right)
                }
                (Some(SkinValue::Undefined), Some(SkinValue::Undefined)) => true,
                _ => false,
            };
            if is_held {
                return Ok(());
            }
            let gun_index = match gun_value {
                Some(SkinValue::Number(number)) => {
                    slot(number).filter(|found| *found < world.guns.len())
                }
                _ => None,
            };
            let Some(gun) = gun_index else {
                return Err(NetworkStop::new(StopKind::Throws, Site::SyncBody));
            };
            let wants_ready = !is_set;
            if wants_ready != world.guns.get(gun).ok_or(callee)?.ready {
                if wants_ready {
                    let found = world.guns.get_mut(gun).ok_or(callee)?;
                    found.ready = true;
                    found.floatframe = READY_FRAME;
                    crate::gun_frame::goto_and_stop(state, world, events, gun, READY_FRAME)
                        .ok_or(callee)?;
                    crate::gun_frame::end_reached(state, world, events, gun).ok_or(callee)?;
                } else {
                    let found = world.guns.get_mut(gun).ok_or(callee)?;
                    found.ready = false;
                    let half = f64::from(to_int32(found.total_frames / 2.0));
                    found.floatframe = js_min(RELOAD_FRAME_CAP, half);
                    let frame = found.floatframe;
                    crate::gun_frame::goto_and_stop(state, world, events, gun, frame)
                        .ok_or(callee)?;
                }
            }
        }
    }
    if same(flag, slot_count) {
        set_stand_in(
            state,
            at,
            crate::original_names::ACT_FIRE_KEY,
            SkinValue::Boolean(is_set),
        )?;
    }
    if same(flag, slot_count + 1.0) && is_set {
        set_stand_in(
            state,
            at,
            crate::original_names::ACT_MOVEX_KEY,
            SkinValue::Number(1.0),
        )?;
    }
    if same(flag, slot_count + 2.0) && is_set {
        set_stand_in(
            state,
            at,
            crate::original_names::ACT_MOVEX_KEY,
            SkinValue::Number(-1.0),
        )?;
    }
    if same(flag, slot_count + 3.0) && is_set {
        set_stand_in(
            state,
            at,
            crate::original_names::ACT_MOVEY_KEY,
            SkinValue::Number(1.0),
        )?;
    }
    if same(flag, slot_count + 4.0) && is_set {
        set_stand_in(
            state,
            at,
            crate::original_names::ACT_MOVEY_KEY,
            SkinValue::Number(-1.0),
        )?;
    }
    Ok(())
}

/// [`apply_limb_health`] on a stand-in player `placeholder_players[at]`:
/// `get_player_allow_limb_hp_stab_change` always returns `true` for a
/// plain stand-in (no lowered-HP entry matches it by identity).
fn apply_stand_in_limb_health(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (player_slot, at): (f64, usize),
    fields: &Fields<'_>,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let clock = core::cell::RefCell::new(clock);
    let read = || clock.borrow_mut().timer();
    let mut change = LimbChange::None;
    let mut spawned = false;
    for (limb, field_index) in LIMB_FIELDS {
        let sent = fields.number(field_index)?;
        let (hp_key, brk_key) = limb.stand_in_keys();
        let (own, broken) = {
            let stand_in = stand_in_mut(state, at)?;
            (stand_in.number(hp_key), stand_in.truth(brk_key))
        };
        if (own <= 0.0 || broken) && sent > 0.0 {
            change = LimbChange::Mended;
            if !spawned {
                spawned = true;
                crate::multiplayer::first_sync::spawn_stand_in(stand_in_mut(state, at)?)?;
                if crate::limb_break::hurt_nopain(state, world, events, player_slot, &read)
                    .is_none()
                {
                    let kind = if slot(player_slot).is_some_and(|index| index < world.mens.len()) {
                        StopKind::Callee
                    } else {
                        StopKind::Throws
                    };
                    return Err(NetworkStop::new(kind, Site::SyncBody));
                }
            }
        }
        let own = stand_in_mut(state, at)?.number(hp_key);
        if own > 0.0 && sent <= 0.0 {
            change = LimbChange::Lost;
        }
        set_stand_in(state, at, hp_key, SkinValue::Number(sent))?;
    }
    if change == LimbChange::Lost
        && crate::hurt::hurt(
            state,
            world,
            events,
            player_slot,
            crate::hurt::DEFAULT_HURT_POWER,
            &read,
        )
        .is_none()
    {
        let kind = if slot(player_slot).is_some_and(|index| index < world.mens.len()) {
            StopKind::Callee
        } else {
            StopKind::Throws
        };
        return Err(NetworkStop::new(kind, Site::SyncBody));
    }
    Ok(())
}

/// `make_dying(stand_in)` on a stand-in player: when `hea <= 0` or
/// `dying` is already truthy it does nothing; otherwise it reads
/// `stand_in.voice.dying.length`, which throws a `TypeError` when
/// `voice` is missing or not an object.
fn stand_in_make_dying(state: &mut State, at: usize) -> Result<(), NetworkStop> {
    let stand_in = stand_in_mut(state, at)?;
    let health = stand_in.number(HEALTH_KEY);
    if health <= 0.0 || health.is_nan() || stand_in.truth(crate::original_names::DYING_KEY) {
        return Ok(());
    }
    let voice = stand_in.get(crate::original_names::VOICE_KEY);
    if !matches!(voice, Some(SkinValue::Object(_))) {
        return Err(NetworkStop::new(StopKind::Throws, Site::SyncBody));
    }
    Err(NetworkStop::new(StopKind::Untranslated, Site::SyncBody))
}
