//! Reduction of a finite angle by quarter turns, exact for every binary64
//! value: the angle, an integer times a power of two, is multiplied by a
//! 256-bit window of the binary digits of 2/pi, the digits whose products
//! fall at or below the twos place, so that the integer part of the
//! product gives the quarter turn modulo four and its fraction the rest
//! with an absolute error below 2^-200 quarter turns. The rest, between
//! minus and plus one eighth of a turn, comes out as a double-double.
use crate::angle::Pair;

/// The binary digits of 2/pi after the binary point, most significant
/// first, 64 per word (computed with Machin's formula in integers).
const TWO_OVER_PI: [u64; 22] = [
    0xA2F9_836E_4E44_1529,
    0xFC27_57D1_F534_DDC0,
    0xDB62_9599_3C43_9041,
    0xFE51_63AB_DEBB_C561,
    0xB724_6E3A_424D_D2E0,
    0x0649_2EEA_09D1_921C,
    0xFE1D_EB1C_B129_A73E,
    0xE882_35F5_2EBB_4484,
    0xE99C_7026_B45F_7E41,
    0x3991_D639_8353_39F4,
    0x9C84_5F8B_BDF9_283B,
    0x1FF8_97FF_DE05_980F,
    0xEF2F_118B_5A0A_6D1F,
    0x6D36_7ECF_27CB_09B7,
    0x4F46_3F66_9E5F_EA2D,
    0x7527_BAC7_EBE5_F17B,
    0x3D07_39F7_8A52_92EA,
    0x6BFB_5FB1_1F8D_5D08,
    0x5603_3046_FC7B_6BAB,
    0xF0CF_BC20_9AF4_361D,
    0xA9E3_9161_5EE6_1B08,
    0x6599_855F_14A0_6840,
];

/// Bits in a word.
const WORD_BITS: usize = 64;

/// Two to the 32nd: the value of the high half of a word.
const WORD_SPAN: f64 = 4_294_967_296.0;

/// Words of the window of 2/pi.
const WINDOW_WORDS: usize = 4;

/// Words of the product of the significand and the window.
const PRODUCT_WORDS: usize = WINDOW_WORDS + 1;

/// Fraction bits of a binary64 significand.
const FRACTION_BITS: u32 = 52;

/// Significand bits of a binary64 value, with the implicit one.
const SIGNIFICAND_BITS: u32 = 53;

/// The exponent field's bias plus [`FRACTION_BITS`]: a normal value is
/// its significand times two to its field minus this.
const SCALE_BIAS: i64 = 1075;

/// The bit of the integer one among the significand's.
const IMPLICIT_BIT: u64 = 1 << FRACTION_BITS;

/// The mask of the stored fraction bits.
const FRACTION_MASK: u64 = IMPLICIT_BIT - 1;

/// Bits of the window of 2/pi below the twos place that each reduction
/// keeps: the window starts at the place whose product with the
/// significand's lowest bit is two.
const WINDOW_BITS: i64 = 256;

/// The value of a quarter turn as a double-double, pi/2.
const QUARTER_TURN: Pair = Pair(
    core::f64::consts::FRAC_PI_2,
    f64::from_bits(0x3c91_a626_3314_5c07),
);

/// The number of quarter turns modulo four and the rest of an angle.
pub(crate) struct Reduced {
    /// Quarter turns modulo four.
    pub(crate) quadrant: u32,
    /// The rest, from -pi/4 to pi/4.
    pub(crate) rest: Pair,
}

/// The 64 digits of 2/pi from the zero-based digit `position`, zeros past
/// the table.
fn digits_at(position: usize) -> u64 {
    let word = position / WORD_BITS;
    let shift = position % WORD_BITS;
    let first = TWO_OVER_PI.get(word).copied().unwrap_or(0);
    let second = TWO_OVER_PI
        .get(word.saturating_add(1))
        .copied()
        .unwrap_or(0);
    if shift == 0 {
        return first;
    }
    (first << shift) | (second >> (WORD_BITS - shift))
}

/// Bit `index` of a little-endian number.
fn bit(words: &[u64; PRODUCT_WORDS], index: usize) -> u64 {
    words
        .get(index / WORD_BITS)
        .map_or(0, |word| (word >> (index % WORD_BITS)) & 1)
}

/// The value of up to 53 bits as a binary64 value, exactly.
fn exact(bits: u64) -> f64 {
    let [first, second, third, fourth, fifth, sixth, seventh, eighth] = bits.to_le_bytes();
    let low = u32::from_le_bytes([first, second, third, fourth]);
    let high = u32::from_le_bytes([fifth, sixth, seventh, eighth]);
    f64::from(high) * WORD_SPAN + f64::from(low)
}

/// The word of a little-endian number at `index`, zero past either end.
fn word_at(words: &[u64; PRODUCT_WORDS], index: i64) -> u64 {
    usize::try_from(index)
        .ok()
        .and_then(|place| words.get(place))
        .copied()
        .unwrap_or(0)
}

