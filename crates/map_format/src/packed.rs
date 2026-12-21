//! Campaign substitution table.

/// Registration order from `game/scripts/libs/xml.js:147–262` and
/// `game/_strings.js:1`, checked against
/// `flash/pb2_re34_fla/MainTimeline.as:15293–15308,43722–43808`.
const RULES: &[(&str, &str)] = &[
    ("[^]", "^"),
    ("^0", "\" /><player x=\""),
    ("^1", "\" /><enemy x=\""),
    ("^2", "\" /><door x=\""),
    ("^3", "\" /><box x=\""),
    ("^4", "\" /><gun x=\""),
    ("^5", "\" /><pushf x=\""),
    ("^6", "\" /><decor x=\""),
    ("^7", "\" /><trigger enabled=\"true"),
    ("^8", "\" /><trigger enabled=\"false"),
    ("^9", "\" /><timer enabled=\"true"),
    ("^a", "\" /><timer enabled=\"false"),
    ("^b", "\" /><inf mark=\""),
    ("^c", " /><bg x=\""),
    ("^d", " /><lamp x=\""),
    ("^e", " /><region x=\""),
    ("^f", "<player x=\""),
    ("^g", "\" damage=\""),
    ("^h", "\" maxspeed=\""),
    ("^i", "\" model=\"gun_"),
    ("^j", "\" model=\""),
    ("^k", "\" botaction=\""),
    ("^l", "\" ondeath=\""),
    ("^m", "\" actions_"),
    ("^n", "_targetB=\""),
    ("^o", "_type=\""),
    ("^p", "_targetA=\""),
    ("^q", "\" team=\""),
    ("^r", "\" side=\""),
    ("^s", "\" command=\""),
    ("^t", "\" flare=\""),
    ("^u", "\" power=\""),
    ("^w", "\" moving=\"true"),
    ("^x", "\" moving=\"false"),
    ("^y", "\" tarx=\""),
    ("^z", "\" tary=\""),
    ("^A", "\" tox=\""),
    ("^B", "\" toy=\""),
    ("^C", "\" hea=\""),
    ("^D", "\" hmax=\""),
    ("^E", "\" incar=\""),
    ("^F", "\" char=\""),
    ("^G", "\" maxcalls=\""),
    ("^H", "\" vis=\"false"),
    ("^I", "\" vis=\"true"),
    ("^J", "\" use_on=\""),
    ("^K", "\" use_target=\""),
    ("^L", "\" upg=\"0^"),
    ("^M", "\" upg=\""),
    ("^N", "^fgun_"),
    ("^O", "\" addx=\""),
    ("^P", "\" addy=\""),
    ("^Q", "\" y=\""),
    ("^R", "\" w=\""),
    ("^S", "\" h=\""),
    ("^T", "\" m=\""),
    ("^U", "\" at=\""),
    ("^W", "\" delay=\""),
    ("^X", "\" target=\""),
    ("^Y", "\" stab=\""),
    ("^Z", "\" mark=\""),
    ("^_", "0^T0^3"),
    ("^(", "0^x^y0^z0^h1^"),
    (
        "^)",
        "^m3^o-1^m3^p0^m3^n0^m4^o-1^m4^p0^m4^n0^m5^o-1^m5^p0^m5^n0^m6^o-1^m6^p0^m6^n0^m7^o-1^m7^p0^m7^n0^m8^o-1^m8^p0^m8^n0^m9^o-1^m9^p0^m9^n0^m10^o-1^m10^p0^m10^n0",
    ),
    (
        "^$",
        "^m5^o-1^m5^p0^m5^n0^m6^o-1^m6^p0^m6^n0^m7^o-1^m7^p0^m7^n0^m8^o-1^m8^p0^m8^n0^m9^o-1^m9^p0^m9^n0^m10^o-1^m10^p0^m10^n0",
    ),
    ("^@", "^A0^B0^C130^D130^q"),
    ("^~", "0^u0.4^t1\"^"),
    ("^!", "0^Q1"),
    ("^.", "0^R"),
    ("^,", "0^S"),
    ("^*", "0^Q-"),
    ("^-", "0^Q"),
    ("^+", "\" /><water x=\""),
    ("^;", "\" forteam=\""),
    ("^:", "^Ttrue"),
    ("^?", "true"),
    ("^<", "false"),
    ("^>", "^m2^o-1^m2^p0^m2^n0^)"),
    ("^/", "pistol"),
    ("^#", "rifle"),
    ("^%", "shotgun"),
    ("^&", "real_"),
    ("<q.", ""),
];

/// Reverse the substitutions, including nested patterns and the final caret escape.
/// `game/scripts/frame2.js:10612–10616`, `game/scripts/libs/xml.js:171–178`
/// and `flash/pb2_re34_fla/MainTimeline.as:12389–12393,15310–15318`.
pub(crate) fn expand(source: &str) -> Result<String, crate::Error> {
    const MAX_BYTES: usize = 8 * 1024 * 1024;
    if source.len() > MAX_BYTES {
        return Err(crate::Error::Oversized);
    }
    let mut output = source.to_owned();
    if source.starts_with("<q.") {
        for &(code, text) in RULES.iter().rev() {
            let count = output.matches(code).count();
            if count == 0 {
                continue;
            }
            if output
                .len()
                .saturating_add(count.saturating_mul(text.len().saturating_sub(code.len())))
                > MAX_BYTES
            {
                return Err(crate::Error::Oversized);
            }
            output = output.replace(code, text);
        }
    }
    Ok(output)
}

#[test]
fn escape_is_restored_after_all_other_rules() -> Result<(), crate::Error> {
    assert_eq!(expand("<q.[^]f^f")?, "^f<player x=\"");
    assert_eq!(expand("raw^f")?, "raw^f");
    Ok(())
}
