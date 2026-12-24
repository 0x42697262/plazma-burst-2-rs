//! Actions that move every living character inside one region to
//! another: case 30 keeps their speed and facing, case 31 mirrors them;
//! cases 70 and 279 move the character that started the trigger.
//! The loop over the characters uses the global `$Осрcр`
//! ([`crate::contact::State::action_loop_index`]), the loop over the
//! atoms the global `i4`, the offset the globals `u` and `v`
//! ([`crate::contact::State::horizontal_contact`],
//! [`crate::contact::State::vertical_contact`]); the moved character
//! `$Т0TpA` is a local of the case.
use crate::atom::{element, slot};
use crate::contact::{Event, Player, Subject};
use crate::region::Region;
use crate::trigger::characters::{is_inside, looped, region};
use crate::trigger::target::{Side, TargetValue, parse_integer};
use crate::trigger::{Action, Game, Stop};
use pb2_js_number::js_floor;

/// Height above the character's position of the teleport effect.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1031–1031
const EFFECT_HEIGHT: f64 = 41.0;

/// `$1cМоо.$АMHоA`, the effect kind `eff_teleport`.
///
/// Original: `$1cМоо`, game/scripts/frame2.js:6068–6068
const TELEPORT_EFFECT: f64 = 14.0;

/// `death_cam` when no character is followed.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1007–1007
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
    targets: (u32, u32),
    /// `$0Ме1А[$Осрcр].io`.
    alive: u32,
    /// The first test against region A.
    inside: u32,
    /// The offset to the center of region B.
    offset: u32,
    /// The test of the atom's owner, which reads `guns`.
    owner: u32,
    /// The atom writes `ax`, `ay`, `lax`, `lay` and, in case 31, `atox`:
    /// each a keyed store site of its own
    /// ([`crate::double_elements::ElementStoreSites`]).
    atom: AtomSites,
    /// The first effect.
    first_effect: u32,
    /// The second effect.
    second_effect: u32,
    /// `$Т0TpA.$ОНMIА()`.
    release: u32,
}

/// The lines of a case's keyed stores into the atom arrays.
#[derive(Debug, Clone, Copy)]
struct AtomSites {
    /// `ax[i4]-=u`.
    horizontal: u32,
    /// `ay[i4]-=v`.
    vertical: u32,
    /// `lax[i4]-=u`, under light physics.
    last_horizontal: u32,
    /// `lay[i4]-=v`, under light physics.
    last_vertical: u32,
    /// `atox[i4]=-atox[i4]`, case 31's alone.
    speed: Option<u32>,
}

/// Case 30: each living character inside region A moves so that its toe
/// lands at the center of region B, or, when both regions have the same
/// size, by the offset between them; its atoms and the atoms of the guns
/// it holds go with it, a teleport effect shows where it was and where it
/// is, and it lets go of what it holds.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:975–1042
pub(crate) fn move_characters(game: &mut Game, action: Action) -> Result<(), Stop> {
    let lines = Lines {
        targets: (977, 978),
        alive: 981,
        inside: 982,
        offset: 996,
        owner: 1018,
        atom: AtomSites {
            horizontal: 1020,
            vertical: 1021,
            last_horizontal: 1025,
            last_vertical: 1026,
            speed: None,
        },
        first_effect: 1031,
        second_effect: 1036,
        release: 1038,
    };
    move_region(game, action, Turn::Keep, lines)
}

/// Case 31: as case 30, but always to the center of region B, mirrored:
/// the horizontal speed of the atoms, the character's `tox` and its
/// `side` change sign.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1043–1108
pub(crate) fn mirror_characters(game: &mut Game, action: Action) -> Result<(), Stop> {
    let lines = Lines {
        targets: (1045, 1046),
        alive: 1049,
        inside: 1050,
        offset: 1064,
        owner: 1079,
        atom: AtomSites {
            horizontal: 1081,
            vertical: 1082,
            last_horizontal: 1086,
            last_vertical: 1087,
            speed: Some(1090),
        },
        first_effect: 1094,
        second_effect: 1102,
        release: 1104,
    };
    move_region(game, action, Turn::Mirror, lines)
}

/// The body both cases share, statement by statement.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:975–1108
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

