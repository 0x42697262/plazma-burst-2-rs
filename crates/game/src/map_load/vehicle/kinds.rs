//! The branch of `create_vehicle` for each kind: its name, health, atoms
//! and constraints. The constraint loops run on the global `i`
//! ([`State::loop_index`]), as the original's do, and the walker's on the
//! global `xx` as stiffness.
use crate::atom::{Vehicle, World, slot};
use crate::constraint::{Link, connect};
use crate::contact::State;
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::{ClipRef, VehicleRecord};
use crate::projectile::{PointShape, create_point};
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;
use core::f64::consts::PI;

/// The jeep's name.
const JEEP_NAME: &str = "Mobile r081-CS";

/// The walker's name.
const WALKER_NAME: &str = "Hound Walker-CS";

/// The life capsule's name.
const CAPSULE_NAME: &str = "Life-Capsule";

/// The empty name of a crate and a rope.
const NO_NAME: &str = "";

/// The drone's name.
const DRONE_NAME: &str = "Drone";

/// The label of a hand holder.
const HAND_HOLDER_LABEL: &str = "Hand holder";

/// The corvette's name.
const CORVETTE_NAME: &str = "Corvette";

/// Health of a hand holder.
const HAND_HOLDER_HEALTH: f64 = 70.0;

/// A rope's atoms, `"b_c"+i` for `i` from 0 to 9.
const ROPE_ATOMS: f64 = 10.0;

/// What a kind's branch works on: the simulation, the vehicle and its
/// clip record being made, and `of`, the atoms' owner.
#[derive(Debug)]
pub(crate) struct Assembly<'load> {
    /// The simulation globals.
    pub(crate) state: &'load mut State,
    /// The atoms and constraints.
    pub(crate) world: &'load mut World,
    /// The vehicle, `mcc`.
    pub(crate) vehicle: &'load mut Vehicle,
    /// What is written on its clip besides the vehicle.
    pub(crate) record: &'load mut VehicleRecord,
    /// The clip, for the events.
    pub(crate) clip: ClipRef,
    /// `of`: `owner_base_vehicles` plus the vehicle's index.
    pub(crate) owner: f64,
    /// The loader's events.
    pub(crate) events: &'load mut Vec<MapEvent>,
}

impl Assembly<'_> {
    /// `create_point(place, mcc.tox, mcc.toy, radius, round, material,
    /// of)`. A `tox` or `toy` still `undefined` is NaN to
    /// `create_point`'s `parseFloat`.
    fn point(
        &mut self,
        place: (f64, f64),
        (radius, round, material): (f64, bool, f64),
        line: Site,
    ) -> Result<f64, LoadError> {
        let shape = PointShape {
            speed_horizontal: self
                .record
                .tox
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER),
            speed_vertical: self
                .record
                .toy
                .unwrap_or(crate::script_value::UNDEFINED_NUMBER),
            radius,
            round,
            material,
            owner: self.owner,
        };
        create_point(self.state, self.world, place.0, place.1, shape)
            .ok_or(LoadError::Unrepresentable(line))
    }

    /// `connect(first, second, kind, length, stiffness)`.
    fn link(
        &mut self,
        (first, second): (Option<f64>, Option<f64>),
        (kind, length, stiffness): (f64, f64, f64),
        line: Site,
    ) -> Result<f64, LoadError> {
        let shape = Link {
            kind,
            length,
            stiffness,
        };
        connect(self.state, self.world, first, second, shape)
            .ok_or(LoadError::Unrepresentable(line))
    }

    /// `connect(first, second, 0, -1, 1)`, the stiff link of every kind
    /// but the walker.
    fn stiff(&mut self, pair: (Option<f64>, Option<f64>), line: Site) -> Result<f64, LoadError> {
        self.link(pair, (0.0, -1.0, 1.0), line)
    }

    /// `mcc.nick=mcc.gui.txt1.text=name`.
    fn name(&mut self, name: &str) {
        self.events.push(MapEvent::VehicleLabel {
            vehicle: self.clip,
            text: String::from(name),
        });
        self.record.nickname = String::from(name);
    }

    /// `mcc.carbody.scaleY=mcc.side`.
    fn flip_body(&mut self) {
        self.events.push(MapEvent::VehicleBodyScaled {
            vehicle: self.clip,
            scale: self.vehicle.side,
        });
    }

    /// `mcc.gui.visible=false`.
    fn hide_label(&mut self) {
        self.events.push(MapEvent::VehicleGuiHidden(self.clip));
    }

    /// `mcc[name].x` and `mcc[name].y` of a part clip.
    ///
    /// # Errors
    /// [`LoadError::Thrown`] at `line` where the clip has no such part:
    /// reading a property of `undefined` throws.
    fn part(&self, name: &str, line: Site) -> Result<(f64, f64), LoadError> {
        self.record
            .parts
            .iter()
            .find(|part| part.name == name)
            .map(|part| (part.position_horizontal, part.position_vertical))
            .ok_or(LoadError::Thrown(line))
    }

    /// `x`, `y` and `side` of the vehicle, which a branch reads after it
    /// has set them.
    fn place(&self) -> (f64, f64, f64) {
        (
            self.vehicle.position_horizontal,
            self.vehicle.position_vertical,
            self.vehicle.side,
        )
    }
}

