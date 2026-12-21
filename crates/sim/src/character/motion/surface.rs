use crate::{Atom, Offset, Rectangle, character::tuning};

/// Port of game/scripts/frame2.js:19558–19565,25631.
const PAD: f64 = 1.;
/// Port of game/scripts/frame2.js:24425–24431,24832–24845,24890,24915.
const HALF: f64 = 0.5;
/// Port of game/scripts/frame2.js:24815,24867.
const RETAIN: f64 = 5.;
/// Port of game/scripts/frame2.js:24815,24867.
const TOTAL: f64 = 6.;

/// Port of game/scripts/frame2.js:19551–19569.
fn crosses(current: Offset, prior: Offset, from: Offset, to: Offset) -> bool {
    let dx = current.horizontal - prior.horizontal;
    let dy = current.vertical - prior.vertical;
    let width = to.horizontal - from.horizontal;
    let height = to.vertical - from.vertical;
    let fraction = (dx * (from.vertical - prior.vertical)
        + dy * (prior.horizontal - from.horizontal))
        / (dy * width - dx * height);
    let across = from.horizontal + width * fraction;
    let down = from.vertical + height * fraction;
    [(current, prior), (from, to)].iter().all(|(start, end)| {
        start.horizontal.min(end.horizontal) - PAD <= across
            && start.horizontal.max(end.horizontal) + PAD >= across
            && start.vertical.min(end.vertical) - PAD <= down
            && start.vertical.max(end.vertical) + PAD >= down
    })
}

/// Port of game/scripts/frame2.js:24813–24825,24864–24884 for non-round player atoms.
fn drag(velocity: f64) -> f64 {
    let slowed = velocity * RETAIN / TOTAL;
    if slowed > tuning::GRAVITY {
        return slowed - tuning::GRAVITY;
    }
    if slowed < -tuning::GRAVITY {
        return slowed + tuning::GRAVITY;
    }
    0.
}

/// Interior face hit in game/scripts/frame2.js:24835–24854,24893–24924.
#[derive(Clone, Copy)]
pub(super) enum Face {
    Left,
    Right,
    Top,
    Bottom,
}

/// Port of game/scripts/frame2.js:24281–24439,24805–24928,25611–25652.
/// Return the incoming impact speed from game/scripts/frame2.js:24444–24459.
/// Stationary rectangular floor, active player, interior contact flags. See `flash/pb2_re34_fla/MainTimeline.as:22448–22573,22896–23015,23398`.
pub(super) fn collide(
    atom: &mut Atom,
    floor: Rectangle,
    radius: f64,
    speed: f64,
    original: Offset,
    prior: Offset,
    occupied: impl Fn(f64, f64) -> bool,
) -> Option<(f64, Option<Face>)> {
    const INSET: f64 = 30.;
    let across = atom.velocity.horizontal;
    let down = atom.velocity.vertical;
    let right = floor.left + floor.width;
    let bottom = floor.top + floor.height;
    let current = &mut atom.position;
    if original.horizontal.max(prior.horizontal) + radius < floor.left
        || original.horizontal.min(prior.horizontal) - radius > right
        || original.vertical.max(prior.vertical) + radius + PAD < floor.top
        || original.vertical.min(prior.vertical) - radius > bottom
    {
        return None;
    }
    let (edge, side) = if across > 0. {
        (floor.left, 1.)
    } else {
        (right, -1.)
    };
    let (face, direction) = if down > 0. {
        (floor.top, 1.)
    } else {
        (bottom, -1.)
    };
    let mut normal = Offset {
        horizontal: 0.,
        vertical: 0.,
    };
    if crosses(
        *current,
        prior,
        Offset {
            horizontal: edge,
            vertical: floor.top,
        },
        Offset {
            horizontal: edge,
            vertical: bottom,
        },
    ) {
        current.horizontal = edge;
        normal.horizontal = side;
    }
    if crosses(
        *current,
        prior,
        Offset {
            horizontal: floor.left,
            vertical: face,
        },
        Offset {
            horizontal: right,
            vertical: face,
        },
    ) {
        current.vertical = face;
        normal.vertical = direction;
    }
    if normal.horizontal == 0. && normal.vertical == 0. {
        if original.horizontal + radius < floor.left
            || original.horizontal - radius > right
            || original.vertical + radius + PAD < floor.top
            || original.vertical - radius > bottom
        {
            return None;
        }
        let mut rewind = speed.max(1.);
        if occupied(
            current.horizontal - across * speed,
            current.vertical - down * speed,
        ) {
            rewind = 0.;
        }
        let half = floor.width.min(floor.height) * HALF;
        let center = |start: f64, end: f64, position: f64, velocity: f64| {
            (start + half).max((end - half).min(position - velocity * rewind)) - position
                + velocity * rewind
        };
        normal.horizontal = center(floor.left, right, current.horizontal, across);
        normal.vertical = center(floor.top, bottom, current.vertical, down);
    }
    let resolve = |start: f64, end: f64, normal: f64, velocity: f64| {
        if normal < 0. {
            return (end + radius, velocity.abs() * HALF);
        }
        (start - radius, -velocity.abs() * HALF)
    };
    let mut impact = across.abs();
    if normal.horizontal.abs() < normal.vertical.abs() {
        impact = down.abs();
    }
    let mut face = None;
    if normal.horizontal.abs() > normal.vertical.abs() {
        if current.vertical >= floor.top + radius + INSET
            && current.vertical <= floor.top - radius + floor.height - INSET
        {
            if normal.horizontal < 0. {
                face = Some(Face::Right);
            } else {
                face = Some(Face::Left);
            }
        }
        atom.velocity.vertical = drag(down);
        (current.horizontal, atom.velocity.horizontal) =
            resolve(floor.left, right, normal.horizontal, across);
        atom.previous.horizontal = current.horizontal;
    } else {
        if current.horizontal >= floor.left + radius + INSET
            && current.horizontal <= floor.left - radius + floor.width - INSET
        {
            if normal.vertical < 0. {
                face = Some(Face::Bottom);
            } else {
                face = Some(Face::Top);
            }
        }
        atom.velocity.horizontal = drag(across);
        (current.vertical, atom.velocity.vertical) =
            resolve(floor.top, bottom, normal.vertical, down);
        atom.previous.vertical = current.vertical;
    }
    Some((impact, face))
}
