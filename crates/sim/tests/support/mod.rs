#[derive(Clone, Copy, Debug)]
pub(crate) struct State {
    pub(crate) horizontal_position: f64,
    pub(crate) vertical_position: f64,
    pub(crate) horizontal_velocity: f64,
    pub(crate) vertical_velocity: f64,
    pub(crate) is_grounded: bool,
}

/// Unit ticks, upward positive, unit downward acceleration applied before motion.
/// From height five the successive displacements are minus one, two and three.
/// The floor clips the third displacement and supports the body for another tick.
pub(crate) const START: State = State {
    horizontal_position: 1.0,
    vertical_position: 5.0,
    horizontal_velocity: 0.0,
    vertical_velocity: 0.0,
    is_grounded: false,
};
pub(crate) const TICK_COUNT: usize = 4;
pub(crate) const UNEVEN_TICKS: [f64; 5] = [0.5, 0.0, 1.5, 1.0, 0.5];
const UNIT_TICKS: [f64; TICK_COUNT] = [1.0; TICK_COUNT];

/// Exercise the checker with a simple test body independent of the expected samples.
pub(crate) fn replay() -> [State; TICK_COUNT] {
    replay_intervals(UNIT_TICKS)
}

pub(crate) fn replay_intervals<const COUNT: usize>(intervals: [f64; COUNT]) -> [State; COUNT] {
    let mut body = START;
    intervals.map(|elapsed| {
        body.vertical_velocity -= elapsed;
        body.vertical_position += body.vertical_velocity * elapsed;
        body.is_grounded = body.vertical_position <= 0.0;
        if body.is_grounded {
            body.vertical_position = 0.0;
            body.vertical_velocity = 0.0;
        }
        body
    })
}
