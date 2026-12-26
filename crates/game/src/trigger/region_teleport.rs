//! Actions that move every living character inside one region to
//! another: case 30 keeps their speed and facing, case 31 mirrors them;
//! cases 70 and 279 move the character that started the trigger. The
//! loop over the characters uses the global `action_loop_index`
//! ([`crate::contact::State::action_loop_index`]), the loop over the
//! atoms the global `i4`, the offset the globals `u` and `v`
//! ([`crate::contact::State::horizontal_contact`],
//! [`crate::contact::State::vertical_contact`]); the moved character
//! `mcc` is a local of the case.
use crate::atom::{element, slot};
use crate::contact::{Event, Player, Subject};
use crate::region::Region;
use crate::site::Site;
use crate::trigger::characters::{is_inside, looped, region};
use crate::trigger::target::{Side, TargetValue, parse_integer};
use crate::trigger::{Action, Game, Stop};
use pb2_js_number::js_floor;

/// Height above the character's position of the teleport effect.
const EFFECT_HEIGHT: f64 = 41.0;

/// `effect_kinds.teleport`, the effect kind `eff_teleport`.
const TELEPORT_EFFECT: f64 = 14.0;

/// `death_cam` when no character is followed.
const NO_DEATH_CAM: f64 = -1.0;

/// How a case treats the moved character and its atoms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// Case 30: regions of equal size keep the character's place in
    /// them; speed and facing are kept.
    Keep,
    /// Case 31: the character always lands at the center, its atoms'
    /// horizontal speed, its own `tox` and its `side` change sign.
    Mirror,
}

/// The lines of one case where the same statement stands.
#[derive(Debug, Clone, Copy)]
struct Lines {
    /// The two target conversions.
    targets: (Site, Site),
    /// `mens[action_loop_index].io`.
    alive: Site,
    /// The first test against region A.
    inside: Site,
    /// The offset to the center of region B.
    offset: Site,
    /// The test of the atom's owner, which reads `guns`.
    owner: Site,
    /// The atom writes `ax`, `ay`, `lax`, `lay` and, in case 31, `atox`:
    /// each a keyed store site of its own
    /// ([`crate::double_elements::ElementStoreSites`]).
    atom: AtomSites,
    /// The first effect.
    first_effect: Site,
    /// The second effect.
    second_effect: Site,
    /// `mcc.release_holds()`.
    release: Site,
}

/// The lines of a case's keyed stores into the atom arrays.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AtomSites {
    /// `ax[i4]-=u`.
    pub(crate) horizontal: Site,
    /// `ay[i4]-=v`.
    pub(crate) vertical: Site,
    /// `lax[i4]-=u`, under light physics.
    pub(crate) last_horizontal: Site,
    /// `lay[i4]-=v`, under light physics.
    pub(crate) last_vertical: Site,
    /// `atox[i4]=-atox[i4]`, case 31's alone.
    pub(crate) speed: Option<Site>,
}

/// Case 30: each living character inside region A moves so that its toe
/// lands at the center of region B, or, when both regions have the same
/// size, by the offset between them; its atoms and the atoms of the guns
/// it holds go with it, a teleport effect shows where it was and where it
/// is, and it lets go of what it holds.
pub(crate) fn move_characters(game: &mut Game, action: Action) -> Result<(), Stop> {
    let lines = Lines {
        targets: (Site::MoveCharacters1, Site::MoveCharacters2),
        alive: Site::MoveCharacters3,
        inside: Site::MoveCharacters4,
        offset: Site::MoveCharacters5,
        owner: Site::MoveCharacters6,
        atom: AtomSites {
            horizontal: Site::MoveCharacters7,
            vertical: Site::MoveCharacters8,
            last_horizontal: Site::MoveCharacters9,
            last_vertical: Site::MoveCharacters10,
            speed: None,
        },
        first_effect: Site::MoveCharacters11,
        second_effect: Site::MoveCharacters12,
        release: Site::MoveCharacters13,
    };
    move_region(game, action, Turn::Keep, lines)
}