/// The `count` bits (up to 63) of a little-endian number from bit `lowest`
/// up, zeros below bit 0.
fn bits_from(words: &[u64; PRODUCT_WORDS], lowest: i64, count: u32) -> u64 {
    let word_bits = i64::try_from(WORD_BITS).unwrap_or(0);
    let index = lowest.div_euclid(word_bits);
    let shift = u32::try_from(lowest.rem_euclid(word_bits)).unwrap_or(0);
    let low = word_at(words, index);
    let high = word_at(words, index + 1);
    let joined = (u128::from(high) << WORD_BITS) | u128::from(low);
    let mask = (1_u128 << count) - 1;
    split((joined >> shift) & mask)[0]
}

/// The highest set bit below bit `width` of a little-endian number.
fn highest_bit(words: &[u64; PRODUCT_WORDS], width: usize) -> Option<usize> {
    for index in (0..PRODUCT_WORDS).rev() {
        let start = index.saturating_mul(WORD_BITS);
        if start >= width {
            continue;
        }
        let keep = width - start;
        let mut word = words.get(index).copied().unwrap_or(0);
        if keep < WORD_BITS {
            word &= (1_u64 << keep) - 1;
        }
        if word != 0 {
            let place = WORD_BITS - 1 - usize::try_from(word.leading_zeros()).unwrap_or(0);
            return Some(start + place);
        }
    }
    None
}

/// Two's complement of the low `width` bits of a little-endian number.
fn negate_low(words: &mut [u64; PRODUCT_WORDS], width: usize) {
    let mut carry = 1_u64;
    for (index, word) in words.iter_mut().enumerate() {
        let (sum, overflow) = (!*word).overflowing_add(carry);
        *word = sum;
        carry = u64::from(overflow);
        let below = index.saturating_add(1).saturating_mul(WORD_BITS);
        if below > width {
            let keep = width.saturating_sub(index.saturating_mul(WORD_BITS));
            let mask = (1_u64 << keep).wrapping_sub(1);
            *word &= mask;
        }
    }
}

/// Reduce a finite `magnitude` of at least one half.
pub(crate) fn reduce(magnitude: f64) -> Reduced {
    let bits = magnitude.to_bits();
    let field = i64::try_from(bits >> FRACTION_BITS).unwrap_or(0);
    let significand = (bits & FRACTION_MASK) | IMPLICIT_BIT;
    let exponent = field - SCALE_BIAS;
    let first_digit = (exponent - 1).max(1);
    let start = usize::try_from(first_digit - 1).unwrap_or(0);
    let mut window = [0_u64; WINDOW_WORDS];
    for (index, word) in window.iter_mut().enumerate() {
        let from_top = WINDOW_WORDS - 1 - index;
        *word = digits_at(start.saturating_add(from_top.saturating_mul(WORD_BITS)));
    }
    let mut product = [0_u64; PRODUCT_WORDS];
    let mut carry = 0_u128;
    for (index, word) in window.iter().enumerate() {
        let full = u128::from(*word) * u128::from(significand) + carry;
        let [low, high] = split(full);
        if let Some(slot) = product.get_mut(index) {
            *slot = low;
        }
        carry = u128::from(high);
    }
    if let Some(slot) = product.get_mut(WINDOW_WORDS) {
        *slot = split(carry)[0];
    }
    let fraction_bits = usize::try_from(first_digit + WINDOW_BITS - 1 - exponent).unwrap_or(0);
    let mut quadrant = u32::try_from(
        bit(&product, fraction_bits) + 2 * bit(&product, fraction_bits.saturating_add(1)),
    )
    .unwrap_or(0);
    let is_upper_half = bit(&product, fraction_bits.saturating_sub(1)) == 1;
    if is_upper_half {
        negate_low(&mut product, fraction_bits);
        quadrant = (quadrant + 1) % 4;
    }
    let Some(top) = highest_bit(&product, fraction_bits) else {
        return Reduced {
            quadrant,
            rest: Pair(0.0, 0.0),
        };
    };
    let top_place = i64::try_from(top).unwrap_or(0);
    let width = i64::from(SIGNIFICAND_BITS);
    let high_bits = bits_from(&product, top_place - width + 1, SIGNIFICAND_BITS);
    let low_bits = bits_from(&product, top_place - 2 * width + 1, SIGNIFICAND_BITS);
    let fraction_place = i64::try_from(fraction_bits).unwrap_or(0);
    let high = libm::scalbn(
        exact(high_bits),
        i32::try_from(top_place - width + 1 - fraction_place).unwrap_or(0),
    );
    let low = libm::scalbn(
        exact(low_bits),
        i32::try_from(top_place - 2 * width + 1 - fraction_place).unwrap_or(0),
    );
    let mut rest = Pair::sum(high, low).mul(QUARTER_TURN);
    if is_upper_half {
        rest = rest.neg();
    }
    Reduced { quadrant, rest }
}

/// The low and high words of a 128-bit number.
fn split(value: u128) -> [u64; 2] {
    let bytes = value.to_le_bytes();
    let mut low = [0_u8; 8];
    let mut high = [0_u8; 8];
    for (index, byte) in bytes.iter().enumerate() {
        if let Some(slot) = low.get_mut(index) {
            *slot = *byte;
        } else if let Some(slot) = high.get_mut(index - 8) {
            *slot = *byte;
        }
    }
    [u64::from_le_bytes(low), u64::from_le_bytes(high)]
}
