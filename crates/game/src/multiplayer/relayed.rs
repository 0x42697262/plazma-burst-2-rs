//! The messages another player's client sends that the server relays and
//! a client applies: projectiles made and removed, and the damage of that
//! player's explosions.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::map_load::level::Level;
use crate::multiplayer::outgoing::NETWORK_SPEED_SCALE;
use crate::multiplayer::{NetworkClock, NetworkStop, StopKind, decode_field};
use crate::physics::math_abs;
use crate::script_value::ScriptValue;
use crate::site::Site;
use alloc::string::String;

/// The key of a health in the logged message's details, `hea`: the
/// handlers key it by the string table's text, not by an identifier of
/// the build.
const HEALTH_DETAIL: &str = "hea";

/// The network rules from which projectiles are synced.
const PROJECTILE_NETCODE: f64 = 3.0;

/// The divisor of a projectile's angle in its message.
const ANGLE_SCALE: f64 = 1000.0;

/// The gun numbers that name a grenade kind (`-1` to `-3`).
const GRENADE_KINDS: f64 = -3.0;

/// The frame a gun shows once it fired.
const FIRED_FRAME: f64 = 2.0;

/// The divisor of the stability damage in the report.
const STABILITY_SCALE: f64 = 100.0;

/// The divisor of a damage, which takes the health.
const HEALTH_DIVISOR: f64 = 6.0;

/// The hit marker's alpha a kill adds.
const KILL_MARKER_ALPHA: f64 = 0.5;

/// The blood flow's kind and drops.
const FLOW: (f64, f64) = (0.0, 2.0);

/// The parts of a message after its sender, read in order.
struct Parts<'message> {
    /// The parts.
    parts: &'message [String],
    /// The next part's place.
    offset: usize,
}

impl Parts<'_> {
    /// `parts[offset++]`, `None` past the end.
    fn next_text(&mut self) -> Option<&str> {
        let part = self.parts.get(self.offset).map(String::as_str);
        self.offset += 1;
        part
    }

    /// The next part read from the base: throws past the end.
    fn next_number(&mut self) -> Result<f64, NetworkStop> {
        let part = self.parts.get(self.offset).map(String::as_str);
        self.offset += 1;
        decode_field(part)
    }

    /// Whether `offset<parts.length`.
    fn has_more(&self) -> bool {
        self.offset < self.parts.len()
    }
}

/// The match's network rules, `match_details.netcode`; throws without
/// details.
fn netcode(state: &State) -> Result<f64, NetworkStop> {
    state.multiplayer.netcode().ok_or(NetworkStop::new(
        StopKind::Throws,
        Site::RelayedMatchDetails,
    ))
}

/// `RELIABLE_PROJECTILE_REMOVE`: the sender's projectile of the number
/// sent takes the place the server gives it, from netcode 3.
///
/// # Errors
/// [`NetworkStop`] where the original throws: no match details, a field
/// read past the end.
pub(crate) fn projectile_remove(
    state: &State,
    world: &mut World,
    sender_idd: f64,
    parts: &[String],
) -> Result<(), NetworkStop> {
    if netcode(state)? < PROJECTILE_NETCODE {
        return Ok(());
    }
    let mut reader = Parts { parts, offset: 1 };
    let number = reader.next_number()?;
    let horizontal = reader.next_number()?;
    let vertical = reader.next_number()?;
    for projectile in world.puls.iter_mut().flatten() {
        let is_it = same(projectile.master, sender_idd)
            && projectile.network_id == ScriptValue::Number(number)
            && !number.is_nan();
        if is_it {
            projectile.server_position = Some((horizontal, vertical));
            break;
        }
    }
    Ok(())
}

/// `RELIABLE_PROJECTILE_CREATE`: from netcode 3, each bullet of the
/// message (number, place and angle) is a grenade of the kind a gun
/// number of -1 to -3 names in the sender's hand, or a bullet of the
/// gun the sender holds (when it is the gun's holder), numbered as sent;
/// then that gun, unless it fires fast, shows its fired frame, is not
/// ready and plays its sound.
///
/// # Errors
/// [`NetworkStop`] where the original throws (no match details, a field
/// read past the end) or a translated callee stops.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn projectile_create(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (sender, sender_index): (f64, usize),
    parts: &[String],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::RelayedProjectile);
    if netcode(state)? < PROJECTILE_NETCODE {
        return Ok(());
    }
    let mut reader = Parts { parts, offset: 1 };
    let gun_number = reader.next_number()?;
    let mut gun = None;
    if gun_number >= 0.0 {
        let held = slot(gun_number).filter(|found| *found < world.guns.len());
        if let Some(found) = held
            && world.guns.get(found).ok_or(callee)?.picken_by == sender
        {
            gun = Some(found);
        }
    }
    let clock = core::cell::RefCell::new(clock);
    let read = || clock.borrow_mut().timer();
    while reader.has_more() {
        let number = reader.next_number()?;
        let horizontal = reader.next_number()?;
        let vertical = reader.next_number()?;
        let angle = reader.next_number()? / ANGLE_SCALE;
        if (GRENADE_KINDS..0.0).contains(&gun_number) {
            let index = state.pulscur;
            let holder = crate::atom::index_value(sender_index).ok_or(callee)?;
            crate::projectile::spawn_held_grenade(state, world, events, -gun_number, holder, &read)
                .ok_or(callee)?;
            number_projectile(world, index, number)?;
        } else if let Some(weapon) = gun {
            let index = state.pulscur;
            let aim = crate::shot::Aim {
                angle,
                horizontal,
                vertical,
            };
            crate::shot::shoot_bullet(
                state,
                world,
                events,
                (weapon, sender_index),
                aim,
                (None, true),
                &read,
            )
            .ok_or(callee)?;
            number_projectile(world, index, number)?;
        }
    }
    if let Some(weapon) = gun {
        let fast = crate::shot::is_fast_firing(state, world.guns.get(weapon).ok_or(callee)?);
        if !fast {
            let found = world.guns.get_mut(weapon).ok_or(callee)?;
            found.ready = false;
            found.floatframe = FIRED_FRAME;
            crate::gun_frame::goto_and_stop(state, world, events, weapon, FIRED_FRAME)
                .ok_or(callee)?;
            let found = world.guns.get(weapon).ok_or(callee)?;
            if let Some(sound) = found.sou.resource_name() {
                let (horizontal, vertical) = (found.position_horizontal, found.position_vertical);
                crate::positioned_sound::place_sound_with_volume(
                    state,
                    events,
                    horizontal,
                    vertical,
                    (
                        crate::positioned_sound::listing_of(Some(sound)),
                        Some(sound),
                    ),
                    found.sou.custom_volume(),
                )
                .ok_or(callee)?;
                events.push(Event::PlayGunSound(
                    crate::atom::index_value(weapon).ok_or(callee)?,
                    horizontal,
                    vertical,
                ));
            }
        }
    }
    Ok(())
}