/// Case 31: as case 30, but always to the center of region B, mirrored:
/// the horizontal speed of the atoms, the character's `tox` and its
/// `side` change sign.
pub(crate) fn mirror_characters(game: &mut Game, action: Action) -> Result<(), Stop> {
    let lines = Lines {
        targets: (Site::MirrorCharacters1, Site::MirrorCharacters2),
        alive: Site::MirrorCharacters3,
        inside: Site::MirrorCharacters4,
        offset: Site::MirrorCharacters5,
        owner: Site::MirrorCharacters6,
        atom: AtomSites {
            horizontal: Site::MirrorCharacters7,
            vertical: Site::MirrorCharacters8,
            last_horizontal: Site::MirrorCharacters9,
            last_vertical: Site::MirrorCharacters10,
            speed: Some(Site::MirrorCharacters11),
        },
        first_effect: Site::MirrorCharacters12,
        second_effect: Site::MirrorCharacters13,
        release: Site::MirrorCharacters14,
    };
    move_region(game, action, Turn::Mirror, lines)
}

/// The body both cases share, statement by statement.
fn move_region(game: &mut Game, action: Action, turn: Turn, lines: Lines) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, lines.targets.0)?;
    let second = parse_integer(game.level, action, Side::Second, lines.targets.1)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, lines.alive)?.clone();
        if current.io {
            let from = region(game, &first, lines.inside)?;
            let is_in_from = is_inside(
                current.position_horizontal,
                current.position_vertical,
                &from,
            );
            if is_in_from && current.hea > 0.0 {
                move_character(game, &second, &from, turn, lines)?;
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// The character `mens[action_loop_index]`, alive inside region A,
/// moves to region B with what it owns.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn move_character(
    game: &mut Game,
    to_target: &TargetValue,
    from: &Region,
    turn: Turn,
    lines: Lines,
) -> Result<(), Stop> {
    let moved = looped(game.state, &mut game.world.mens, lines.offset)?.clone();
    let toe_horizontal =
        element(&game.world.atoms.ax, moved.b_toe).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let to = region(game, to_target, lines.offset)?;
    game.state.horizontal_contact = toe_horizontal - (to.position_horizontal + to.width / 2.0);
    let toe_vertical =
        element(&game.world.atoms.ay, moved.b_toe).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    game.state.vertical_contact = toe_vertical - (to.position_vertical + to.height / 2.0);
    if turn == Turn::Keep {
        if from.width == to.width {
            if from.height == to.height {
                game.state.horizontal_contact = from.position_horizontal - to.position_horizontal;
                game.state.vertical_contact = from.position_vertical - to.position_vertical;
            }
        }
    }
    if game.state.action_loop_index == game.state.mp_myid {
        if game.state.death_cam != NO_DEATH_CAM || !game.state.mp_spectator {
            game.state.game_horizontal += game.state.horizontal_contact;
            game.state.game_vertical += game.state.vertical_contact;
            let view = (game.state.game_horizontal, game.state.game_vertical);
            game.events.push(Event::MoveView(view.0, view.1));
            game.events.push(Event::ClearViewInterpolation);
        }
    }
    move_atoms(game, &moved, turn, lines)?;
    let at = slot(game.state.action_loop_index).ok_or(Stop::Thrown(lines.first_effect))?;
    show_teleport(game, at, lines.first_effect)?;
    let (horizontal, vertical) = (game.state.horizontal_contact, game.state.vertical_contact);
    let target = game
        .world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(lines.first_effect))?;
    target.position_horizontal -= horizontal;
    target.position_vertical -= vertical;
    if turn == Turn::Mirror {
        target.tox = -target.tox;
        target.side = -target.side;
    }
    show_teleport(game, at, lines.second_effect)?;
    crate::bullet_logic::fuse::teleport::release_holds(game.world, game.level, at)
        .ok_or(Stop::Thrown(lines.release))
}

