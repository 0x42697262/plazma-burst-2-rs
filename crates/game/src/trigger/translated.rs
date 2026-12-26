//! The case labels of the runner's `switch` whose body is translated, for
//! tools that report the translation's coverage; the test
//! `every_untranslated_case_stops_at_its_line` (`crates/game/tests/trigger_cases.rs`)
//! runs every label and checks this list against
//! [`crate::trigger::exec_trigger`].
use crate::site::Site;

/// The translated case labels, in order. A label that shares its body
/// with another (28 and 53) is listed with it.
const TRANSLATED_CASES: [u32; 390] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 14, 15, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29,
    30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 51, 52, 53, 54,
    55, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80,
    81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 99, 100, 101, 102, 103,
    104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122,
    123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138, 139, 140, 141,
    142, 143, 144, 145, 146, 147, 148, 149, 150, 151, 152, 153, 154, 155, 156, 157, 158, 159, 160,
    161, 162, 163, 164, 165, 166, 167, 168, 170, 171, 172, 173, 174, 175, 177, 178, 180, 181, 182,
    183, 184, 185, 186, 187, 188, 189, 190, 191, 192, 193, 194, 204, 205, 206, 207, 208, 209, 210,
    211, 212, 213, 214, 215, 216, 217, 218, 219, 220, 221, 223, 224, 225, 226, 227, 228, 230, 231,
    232, 233, 234, 235, 236, 237, 238, 239, 245, 246, 247, 248, 252, 253, 254, 255, 259, 260, 263,
    264, 265, 266, 267, 268, 272, 273, 274, 277, 278, 279, 284, 286, 287, 288, 289, 291, 292, 294,
    295, 296, 297, 298, 299, 300, 301, 302, 303, 304, 305, 306, 308, 309, 310, 311, 312, 314, 315,
    318, 319, 321, 322, 323, 324, 326, 327, 328, 331, 332, 333, 336, 337, 342, 343, 344, 345, 347,
    348, 349, 350, 351, 352, 353, 354, 355, 356, 357, 358, 359, 360, 361, 362, 363, 364, 365, 368,
    369, 370, 372, 373, 374, 375, 376, 377, 379, 382, 383, 384, 385, 386, 387, 388, 389, 390, 391,
    392, 396, 397, 398, 399, 403, 405, 413, 414, 415, 418, 419, 424, 425, 426, 427, 428, 429, 430,
    431, 432, 433, 434, 435, 436, 443, 444, 446, 447, 448, 449, 451, 453, 454, 464, 465, 466, 467,
    468, 470, 471, 472, 473, 474, 478, 479, 480, 481, 484, 486, 495, 496, 497, 498, 507, 509, 519,
    521, 523, 533, 537, 541, 544, 552, 553, 559,
];

/// Whether [`crate::trigger::exec_trigger`] runs the body of case label
/// `case` rather than stopping at its first line.
#[must_use]
pub fn is_case_translated(case: u32) -> bool {
    TRANSLATED_CASES.contains(&case)
}

/// The place where case label `case` first appears, where the runner
/// stops when the case is not translated; `None` where no case has the
/// label. The labels and their places are the mapping's
/// ([`Site::case_label`]).
#[must_use]
pub fn case_first_line(case: u32) -> Option<Site> {
    Site::case_label(case)
}
