//! The values `Math.random()` returns, supplied to the game's draw queue.
//!
//! The generator is xorshift128+, the one V8 uses for `Math.random()`,
//! with V8's conversion of the first state word to a number in [0, 1).
//! It is seeded once from the operating system, or from a fixed seed in
//! tests; the game itself only pops the queue.
use pb2_game::contact::State;

/// Values kept in the queue before each tick and the level start: a
/// barrel chain on `maps/test/barrel_break.xml` draws more than 4,096 in
/// one tick.
const QUEUE: usize = 65536;

/// The exponent bits of 1.0: a state word shifted into the mantissa
/// reads as a number in [1, 2).
const ONE_BITS: u64 = 0x3FF0_0000_0000_0000;

/// The generator's state, and the values a recording gives the game
/// instead of it.
#[derive(Debug, Clone)]
pub(crate) struct Draws {
    first: u64,
    second: u64,
    /// The recorded values, given in order from the fill after
    /// [`Recorded::skipped_fills`] fills on; the generator's afterwards.
    recorded: Option<Recorded>,
}

/// Recorded `Math.random()` values.
#[derive(Debug, Clone)]
struct Recorded {
    /// Fills that still take the generator's values.
    skipped_fills: usize,
    /// The values not yet given.
    values: std::collections::VecDeque<f64>,
    /// The queue has been switched to the recorded values.
    started: bool,
}

impl Draws {
    /// A generator from two seed words; an all-zero state is replaced, as
    /// xorshift never leaves it.
    pub(crate) fn from_seed(first: u64, second: u64) -> Self {
        let is_zero = first == 0 && second == 0;
        let first = if is_zero {
            1
        } else {
            first
        };
        Self {
            first,
            second,
            recorded: None,
        }
    }

    /// The generator of `seed`, whose values the game takes for its first
    /// `skipped_fills` fills; from the next fill on the game's queue holds
    /// `values` in order (what it had left is dropped), then the
    /// generator's: a page's values recorded from a level's start, given
    /// to a page that declared itself with the generator first.
    #[cfg(test)]
    pub(crate) fn recorded_after(
        (first, second): (u64, u64),
        skipped_fills: usize,
        values: Vec<f64>,
    ) -> Self {
        let mut draws = Self::from_seed(first, second);
        draws.recorded = Some(Recorded {
            skipped_fills,
            values: values.into(),
            started: false,
        });
        draws
    }

    /// A generator seeded by the operating system.
    ///
    /// # Errors
    /// The operating system's error text.
    pub(crate) fn from_system() -> Result<Self, String> {
        let first = getrandom::u64().map_err(|error| error.to_string())?;
        let second = getrandom::u64().map_err(|error| error.to_string())?;
        Ok(Self::from_seed(first, second))
    }

    fn next(&mut self) -> f64 {
        let mut mixed = self.first;
        let other = self.second;
        self.first = other;
        mixed ^= mixed << 23;
        mixed ^= mixed >> 17;
        mixed ^= other;
        mixed ^= other >> 26;
        self.second = mixed;
        f64::from_bits((self.first >> 12) | ONE_BITS) - 1.0
    }

    /// Top the game's queue up to [`QUEUE`] values, and its
    /// `performance.now()` reads up to [`PERFORMANCE_QUEUE`]; give it the
    /// host's local time zone.
    pub(crate) fn fill(&mut self, state: &mut State) {
        if let Some(recorded) = &mut self.recorded {
            if recorded.skipped_fills > 0 {
                recorded.skipped_fills -= 1;
            } else {
                if !recorded.started {
                    recorded.started = true;
                    state.draws.clear();
                }
                while state.draws.len() < QUEUE {
                    let Some(value) = recorded.values.pop_front() else {
                        break;
                    };
                    state.draws.push_back(value);
                }
            }
        }
        while state.draws.len() < QUEUE {
            let value = self.next();
            state.draws.push_back(value);
        }
        stand_performance(state);
        crate::desktop::game::time_zone::supply(state);
    }
}

/// `performance.now()` reads kept in the queue: the trigger runner reads
/// two per action.
const PERFORMANCE_QUEUE: usize = 4096;

/// The `performance.now()` the window gives: a clock that stands still,
/// so the trigger runner's profile of action times, which only the
/// original's profiler reads, stays as it is.
fn stand_performance(state: &mut State) {
    while state.performance_reads.len() < PERFORMANCE_QUEUE {
        state.performance_reads.push_back(0.0);
    }
}