/// Each atom of the character, or of a gun it holds, moves back by `u`
/// and `v` (its last position too under light physics), in case 31 its
/// horizontal speed changes sign, and its interpolation is dropped.
fn move_atoms(game: &mut Game, moved: &Player, turn: Turn, lines: Lines) -> Result<(), Stop> {
    let sites = lines.atom;
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.atotal {
        if is_carried(game, moved, lines.owner)? {
            let at = slot(game.state.i4).ok_or(Stop::Untranslated(sites.horizontal))?;
            let (horizontal, vertical) =
                (game.state.horizontal_contact, game.state.vertical_contact);
            let stores = &mut game.state.element_store_sites;
            let atoms = &mut game.world.atoms;
            subtract(stores, sites.horizontal, &mut atoms.ax, at, horizontal)?;
            subtract(stores, sites.vertical, &mut atoms.ay, at, vertical)?;
            if crate::physics::get_lite_phys(game.state.lite_phys) {
                subtract(
                    stores,
                    sites.last_horizontal,
                    &mut atoms.lax,
                    at,
                    horizontal,
                )?;
                subtract(stores, sites.last_vertical, &mut atoms.lay, at, vertical)?;
            }
            if turn == Turn::Mirror {
                let site = sites.speed.ok_or(Stop::Untranslated(sites.horizontal))?;
                let speed = atoms.atox.get_mut(at).ok_or(Stop::Untranslated(site))?;
                let turned = -*speed;
                stores.store(site, speed, turned);
            }
            crate::interpolation::clear_atom_interpolation(game.world, game.state.i4)
                .ok_or(Stop::Untranslated(sites.horizontal))?;
        }
        game.state.i4 += 1.0;
    }
    Ok(())
}

/// `list[at]-=offset` by the keyed store at `site`.
pub(crate) fn subtract(
    stores: &mut crate::double_elements::ElementStoreSites,
    site: Site,
    list: &mut [f64],
    at: usize,
    offset: f64,
) -> Result<(), Stop> {
    let element = list.get_mut(at).ok_or(Stop::Untranslated(site))?;
    let moved = *element - offset;
    stores.store(site, element, moved);
    Ok(())
}

/// Whether atom `i4` belongs to the character or to a gun it holds.
/// Thrown where an owner in the gun range names no gun.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn is_carried(game: &Game, moved: &Player, line: Site) -> Result<bool, Stop> {
    let owner = element(&game.world.atoms.aof, game.state.i4)
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    if owner == moved.idd {
        return Ok(true);
    }
    let base = game.state.owner_base_guns;
    if owner >= base && owner < base + game.state.owner_range {
        let gun = slot(owner - base)
            .and_then(|at| game.world.guns.get(at))
            .ok_or(Stop::Thrown(line))?;
        return Ok(gun.picken_by == moved.idd);
    }
    Ok(false)
}

/// `effect(T.x,T.y-41,effect_kinds.teleport,0,0)`. The teleport effect
/// stops only where the original throws (a slot without its clip, or its
/// sound where `play_sound` throws,
/// [`crate::positioned_sound::place_sound`]), so it throws at `line`.
pub(crate) fn show_teleport(game: &mut Game, at: usize, line: Site) -> Result<(), Stop> {
    let moved = game.world.mens.get(at).ok_or(Stop::Thrown(line))?;
    let (horizontal, vertical) = (moved.position_horizontal, moved.position_vertical);
    crate::effect::effect(
        game.state,
        game.world,
        game.events,
        horizontal,
        vertical - EFFECT_HEIGHT,
        TELEPORT_EFFECT,
        0.0,
        0.0,
    )
    .ok_or(Stop::Thrown(line))
}

/// The lines of cases 70 and 279, for [`move_atoms`] and
/// [`show_teleport`].
const INITIATOR_LINES: Lines = Lines {
    targets: (Site::Initiator1, Site::Initiator2),
    alive: Site::Initiator3,
    inside: Site::Initiator4,
    offset: Site::Initiator5,
    owner: Site::Initiator6,
    atom: AtomSites {
        horizontal: Site::Initiator7,
        vertical: Site::Initiator8,
        last_horizontal: Site::Initiator9,
        last_vertical: Site::Initiator10,
        speed: None,
    },
    first_effect: Site::Initiator11,
    second_effect: Site::Initiator12,
    release: Site::Initiator13,
};

/// The place of cases 70 and 279 where the character moves by the offset.
const INITIATOR_MOVE_LINE: Site = Site::InitiatorMove;

/// The action type of the two that shows the teleport effects.
const SHOWN_TELEPORT: f64 = 70.0;

/// Cases 70 and 279: the character that started the trigger, alive, moves
/// so that its toe lands at the center of region B, or by the offset
/// between regions A and B where they have the same size, with its atoms
/// and its guns' atoms, as in case 30; case 70 shows the teleport effects
/// where it was and where it is. The character's index goes to the global
/// `action_loop_index`.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn move_initiator(game: &mut Game, action: Action, kind: f64) -> Result<(), Stop> {
    let lines = INITIATOR_LINES;
    let first = parse_integer(game.level, action, Side::First, lines.targets.0)?;
    let second = parse_integer(game.level, action, Side::Second, lines.targets.1)?;
    game.state.action_loop_index = game.state.trigger_player_initiator;
    let moved = looped(game.state, &mut game.world.mens, lines.alive)?.clone();
    if moved.io {
        if moved.hea > 0.0 {
            move_alive_initiator(game, (&first, &second), &moved, kind)?;
        }
    }
    Ok(())
}