/// The jeep, kind 0: two round wheels of material 4, `b_w1b` and
/// `b_w2b` the same atoms, three body atoms of material 5, and ten
/// constraints made twice. The wheels' places are the clip's `w1` and
/// `w2` part clips'.
///
/// # Errors
/// [`LoadError::Thrown`] where the clip has no `w1` or `w2`;
/// [`LoadError::Unrepresentable`] where an atom or constraint cannot be
/// made.
pub(crate) fn make_jeep(assembly: &mut Assembly<'_>) -> Result<(), LoadError> {
    assembly.name(JEEP_NAME);
    assembly.flip_body();
    assembly.vehicle.hea = 400.0;
    assembly.vehicle.hmax = 400.0;
    let (horizontal, vertical, side) = assembly.place();
    let wheel = (32.0, true, 4.0);
    let body = (35.0, false, 5.0);
    let corner = (40.0, false, 5.0);
    let wheel_w1 = assembly.part("w1", Site::MakeJeep1)?;
    assembly.vehicle.b_w1 = Some(assembly.point(
        (horizontal + wheel_w1.0 * side, vertical + wheel_w1.1),
        wheel,
        Site::MakeJeep1,
    )?);
    let wheel_w2 = assembly.part("w2", Site::MakeJeep2)?;
    assembly.vehicle.b_w2 = Some(assembly.point(
        (horizontal + wheel_w2.0 * side, vertical + wheel_w2.1),
        wheel,
        Site::MakeJeep2,
    )?);
    assembly.vehicle.b_w1b = assembly.vehicle.b_w1;
    assembly.vehicle.b_w2b = assembly.vehicle.b_w2;
    assembly.vehicle.b_c = Some(assembly.point((horizontal, vertical), body, Site::MakeJeep3)?);
    let wheel_w1 = assembly.part("w1", Site::MakeJeep4)?;
    assembly.vehicle.b_c2 = Some(assembly.point(
        (horizontal + wheel_w1.0 * side, vertical),
        corner,
        Site::MakeJeep4,
    )?);
    let wheel_w2 = assembly.part("w2", Site::MakeJeep5)?;
    assembly.vehicle.b_c3 = Some(assembly.point(
        (
            horizontal + (wheel_w2.0 / 2.0 + 10.0) * side,
            vertical + 20.0,
        ),
        corner,
        Site::MakeJeep5,
    )?);
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < 2.0 {
        let vehicle = &*assembly.vehicle;
        let pairs = [
            ((vehicle.b_w1, vehicle.b_w2), Site::MakeJeep6),
            ((vehicle.b_c, vehicle.b_w1), Site::MakeJeep7),
            ((vehicle.b_c, vehicle.b_w2), Site::MakeJeep8),
            ((vehicle.b_c, vehicle.b_c2), Site::MakeJeep9),
            ((vehicle.b_w1, vehicle.b_c2), Site::MakeJeep10),
            ((vehicle.b_w2, vehicle.b_c2), Site::MakeJeep11),
            ((vehicle.b_c, vehicle.b_c3), Site::MakeJeep12),
            ((vehicle.b_w1, vehicle.b_c3), Site::MakeJeep13),
            ((vehicle.b_w2, vehicle.b_c3), Site::MakeJeep14),
            ((vehicle.b_c2, vehicle.b_c3), Site::MakeJeep15),
        ];
        for (pair, line) in pairs {
            assembly.vehicle.ch_cross = assembly.stiff(pair, line)?;
        }
        assembly.state.loop_index += 1.0;
    }
    Ok(())
}