/// `bullet.network_id=number` of the projectile a shot made in slot
/// `index` (the `pulscur` before the shot).
fn number_projectile(world: &mut World, index: f64, number: f64) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::RelayedProjectile);
    let projectile = slot(index)
        .and_then(|found| world.puls.get_mut(found))
        .and_then(Option::as_mut)
        .ok_or(callee)?;
    projectile.network_id = ScriptValue::Number(number);
    Ok(())
}

/// One player's entry of a damage report.
#[derive(Debug, Clone, Copy)]
struct Damage {
    /// The player's slot.
    target: f64,
    /// The explosion's point.
    origin: (f64, f64),
    /// The push.
    push: (f64, f64),
    /// The stability damage.
    stability: f64,
    /// The health damage.
    health: f64,
    /// The head, arms, legs and body damage.
    limbs: (f64, f64, f64, f64),
    /// No health damage was sent.
    health_unsent: bool,
}

/// `RELIABLE_DAMAGE_PLAYERS_VIA_EXPLOSION`, another player's damage
/// report: for each player in it, the local player of the same respawn
/// count takes the pushes and damage and is hurt when atoms were hit;
/// another's hits hurt it when the sender is another player; each atom
/// hit is woken and pushed (the local player's) and bleeds; a spectator
/// sender's damage to an enemy shows the hit marker and its sound; the
/// local player feels the hit, and dies where no health damage was sent.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a field read past the end,
/// an empty health field without a player) or a translated callee stops.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparisons and nested tests"
)]
pub(crate) fn damage_via_explosion(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    sender: f64,
    parts: &[String],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::RelayedDamage);
    let clock = core::cell::RefCell::new(clock);
    let read = || clock.borrow_mut().timer();
    let mut reader = Parts { parts, offset: 2 };
    let scale = NETWORK_SPEED_SCALE;
    while reader.has_more() {
        let target = reader.next_number()?;
        let player_index = slot(target).filter(|found| *found < world.mens.len());
        let origin_horizontal = reader.next_number()?;
        let origin_vertical = reader.next_number()?;
        let push_horizontal = reader.next_number()? / scale;
        let push_vertical = reader.next_number()? / scale;
        let stability = reader.next_number()? / STABILITY_SCALE;
        let Some(health_text) = reader.next_text() else {
            return Err(NetworkStop::new(StopKind::Throws, Site::SyncMissingField));
        };
        let health_unsent = health_text.is_empty();
        let health = if health_unsent {
            let own = player_index
                .and_then(|found| world.mens.get(found))
                .map_or(0.0, |player| player.hea);
            crate::contact::js_max(0.0, own)
        } else {
            decode_field(Some(health_text))?
        };
        let head = reader.next_number()?;
        let arms = reader.next_number()?;
        let legs = reader.next_number()?;
        let body = reader.next_number()?;
        let damage = Damage {
            target,
            origin: (origin_horizontal, origin_vertical),
            push: (push_horizontal, push_vertical),
            stability,
            health,
            limbs: (head, arms, legs, body),
            health_unsent,
        };
        reader.offset += 1;
        let respawns = reader.next_number()?;
        let atom_count = reader.next_number()?;
        if let Some(index) = player_index {
            let player = world.mens.get(index).ok_or(callee)?;
            if respawns == player.respawns {
                let is_me = target == state.mp_myid && !state.mp_spectator;
                let is_from_other = !is_me && (sender != state.mp_myid || state.mp_spectator);
                if is_me {
                    take_damage(world, index, &damage)?;
                    if atom_count > 0.0 {
                        crate::hurt::hurt(state, world, events, target, 1.0, &read)
                            .ok_or(callee)?;
                    }
                }
                if is_from_other && atom_count > 0.0 {
                    crate::hurt::hurt(state, world, events, target, 1.0, &read).ok_or(callee)?;
                }
            }
        }
        let mut atom = 0.0;
        while atom < atom_count {
            let local = reader.next_number()?;
            let atom_push_horizontal = reader.next_number()? / scale;
            let atom_push_vertical = reader.next_number()? / scale;
            let flow_horizontal = reader.next_number()? / scale;
            let flow_vertical = reader.next_number()? / scale;
            if let Some(index) = player_index {
                hit_atom(
                    state,
                    world,
                    events,
                    (sender, index),
                    &damage,
                    (local, atom_push_horizontal, atom_push_vertical),
                    (flow_horizontal, flow_vertical),
                )?;
            }
            atom += 1.0;
        }
        if damage.health_unsent && target == state.mp_myid && !state.mp_spectator {
            if let Some(index) = player_index {
                let player = world.mens.get_mut(index).ok_or(callee)?;
                if player.hea > 0.0 {
                    player.hea = 0.0;
                }
            }
        }
    }
    Ok(())
}