/// The living character that started the trigger moves.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn move_alive_initiator(
    game: &mut Game,
    (first, second): (&TargetValue, &TargetValue),
    moved: &Player,
    kind: f64,
) -> Result<(), Stop> {
    let lines = INITIATOR_LINES;
    let toe_horizontal =
        element(&game.world.atoms.ax, moved.b_toe).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let to = region(game, second, lines.offset)?;
    game.state.horizontal_contact = toe_horizontal - (to.position_horizontal + to.width / 2.0);
    let toe_vertical =
        element(&game.world.atoms.ay, moved.b_toe).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    game.state.vertical_contact = toe_vertical - (to.position_vertical + to.height / 2.0);
    let from = region(game, first, lines.inside)?;
    if from.width == to.width {
        if from.height == to.height {
            game.state.horizontal_contact = from.position_horizontal - to.position_horizontal;
            game.state.vertical_contact = from.position_vertical - to.position_vertical;
        }
    }
    if game.state.action_loop_index == game.state.mp_myid {
        if game.state.death_cam != NO_DEATH_CAM || !game.state.mp_spectator {
            game.state.game_horizontal += game.state.horizontal_contact;
            game.state.game_vertical += game.state.vertical_contact;
            let view = (game.state.game_horizontal, game.state.game_vertical);
            game.events.push(Event::MoveView(view.0, view.1));
            game.events.push(Event::ClearViewInterpolation);
        }
    }
    move_atoms(game, moved, Turn::Keep, lines)?;
    let at = slot(game.state.action_loop_index).ok_or(Stop::Thrown(lines.first_effect))?;
    if kind == SHOWN_TELEPORT {
        show_teleport(game, at, lines.first_effect)?;
    }
    let (horizontal, vertical) = (game.state.horizontal_contact, game.state.vertical_contact);
    let target = game
        .world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(INITIATOR_MOVE_LINE))?;
    target.position_horizontal -= horizontal;
    target.position_vertical -= vertical;
    if kind == SHOWN_TELEPORT {
        show_teleport(game, at, lines.second_effect)?;
    }
    crate::bullet_logic::fuse::teleport::release_holds(game.world, game.level, at)
        .ok_or(Stop::Thrown(lines.release))
}

/// The lines of case 559's keyed stores into the atom arrays.
const VARIABLE_ATOM_SITES: AtomSites = AtomSites {
    horizontal: Site::VariableAtom1,
    vertical: Site::VariableAtom2,
    last_horizontal: Site::VariableAtom3,
    last_vertical: Site::VariableAtom4,
    speed: None,
};

/// The vehicle kinds whose driver case 559 takes away.
const RIDDEN_KINDS: (f64, f64) = (5.0, 6.0);

/// `master` of a vehicle nobody drives.
const NO_MASTER: f64 = -1.0;

/// `incar` of a character on foot.
const ON_FOOT: f64 = -1.0;

/// Case 559: the character whose index is `Math.floor` of variable A, if
/// alive, moves so that its toe lands at the middle of region
/// `Math.floor(B)`, with its own atoms (not its guns'), and the view with
/// it where it is the local player; the vehicles of kinds 5 and 6 it
/// drives lose their driver, and one it sits in makes it call
/// `remove_vehicle`, which no script defines, and throw. A and B are the
/// runner's locals, floored in place; the index goes to the global
/// `action_loop_index` and the character to `mcc`. A character or region
/// that does not exist throws.
pub(crate) fn move_by_variable(
    game: &mut Game,
    (first, second): &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let name = crate::trigger::variables::name_of(first, Site::MoveByVariable3)?;
    let value = crate::trigger::variables::variable(game, &name, Site::MoveByVariable3)?;
    let index = js_floor(value.to_number(&game.state.level_variables.arrays));
    let to = TargetValue::Number(js_floor(second.to_number()));
    game.state.action_loop_index = index;
    let at = slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::MoveByVariable4))?;
    let moved = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::MoveByVariable4))?
        .clone();
    if moved.io {
        game.state.mcc = Some(Subject::Character(at));
        if moved.hea > 0.0 {
            move_alive_by_variable(game, at, &moved, &to)?;
        }
    }
    Ok(())
}