/// The walker, kind 1: its state, three hip atoms, two feet and two
/// knees, the hips' and legs' constraints with the global `xx` (set to
/// 1) as stiffness, made twice, the feet's link, and its leg clips.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where an atom or constraint cannot be
/// made.
pub(crate) fn make_walker(assembly: &mut Assembly<'_>) -> Result<(), LoadError> {
    assembly.name(WALKER_NAME);
    assembly.vehicle.hea = 300.0;
    assembly.vehicle.hmax = 300.0;
    assembly.vehicle.move_state = 0.0;
    assembly.vehicle.move_height = 0.0;
    assembly.vehicle.jump_state = 0.0;
    assembly.vehicle.jump_state2 = PI / 2.0;
    assembly.vehicle.corpse_h = 80.0;
    assembly.vehicle.deadtim = 0.0;
    let (horizontal, vertical, side) = assembly.place();
    assembly.vehicle.b_p1 = Some(assembly.point(
        (horizontal + 0.0 * side, vertical),
        (45.0, false, 5.0),
        Site::MakeWalker1,
    )?);
    assembly.vehicle.b_p2 = Some(assembly.point(
        (horizontal + 62.0 * side, vertical),
        (50.0, false, 5.0),
        Site::MakeWalker2,
    )?);
    assembly.vehicle.b_p3 = Some(assembly.point(
        (horizontal + 0.0 * side, vertical - 50.0),
        (50.0, false, 5.0),
        Site::MakeWalker3,
    )?);
    assembly.vehicle.b_w1 = Some(assembly.point(
        (horizontal + 5.0 * side, vertical + 210.0),
        (30.0, false, 6.0),
        Site::MakeWalker4,
    )?);
    assembly.vehicle.b_w2 = Some(assembly.point(
        (horizontal - 5.0 * side, vertical + 210.0),
        (30.0, false, 6.0),
        Site::MakeWalker5,
    )?);
    assembly.vehicle.b_w1b = Some(assembly.point(
        (horizontal + 2.5 * side, vertical + 210.0 / 2.0),
        (40.0, false, 5.0),
        Site::MakeWalker6,
    )?);
    assembly.vehicle.b_w2b = Some(assembly.point(
        (horizontal - 2.5 * side, vertical + 210.0 / 2.0),
        (40.0, false, 5.0),
        Site::MakeWalker7,
    )?);
    assembly.state.xx = 1.0;
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < 2.0 {
        let vehicle = &*assembly.vehicle;
        let crossings = [
            ((vehicle.b_p1, vehicle.b_p2), (0.0, -1.0), Site::MakeWalker8),
            ((vehicle.b_p2, vehicle.b_p3), (0.0, -1.0), Site::MakeWalker9),
            (
                (vehicle.b_p1, vehicle.b_p3),
                (0.0, -1.0),
                Site::MakeWalker10,
            ),
            (
                (vehicle.b_p1, vehicle.b_w1),
                (2.0, 180.0),
                Site::MakeWalker11,
            ),
            (
                (vehicle.b_p1, vehicle.b_w2),
                (2.0, 180.0),
                Site::MakeWalker12,
            ),
            (
                (vehicle.b_p1, vehicle.b_w1),
                (1.0, 40.0),
                Site::MakeWalker13,
            ),
            (
                (vehicle.b_p1, vehicle.b_w2),
                (1.0, 40.0),
                Site::MakeWalker14,
            ),
            (
                (vehicle.b_p3, vehicle.b_w1),
                (1.0, 110.0),
                Site::MakeWalker15,
            ),
            (
                (vehicle.b_p3, vehicle.b_w2),
                (1.0, 110.0),
                Site::MakeWalker16,
            ),
            (
                (vehicle.b_p2, vehicle.b_w1),
                (1.0, 130.0),
                Site::MakeWalker17,
            ),
            (
                (vehicle.b_p2, vehicle.b_w2),
                (1.0, 130.0),
                Site::MakeWalker18,
            ),
        ];
        for (pair, (kind, length), line) in crossings {
            let stiffness = assembly.state.xx;
            assembly.vehicle.ch_cross = assembly.link(pair, (kind, length, stiffness), line)?;
        }
        let leg = (0.0, 210.0 / 2.0, 0.1);
        let pair = (assembly.vehicle.b_p1, assembly.vehicle.b_w1b);
        assembly.vehicle.ch_legs[0] = assembly.link(pair, leg, Site::MakeWalker19)?;
        let pair = (assembly.vehicle.b_w1, assembly.vehicle.b_w1b);
        assembly.vehicle.ch_legs[1] = assembly.link(pair, leg, Site::MakeWalker20)?;
        let pair = (assembly.vehicle.b_p1, assembly.vehicle.b_w2b);
        assembly.vehicle.ch_legs[2] = assembly.link(pair, leg, Site::MakeWalker21)?;
        let pair = (assembly.vehicle.b_w2, assembly.vehicle.b_w2b);
        assembly.vehicle.ch_legs[3] = assembly.link(pair, leg, Site::MakeWalker22)?;
        assembly.state.loop_index += 1.0;
    }
    let pair = (assembly.vehicle.b_w1, assembly.vehicle.b_w2);
    let stiffness = assembly.state.xx;
    assembly.vehicle.ch_cross2 =
        assembly.link(pair, (2.0, 150.0, stiffness), Site::MakeWalker23)?;
    for part in &mut assembly.record.parts {
        if part.name == "leg1" || part.name == "leg2" {
            part.position_horizontal = 0.0;
            part.position_vertical = 0.0;
        }
    }
    assembly.events.push(MapEvent::WalkerLegsPlaced {
        vehicle: assembly.clip,
        side: assembly.vehicle.side,
    });
    assembly.flip_body();
    Ok(())
}

