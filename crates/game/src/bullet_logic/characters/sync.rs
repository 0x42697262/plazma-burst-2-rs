//! The helpers of the network messages of a character hit.
use crate::atom::Projectile;
use crate::bullet_logic::kinds;
use pb2_js_number::js_round;

/// `r2` rounds to this fraction.
///
/// Original: literals in `$ср1О0`, game/scripts/frame2.js:28193–28193
const HUNDREDTHS: f64 = 100.0;

/// The grenade kinds `nadekind` a hand grenade of
/// [`allow_extra_bullet_class_sync`] is not synchronized for.
///
/// Original: literals in `$OIТеМ`, game/scripts/frame2.js:2339–2339
const GRENADE_KINDS: (f64, f64, f64) = (1.0, 2.0, 3.0);

/// `r2(value)`: the value rounded to hundredths. The original returns
/// the text `""+rounded` for a network message; the events carry the
/// number.
///
/// Original: `$ср1О0`, game/scripts/frame2.js:28191–28194
pub(crate) fn r2(value: f64) -> f64 {
    js_round(value * HUNDREDTHS) / HUNDREDTHS
}

/// Whether another client synchronizes this projectile's hits itself:
/// rockets, launched grenades, plasma, and hand grenades of a kind other
/// than 1, 2 and 3.
///
/// Original: `$OIТеМ`, game/scripts/frame2.js:2335–2340
/// Flash: `AllowExtraBulletClassSync`, `flash/pb2_re34_fla/MainTimeline.as:7043`
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn allow_extra_bullet_class_sync(bullet: &Projectile) -> bool {
    let (first_kind, second_kind, third_kind) = GRENADE_KINDS;
    bullet.cclass == kinds::ROCKET
        || bullet.cclass == kinds::LAUNCHED_GRENADE
        || bullet.cclass == kinds::PLASMA
        || (bullet.cclass == kinds::HAND_GRENADE
            && bullet.nadekind != first_kind
            && bullet.nadekind != second_kind
            && bullet.nadekind != third_kind)
}
