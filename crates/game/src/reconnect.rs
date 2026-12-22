//! `re_connect` (`$loсАТ`, frame2.js:7191–7209): an existing constraint
//! joins two other atoms.
use crate::atom::{World, slot};
use crate::barrel::number_at;
use crate::constraint::NOT_GIVEN;
use crate::physics::dist2_d;
use crate::projectile::put;
use crate::script_value::{ScriptValue, write};

/// Stiffness of a constraint given without one.
///
/// Original: literal in `$loсАТ`, game/scripts/frame2.js:7202–7202
const FULL_STIFFNESS: f64 = 1.0;

/// Make constraint `chain` join the atoms `atoms` with kind `kind`, rest
/// length `length` (or [`NOT_GIVEN`] for their distance) and stiffness
/// `stiffness` (or [`NOT_GIVEN`] for 1), and wake it. `None` where the
/// constraint index names no array element.
///
/// Original: `$loсАТ`, game/scripts/frame2.js:7191–7209
/// Flash: `ReConnect`, `flash/pb2_re34_fla/MainTimeline.as:9692`
pub fn re_connect(
    world: &mut World,
    chain: f64,
    atoms: (f64, f64),
    kind: f64,
    length: f64,
    stiffness: f64,
) -> Option<()> {
    let (first, second) = atoms;
    let index = slot(chain)?;
    let chains = &mut world.chains;
    put(&mut chains.ch_p, index, f64::NAN, first)?;
    put(&mut chains.ch_c, index, f64::NAN, second)?;
    let rest = if length == NOT_GIVEN {
        let atoms = &world.atoms;
        dist2_d(
            number_at(&atoms.ax, first),
            number_at(&atoms.ay, first),
            number_at(&atoms.ax, second),
            number_at(&atoms.ay, second),
        )
    } else {
        length
    };
    let chains = &mut world.chains;
    put(&mut chains.chdef, index, f64::NAN, rest)?;
    let damping = if stiffness == NOT_GIVEN {
        FULL_STIFFNESS
    } else {
        stiffness
    };
    put(&mut chains.chdamp, index, f64::NAN, damping)?;
    put(&mut chains.chtypa, index, f64::NAN, kind)?;
    write(&mut chains.chio, chain, ScriptValue::Boolean(true))
}
