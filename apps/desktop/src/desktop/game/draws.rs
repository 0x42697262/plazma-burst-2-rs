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

/// The generator's state.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Draws {
    first: u64,
    second: u64,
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
        Self { first, second }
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

    /// Top the game's queue up to [`QUEUE`] values.
    pub(crate) fn fill(&mut self, state: &mut State) {
        while state.draws.len() < QUEUE {
            let value = self.next();
            state.draws.push_back(value);
        }
    }
}