/// The local player takes a report's pushes and damage.
fn take_damage(world: &mut World, index: usize, damage: &Damage) -> Result<(), NetworkStop> {
    let player = world
        .mens
        .get_mut(index)
        .ok_or(NetworkStop::new(StopKind::Callee, Site::RelayedDamage))?;
    let (push_horizontal, push_vertical) = damage.push;
    let (head, arms, legs, body) = damage.limbs;
    player.tox += push_horizontal;
    player.toy += push_vertical;
    player.hp_head -= head;
    player.hp_arms -= arms;
    player.hp_legs -= legs;
    player.hp_body -= body;
    player.hea -= damage.health;
    player.stability -= damage.stability;
    Ok(())
}

/// One atom of a report's player: the local player's atom wakes and takes
/// its push; the atom bleeds in the player's color; a spectator's report
/// of damage to an enemy shows the hit marker; the local player feels the
/// hit from the explosion's point.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn hit_atom(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (sender, index): (f64, usize),
    damage: &Damage,
    (local, push_horizontal, push_vertical): (f64, f64, f64),
    flow: (f64, f64),
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::RelayedDamage);
    let target = damage.target;
    let atom = crate::wave_damage::player_local_atom_id_toglobal_atom_id(world, local, index)
        .ok_or(callee)?;
    let is_me = target == state.mp_myid && !state.mp_spectator;
    if is_me {
        crate::atom_life::wake_up_atom(world, atom, crate::atom_life::SleepTimer::Reset)
            .ok_or(callee)?;
        let at = atom
            .and_then(slot)
            .filter(|found| *found < world.atoms.atox.len());
        let Some(at) = at else {
            return Err(NetworkStop::new(
                StopKind::Untranslated,
                Site::RelayedDamageAtom,
            ));
        };
        *world.atoms.atox.get_mut(at).ok_or(callee)? += push_horizontal;
        *world.atoms.atoy.get_mut(at).ok_or(callee)? += push_vertical;
    }
    state.effcolor = Some(target);
    let at = atom.and_then(slot);
    let place = |world: &World| {
        (
            at.and_then(|found| world.atoms.ax.get(found).copied())
                .unwrap_or(f64::NAN),
            at.and_then(|found| world.atoms.ay.get(found).copied())
                .unwrap_or(f64::NAN),
        )
    };
    let origin = place(world);
    let (kind, drops) = FLOW;
    crate::flow::flow_at(
        state,
        world,
        events,
        origin,
        kind,
        flow,
        drops,
        crate::flow::FlowSync::Quiet,
    )
    .ok_or(callee)?;
    if sender == state.mp_myid && state.mp_spectator {
        let sender_team = slot(sender)
            .and_then(|found| world.mens.get(found))
            .map(|player| player.team)
            .ok_or(NetworkStop::new(StopKind::Throws, Site::RelayedDamage))?;
        let player = world.mens.get(index).ok_or(callee)?;
        if player.team != sender_team {
            let health_loss = damage.health;
            if state.hq && state.screen_effects {
                state.whitness_alpha += math_abs(health_loss) / HEALTH_DIVISOR / player.hmax;
                if player.hea <= 0.0 {
                    state.whitness_alpha += KILL_MARKER_ALPHA;
                }
                state.whitness_visible = true;
            }
            events.push(Event::DamageReport(health_loss / HEALTH_DIVISOR));
            crate::hit_sound::damage_report(state, health_loss / HEALTH_DIVISOR);
            let player = world.mens.get(index).ok_or(callee)?;
            if player.hea <= 0.0 && !player.isplayer {
                let my_team = slot(state.mp_myid)
                    .and_then(|found| world.mens.get(found))
                    .map(|me| me.team)
                    .ok_or(NetworkStop::new(StopKind::Throws, Site::RelayedDamage))?;
                let same_team = player.team == my_team;
                let character = crate::atom::index_value(index).ok_or(callee)?;
                events.push(Event::FragReport(same_team, character));
                crate::hit_sound::queue_frag(state, character);
            }
        }
    }
    if is_me {
        let (origin_horizontal, origin_vertical) = damage.origin;
        let (atom_horizontal, atom_vertical) = place(world);
        let direction = (
            origin_horizontal - atom_horizontal,
            origin_vertical - atom_vertical,
        );
        let power = math_abs(damage.health) / HEALTH_DIVISOR;
        crate::hurt_feedback::hurt_my_player(state, world, events, direction, power)
            .ok_or(callee)?;
    }
    Ok(())
}

/// `first === second` of two numbers.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn same(first: f64, second: f64) -> bool {
    first == second
}

/// The kept properties' list (`multiplayer.sent_properties_list`):
/// `team`, `skin_snapshot`, `slot0` to `slot9`, `curwea`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Property {
    /// `team`.
    Team,
    /// `skin_snapshot`, an accessor.
    SkinSnapshot,
    /// `slot0` to `slot9`, accessors, by slot.
    Slot(usize),
    /// `curwea`.
    Curwea,
}

/// The weapon slots a property names.
const PROPERTY_SLOTS: usize = 10;

/// The property of number `id` of the list, `None` for a number past it
/// (the list's length names `undefined`).
fn property(id: f64) -> Option<Property> {
    let index = slot(id)?;
    match index {
        0 => Some(Property::Team),
        1 => Some(Property::SkinSnapshot),
        slot_place if slot_place < PROPERTY_SLOTS + 2 => Some(Property::Slot(slot_place - 2)),
        last if last == PROPERTY_SLOTS + 2 => Some(Property::Curwea),
        _ => None,
    }
}

/// `is_valid_gun_index`: a whole number that is a gun in use, or -1.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn is_valid_gun(world: &World, value: &SkinValue) -> bool {
    let SkinValue::Number(number) = value else {
        return false;
    };
    let number = *number;
    let is_whole = f64::from(pb2_js_number::to_int32(number)) == number;
    if !is_whole {
        return false;
    }
    let is_gun = slot(number)
        .and_then(|found| world.guns.get(found))
        .is_some_and(|gun| gun.io);
    is_gun || same(number, -1.0)
}

