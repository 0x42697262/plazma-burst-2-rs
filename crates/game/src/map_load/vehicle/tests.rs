//! The first pass's `vehicle` element and `create_vehicle` for each kind,
//! checked against values worked out by hand.
use crate::atom::World;
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::attributes::Attributes;
use crate::map_load::events::MapEvent;
use crate::map_load::level::{ClipRef, Level};
use crate::map_load::vehicle::element::add_vehicle;
use crate::map_xml::{XmlError, read_xml};
use crate::site::Site;
use alloc::vec::Vec;

/// A fresh loader with arcade mode on, so `hpp` alone scales health.
fn loader() -> (State, World, Level) {
    let state = State {
        arcade_game_mode: true,
        owner_base_vehicles: 1000.0,
        ..State::default()
    };
    (state, World::default(), Level::default())
}

/// Run one `vehicle` element from its XML text.
fn run(
    xml: &str,
    loaded: &mut (State, World, Level),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let wrapped = alloc::format!("<r>{xml}</r>");
    let elements = read_xml(&wrapped).map_err(|_| LoadError::Xml(XmlError::NeverEnds))?;
    let element = elements
        .first()
        .ok_or(LoadError::Xml(XmlError::NeverEnds))?;
    let attributes = Attributes::of(element, crate::map_load::first_pass::ATTRIBUTES_LINE)?;
    let (state, world, level) = loaded;
    add_vehicle(state, world, level, &attributes, events)
}

fn bits(values: &[f64]) -> Vec<u64> {
    values.iter().map(|value| value.to_bits()).collect()
}

#[test]
fn jeep_makes_five_atoms_and_twenty_links() -> Result<(), LoadError> {
    let mut loaded = loader();
    let mut events = Vec::new();
    run(
        r#"<vehicle x="100" y="200" tox="1" toy="2" side="-1" model="veh_jeep" hpp="50"/>"#,
        &mut loaded,
        &mut events,
    )?;
    let (state, world, level) = &loaded;
    assert_eq!(state.vehiclestotal.to_bits(), 1.0_f64.to_bits());
    assert_eq!(state.atotal.to_bits(), 5.0_f64.to_bits());
    assert_eq!(world.chains.chtotal.to_bits(), 20.0_f64.to_bits());
    assert_eq!(state.loop_index.to_bits(), 2.0_f64.to_bits());
    let vehicle = world
        .vehicles
        .first()
        .ok_or(LoadError::Xml(XmlError::NeverEnds))?;
    assert_eq!(
        vehicle.hea.to_bits(),
        (400.0_f64 * (50.0 / 100.0)).to_bits()
    );
    assert_eq!((vehicle.b_w1, vehicle.b_w2), (Some(0.0), Some(1.0)));
    assert_eq!(vehicle.b_w1b, vehicle.b_w1);
    assert_eq!(vehicle.ch_cross.to_bits(), 19.0_f64.to_bits());
    let side = -1.0_f64;
    assert_eq!(
        bits(&world.atoms.ax),
        bits(&[
            100.0 + -51.1 * side,
            100.0 + 90.1 * side,
            100.0,
            100.0 + -51.1 * side,
            100.0 + (90.1 / 2.0 + 10.0) * side,
        ])
    );
    assert_eq!(bits(&world.atoms.atox), bits(&[1.0; 5]));
    assert_eq!(bits(&world.atoms.aof), bits(&[1000.0; 5]));
    let record = level
        .vehicles
        .first()
        .ok_or(LoadError::Xml(XmlError::NeverEnds))?;
    assert_eq!(record.nickname, "Mobile r081-CS");
    assert_eq!(record.tox, Some(1.0));
    assert_eq!(state.mc, ClipRef::Vehicle(0));
    Ok(())
}

#[test]
fn rope_links_its_ten_atoms_from_both_ends() -> Result<(), LoadError> {
    let mut loaded = loader();
    let mut events = Vec::new();
    run(
        r#"<vehicle x="0" y="0" tox="0" toy="0" side="1" model="veh_rope" hpp="100"/>"#,
        &mut loaded,
        &mut events,
    )?;
    let (state, world, _) = &loaded;
    assert_eq!(state.atotal.to_bits(), 10.0_f64.to_bits());
    assert_eq!(world.chains.chtotal.to_bits(), 32.0_f64.to_bits());
    assert_eq!(state.loop_index.to_bits(), 10.0_f64.to_bits());
    assert_eq!(
        bits(&world.chains.ch_p),
        bits(&[
            0.0, 0.0, 9.0, 9.0, 1.0, 1.0, 8.0, 8.0, 2.0, 2.0, 7.0, 7.0, 3.0, 3.0, 6.0, 6.0, 4.0,
            4.0, 5.0, 5.0, 5.0, 5.0, 4.0, 4.0, 6.0, 6.0, 3.0, 3.0, 7.0, 7.0, 2.0, 8.0,
        ])
    );
    let vehicle = world
        .vehicles
        .first()
        .ok_or(LoadError::Xml(XmlError::NeverEnds))?;
    let [_, .., tenth] = vehicle.rope_atoms;
    assert_eq!(tenth, Some(9.0));
    assert_eq!(vehicle.resttim.to_bits(), 0.0_f64.to_bits());
    Ok(())
}