/// The life capsule, kind 2: facing right, two sets of four corner
/// atoms of material 7, their edges made twice and the eight links
/// `ch_t0` to `ch_t7` between and across them.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where an atom or constraint cannot be
/// made.
pub(crate) fn make_capsule(assembly: &mut Assembly<'_>) -> Result<(), LoadError> {
    assembly.name(CAPSULE_NAME);
    assembly.vehicle.side = 1.0;
    assembly.vehicle.hea = 10.0;
    assembly.vehicle.hmax = 10.0;
    let (horizontal, vertical, _) = assembly.place();
    let shape = (10.0, false, 7.0);
    let left = horizontal - 16.4;
    let right = horizontal + 16.4;
    let top = vertical - 53.6;
    let bottom = vertical + 53.6;
    let left_top = Some(assembly.point((left, top), shape, Site::MakeCapsule1)?);
    assembly.vehicle.corners[0] = left_top;
    let right_top = Some(assembly.point((right, top), shape, Site::MakeCapsule2)?);
    assembly.vehicle.corners[1] = right_top;
    let left_bottom = Some(assembly.point((left, bottom), shape, Site::MakeCapsule3)?);
    assembly.vehicle.corners[2] = left_bottom;
    let right_bottom = Some(assembly.point((right, bottom), shape, Site::MakeCapsule4)?);
    assembly.vehicle.corners[3] = right_bottom;
    assembly.vehicle.corners2[0] = Some(assembly.point((left, top), shape, Site::MakeCapsule5)?);
    assembly.vehicle.corners2[1] = Some(assembly.point((right, top), shape, Site::MakeCapsule6)?);
    assembly.vehicle.corners2[2] =
        Some(assembly.point((left, bottom), shape, Site::MakeCapsule7)?);
    assembly.vehicle.corners2[3] =
        Some(assembly.point((right, bottom), shape, Site::MakeCapsule8)?);
    let [left_top2, right_top2, left_bottom2, right_bottom2] = assembly.vehicle.corners2;
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < 2.0 {
        let pairs = [
            ((left_top, right_top), Site::MakeCapsule9),
            ((left_bottom, right_bottom), Site::MakeCapsule10),
            ((left_top2, left_bottom2), Site::MakeCapsule11),
            ((right_top2, right_bottom2), Site::MakeCapsule12),
        ];
        for (pair, line) in pairs {
            assembly.vehicle.ch_cross = assembly.stiff(pair, line)?;
        }
        assembly.state.loop_index += 1.0;
    }
    let links = [
        ((left_top, left_top2), Site::MakeCapsule13),
        ((right_top, right_top2), Site::MakeCapsule14),
        ((left_bottom, left_bottom2), Site::MakeCapsule15),
        ((right_bottom, right_bottom2), Site::MakeCapsule16),
        ((left_top, right_bottom), Site::MakeCapsule17),
        ((right_top, left_bottom), Site::MakeCapsule18),
        ((left_top2, right_bottom2), Site::MakeCapsule19),
        ((right_top2, left_bottom2), Site::MakeCapsule20),
    ];
    for (number, (pair, line)) in links.into_iter().enumerate() {
        let made = assembly.stiff(pair, line)?;
        let link = assembly
            .vehicle
            .ch_t
            .get_mut(number)
            .ok_or(LoadError::Unrepresentable(line))?;
        *link = made;
    }
    Ok(())
}

