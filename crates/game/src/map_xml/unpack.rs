//! The packed map text and its unpacking, `$сOAМpO` of the original XML
//! library. Packed text starts with `<q.`; each replacement pair turns a
//! short code back into the text it stands for.
use alloc::string::String;

/// Prefix of packed map text, `$M1Aop`.
///
/// Original: `$M1Aop`, game/scripts/libs/xml.js:262–262
pub const PACKED_PREFIX: &str = "<q.";

/// The replacement pairs in the order the library registers them, each
/// as (text, code). The first escapes the code marker (`$oНоeH1`,
/// libs/xml.js:180); the 81 that follow (`$HМ1OТТ`, 181–261) take the
/// code `^` and the next character of `$Арlо1`; the last removes the
/// packed prefix (262).
///
/// Original: `$OIIТTo`, game/scripts/libs/xml.js:130–262
pub const PAIRS: [(&str, &str); 83] = [
    ("^", "[^]"),
    ("\" /><player x=\"", "^0"),
    ("\" /><enemy x=\"", "^1"),
    ("\" /><door x=\"", "^2"),
    ("\" /><box x=\"", "^3"),
    ("\" /><gun x=\"", "^4"),
    ("\" /><pushf x=\"", "^5"),
    ("\" /><decor x=\"", "^6"),
    ("\" /><trigger enabled=\"true", "^7"),
    ("\" /><trigger enabled=\"false", "^8"),
    ("\" /><timer enabled=\"true", "^9"),
    ("\" /><timer enabled=\"false", "^a"),
    ("\" /><inf mark=\"", "^b"),
    (" /><bg x=\"", "^c"),
    (" /><lamp x=\"", "^d"),
    (" /><region x=\"", "^e"),
    ("<player x=\"", "^f"),
    ("\" damage=\"", "^g"),
    ("\" maxspeed=\"", "^h"),
    ("\" model=\"gun_", "^i"),
    ("\" model=\"", "^j"),
    ("\" botaction=\"", "^k"),
    ("\" ondeath=\"", "^l"),
    ("\" actions_", "^m"),
    ("_targetB=\"", "^n"),
    ("_type=\"", "^o"),
    ("_targetA=\"", "^p"),
    ("\" team=\"", "^q"),
    ("\" side=\"", "^r"),
    ("\" command=\"", "^s"),
    ("\" flare=\"", "^t"),
    ("\" power=\"", "^u"),
    ("\" moving=\"true", "^w"),
    ("\" moving=\"false", "^x"),
    ("\" tarx=\"", "^y"),
    ("\" tary=\"", "^z"),
    ("\" tox=\"", "^A"),
    ("\" toy=\"", "^B"),
    ("\" hea=\"", "^C"),
    ("\" hmax=\"", "^D"),
    ("\" incar=\"", "^E"),
    ("\" char=\"", "^F"),
    ("\" maxcalls=\"", "^G"),
    ("\" vis=\"false", "^H"),
    ("\" vis=\"true", "^I"),
    ("\" use_on=\"", "^J"),
    ("\" use_target=\"", "^K"),
    ("\" upg=\"0^", "^L"),
    ("\" upg=\"", "^M"),
    ("^fgun_", "^N"),
    ("\" addx=\"", "^O"),
    ("\" addy=\"", "^P"),
    ("\" y=\"", "^Q"),
    ("\" w=\"", "^R"),
    ("\" h=\"", "^S"),
    ("\" m=\"", "^T"),
    ("\" at=\"", "^U"),
    ("\" delay=\"", "^W"),
    ("\" target=\"", "^X"),
    ("\" stab=\"", "^Y"),
    ("\" mark=\"", "^Z"),
    ("0^T0^3", "^_"),
    ("0^x^y0^z0^h1^", "^("),
    (
        "^m3^o-1^m3^p0^m3^n0^m4^o-1^m4^p0^m4^n0^m5^o-1^m5^p0^m5^n0^m6^o-1^m6^p0^m6^n0^m7^o-1^m7^p0^m7^n0^m8^o-1^m8^p0^m8^n0^m9^o-1^m9^p0^m9^n0^m10^o-1^m10^p0^m10^n0",
        "^)",
    ),
    (
        "^m5^o-1^m5^p0^m5^n0^m6^o-1^m6^p0^m6^n0^m7^o-1^m7^p0^m7^n0^m8^o-1^m8^p0^m8^n0^m9^o-1^m9^p0^m9^n0^m10^o-1^m10^p0^m10^n0",
        "^$",
    ),
    ("^A0^B0^C130^D130^q", "^@"),
    ("0^u0.4^t1\"^", "^~"),
    ("0^Q1", "^!"),
    ("0^R", "^."),
    ("0^S", "^,"),
    ("0^Q-", "^*"),
    ("0^Q", "^-"),
    ("\" /><water x=\"", "^+"),
    ("\" forteam=\"", "^;"),
    ("^Ttrue", "^:"),
    ("true", "^?"),
    ("false", "^<"),
    ("^m2^o-1^m2^p0^m2^n0^)", "^>"),
    ("pistol", "^/"),
    ("rifle", "^#"),
    ("shotgun", "^%"),
    ("real_", "^&"),
    ("", PACKED_PREFIX),
];

/// Replace every code by its text, from the last pair registered to the
/// first; `split(code).join(text)` replaces the non-overlapping matches
/// from the left, as [`str::replace`] does. The loop variable is the
/// global `i`, left at -1.
///
/// Original: `$сOAМpO`, game/scripts/libs/xml.js:171–178
#[must_use]
pub fn unpack(text: &str) -> String {
    let mut unpacked = String::from(text);
    for (replacement, code) in PAIRS.iter().rev() {
        unpacked = unpacked.replace(code, replacement);
    }
    unpacked
}
