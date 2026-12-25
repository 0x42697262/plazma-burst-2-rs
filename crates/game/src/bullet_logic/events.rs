//! What `bullet_logic` and its callees hand to the page: display, sound
//! and network calls, in source order, each carried by
//! [`crate::contact::Event::Bullet`].

/// A call of `bullet_logic` or its callees that leaves the simulation.
#[derive(Debug, Clone, PartialEq)]
pub enum BulletEvent {
    /// `SetMCInterpolationData(time)` of this projectile's clip
    /// (frame2.js:31017); display only.
    SampleClip(f64, f64),
    /// `trace("shields[puls[i].shield_id].io === false when its alive!")`
    /// (frame2.js:28821): this projectile's shield slot was freed while
    /// the grenade lives; debug output only.
    ShieldLostTrace(f64),
    /// `graphics_3d_front.addChildAt(puls[i], numChildren)`
    /// (frame2.js:28889): this opened shield grenade's clip moves to the
    /// top of `graphics_3d_front`; display only.
    RaiseShieldGrenade(f64),
    /// Network message `RELIABLE_HIT_SHIELD` (frame2.js:29074–29086): the
    /// shield grenade's network id, its health rounded up before the hit,
    /// the damage, and its owner (`master`).
    SendHitShield(crate::script_value::ScriptValue, f64, f64, f64),
    /// `MP_custom_events+=";hit|"+[...].join("#")` (frame2.js:30474–30491):
    /// a projectile of the local player hit a character, with netcode
    /// below 3. The values in order: `mp_myid`, the character index, the
    /// limb part (`str`), the power, the knockback multiplier, the
    /// projectile's frame, the hit position (two values), the speed (two
    /// values), `cclass`, `thisis` and the character's local number of the
    /// atom hit; power, knockback, position and speed rounded to
    /// hundredths by `r2` (frame2.js:28191), which formats them as text.
    AnnounceHit([f64; 13]),
    /// Network message `RELIABLE_HIT_PLAYER` (frame2.js:30493–30512,
    /// 30527–30528): the values after the message name, each encoded by
    /// `$ММ.$Oоolр` for the wire: the character index, the limb part,
    /// the power and the knockback multiplier times 100, the projectile's
    /// frame, the hit position, the speed times 5, `cclass`, `thisis`, the
    /// local number of the atom hit, the health the hit took times 100 and
    /// the character's `respawns`.
    SendHitPlayer([f64; 14]),
    /// `clearMCInterpolationData()` of this projectile's clip
    /// (frame2.js:29403): a bullet bounced off a wall; display only.
    ClearClipInterpolation(f64),
    /// Network message `RELIABLE_HIT_GRENADE` (frame2.js:28600–28608):
    /// the grenade's network id, the projectile's network id, and the push
    /// given to the grenade's atom times 5, before the page's number
    /// encoding.
    SendHitGrenade(
        crate::script_value::ScriptValue,
        crate::script_value::ScriptValue,
        f64,
        f64,
    ),
    /// `alpha=1` of projectile `index`'s clip (frame2.js:28749–28750), on
    /// its first step (`life==0`); display only, the simulation never reads
    /// a projectile's `alpha`.
    ShowClip(f64),
    /// `say(vehicles[i3], drone_hurt, true)` (frame2.js:29830, `say` at
    /// 6811–6878): the drone of this vehicle index plays `drone_hurt` on
    /// its voice channel, stopping the line before; the second value is
    /// the `getTimer()` it stores in the vehicle's `last_say_sound`, which
    /// only `say` reads, and never for a vehicle without its third
    /// argument `true`. Sound only.
    DroneHurtSay(f64, f64),
    /// `flare[a_int].scaleX=0` (frame2.js:10241): the flare of this index,
    /// at a lamp that broke, shrinks to nothing; display only.
    HideFlare(f64),
    /// `flare[a_int].scaleX=1` (frame2.js:10257): the flare of this
    /// index, at a lamp a trigger switched on, grows back to its size;
    /// display only.
    ShowFlare(f64),
    /// `update_lightmap` (frame2.js:10168–10189) redraws the light map
    /// from the sprite of each lamp whose `lamps_power2` is not 0 and
    /// shows it; display only.
    RedrawLightmap,
    /// `update_lightmap` gave up (frame2.js:10220–10228): it traces
    /// `"Gave up updating lightmap, calculation took "+ms+" ms"` with
    /// this time in milliseconds, disposes the light map and drops the lamp sprites; display
    /// and debug output only.
    LightmapGivenUp(f64),
    /// A display clip attached to a moving door follows it
    /// (frame2.js:28336–28357): the attachment's index in `attachments`,
    /// the clip's new `x` and `y`, and the frame's `time`. The page keeps
    /// the clip's old `x` and `y`, sets the new ones, runs the clip's
    /// `$ОIрpА` (`on_move`) if it has one when the attachment's `type` is
    /// 2, then calls `clearMCInterpolationData()` when `time` is 0 or the
    /// clip moved more than 50 on either axis, else
    /// `SetMCInterpolationData(time)`. Display only: background sprites,
    /// switch clips and decorations.
    AttachmentClipFollows(f64, f64, f64, f64),
    /// The water clip of a water attached to a moving door takes this
    /// `x` and `y` (frame2.js:28377–28378): the attachment's index in
    /// `attachments` and the position; display only.
    AttachmentClipPlaced(f64, f64, f64),
    /// `$T0OMое(array, key)` (game/scripts/libs/tools.js:128–137): the
    /// integrity check's copy of a protected array takes the array's
    /// element at this key (frame2.js:28369–28372, 28380–28381); only the
    /// integrity checks read the copies.
    ProtectedArrayCopy(ProtectedArray, f64),
}

/// An array of the original whose element `$T0OMое` copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectedArray {
    /// `pushx` (`$TpelH`).
    Pushx,
    /// `pushy` (`$c0НIO`).
    Pushy,
    /// `pushw` (`$сеHОp`).
    Pushw,
    /// `pushh` (`$оТТAe`).
    Pushh,
    /// `wax` (`$ММoОo`).
    Wax,
    /// `way` (`$11ТоО`).
    Way,
}