/// The crate, kind 3: frame 1, whose frame logic hides its pieces, no
/// name or label, four corner atoms and a center atom of material 9,
/// and ten links, two of them repeated.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where an atom or constraint cannot be
/// made.
pub(crate) fn make_crate(assembly: &mut Assembly<'_>) -> Result<(), LoadError> {
    assembly.vehicle.current_frame = 1.0;
    for piece in &mut assembly.vehicle.debris {
        piece.visible = false;
    }
    assembly.vehicle.hea = 20.0;
    assembly.vehicle.hmax = 20.0;
    assembly.vehicle.side = 1.0;
    assembly.vehicle.grabtim = 10.0;
    assembly.name(NO_NAME);
    assembly.hide_label();
    let (horizontal, vertical, _) = assembly.place();
    let shape = (10.0, false, 9.0);
    let left_top = Some(assembly.point(
        (horizontal - 20.0, vertical - 20.0),
        shape,
        Site::MakeCrate1,
    )?);
    assembly.vehicle.corners[0] = left_top;
    let right_top = Some(assembly.point(
        (horizontal + 20.0, vertical - 20.0),
        shape,
        Site::MakeCrate2,
    )?);
    assembly.vehicle.corners[1] = right_top;
    let left_bottom = Some(assembly.point(
        (horizontal - 20.0, vertical + 20.0),
        shape,
        Site::MakeCrate3,
    )?);
    assembly.vehicle.corners[2] = left_bottom;
    let right_bottom = Some(assembly.point(
        (horizontal + 20.0, vertical + 20.0),
        shape,
        Site::MakeCrate4,
    )?);
    assembly.vehicle.corners[3] = right_bottom;
    let body =
        Some(assembly.point((horizontal, vertical), (25.0, false, 9.0), Site::MakeCrate5)?);
    assembly.vehicle.b_c = body;
    let pairs = [
        ((left_top, right_top), Site::MakeCrate6),
        ((left_bottom, right_bottom), Site::MakeCrate7),
        ((left_top, left_bottom), Site::MakeCrate8),
        ((right_top, right_bottom), Site::MakeCrate9),
        ((left_top, right_bottom), Site::MakeCrate10),
        ((right_top, left_bottom), Site::MakeCrate11),
        ((left_top, body), Site::MakeCrate12),
        ((left_bottom, body), Site::MakeCrate13),
        ((left_top, body), Site::MakeCrate14),
        ((right_top, body), Site::MakeCrate15),
    ];
    for (pair, line) in pairs {
        assembly.vehicle.ch_cross = assembly.stiff(pair, line)?;
    }
    Ok(())
}