/// The character `mens[$Осрcр]`, alive inside region A, moves to region
/// B with what it owns.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:987–1038 and 1055–1104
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
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1016–1030 and 1077–1093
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
fn subtract(
    stores: &mut crate::double_elements::ElementStoreSites,
    site: u32,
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
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1017–1018 and 1078–1079
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn is_carried(game: &Game, moved: &Player, line: u32) -> Result<bool, Stop> {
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

/// `$р00Ap(T.x,T.y-41,$1cМоо.$АMHоA,0,0)`. The teleport effect stops
/// only where the original throws (a slot without its clip, or its sound
/// where `play_sound` throws, [`crate::positioned_sound::place_sound`]), so
/// it throws at `line`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1031–1031
fn show_teleport(game: &mut Game, at: usize, line: u32) -> Result<(), Stop> {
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
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1798–1871
const INITIATOR_LINES: Lines = Lines {
    targets: (1801, 1802),
    alive: 1806,
    inside: 1826,
    offset: 1823,
    owner: 1845,
    atom: AtomSites {
        horizontal: 1847,
        vertical: 1848,
        last_horizontal: 1852,
        last_vertical: 1853,
        speed: None,
    },
    first_effect: 1860,
    second_effect: 1866,
    release: 1868,
};

/// The action type of the two that shows the teleport effects.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1859–1859
const SHOWN_TELEPORT: f64 = 70.0;

/// Cases 70 and 279: the character that started the trigger, alive, moves
/// so that its toe lands at the center of region B, or by the offset
/// between regions A and B where they have the same size, with its atoms
/// and its guns' atoms, as in case 30; case 70 shows the teleport effects
/// where it was and where it is. The character's index goes to the
/// global `$Осрcр`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1798–1822 and 1869–1871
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

/// The living character that started the trigger moves (actions.js:1823–1868).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1823–1868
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
        .ok_or(Stop::Thrown(lines.first_effect + 2))?;
    target.position_horizontal -= horizontal;
    target.position_vertical -= vertical;
    if kind == SHOWN_TELEPORT {
        show_teleport(game, at, lines.second_effect)?;
    }
    crate::bullet_logic::fuse::teleport::release_holds(game.world, game.level, at)
        .ok_or(Stop::Thrown(lines.release))
}

/// The lines of case 559's keyed stores into the atom arrays.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:6410–6415
const VARIABLE_ATOM_SITES: AtomSites = AtomSites {
    horizontal: 6410,
    vertical: 6411,
    last_horizontal: 6414,
    last_vertical: 6415,
    speed: None,
};

/// The vehicle kinds whose driver case 559 takes away.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:6429–6429
const RIDDEN_KINDS: (f64, f64) = (5.0, 6.0);

/// `master` of a vehicle nobody drives.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:6431–6431
const NO_MASTER: f64 = -1.0;

/// `incar` of a character on foot.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:6437–6437
const ON_FOOT: f64 = -1.0;

/// Case 559: the character whose index is `Math.floor` of variable A, if
/// alive, moves so that its toe lands at the middle of region
/// `Math.floor(B)`, with its own atoms (not its guns'), and the view with
/// it where it is the local player; the vehicles of kinds 5 and 6 it
/// drives lose their driver, and one it sits in makes it call `$eeМНl`,
/// which no script defines, and throw. A and B are the runner's locals,
/// floored in place; the index goes to the global `$Осрcр` and the
/// character to `mcc`. A character or region that does not exist throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:6389–6443
pub(crate) fn move_by_variable(
    game: &mut Game,
    (first, second): &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let name = crate::trigger::variables::name_of(first, 6390)?;
    let value = crate::trigger::variables::variable(game, &name, 6390)?;
    let index = js_floor(value.to_number(&game.state.level_variables.arrays));
    let to = TargetValue::Number(js_floor(second.to_number()));
    game.state.action_loop_index = index;
    let at = slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(6393))?;
    let moved = game.world.mens.get(at).ok_or(Stop::Thrown(6393))?.clone();
    if moved.io {
        game.state.mcc = Some(Subject::Character(at));
        if moved.hea > 0.0 {
            move_alive_by_variable(game, at, &moved, &to)?;
        }
    }
    Ok(())
}

/// The living character of case 559 moves (actions.js:6398–6440).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:6398–6440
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
    let place = region(game, to, 6398)?;
    game.state.horizontal_contact =
        toe_horizontal - (place.position_horizontal + place.width / 2.0);
    let toe_vertical =
        element(&game.world.atoms.ay, moved.b_toe).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let place = region(game, to, 6399)?;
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
    let target = game.world.mens.get_mut(at).ok_or(Stop::Thrown(6420))?;
    target.position_horizontal -= horizontal;
    target.position_vertical -= vertical;
    let (first_kind, second_kind) = RIDDEN_KINDS;
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.vehiclestotal {
        let vehicle = slot(game.state.i4)
            .and_then(|index| game.world.vehicles.get_mut(index))
            .ok_or(Stop::Thrown(6425))?;
        if vehicle.io {
            if vehicle.master == moved.idd {
                if vehicle.typ == first_kind || vehicle.typ == second_kind {
                    vehicle.master = NO_MASTER;
                }
            }
        }
        game.state.i4 += 1.0;
    }
    let incar = game.world.mens.get(at).ok_or(Stop::Thrown(6437))?.incar;
    if incar != ON_FOOT {
        return Err(Stop::Thrown(6439));
    }
    Ok(())
}