/// `RELIABLE_MY_PLAYER_PROPERTIES_CHANGED` on a client: each pair of a
/// property's number and its JSON value sets the sender's property: a
/// weapon slot or the gun in hand only to a valid gun (the gun in hand
/// changing its gun), the team (its color updated) and the skin as the
/// other client sent them; a number past the list names `undefined`, a
/// property the player does not have, which throws.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a field read past the end,
/// a value that is not JSON) or a translated callee stops.
///
/// A value of another type than the property's is traced and ignored,
/// as in the original; the team's color is updated either way.
///
/// # Incomplete
/// The server's side (its checks of the values, its relay to the other
/// players) is not translated: a client does not run it.
pub(crate) fn properties_changed(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    player_index: usize,
    parts: &[String],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::RelayedProperties);
    let mut reader = Parts { parts, offset: 2 };
    while reader.has_more() {
        let id = reader.next_number()?;
        let Some(value_text) = reader.next_text() else {
            return Err(NetworkStop::new(StopKind::Throws, Site::RelayedProperties));
        };
        let value = crate::map_load::first_pass::skin_properties::parse_json(value_text)
            .ok_or(NetworkStop::new(StopKind::Throws, Site::RelayedProperties))?;
        let is_listed =
            id >= 0.0 && id <= crate::atom::index_value(PROPERTY_SLOTS + 3).ok_or(callee)?;
        if !is_listed {
            continue;
        }
        let Some(name) = property(id) else {
            return Err(NetworkStop::new(StopKind::Throws, Site::RelayedProperties));
        };
        match name {
            Property::Slot(owned) => {
                if is_valid_gun(world, &value) {
                    let SkinValue::Number(gun) = value else {
                        return Err(callee);
                    };
                    set_weapon_slot(state, world, events, (player_index, owned), gun, clock)?;
                }
            }
            Property::Curwea => {
                if is_valid_gun(world, &value) {
                    let SkinValue::Number(gun) = value else {
                        return Err(callee);
                    };
                    let player = world.mens.get_mut(player_index).ok_or(callee)?;
                    player.curwea = gun;
                    let idd = player.idd;
                    crate::weapon::changed_gun(state, world, events, idd).ok_or(callee)?;
                }
            }
            Property::Team => {
                let player = world.mens.get_mut(player_index).ok_or(callee)?;
                let kept = player.team;
                match value {
                    SkinValue::Number(team) => player.team = team,
                    SkinValue::Undefined
                    | SkinValue::Null
                    | SkinValue::Boolean(_)
                    | SkinValue::Text(_)
                    | SkinValue::Array(_)
                    | SkinValue::Object(_) => {
                        let kept_text = crate::number_text::number_to_string(kept);
                        type_change(events, TEAM, &kept_text, &value);
                    }
                }
                let character = crate::atom::index_value(player_index).ok_or(callee)?;
                crate::spawn::update_team_color(state, world, events, character)
                    .ok_or_else(|| thrown_or(state, callee))?;
            }
            Property::SkinSnapshot => {
                let own = |world: &World, level: &Level| {
                    crate::multiplayer::outgoing::skin_snapshot(
                        world.mens.get(player_index).ok_or(callee)?,
                        level.characters.get(player_index).ok_or(callee)?,
                    )
                };
                own(world, level)?;
                let kept = own(world, level)?;
                if let SkinValue::Text(_) = value {
                    crate::part_models::set_part_models(
                        state,
                        world,
                        level,
                        events,
                        (player_index, &value),
                        false,
                    )?;
                } else {
                    type_change(events, SKIN_SNAPSHOT, &kept, &value);
                }
            }
        }
    }
    Ok(())
}

/// The divisor of a hit's power and knockback in its message.
const POWER_SCALE: f64 = 100.0;

/// The divisor of a hit's health change in its message.
const HEALTH_DELTA_SCALE: f64 = 100.0;

/// The keys the relayed hit adds to the logged message's details.
const HIT_DETAILS: [&str; 12] = [
    "target_login",
    "target_nickname",
    "limb_type",
    "projectile_power",
    "projectile_knockback_multiplier",
    "projectile_frame",
    "spx",
    "spy",
    "cclass",
    "thisis",
    "local_atom_id",
    "provided_health_delta",
];