/// The living character of case 559 moves.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::nonminimal_bool,
    reason = "Keep the original comparisons, nested tests and condition"
)]
fn move_alive_by_variable(
    game: &mut Game,
    at: usize,
    moved: &Player,
    to: &TargetValue,
) -> Result<(), Stop> {
    let toe_horizontal =
        element(&game.world.atoms.ax, moved.b_toe).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let place = region(game, to, Site::MoveAliveByVariable1)?;
    game.state.horizontal_contact =
        toe_horizontal - (place.position_horizontal + place.width / 2.0);
    let toe_vertical =
        element(&game.world.atoms.ay, moved.b_toe).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let place = region(game, to, Site::MoveAliveByVariable2)?;
    game.state.vertical_contact = toe_vertical - (place.position_vertical + place.height / 2.0);
    let index = game.state.action_loop_index;
    let is_local = index == game.state.mp_myid;
    let is_followed = is_local && !game.state.mp_spectator
        || game.state.mp_spectator && game.state.death_cam >= 0.0 && is_local;
    if is_followed {
        game.state.game_horizontal += game.state.horizontal_contact;
        game.state.game_vertical += game.state.vertical_contact;
        let view = (game.state.game_horizontal, game.state.game_vertical);
        game.events.push(Event::MoveView(view.0, view.1));
    }
    let sites = VARIABLE_ATOM_SITES;
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.atotal {
        let owner = element(&game.world.atoms.aof, game.state.i4)
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        if owner == moved.idd {
            let atom = slot(game.state.i4).ok_or(Stop::Untranslated(sites.horizontal))?;
            let (horizontal, vertical) =
                (game.state.horizontal_contact, game.state.vertical_contact);
            let stores = &mut game.state.element_store_sites;
            let atoms = &mut game.world.atoms;
            subtract(stores, sites.horizontal, &mut atoms.ax, atom, horizontal)?;
            subtract(stores, sites.vertical, &mut atoms.ay, atom, vertical)?;
            if crate::physics::get_lite_phys(game.state.lite_phys) {
                subtract(
                    stores,
                    sites.last_horizontal,
                    &mut atoms.lax,
                    atom,
                    horizontal,
                )?;
                subtract(stores, sites.last_vertical, &mut atoms.lay, atom, vertical)?;
            }
        }
        game.state.i4 += 1.0;
    }
    let (horizontal, vertical) = (game.state.horizontal_contact, game.state.vertical_contact);
    let target = game
        .world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::MoveAliveByVariable3))?;
    target.position_horizontal -= horizontal;
    target.position_vertical -= vertical;
    let (first_kind, second_kind) = RIDDEN_KINDS;
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.vehiclestotal {
        let vehicle = slot(game.state.i4)
            .and_then(|index| game.world.vehicles.get_mut(index))
            .ok_or(Stop::Thrown(Site::MoveAliveByVariable4))?;
        if vehicle.io {
            if vehicle.master == moved.idd {
                if vehicle.typ == first_kind || vehicle.typ == second_kind {
                    vehicle.master = NO_MASTER;
                }
            }
        }
        game.state.i4 += 1.0;
    }
    let rider = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::MoveAliveByVariable5))?;
    if rider.incar_text.is_some() || rider.incar != ON_FOOT {
        return Err(Stop::Thrown(Site::MoveAliveByVariable6));
    }
    Ok(())
}

/// Case 558: as case 559, but `action_loop_index` is not set, the
/// character's atoms reverse their horizontal speed `atox`, and the
/// teleport effect shows where the character was and where it lands. A
/// and B are the runner's locals, floored in place; the character goes to
/// `mcc`. A character or region that does not exist throws.
pub(crate) fn move_shown_by_variable(
    game: &mut Game,
    (first, second): &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let name = crate::trigger::variables::name_of(first, Site::MoveShownByVariable1)?;
    let value = crate::trigger::variables::variable(game, &name, Site::MoveShownByVariable1)?;
    let index = js_floor(value.to_number(&game.state.level_variables.arrays));
    let to = TargetValue::Number(js_floor(second.to_number()));
    let at = slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::MoveShownByVariable2))?;
    let moved = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::MoveShownByVariable2))?
        .clone();
    if moved.io {
        game.state.mcc = Some(Subject::Character(at));
        if moved.hea > 0.0 {
            move_alive_shown(game, (index, at), &moved, &to)?;
        }
    }
    Ok(())
}

