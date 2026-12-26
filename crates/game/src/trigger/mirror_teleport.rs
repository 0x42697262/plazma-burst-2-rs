//! The action that moves a character to a region turned around: its toe
//! lands at the region's middle, it and its atoms face and move the other
//! way.
use crate::atom::{element, slot};
use crate::contact::{Event, Player, Subject};
use crate::site::Site;
use crate::trigger::characters::region;
use crate::trigger::region_teleport::{AtomSites, show_teleport, subtract};
use crate::trigger::target::TargetValue;
use crate::trigger::variables::variable_of;
use crate::trigger::{Game, Stop};
use pb2_js_number::js_floor;

/// The vehicle kinds whose driver the move takes away.
const RIDDEN_KINDS: (f64, f64) = (5.0, 6.0);

/// `master` of a vehicle nobody drives.
const NO_MASTER: f64 = -1.0;

/// `incar` of a character on foot.
const ON_FOOT: f64 = -1.0;

/// The keyed stores of case 557 into the atom arrays.
const MIRROR_ATOM_SITES: AtomSites = AtomSites {
    horizontal: Site::MirrorAtom1,
    vertical: Site::MirrorAtom2,
    last_horizontal: Site::MirrorAtom3,
    last_vertical: Site::MirrorAtom4,
    speed: Some(Site::MirrorAtom5),
};

/// Case 557: as case 558, the character `to_int` of variable A, if alive,
/// moves so that its toe lands at the middle of region `to_int(B)`, with
/// its own atoms, whose horizontal speed `atox` reverses, and the view
/// with it where it is the local player; the teleport effect shows where
/// it was and where it lands, and between them its own `tox` and `side`
/// change sign. The vehicles of kinds 5 and 6 it drives lose their
/// driver, and one it sits in makes it call `remove_vehicle`, which no
/// script defines, and throw. A and B are the runner's locals, floored in
/// place; the character goes to `mcc`, the offset to the globals `u` and
/// `v`, the loop index to `i4`. A character or region that does not exist
/// throws.
pub(crate) fn mirror_by_variable(
    game: &mut Game,
    (first, second): &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let value = variable_of(game, first, Site::MirrorByVariable1)?;
    let index = js_floor(value.to_number(&game.state.level_variables.arrays));
    let to = TargetValue::Number(js_floor(second.to_number()));
    let at = slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::MirrorByVariable2))?;
    let moved = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::MirrorByVariable2))?
        .clone();
    if moved.io {
        game.state.mcc = Some(Subject::Character(at));
        if moved.hea > 0.0 {
            mirror_alive(game, (index, at), &moved, &to)?;
        }
    }
    Ok(())
}

/// The living character of case 557 moves.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::nonminimal_bool,
    reason = "Keep the original comparisons, nested tests and condition"
)]
fn mirror_alive(
    game: &mut Game,
    (index, at): (f64, usize),
    moved: &Player,
    to: &TargetValue,
) -> Result<(), Stop> {
    let toe_horizontal =
        element(&game.world.atoms.ax, moved.b_toe).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let place = region(game, to, Site::MirrorAlive1)?;
    game.state.horizontal_contact =
        toe_horizontal - (place.position_horizontal + place.width / 2.0);
    let toe_vertical =
        element(&game.world.atoms.ay, moved.b_toe).unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let place = region(game, to, Site::MirrorAlive2)?;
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
    let sites = MIRROR_ATOM_SITES;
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
    show_teleport(game, at, Site::MirrorAlive3)?;
    let (horizontal, vertical) = (game.state.horizontal_contact, game.state.vertical_contact);
    let target = game
        .world
        .mens
        .get_mut(at)
        .ok_or(Stop::Thrown(Site::MirrorAlive4))?;
    target.position_horizontal -= horizontal;
    target.position_vertical -= vertical;
    target.tox = -target.tox;
    target.side = -target.side;
    show_teleport(game, at, Site::MirrorAlive5)?;
    let (first_kind, second_kind) = RIDDEN_KINDS;
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.vehiclestotal {
        let vehicle = slot(game.state.i4)
            .and_then(|found| game.world.vehicles.get_mut(found))
            .ok_or(Stop::Thrown(Site::MirrorAlive6))?;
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
        .ok_or(Stop::Thrown(Site::MirrorAlive7))?;
    if rider.incar_text.is_some() || rider.incar != ON_FOOT {
        return Err(Stop::Thrown(Site::MirrorAlive8));
    }
    Ok(())
}