/// `RELIABLE_HIT_PLAYER` on a client: another player's projectile hit
/// the character of the slot sent (its part, power, knockback, frame,
/// place, speed, class, source, atom, health change, respawns and whether
/// it killed). The logged message gets the target's login and name and
/// the hit's fields. A hit of an earlier life (its respawns differ) or of
/// negative power does nothing; else the target takes the hit
/// ([`crate::bullet_logic::limb_damage::apply_limb_damage_to_player`],
/// its health taken only for the local player), then the sent health
/// change bounds its health, and a kill of the local player leaves it no
/// health.
///
/// # Errors
/// [`NetworkStop`] where the original throws (a field read past the end,
/// a slot with no character) or a callee stops.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn hit_player(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Events,
    sender: f64,
    parts: &[String],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::RelayedHit);
    let mut reader = Parts { parts, offset: 1 };
    let target = reader.next_number()?;
    let limb = reader.next_number()?;
    let power = reader.next_number()? / POWER_SCALE;
    let knockback = reader.next_number()? / POWER_SCALE;
    let frame = reader.next_number()?;
    let horizontal = reader.next_number()?;
    let vertical = reader.next_number()?;
    let speed_horizontal = reader.next_number()? / NETWORK_SPEED_SCALE;
    let speed_vertical = reader.next_number()? / NETWORK_SPEED_SCALE;
    let cclass = reader.next_number()?;
    let source = reader.next_number()?;
    let local_atom = reader.next_number()?;
    let health_delta = reader.next_number()? / HEALTH_DELTA_SCALE;
    let respawns = reader.next_number()?;
    let Some(killed_text) = parts.get(reader.offset) else {
        return Err(NetworkStop::new(StopKind::Throws, Site::RelayedHit));
    };
    let is_kill = !killed_text.is_empty();
    let Some(index) = slot(target).filter(|found| *found < world.mens.len()) else {
        return Err(NetworkStop::new(StopKind::Throws, Site::RelayedHit));
    };
    let record = level.characters.get(index).ok_or(callee)?;
    let values = [
        SkinValue::Text(record.login_name.clone()),
        SkinValue::Text(record.nickname.clone()),
        SkinValue::Number(limb),
        SkinValue::Number(power),
        SkinValue::Number(knockback),
        SkinValue::Number(frame),
        SkinValue::Number(speed_horizontal),
        SkinValue::Number(speed_vertical),
        SkinValue::Number(cclass),
        SkinValue::Number(source),
        SkinValue::Number(local_atom),
        SkinValue::Number(health_delta),
    ];
    for (key, value) in HIT_DETAILS.iter().zip(values) {
        crate::multiplayer::log_detail(state, key, value);
    }
    let player = world.mens.get(index).ok_or(callee)?;
    if respawns != player.respawns {
        return Ok(());
    }
    if power < 0.0 {
        return Ok(());
    }
    let health_before = player.hea;
    let was_alive = player.hea > 0.0;
    let atom = crate::wave_damage::player_local_atom_id_toglobal_atom_id(world, local_atom, index)
        .ok_or(callee)?;
    let is_mine = target == state.mp_myid && !state.mp_spectator;
    let hit = crate::bullet_logic::limb_damage::LimbHit {
        character: target,
        part: limb,
        owner: sender,
        power,
        knockback_multiplier: crate::level_variables::VariableValue::Number(knockback),
        frame,
        position: (horizontal, vertical),
        speed: (speed_horizontal, speed_vertical),
        cclass,
        thisis: source,
        is_applied: true,
        was_alive,
        is_mine: false,
        atom: atom.unwrap_or(crate::script_value::UNDEFINED_NUMBER),
        flag: is_mine,
        time: -1.0,
    };
    let clock = core::cell::RefCell::new(clock);
    let read = || clock.borrow_mut().timer();
    crate::bullet_logic::limb_damage::apply_limb_damage_to_player(state, world, events, hit, &read)
        .ok_or_else(|| thrown_or(state, callee))?;
    let player = world.mens.get_mut(index).ok_or(callee)?;
    if !health_delta.is_nan() {
        if health_delta > 0.0 {
            player.hea = crate::contact::js_min(player.hea, health_before - health_delta);
        } else {
            player.hea = crate::contact::js_min(
                player.hmax,
                crate::contact::js_max(player.hea, health_before - health_delta),
            );
        }
    }
    if is_kill && is_mine && player.hea > 0.0 {
        player.hea = 0.0;
    }
    Ok(())
}

/// The name of the team property.
const TEAM: &str = "team";

/// The name of the skin property.
const SKIN_SNAPSHOT: &str = "skin_snapshot";

/// The trace of a property's value of another type than it holds, which
/// is ignored: the property's name, its value and the new one.
fn type_change(events: &mut Events, name: &str, kept: &str, value: &SkinValue) {
    let new = value.to_text();
    events.push(Event::Trace(alloc::format!(
        "Player property \"{name}\" type change attempt, ignoring new value ( {kept} -> {new} )"
    )));
}

/// The exception a callee recorded as a throw, else `callee`.
fn thrown_or(state: &mut State, callee: NetworkStop) -> NetworkStop {
    match crate::thrown::catch(state) {
        Some(exception) => NetworkStop::new(StopKind::Throws, exception.site),
        None => callee,
    }
}

/// The setter of a character's weapon slot `owned`: a new value that is a
/// gun or -1 lets the slot's gun go (the local player ignores picking it
/// up for a while) and makes the character the new gun's holder, or
/// empties the slot.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn set_weapon_slot(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (player_index, owned): (usize, usize),
    value: f64,
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::RelayedProperties);
    let player = world.mens.get(player_index).ok_or(callee)?;
    let current = player
        .weapon_slots
        .get(owned)
        .copied()
        .ok_or(callee)?
        .unwrap_or(-1.0);
    if current == value {
        return Ok(());
    }
    let is_gun = slot(value).is_some_and(|found| found < world.guns.len());
    if !(is_gun || value == -1.0) {
        return Ok(());
    }
    let idd = player.idd;
    if current != -1.0 {
        let gun = slot(current)
            .filter(|found| *found < world.guns.len())
            .ok_or(NetworkStop::new(StopKind::Throws, Site::RelayedProperties))?;
        if idd == state.mp_myid {
            let clock = core::cell::RefCell::new(&mut *clock);
            let read = || clock.borrow_mut().timer();
            crate::gun_drop::ignore_gun_pick_temp(state, gun, &read);
        }
        crate::gun_pickup::set_picken_by(state, world, events, gun, -1.0).ok_or(callee)?;
    }
    if value == -1.0 {
        let player = world.mens.get_mut(player_index).ok_or(callee)?;
        *player.weapon_slots.get_mut(owned).ok_or(callee)? = None;
    } else {
        let gun = slot(value).ok_or(callee)?;
        crate::gun_pickup::set_picken_by(state, world, events, gun, idd).ok_or(callee)?;
    }
    Ok(())
}

/// The message log's keys of a relayed barrel: the barrel, whether a
/// player hurt it, and its place.
const BARREL_DETAILS: (&str, &str, &str, &str) = ("barrel_id", "by_player", "xx", "yy");