/// The atom lines of case 558.
const SHOWN_ATOM_SITES: AtomSites = AtomSites {
    horizontal: Site::ShownAtom1,
    vertical: Site::ShownAtom2,
    last_horizontal: Site::ShownAtom3,
    last_vertical: Site::ShownAtom4,
    speed: Some(Site::ShownAtom5),
};

/// The living character of case 558 moves.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::nonminimal_bool,
    reason = "Keep the original comparisons, nested tests and condition"
)]
fn move_alive_shown(
    game: &mut Game,
    (index, at): (f64, usize),
    moved: &Player,
    to: &TargetValue,
) -> Result<(), Stop> {
    let toe_horizontal =
        element(&game.world.atoms.ax, moved.b_toe).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let place = region(game, to, Site::MoveAliveShown1)?;
    game.state.horizontal_contact =
        toe_horizontal - (place.position_horizontal + place.width / 2.0);
    let toe_vertical =
        element(&game.world.atoms.ay, moved.b_toe).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let place = region(game, to, Site::MoveAliveShown2)?;
    game.state.vertical_contact = toe_vertical - (place.position_vertical + place.height / 2.0);
    let is_local = index == game.state.mp_myid;
    let is_followed = is_local && !game.state.mp_spectator
        || game.state.mp_spectator && game.state.death_cam >= 0.0 && is_local;
    if is_followed {
        game.state.game_horizontal += game.state.horizontal_contact;
        game.state.game_vertical += game.state.vertical_contact;
        let view = (game.state.game_horizontal, game.state.game_vertical);
        game.events.push(Event::MoveView(view.0, view.1));
    }
    let sites = SHOWN_ATOM_SITES;
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.atotal {
        let owner = element(&game.world.atoms.aof, game.state.i4)
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        if owner == moved.idd {
            let atom = slot(game.state.i4).ok_or(Stop::Untranslated(sites.horizontal))?;
            let (horizontal, vertical) =
                (game.state.horizontal_contact, game.state.vertical_contact);
            let stores = &mut game.state.element_store_sites;
            let atoms = &mut game.world.atoms;
            subtract(stores, sites.horizontal, &mut atoms.ax, atom, horizontal)?;
            subtract(stores, sites.vertical, &mut atoms.ay, atom, vertical)?;
            if crate::physics::get_lite_phys(game.state.lite_phys) {
                subtract(
                    stores,
                    sites.last_horizontal,
                    &mut atoms.lax,
                    atom,
                    horizontal,
                )?;
                subtract(stores, sites.last_vertical, &mut atoms.lay, atom, vertical)?;
            }
            let site = sites.speed.ok_or(Stop::Untranslated(sites.horizontal))?;
            let speed = atoms.atox.get_mut(atom).ok_or(Stop::Untranslated(site))?;
            let turned = -*speed;
            stores.store(site, speed, turned);
        }
        game.state.i4 += 1.0;
    }
    show_teleport(game, at, Site::MoveAliveShown3)?;
    let (horizontal, vertical) = (game.state.horizontal_contact, game.state.vertical_contact);
    let target = game
        .world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::MoveAliveShown4))?;
    target.position_horizontal -= horizontal;
    target.position_vertical -= vertical;
    show_teleport(game, at, Site::MoveAliveShown5)?;
    let (first_kind, second_kind) = RIDDEN_KINDS;
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.vehiclestotal {
        let vehicle = slot(game.state.i4)
            .and_then(|found| game.world.vehicles.get_mut(found))
            .ok_or(Stop::Thrown(Site::MoveAliveShown6))?;
        if vehicle.io {
            if vehicle.master == moved.idd {
                if vehicle.typ == first_kind || vehicle.typ == second_kind {
                    vehicle.master = NO_MASTER;
                }
            }
        }
        game.state.i4 += 1.0;
    }
    let rider = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::MoveAliveShown7))?;
    if rider.incar_text.is_some() || rider.incar != ON_FOOT {
        return Err(Stop::Thrown(Site::MoveAliveShown8));
    }
    Ok(())
}
