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
use alloc::string::String;
use alloc::vec::Vec;
use core::f64::consts::PI;

/// The jeep's name.
///
/// Original: `$рAOOH`, game/_strings.js
const JEEP_NAME: &str = "Mobile r081-CS";

/// The walker's name.
///
/// Original: `$Оеllo`, game/_strings.js
const WALKER_NAME: &str = "Hound Walker-CS";

/// The life capsule's name.
///
/// Original: `$lTМMр`, game/_strings.js
const CAPSULE_NAME: &str = "Life-Capsule";

/// The empty name of a crate and a rope.
///
/// Original: `$Аcle`, game/_strings.js
const NO_NAME: &str = "";

/// The drone's name.
///
/// Original: `$оeсАc`, game/_strings.js
const DRONE_NAME: &str = "Drone";

/// The label of a hand holder.
///
/// Original: `$0HНoA`, game/_strings.js
const HAND_HOLDER_LABEL: &str = "Hand holder";

/// The corvette's name.
///
/// Original: `$рcHрe`, game/_strings.js
const CORVETTE_NAME: &str = "Corvette";

/// Health of a hand holder.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15458–15458
const HAND_HOLDER_HEALTH: f64 = 70.0;

/// A rope's atoms, `"b_c"+i` for `i` from 0 to 9.
///
/// Original: literal in `$lTHМTM`, game/scripts/frame2.js:15418–15418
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
    /// `of`: `owner_base_vehicles` plus the vehicle's index (15181).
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
        line: u32,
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
        line: u32,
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
    fn stiff(&mut self, pair: (Option<f64>, Option<f64>), line: u32) -> Result<f64, LoadError> {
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
    fn part(&self, name: &str, line: u32) -> Result<(f64, f64), LoadError> {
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
///
/// Original: `$lTHМTM`, game/scripts/frame2.js:15183–15222
pub(crate) fn make_jeep(assembly: &mut Assembly<'_>) -> Result<(), LoadError> {
    assembly.name(JEEP_NAME);
    assembly.flip_body();
    assembly.vehicle.hea = 400.0;
    assembly.vehicle.hmax = 400.0;
    let (horizontal, vertical, side) = assembly.place();
    let wheel = (32.0, true, 4.0);
    let body = (35.0, false, 5.0);
    let corner = (40.0, false, 5.0);
    let wheel_w1 = assembly.part("w1", 15192)?;
    assembly.vehicle.b_w1 = Some(assembly.point(
        (horizontal + wheel_w1.0 * side, vertical + wheel_w1.1),
        wheel,
        15192,
    )?);
    let wheel_w2 = assembly.part("w2", 15193)?;
    assembly.vehicle.b_w2 = Some(assembly.point(
        (horizontal + wheel_w2.0 * side, vertical + wheel_w2.1),
        wheel,
        15193,
    )?);
    assembly.vehicle.b_w1b = assembly.vehicle.b_w1;
    assembly.vehicle.b_w2b = assembly.vehicle.b_w2;
    assembly.vehicle.b_c = Some(assembly.point((horizontal, vertical), body, 15198)?);
    let wheel_w1 = assembly.part("w1", 15200)?;
    assembly.vehicle.b_c2 =
        Some(assembly.point((horizontal + wheel_w1.0 * side, vertical), corner, 15200)?);
    let wheel_w2 = assembly.part("w2", 15201)?;
    assembly.vehicle.b_c3 = Some(assembly.point(
        (
            horizontal + (wheel_w2.0 / 2.0 + 10.0) * side,
            vertical + 20.0,
        ),
        corner,
        15201,
    )?);
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < 2.0 {
        let vehicle = &*assembly.vehicle;
        let pairs = [
            ((vehicle.b_w1, vehicle.b_w2), 15205),
            ((vehicle.b_c, vehicle.b_w1), 15206),
            ((vehicle.b_c, vehicle.b_w2), 15207),
            ((vehicle.b_c, vehicle.b_c2), 15209),
            ((vehicle.b_w1, vehicle.b_c2), 15210),
            ((vehicle.b_w2, vehicle.b_c2), 15211),
            ((vehicle.b_c, vehicle.b_c3), 15213),
            ((vehicle.b_w1, vehicle.b_c3), 15214),
            ((vehicle.b_w2, vehicle.b_c3), 15215),
            ((vehicle.b_c2, vehicle.b_c3), 15217),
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
///
/// Original: `$lTHМTM`, game/scripts/frame2.js:15223–15290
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
        15238,
    )?);
    assembly.vehicle.b_p2 = Some(assembly.point(
        (horizontal + 62.0 * side, vertical),
        (50.0, false, 5.0),
        15239,
    )?);
    assembly.vehicle.b_p3 = Some(assembly.point(
        (horizontal + 0.0 * side, vertical - 50.0),
        (50.0, false, 5.0),
        15240,
    )?);
    assembly.vehicle.b_w1 = Some(assembly.point(
        (horizontal + 5.0 * side, vertical + 210.0),
        (30.0, false, 6.0),
        15242,
    )?);
    assembly.vehicle.b_w2 = Some(assembly.point(
        (horizontal - 5.0 * side, vertical + 210.0),
        (30.0, false, 6.0),
        15243,
    )?);
    assembly.vehicle.b_w1b = Some(assembly.point(
        (horizontal + 2.5 * side, vertical + 210.0 / 2.0),
        (40.0, false, 5.0),
        15245,
    )?);
    assembly.vehicle.b_w2b = Some(assembly.point(
        (horizontal - 2.5 * side, vertical + 210.0 / 2.0),
        (40.0, false, 5.0),
        15246,
    )?);
    assembly.state.xx = 1.0;
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < 2.0 {
        let vehicle = &*assembly.vehicle;
        let crossings = [
            ((vehicle.b_p1, vehicle.b_p2), (0.0, -1.0), 15250),
            ((vehicle.b_p2, vehicle.b_p3), (0.0, -1.0), 15251),
            ((vehicle.b_p1, vehicle.b_p3), (0.0, -1.0), 15252),
            ((vehicle.b_p1, vehicle.b_w1), (2.0, 180.0), 15254),
            ((vehicle.b_p1, vehicle.b_w2), (2.0, 180.0), 15255),
            ((vehicle.b_p1, vehicle.b_w1), (1.0, 40.0), 15257),
            ((vehicle.b_p1, vehicle.b_w2), (1.0, 40.0), 15258),
            ((vehicle.b_p3, vehicle.b_w1), (1.0, 110.0), 15260),
            ((vehicle.b_p3, vehicle.b_w2), (1.0, 110.0), 15261),
            ((vehicle.b_p2, vehicle.b_w1), (1.0, 130.0), 15263),
            ((vehicle.b_p2, vehicle.b_w2), (1.0, 130.0), 15264),
        ];
        for (pair, (kind, length), line) in crossings {
            let stiffness = assembly.state.xx;
            assembly.vehicle.ch_cross = assembly.link(pair, (kind, length, stiffness), line)?;
        }
        let leg = (0.0, 210.0 / 2.0, 0.1);
        let pair = (assembly.vehicle.b_p1, assembly.vehicle.b_w1b);
        assembly.vehicle.ch_legs[0] = assembly.link(pair, leg, 15269)?;
        let pair = (assembly.vehicle.b_w1, assembly.vehicle.b_w1b);
        assembly.vehicle.ch_legs[1] = assembly.link(pair, leg, 15270)?;
        let pair = (assembly.vehicle.b_p1, assembly.vehicle.b_w2b);
        assembly.vehicle.ch_legs[2] = assembly.link(pair, leg, 15272)?;
        let pair = (assembly.vehicle.b_w2, assembly.vehicle.b_w2b);
        assembly.vehicle.ch_legs[3] = assembly.link(pair, leg, 15273)?;
        assembly.state.loop_index += 1.0;
    }
    let pair = (assembly.vehicle.b_w1, assembly.vehicle.b_w2);
    let stiffness = assembly.state.xx;
    assembly.vehicle.ch_cross2 = assembly.link(pair, (2.0, 150.0, stiffness), 15275)?;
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
///
/// Original: `$lTHМTM`, game/scripts/frame2.js:15291–15332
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
    let left_top = Some(assembly.point((left, top), shape, 15303)?);
    assembly.vehicle.corners[0] = left_top;
    let right_top = Some(assembly.point((right, top), shape, 15304)?);
    assembly.vehicle.corners[1] = right_top;
    let left_bottom = Some(assembly.point((left, bottom), shape, 15305)?);
    assembly.vehicle.corners[2] = left_bottom;
    let right_bottom = Some(assembly.point((right, bottom), shape, 15306)?);
    assembly.vehicle.corners[3] = right_bottom;
    assembly.vehicle.corners2[0] = Some(assembly.point((left, top), shape, 15308)?);
    assembly.vehicle.corners2[1] = Some(assembly.point((right, top), shape, 15309)?);
    assembly.vehicle.corners2[2] = Some(assembly.point((left, bottom), shape, 15310)?);
    assembly.vehicle.corners2[3] = Some(assembly.point((right, bottom), shape, 15311)?);
    let [left_top2, right_top2, left_bottom2, right_bottom2] = assembly.vehicle.corners2;
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < 2.0 {
        let pairs = [
            ((left_top, right_top), 15315),
            ((left_bottom, right_bottom), 15316),
            ((left_top2, left_bottom2), 15318),
            ((right_top2, right_bottom2), 15319),
        ];
        for (pair, line) in pairs {
            assembly.vehicle.ch_cross = assembly.stiff(pair, line)?;
        }
        assembly.state.loop_index += 1.0;
    }
    let links = [
        ((left_top, left_top2), 15321),
        ((right_top, right_top2), 15322),
        ((left_bottom, left_bottom2), 15323),
        ((right_bottom, right_bottom2), 15324),
        ((left_top, right_bottom), 15326),
        ((right_top, left_bottom), 15327),
        ((left_top2, right_bottom2), 15328),
        ((right_top2, left_bottom2), 15329),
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

/// The crate, kind 3: frame 1, whose frame logic hides its pieces
/// (game/scripts/spritesheets.js:1889–1893), no name or label, four
/// corner atoms and a center atom of material 9, and ten links, two of
/// them repeated.
///
/// # Errors
/// [`LoadError::Unrepresentable`] where an atom or constraint cannot be
/// made.
///
/// Original: `$lTHМTM`, game/scripts/frame2.js:15333–15378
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
    let left_top = Some(assembly.point((horizontal - 20.0, vertical - 20.0), shape, 15348)?);
    assembly.vehicle.corners[0] = left_top;
    let right_top = Some(assembly.point((horizontal + 20.0, vertical - 20.0), shape, 15349)?);
    assembly.vehicle.corners[1] = right_top;
    let left_bottom = Some(assembly.point((horizontal - 20.0, vertical + 20.0), shape, 15350)?);
    assembly.vehicle.corners[2] = left_bottom;
    let right_bottom = Some(assembly.point((horizontal + 20.0, vertical + 20.0), shape, 15351)?);
    assembly.vehicle.corners[3] = right_bottom;
    let body = Some(assembly.point((horizontal, vertical), (25.0, false, 9.0), 15353)?);
    assembly.vehicle.b_c = body;
    let pairs = [
        ((left_top, right_top), 15358),
        ((left_bottom, right_bottom), 15359),
        ((left_top, left_bottom), 15361),
        ((right_top, right_bottom), 15362),
        ((left_top, right_bottom), 15364),
        ((right_top, left_bottom), 15365),
        ((left_top, body), 15369),
        ((left_bottom, body), 15370),
        ((left_top, body), 15372),
        ((right_top, body), 15373),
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
///
/// Original: `$lTHМTM`, game/scripts/frame2.js:15379–15406
pub(crate) fn make_drone(assembly: &mut Assembly<'_>) -> Result<(), LoadError> {
    assembly.name(DRONE_NAME);
    assembly.vehicle.ecosystem = true;
    assembly.flip_body();
    assembly.vehicle.hea = 100.0;
    assembly.vehicle.hmax = 100.0;
    let (horizontal, vertical, side) = assembly.place();
    let large = (10.0, false, 7.0);
    let small = (3.0, false, 7.0);
    assembly.vehicle.b_c = Some(assembly.point((horizontal, vertical), large, 15389)?);
    assembly.vehicle.b_c1 =
        Some(assembly.point((horizontal + 15.0 * side, vertical), large, 15390)?);
    assembly.vehicle.b_c2 = Some(assembly.point((horizontal, vertical + 17.0), small, 15392)?);
    assembly.vehicle.b_c3 =
        Some(assembly.point((horizontal + 15.0 * side, vertical + 17.0), small, 15393)?);
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < 1.0 {
        let vehicle = &*assembly.vehicle;
        let pairs = [
            ((vehicle.b_c, vehicle.b_c1), 15397),
            ((vehicle.b_c, vehicle.b_c2), 15398),
            ((vehicle.b_c, vehicle.b_c3), 15399),
            ((vehicle.b_c1, vehicle.b_c2), 15400),
            ((vehicle.b_c1, vehicle.b_c3), 15401),
            ((vehicle.b_c2, vehicle.b_c3), 15402),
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
///
/// Original: `$lTHМTM`, game/scripts/frame2.js:15407–15455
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
            15420,
        )?;
        *rope_atom_mut(assembly.vehicle, index).ok_or(LoadError::Unrepresentable(15420))? =
            Some(made);
        assembly.state.loop_index += 1.0;
    }
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < ROPE_ATOMS {
        let index = assembly.state.loop_index;
        if index + 1.0 < 10.0 {
            rope_link(assembly, (index, index + 1.0), 15436)?;
        }
        if index + 2.0 < 10.0 {
            rope_link(assembly, (index, index + 2.0), 15439)?;
        }
        if 9.0 - index - 1.0 > 0.0 {
            rope_link(assembly, (9.0 - index, 9.0 - index - 1.0), 15442)?;
        }
        if 9.0 - index - 2.0 > 0.0 {
            rope_link(assembly, (9.0 - index, 9.0 - index - 2.0), 15445)?;
        }
        assembly.state.loop_index += 1.0;
    }
    Ok(())
}

/// `connect(mcc["b_c"+first], mcc["b_c"+second], 0, -1, 1)`.
fn rope_link(
    assembly: &mut Assembly<'_>,
    (first, second): (f64, f64),
    line: u32,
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
///
/// Original: `$lTHМTM`, game/scripts/frame2.js:15456–15470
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
///
/// Original: `$lTHМTM`, game/scripts/frame2.js:15472–15498
pub(crate) fn make_corvette(assembly: &mut Assembly<'_>) -> Result<(), LoadError> {
    assembly.name(CORVETTE_NAME);
    assembly.vehicle.ecosystem = true;
    assembly.flip_body();
    assembly.vehicle.hea = 100.0;
    assembly.vehicle.hmax = 100.0;
    let (horizontal, vertical, side) = assembly.place();
    let shape = (36.0, false, 4.0);
    assembly.vehicle.b_c = Some(assembly.point((horizontal, vertical), shape, 15482)?);
    assembly.vehicle.b_c1 =
        Some(assembly.point((horizontal + 90.0 * side, vertical), shape, 15483)?);
    assembly.vehicle.b_c2 = Some(assembly.point((horizontal, vertical + 26.0), shape, 15485)?);
    assembly.vehicle.b_c3 =
        Some(assembly.point((horizontal + 90.0 * side, vertical + 26.0), shape, 15486)?);
    assembly.state.loop_index = 0.0;
    while assembly.state.loop_index < 1.0 {
        let vehicle = &*assembly.vehicle;
        let pairs = [
            ((vehicle.b_c, vehicle.b_c1), 15490),
            ((vehicle.b_c, vehicle.b_c2), 15491),
            ((vehicle.b_c, vehicle.b_c3), 15492),
            ((vehicle.b_c1, vehicle.b_c2), 15493),
            ((vehicle.b_c1, vehicle.b_c3), 15494),
            ((vehicle.b_c2, vehicle.b_c3), 15495),
        ];
        for (pair, line) in pairs {
            assembly.vehicle.ch_cross = assembly.stiff(pair, line)?;
        }
        assembly.state.loop_index += 1.0;
    }
    Ok(())
}