/// `RELIABLE_BARREL` relayed from another player: a barrel of the index
/// sent that exists and is not broken is logged, moves its four atoms by
/// the move from its place to the place sent, keeps the lower of its
/// health and the health sent, takes the sender as the player that hurt
/// it where a player did, and reacts to the damage
/// ([`crate::barrel::hurt_barrel`], not sent again).
///
/// # Errors
/// [`NetworkStop`] where the original throws (a field read past the end)
/// or the barrel's reaction stops.
pub(crate) fn barrel(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    sender: f64,
    parts: &[String],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let mut reader = Parts { parts, offset: 1 };
    let index = reader.next_number()?;
    let health = reader.next_number()?;
    let Some(cause) = reader.next_text() else {
        return Err(NetworkStop::new(StopKind::Throws, Site::RelayedBarrel));
    };
    let by_player = !cause.is_empty();
    let horizontal = reader.next_number()?;
    let vertical = reader.next_number()?;
    let Some(at) = slot(index).filter(|found| world.barrels.get(*found).is_some()) else {
        return Ok(());
    };
    let callee = NetworkStop::new(StopKind::Callee, Site::RelayedBarrel);
    let found = world.barrels.get(at).ok_or(callee)?;
    if found.hea <= 0.0 {
        return Ok(());
    }
    let (id_key, player_key, horizontal_key, vertical_key) = BARREL_DETAILS;
    crate::multiplayer::log_detail(state, id_key, SkinValue::Number(index));
    crate::multiplayer::log_detail(state, HEALTH_DETAIL, SkinValue::Number(health));
    crate::multiplayer::log_detail(state, player_key, SkinValue::Boolean(by_player));
    crate::multiplayer::log_detail(state, horizontal_key, SkinValue::Number(horizontal));
    crate::multiplayer::log_detail(state, vertical_key, SkinValue::Number(vertical));
    let found = world.barrels.get(at).ok_or(callee)?;
    let moved_horizontal = horizontal - found.position_horizontal;
    let moved_vertical = vertical - found.position_vertical;
    let corners = [
        found.b_left_top,
        found.b_right_top,
        found.b_right_bottom,
        found.b_left_bottom,
    ];
    for corner in corners {
        let atom = slot(corner).ok_or(NetworkStop::new(
            StopKind::Untranslated,
            Site::RelayedBarrel,
        ))?;
        let atoms = &mut world.atoms;
        *atoms.ax.get_mut(atom).ok_or(callee)? += moved_horizontal;
        *atoms.lax.get_mut(atom).ok_or(callee)? += moved_horizontal;
        *atoms.ay.get_mut(atom).ok_or(callee)? += moved_vertical;
        *atoms.lay.get_mut(atom).ok_or(callee)? += moved_vertical;
    }
    let found = world.barrels.get_mut(at).ok_or(callee)?;
    let before = found.hea;
    found.hea = crate::contact::js_min(before, health);
    if by_player {
        found.master = sender;
    }
    let clock = core::cell::RefCell::new(clock);
    let read = || clock.borrow_mut().timer();
    crate::barrel::hurt_barrel(
        state,
        world,
        events,
        index,
        crate::barrel::BarrelSync::Quiet,
        crate::barrel::BarrelBlow::Other,
        &read,
    )
    .ok_or_else(|| thrown_or(state, callee))
}

/// The message log's keys of a relayed trigger: its name and the power
/// of the projectile that ran it.
const TRIGGER_DETAILS: (&str, &str) = ("trigger_name", "projectile_power");

/// The name the log gives a trigger the map does not have, before its
/// index.
const MISSING_TRIGGER: &str = "non-existing trigger ";

/// `RELIABLE_EXEC_TRIGGER` relayed from another player: where it names
/// no region (an empty part) or a region that exists, the sender becomes
/// the trigger's starter, the power sent its projectile power, the log
/// takes the trigger's name and the power, and the trigger runs where it
/// exists ([`crate::trigger::exec_trigger`]).
///
/// # Errors
/// [`NetworkStop`] where the original throws (a part read past the end),
/// where the trigger's runner stops, or where the trigger's name is a
/// method of its map element, which the log cannot hold.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn exec_trigger(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    sender: f64,
    parts: &[String],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let mut reader = Parts { parts, offset: 1 };
    let trigger = reader.next_number()?;
    let Some(region_part) = reader.next_text() else {
        return Err(NetworkStop::new(StopKind::Throws, Site::RelayedExecTrigger));
    };
    let region = if region_part.is_empty() {
        -1.0
    } else {
        decode_field(Some(region_part))?
    };
    let power = reader.next_number()? / POWER_SCALE;
    let is_named = region == -1.0;
    let is_region = slot(region).is_some_and(|found| world.regions.get(found).is_some());
    if !is_named && !is_region {
        return Ok(());
    }
    state.trigger_player_initiator = sender;
    state.trigger_projectile_power = power;
    let exists = slot(trigger)
        .and_then(|found| world.triggers.get(found))
        .is_some_and(Option::is_some);
    let name = if exists {
        let record = slot(trigger).and_then(|found| level.triggers.get(found));
        match record.map(|found| &found.uid) {
            Some(crate::map_load::level::MapText::Text(text)) => SkinValue::Text(text.clone()),
            Some(crate::map_load::level::MapText::Undefined) => SkinValue::Undefined,
            Some(crate::map_load::level::MapText::Method) | None => {
                return Err(NetworkStop::new(
                    StopKind::Untranslated,
                    Site::RelayedExecTrigger,
                ));
            }
        }
    } else {
        let mut text = String::from(MISSING_TRIGGER);
        text.push_str(&crate::number_text::number_to_string(trigger));
        SkinValue::Text(text)
    };
    let (name_key, power_key) = TRIGGER_DETAILS;
    crate::multiplayer::log_detail(state, name_key, name);
    crate::multiplayer::log_detail(state, power_key, SkinValue::Number(power));
    if !exists {
        return Ok(());
    }
    let shared = core::cell::RefCell::new(clock);
    let read = || shared.borrow_mut().timer();
    let performance = || shared.borrow_mut().performance_now();
    let ran = crate::trigger::exec_trigger(
        &mut crate::trigger::Game {
            state,
            world,
            level,
            events,
            clock: crate::trigger::Clock(&read, Some(&performance)),
        },
        &crate::region::UseTarget::Index(trigger),
    );
    if ran.is_none() {
        if let Some((_, site)) = crate::trigger::stop_of(events) {
            return Err(NetworkStop::new(StopKind::Untranslated, site));
        }
        let callee = NetworkStop::new(StopKind::Callee, Site::RelayedExecTrigger);
        return Err(thrown_or(state, callee));
    }
    Ok(())
}