#[test]
fn crate_draws_forty_numbers_and_hides_its_pieces() -> Result<(), LoadError> {
    let mut loaded = loader();
    loaded.0.draws = core::iter::repeat_n(0.75, 40).collect();
    let mut events = Vec::new();
    run(
        r#"<vehicle x="0" y="0" tox="0" toy="0" side="-1" model="veh_crate" hpp="100"/>"#,
        &mut loaded,
        &mut events,
    )?;
    let (state, world, level) = &loaded;
    assert!(state.draws.is_empty());
    assert_eq!(state.atotal.to_bits(), 5.0_f64.to_bits());
    assert_eq!(world.chains.chtotal.to_bits(), 10.0_f64.to_bits());
    let record = level
        .vehicles
        .first()
        .ok_or(LoadError::Xml(XmlError::NeverEnds))?;
    assert_eq!(bits(&record.crate_piece_frames), bits(&[3.0; 10]));
    let vehicle = world
        .vehicles
        .first()
        .ok_or(LoadError::Xml(XmlError::NeverEnds))?;
    assert_eq!(vehicle.current_frame.to_bits(), 1.0_f64.to_bits());
    assert_eq!(vehicle.debris_count.to_bits(), 10.0_f64.to_bits());
    assert_eq!(vehicle.debris.len(), 10);
    assert!(vehicle.debris_atoms.is_empty());
    assert_eq!(vehicle.corners.map(|corner| corner.is_some()), [true; 4]);
    for piece in &vehicle.debris {
        assert!(!piece.visible);
        assert_eq!(piece.position_horizontal.to_bits(), 15.0_f64.to_bits());
        assert_eq!(piece.rotation.to_bits(), 270.0_f64.to_bits());
        assert_eq!(piece.alpha.to_bits(), 1.0_f64.to_bits());
    }
    assert_eq!(vehicle.side.to_bits(), 1.0_f64.to_bits());
    assert_eq!(vehicle.grabtim.to_bits(), 10.0_f64.to_bits());
    Ok(())
}

#[test]
fn walker_capsule_drone_and_corvette_counts() -> Result<(), LoadError> {
    for (model, atoms, links) in [
        ("veh_walker", 7.0, 31.0),
        ("veh_capsule", 8.0, 16.0),
        ("veh_drone", 4.0, 6.0),
        ("veh_corvette", 4.0, 6.0),
    ] {
        let mut loaded = loader();
        let mut events = Vec::new();
        let xml = alloc::format!(
            r#"<vehicle x="0" y="0" tox="0" toy="0" side="1" model="{model}" hpp="100"/>"#
        );
        run(&xml, &mut loaded, &mut events)?;
        let (state, world, _) = &loaded;
        assert_eq!(state.atotal.to_bits(), f64::to_bits(atoms), "{model}");
        assert_eq!(
            world.chains.chtotal.to_bits(),
            f64::to_bits(links),
            "{model}"
        );
    }
    Ok(())
}

#[test]
fn corvette_loses_three_quarters_with_low_health() -> Result<(), LoadError> {
    let mut loaded = loader();
    loaded.0.arcade_game_mode = false;
    loaded.0.low_hps = true;
    let mut events = Vec::new();
    run(
        r#"<vehicle x="0" y="0" tox="0" toy="0" side="1" model="veh_corvette" hpp="400"/>"#,
        &mut loaded,
        &mut events,
    )?;
    let vehicle = loaded
        .1
        .vehicles
        .first()
        .ok_or(LoadError::Xml(XmlError::NeverEnds))?;
    let expected = 100.0_f64 * (400.0 / 100.0) * 0.25 * 0.25;
    assert_eq!(vehicle.hea.to_bits(), expected.to_bits());
    assert!(vehicle.ecosystem);
    Ok(())
}

#[test]
fn unknown_model_throws_or_stops() {
    let mut loaded = loader();
    let mut events = Vec::new();
    let xml = r#"<vehicle x="0" y="0" model="veh_tank"/>"#;
    assert_eq!(
        run(xml, &mut loaded, &mut events),
        Err(LoadError::Thrown(Site::AddBarrel1))
    );
    loaded.0.mc = ClipRef::Door(0);
    assert_eq!(
        run(xml, &mut loaded, &mut events),
        Err(LoadError::Untranslated(Site::AddVehicle1))
    );
}