/// The drone, kind 4: an ecosystem flag, four atoms of material 7 and
/// six links, whose indices are not kept.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where an atom or constraint cannot be
/// made.
pub(crate) fn make_drone(assembly: &mut Assembly<'_>) -> Result<(), LoadError> {
    assembly.name(DRONE_NAME);
    assembly.vehicle.ecosystem = true;
    assembly.flip_body();
    assembly.vehicle.hea = 100.0;
    assembly.vehicle.hmax = 100.0;
    let (horizontal, vertical, side) = assembly.place();
    let large = (10.0, false, 7.0);
    let small = (3.0, false, 7.0);
    assembly.vehicle.b_c = Some(assembly.point((horizontal, vertical), large, Site::MakeDrone1)?);
    assembly.vehicle.b_c1 = Some(assembly.point(
        (horizontal + 15.0 * side, vertical),
        large,
        Site::MakeDrone2,
    )?);
    assembly.vehicle.b_c2 =
        Some(assembly.point((horizontal, vertical + 17.0), small, Site::MakeDrone3)?);
    assembly.vehicle.b_c3 = Some(assembly.point(
        (horizontal + 15.0 * side, vertical + 17.0),
        small,
        Site::MakeDrone4,
    )?);
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < 1.0 {
        let vehicle = &*assembly.vehicle;
        let pairs = [
            ((vehicle.b_c, vehicle.b_c1), Site::MakeDrone5),
            ((vehicle.b_c, vehicle.b_c2), Site::MakeDrone6),
            ((vehicle.b_c, vehicle.b_c3), Site::MakeDrone7),
            ((vehicle.b_c1, vehicle.b_c2), Site::MakeDrone8),
            ((vehicle.b_c1, vehicle.b_c3), Site::MakeDrone9),
            ((vehicle.b_c2, vehicle.b_c3), Site::MakeDrone10),
        ];
        for (pair, line) in pairs {
            assembly.stiff(pair, line)?;
        }
        assembly.state.loop_index += 1.0;
    }
    Ok(())
}

/// The rope, kind 5: no name or label, ten atoms `b_c0` to `b_c9` of
/// radius 0 and material 4, 20 apart downward, and links to the next
/// and the one after, made from both ends.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where an atom or constraint cannot be
/// made.
pub(crate) fn make_rope(assembly: &mut Assembly<'_>) -> Result<(), LoadError> {
    assembly.vehicle.hea = 70.0;
    assembly.vehicle.hmax = 70.0;
    assembly.name(NO_NAME);
    assembly.hide_label();
    assembly.vehicle.resttim = 0.0;
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < ROPE_ATOMS {
        let (horizontal, vertical, _) = assembly.place();
        let index = assembly.state.loop_index;
        let made = assembly.point(
            (horizontal, vertical + 20.0 * index),
            (0.0, false, 4.0),
            Site::MakeRope1,
        )?;
        *rope_atom_mut(assembly.vehicle, index)
            .ok_or(LoadError::Unrepresentable(Site::MakeRope1))? = Some(made);
        assembly.state.loop_index += 1.0;
    }
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < ROPE_ATOMS {
        let index = assembly.state.loop_index;
        if index + 1.0 < 10.0 {
            rope_link(assembly, (index, index + 1.0), Site::MakeRope2)?;
        }
        if index + 2.0 < 10.0 {
            rope_link(assembly, (index, index + 2.0), Site::MakeRope3)?;
        }
        if 9.0 - index - 1.0 > 0.0 {
            rope_link(assembly, (9.0 - index, 9.0 - index - 1.0), Site::MakeRope4)?;
        }
        if 9.0 - index - 2.0 > 0.0 {
            rope_link(assembly, (9.0 - index, 9.0 - index - 2.0), Site::MakeRope5)?;
        }
        assembly.state.loop_index += 1.0;
    }
    Ok(())
}

/// `connect(mcc["b_c"+first], mcc["b_c"+second], 0, -1, 1)`.
fn rope_link(
    assembly: &mut Assembly<'_>,
    (first, second): (f64, f64),
    line: Site,
) -> Result<(), LoadError> {
    let first_atom = rope_atom(assembly.vehicle, first).ok_or(LoadError::Unrepresentable(line))?;
    let second_atom =
        rope_atom(assembly.vehicle, second).ok_or(LoadError::Unrepresentable(line))?;
    assembly.stiff((first_atom, second_atom), line)?;
    Ok(())
}