/// The message log's keys of a bot's state, after its health: place,
/// speed, target, hunt, action and random timers.
const BOT_STATE_DETAILS: [&str; 12] = [
    "x",
    "y",
    "tox",
    "toy",
    "tarx",
    "tary",
    "hunt",
    "botaction",
    "rand",
    "rand2",
    "rand3",
    "randtim",
];

/// The scale of a bot's random timers in its state.
const BOT_RANDOM_SCALE: f64 = 1000.0;

/// `RELIABLE_AI_STATE_SYNC` relayed from the bot's owner: a bot (no
/// player) in the game keeps the lower of its health and the health
/// sent; while the health sent is above 0 it takes the place, speed,
/// target, hunt, action and random timers sent, and reacts where its
/// health fell ([`crate::hurt::hurt`]). The log takes the health and,
/// above 0, the values (the vertical speed logged as the horizontal, as
/// the original logs it).
///
/// # Errors
/// [`NetworkStop`] where the original throws (a part read past the end)
/// or the reaction stops.
pub(crate) fn bot_state(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    parts: &[String],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::RelayedBotState);
    let mut reader = Parts { parts, offset: 1 };
    let index = reader.next_number()?;
    let Some(at) = slot(index).filter(|found| world.mens.get(*found).is_some()) else {
        return Ok(());
    };
    let bot = world.mens.get(at).ok_or(callee)?;
    if !bot.io || bot.isplayer {
        return Ok(());
    }
    let health = reader.next_number()?;
    let before = bot.hea;
    let bot = world.mens.get_mut(at).ok_or(callee)?;
    bot.hea = crate::contact::js_min(health, bot.hea);
    if health > 0.0 {
        let mut values = [0.0; 12];
        for value in &mut values {
            *value = reader.next_number()?;
        }
        let [
            horizontal,
            vertical,
            speed_horizontal,
            speed_vertical,
            target_horizontal,
            target_vertical,
            hunt,
            action,
            random_first,
            random_second,
            random_third,
            random_timer,
        ] = values;
        let bot = world.mens.get_mut(at).ok_or(callee)?;
        bot.position_horizontal = horizontal;
        bot.position_vertical = vertical;
        bot.tox = speed_horizontal / NETWORK_SPEED_SCALE;
        bot.toy = speed_vertical / NETWORK_SPEED_SCALE;
        bot.tarx = target_horizontal;
        bot.tary = target_vertical;
        bot.hunt = hunt;
        bot.botaction = action;
        bot.rand = random_first / BOT_RANDOM_SCALE;
        bot.rand2 = random_second / BOT_RANDOM_SCALE;
        bot.rand3 = random_third / BOT_RANDOM_SCALE;
        bot.randtim = random_timer;
        if bot.hea < before {
            let shared = core::cell::RefCell::new(&mut *clock);
            let read = || shared.borrow_mut().timer();
            crate::hurt::hurt(state, world, events, index, 1.0, &read)
                .ok_or_else(|| thrown_or(state, callee))?;
        }
    }
    crate::multiplayer::log_detail(state, HEALTH_DETAIL, SkinValue::Number(health));
    if health > 0.0 {
        let bot = world.mens.get(at).ok_or(callee)?;
        let logged = [
            bot.position_horizontal,
            bot.position_vertical,
            bot.tox,
            bot.tox,
            bot.tarx,
            bot.tary,
            bot.hunt,
            bot.botaction,
            bot.rand,
            bot.rand2,
            bot.rand3,
            bot.randtim,
        ];
        for (key, value) in BOT_STATE_DETAILS.iter().zip(logged) {
            crate::multiplayer::log_detail(state, key, SkinValue::Number(value));
        }
    }
    Ok(())
}

/// The detail key of a relayed chat message's text.
const CHAT_MESSAGE_DETAIL: &str = "msg";

/// The game modes tested when formatting a relayed chat line: deathmatch
/// and co-op.
const CHAT_MODES: (f64, f64) = (1.0, 2.0);

/// The destination code of team chat.
const CHAT_DESTINATION_TEAM: f64 = 2.0;

/// Minimum `display_chat` setting that shows player chat messages.
const DISPLAY_CHAT_MIN: f64 = 1.0;

/// The vertical offset above a speaking character's head and the effect
/// kind of its chat bubble.
const CHAT_BUBBLE: (f64, f64) = (25.0, 20.0);

/// The default color for a deathmatch or uncolored team chat name.
const CHAT_DEFAULT_COLOR: &str = "#78DBE2";

