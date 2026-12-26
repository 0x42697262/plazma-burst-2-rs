//! Actions on what stands in a region: vehicles destroyed, characters'
//! horizontal speed turned, a barrel moved to a region's middle, and a
//! flow of drops there.
use crate::atom::slot;
use crate::site::Site;
use crate::trigger::characters::{is_inside, looped, region, standing_point};
use crate::trigger::target::{Side, TargetValue, parse_integer};
use crate::trigger::{Action, Game, Stop};

/// The factor case 56 multiplies the horizontal speed by.
const BOUNCE: f64 = -2.0;

/// Half the width of a barrel's atom square.
const HALF_WIDTH: f64 = 5.0;

/// Half the height of a barrel's atom square.
const HALF_HEIGHT: f64 = 13.0;

/// The effect kind of case 283's drops, blood.
const BLOOD_KIND: f64 = 0.0;

/// Drops case 283 makes.
const DROPS: f64 = 2.0;

/// Case 12: every vehicle with health inside region A is destroyed, its
/// health 0. Both targets are converted and written back; the loop index
/// is the global `action_loop_index`. A region that does not exist throws
/// once a vehicle has health.
pub(crate) fn destroy_vehicles_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(
        game.level,
        action,
        Side::First,
        Site::DestroyVehiclesInRegion1,
    )?;
    parse_integer(
        game.level,
        action,
        Side::Second,
        Site::DestroyVehiclesInRegion2,
    )?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.vehiclestotal {
        let vehicle = slot(game.state.action_loop_index)
            .and_then(|at| game.world.vehicles.get(at))
            .ok_or(Stop::Thrown(Site::DestroyVehiclesInRegion3))?;
        if vehicle.hea > 0.0 {
            let place = (vehicle.position_horizontal, vehicle.position_vertical);
            let area = region(game, &first, Site::DestroyVehiclesInRegion4)?;
            if is_inside(place.0, place.1, &area) {
                slot(game.state.action_loop_index)
                    .and_then(|at| game.world.vehicles.get_mut(at))
                    .ok_or(Stop::Thrown(Site::DestroyVehiclesInRegion5))?
                    .hea = 0.0;
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// Case 56: every character in play standing in region B has its
/// horizontal speed `tox` doubled and turned, `*=-2`; one down on the
/// floor is tested by its toe. Both targets are converted and written
/// back; the loop index is the global `action_loop_index`.
pub(crate) fn turn_back_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    parse_integer(game.level, action, Side::First, Site::TurnBackInRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::TurnBackInRegion2)?;
    game.state.action_loop_index = 0.0;
    while game.state.action_loop_index < game.state.playerstotal {
        let current = looped(game.state, &mut game.world.mens, Site::TurnBackInRegion3)?.clone();
        if current.io {
            let (horizontal, vertical, is_standing) = standing_point(game, &current);
            let (test_line, write_line) = if is_standing {
                (Site::TurnBackInRegion4, Site::TurnBackInRegion5)
            } else {
                (Site::TurnBackInRegion6, Site::TurnBackInRegion7)
            };
            let place = region(game, &second, test_line)?;
            if is_inside(horizontal, vertical, &place) {
                looped(game.state, &mut game.world.mens, write_line)?.tox *= BOUNCE;
            }
        }
        game.state.action_loop_index += 1.0;
    }
    Ok(())
}

/// `list[atom]=value` for a barrel's atom, by the keyed store at `site`;
/// an atom index that is no index, which would add a property to the
/// array, is not translated.
fn store_atom(
    stores: &mut crate::double_elements::ElementStoreSites,
    list: &mut [f64],
    (atom, value): (f64, f64),
    site: Site,
) -> Result<(), Stop> {
    let element = slot(atom)
        .and_then(|at| list.get_mut(at))
        .ok_or(Stop::Untranslated(site))?;
    stores.store(site, element, value);
    Ok(())
}

/// The store of each corner atom of case 16, by array (`lax`, `lay`,
/// `ax`, `ay`, `atox`, `atoy`) and corner (left top, right top, right
/// bottom, left bottom): one line each.
const BARREL_ATOM_SITES: [[Site; 4]; 6] = [
    [
        Site::BarrelAtom1,
        Site::BarrelAtom2,
        Site::BarrelAtom3,
        Site::BarrelAtom4,
    ],
    [
        Site::BarrelAtom5,
        Site::BarrelAtom6,
        Site::BarrelAtom7,
        Site::BarrelAtom8,
    ],
    [
        Site::BarrelAtom9,
        Site::BarrelAtom10,
        Site::BarrelAtom11,
        Site::BarrelAtom12,
    ],
    [
        Site::BarrelAtom13,
        Site::BarrelAtom14,
        Site::BarrelAtom15,
        Site::BarrelAtom16,
    ],
    [
        Site::BarrelAtom17,
        Site::BarrelAtom18,
        Site::BarrelAtom19,
        Site::BarrelAtom20,
    ],
    [
        Site::BarrelAtom21,
        Site::BarrelAtom22,
        Site::BarrelAtom23,
        Site::BarrelAtom24,
    ],
];

/// Case 16: barrel A, the global `mcc`, with health, moves to the middle
/// of region B, and its four atoms to a 10 by 26 square around it, at
/// rest: their last places `lax`, `lay`, places `ax`, `ay` and speeds
/// `atox`, `atoy`. Both targets are converted and written back. A barrel
/// that does not exist throws where its health is read, a region where
/// its place is.
pub(crate) fn move_barrel_to_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::MoveBarrelToRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::MoveBarrelToRegion2)?;
    let at = first
        .slot()
        .filter(|at| game.world.barrels.get(*at).is_some());
    game.state.mcc = at.map(crate::contact::Subject::Barrel);
    let at = at.ok_or(Stop::Thrown(Site::MoveBarrelToRegion3))?;
    let health = game
        .world
        .barrels
        .get(at)
        .ok_or(Stop::Thrown(Site::MoveBarrelToRegion3))?
        .hea;
    if health > 0.0 {
        let place = region(game, &second, Site::MoveBarrelToRegion4)?;
        let barrel = game
            .world
            .barrels
            .get_mut(at)
            .ok_or(Stop::Thrown(Site::MoveBarrelToRegion4))?;
        barrel.position_horizontal = place.position_horizontal + place.width / 2.0;
        let place = region(game, &second, Site::MoveBarrelToRegion5)?;
        let barrel = game
            .world
            .barrels
            .get_mut(at)
            .ok_or(Stop::Thrown(Site::MoveBarrelToRegion5))?;
        barrel.position_vertical = place.position_vertical + place.height / 2.0;
        let barrel = game
            .world
            .barrels
            .get(at)
            .ok_or(Stop::Thrown(Site::MoveBarrelToRegion6))?
            .clone();
        let (horizontal, vertical) = (barrel.position_horizontal, barrel.position_vertical);
        let corners = [
            barrel.b_left_top,
            barrel.b_right_top,
            barrel.b_right_bottom,
            barrel.b_left_bottom,
        ];
        let across = [
            horizontal - HALF_WIDTH,
            horizontal + HALF_WIDTH,
            horizontal + HALF_WIDTH,
            horizontal - HALF_WIDTH,
        ];
        let down = [
            vertical - HALF_HEIGHT,
            vertical - HALF_HEIGHT,
            vertical + HALF_HEIGHT,
            vertical + HALF_HEIGHT,
        ];
        let stores = &mut game.state.element_store_sites;
        let atoms = &mut game.world.atoms;
        let [
            last_across,
            last_down,
            place_across,
            place_down,
            speed_across,
            speed_down,
        ] = BARREL_ATOM_SITES;
        for ((corner, value), site) in corners.iter().zip(across).zip(last_across) {
            store_atom(stores, &mut atoms.lax, (*corner, value), site)?;
        }
        for ((corner, value), site) in corners.iter().zip(down).zip(last_down) {
            store_atom(stores, &mut atoms.lay, (*corner, value), site)?;
        }
        for ((corner, value), site) in corners.iter().zip(across).zip(place_across) {
            store_atom(stores, &mut atoms.ax, (*corner, value), site)?;
        }
        for ((corner, value), site) in corners.iter().zip(down).zip(place_down) {
            store_atom(stores, &mut atoms.ay, (*corner, value), site)?;
        }
        for (corner, site) in corners.iter().zip(speed_across) {
            store_atom(stores, &mut atoms.atox, (*corner, 0.0), site)?;
        }
        for (corner, site) in corners.iter().zip(speed_down) {
            store_atom(stores, &mut atoms.atoy, (*corner, 0.0), site)?;
        }
    }
    Ok(())
}

/// Case 283: the effect color `effcolor` becomes A, then two drops of
/// blood flow from the middle of region B at rest (`flow_at`). Both
/// targets are converted and written back; a region that does not exist
/// throws.
pub(crate) fn flow_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::FlowInRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::FlowInRegion2)?;
    game.state.effcolor = match first {
        TargetValue::Number(number) => Some(number),
        TargetValue::Undefined => None,
        TargetValue::Text(_) | TargetValue::Method => {
            return Err(Stop::Untranslated(Site::FlowInRegion3));
        }
    };
    let place = region(game, &second, Site::FlowInRegion4)?;
    let origin = (
        place.position_horizontal + place.width / 2.0,
        place.position_vertical + place.height / 2.0,
    );
    crate::flow::flow_at(
        game.state,
        game.world,
        game.events,
        origin,
        BLOOD_KIND,
        (0.0, 0.0),
        DROPS,
        crate::flow::FlowSync::Quiet,
    )
    .ok_or(Stop::Untranslated(Site::FlowInRegion4))
}