/// `mcc["b_c"+index]` for `index` from 0 to 9: `b_c1` to `b_c3` are
/// the atoms the other kinds name, the rest
/// [`Vehicle::rope_atoms`]; `None` for another key, and the inner
/// `None` for `undefined`.
#[expect(
    clippy::option_option,
    reason = "The outer `None` is a missing object, the inner the original's `undefined`"
)]
fn rope_atom(vehicle: &Vehicle, index: f64) -> Option<Option<f64>> {
    let [first, fifth, sixth, seventh, eighth, ninth, tenth] = vehicle.rope_atoms;
    match slot(index)? {
        0 => Some(first),
        1 => Some(vehicle.b_c1),
        2 => Some(vehicle.b_c2),
        3 => Some(vehicle.b_c3),
        4 => Some(fifth),
        5 => Some(sixth),
        6 => Some(seventh),
        7 => Some(eighth),
        8 => Some(ninth),
        9 => Some(tenth),
        _ => None,
    }
}

/// `mcc["b_c"+index]` to assign, as [`rope_atom`].
fn rope_atom_mut(vehicle: &mut Vehicle, index: f64) -> Option<&mut Option<f64>> {
    let [first, fifth, sixth, seventh, eighth, ninth, tenth] = &mut vehicle.rope_atoms;
    match slot(index)? {
        0 => Some(first),
        1 => Some(&mut vehicle.b_c1),
        2 => Some(&mut vehicle.b_c2),
        3 => Some(&mut vehicle.b_c3),
        4 => Some(fifth),
        5 => Some(sixth),
        6 => Some(seventh),
        7 => Some(eighth),
        8 => Some(ninth),
        9 => Some(tenth),
        _ => None,
    }
}

/// The hand holder, kind 6: its health, no door, its marker hidden
/// without hints, its label set and hidden, and no rest.
pub(crate) fn make_hand_holder(assembly: &mut Assembly<'_>) {
    assembly.vehicle.hea = HAND_HOLDER_HEALTH;
    assembly.vehicle.hmax = HAND_HOLDER_HEALTH;
    assembly.vehicle.attached = -1.0;
    if !assembly.state.hints {
        assembly
            .events
            .push(MapEvent::VehicleOriginHidden(assembly.clip));
    }
    assembly.events.push(MapEvent::VehicleLabel {
        vehicle: assembly.clip,
        text: String::from(HAND_HOLDER_LABEL),
    });
    assembly.hide_label();
    assembly.vehicle.resttim = 0.0;
}

/// The corvette, kind 7: an ecosystem flag, four atoms of radius 36 and
/// material 4, and six links.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where an atom or constraint cannot be
/// made.
pub(crate) fn make_corvette(assembly: &mut Assembly<'_>) -> Result<(), LoadError> {
    assembly.name(CORVETTE_NAME);
    assembly.vehicle.ecosystem = true;
    assembly.flip_body();
    assembly.vehicle.hea = 100.0;
    assembly.vehicle.hmax = 100.0;
    let (horizontal, vertical, side) = assembly.place();
    let shape = (36.0, false, 4.0);
    assembly.vehicle.b_c =
        Some(assembly.point((horizontal, vertical), shape, Site::MakeCorvette1)?);
    assembly.vehicle.b_c1 = Some(assembly.point(
        (horizontal + 90.0 * side, vertical),
        shape,
        Site::MakeCorvette2,
    )?);
    assembly.vehicle.b_c2 =
        Some(assembly.point((horizontal, vertical + 26.0), shape, Site::MakeCorvette3)?);
    assembly.vehicle.b_c3 = Some(assembly.point(
        (horizontal + 90.0 * side, vertical + 26.0),
        shape,
        Site::MakeCorvette4,
    )?);
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < 1.0 {
        let vehicle = &*assembly.vehicle;
        let pairs = [
            ((vehicle.b_c, vehicle.b_c1), Site::MakeCorvette5),
            ((vehicle.b_c, vehicle.b_c2), Site::MakeCorvette6),
            ((vehicle.b_c, vehicle.b_c3), Site::MakeCorvette7),
            ((vehicle.b_c1, vehicle.b_c2), Site::MakeCorvette8),
            ((vehicle.b_c1, vehicle.b_c3), Site::MakeCorvette9),
            ((vehicle.b_c2, vehicle.b_c3), Site::MakeCorvette10),
        ];
        for (pair, line) in pairs {
            assembly.vehicle.ch_cross = assembly.stiff(pair, line)?;
        }
        assembly.state.loop_index += 1.0;
    }
    Ok(())
}