/// Escape newlines and angle brackets of a chat line as `escape_html`
/// does (dropping `\n`, replacing `<` with `&lt;` and `>` with `&gt;`).
fn escape_chat_html(text: &str) -> String {
    text.replace('\n', "")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Escape angle brackets of a speaker's name (`<` -> `&lt;`, `>` -> `&gt;`).
fn escape_chat_name(name: &str) -> String {
    name.replace('<', "&lt;").replace('>', "&gt;")
}

/// `RELIABLE_CHAT` relayed by the server on a client: logs the raw text,
/// escapes HTML, updates `spawn_text_for` and `str`, censors and shows
/// the line (with chat sound and bubble above the speaker's head) when
/// `display_chat >= 1` and the local player can hear the speaker, then
/// runs `user_says`.
///
/// # Errors
/// [`NetworkStop`] where the original throws (missing destination or
/// missing local player when checking death status) or a callee stops.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn chat(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (sender, player_index): (f64, usize),
    parts: &[String],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let callee = NetworkStop::new(StopKind::Callee, Site::RelayedMessage);
    let stand_in = state
        .main_timeline
        .level_start
        .placeholder_players
        .get(player_index)
        .and_then(Option::as_ref);
    if state.track_mp_logs != 0.0 && !state.track_mp_logs.is_nan() {
        let (login, nickname, auth_id) = if let Some(player) = stand_in {
            (
                player
                    .get(crate::placeholder_player::LOGIN_KEY)
                    .ok_or(callee)?,
                player
                    .get(crate::placeholder_player::NICKNAME_KEY)
                    .ok_or(callee)?,
                player.get("auth_id").ok_or(callee)?,
            )
        } else {
            let record = level.characters.get(player_index).ok_or(callee)?;
            (
                SkinValue::Text(record.login_name.clone()),
                SkinValue::Text(record.nickname.clone()),
                SkinValue::Number(record.auth_id),
            )
        };
        let entry = state.multiplayer.message_log.last_mut().ok_or(callee)?;
        entry.parts = parts.to_vec();
        entry.set_detail("initiator_login", login);
        entry.set_detail("initiator_nickname", nickname);
        entry.set_detail("initiator_auth_id", auth_id);
    }
    let destination = decode_field(parts.get(1).map(String::as_str))?;
    let raw = parts.get(2).cloned();
    let logged = raw.clone().map_or(SkinValue::Undefined, SkinValue::Text);
    crate::multiplayer::log_detail(state, CHAT_MESSAGE_DETAIL, logged);
    let mut text = escape_chat_html(raw.as_deref().unwrap_or("undefined"));
    if state.track_mp_logs != 0.0 && !state.track_mp_logs.is_nan() {
        let logged = &mut state
            .multiplayer
            .message_log
            .last_mut()
            .ok_or(callee)?
            .parts;
        if let Some(body) = logged.get_mut(2) {
            body.clone_from(&text);
        } else {
            logged.push(text.clone());
        }
    }
    state.spawn_text_for = sender;
    state.str_value = Some(crate::contact::StrValue::Text(text.clone()));
    if state.chat.display_chat >= DISPLAY_CHAT_MIN {
        text = crate::censor::censored(state, &text, false);
        state.str_value = Some(crate::contact::StrValue::Text(text.clone()));
        let stand_in = state
            .main_timeline
            .level_start
            .placeholder_players
            .get(player_index)
            .and_then(Option::as_ref);
        let (sender_dead, list_only, head, team) = if let Some(player) = stand_in {
            (
                player.get(crate::original_names::DEAD_KEY).ok_or(callee)?,
                player.is_list_only(),
                Some(player.number(crate::original_names::ATOM_HEAD_START_KEY)),
                player.number(crate::placeholder_player::TEAM_KEY),
            )
        } else {
            let player = world.mens.get(player_index).ok_or(callee)?;
            (
                SkinValue::Boolean(player.dead),
                player.list_only,
                player.b_head_start,
                player.team,
            )
        };
        let can_hear = if state.mp_let_alive_players_hear_dead || state.mp_spectator {
            true
        } else {
            let me = slot(state.mp_myid)
                .and_then(|at| world.mens.get(at))
                .ok_or(NetworkStop::new(StopKind::Throws, Site::RelayedSender))?;
            sender_dead == SkinValue::Boolean(me.dead) || me.dead
        };
        if can_hear {
            if !state.anonymous_mode {
                crate::positioned_sound::play_sound_full(
                    state,
                    events,
                    crate::contact::Sound::Chat,
                )
                .ok_or_else(|| thrown_or(state, callee))?;
            }
            if !list_only {
                let head_horizontal = head
                    .and_then(slot)
                    .and_then(|at| world.atoms.ax.get(at).copied())
                    .unwrap_or(f64::NAN);
                let head_vertical = head
                    .and_then(slot)
                    .and_then(|at| world.atoms.ay.get(at).copied())
                    .unwrap_or(f64::NAN);
                let (bubble_offset, bubble_kind) = CHAT_BUBBLE;
                crate::effect::effect(
                    state,
                    world,
                    events,
                    head_horizontal,
                    head_vertical - bubble_offset,
                    bubble_kind,
                    0.0,
                    0.0,
                )
                .ok_or(callee)?;
            }
            if !state.anonymous_mode {
                let nickname = match state
                    .main_timeline
                    .level_start
                    .placeholder_players
                    .get(player_index)
                    .and_then(Option::as_ref)
                {
                    Some(player) => {
                        let Some(SkinValue::Text(name)) =
                            player.get(crate::placeholder_player::NICKNAME_KEY)
                        else {
                            return Err(NetworkStop::new(StopKind::Throws, Site::RelayedChatName));
                        };
                        escape_chat_name(&name)
                    }
                    None => escape_chat_name(
                        &level.characters.get(player_index).ok_or(callee)?.nickname,
                    ),
                };
                let (deathmatch, coop) = CHAT_MODES;
                let line: alloc::string::String;
                if state.game_mode == deathmatch && !list_only {
                    line = alloc::format!(
                        "<font color=\"{CHAT_DEFAULT_COLOR}\">{nickname}</font><font color=\"#FFFFFF\">: {text}</font>"
                    );
                } else {
                    let color = crate::multiplayer::teams::chat_team_color(team)
                        .unwrap_or(CHAT_DEFAULT_COLOR);
                    let mut team_tag = "";
                    if destination == CHAT_DESTINATION_TEAM {
                        team_tag = "[Team Chat]";
                    }
                    let mut dead_tag = "";
                    if sender_dead.is_truthy() && state.game_mode == coop {
                        dead_tag = "[Dead-only] ";
                        if state.mp_let_alive_players_hear_dead {
                            dead_tag = "*Dead* ";
                        }
                    }
                    let team_label = crate::multiplayer::teams::team_name(team, false);
                    line = alloc::format!(
                        "<font color=\"{color}\">{team_tag}{dead_tag}({team_label}) {nickname}</font><font color=\"#FFFFFF\">: {text}</font>"
                    );
                }
                crate::chat_message::chat_new_message(state, events, &line).ok_or(callee)?;
            }
        }
    }
    let shared = core::cell::RefCell::new(clock);
    let read = || shared.borrow_mut().timer();
    crate::chat_input::user_says_as(state, world, level, events, &read, sender, &text).ok_or(callee)
}
