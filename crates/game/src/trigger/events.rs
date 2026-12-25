//! What the trigger runner and its actions hand to the display, the sound
//! and the log; none of it is read back by the simulation.
use crate::region::UseTarget;
use alloc::string::String;

/// One call of the trigger runner across the simulation boundary.
#[derive(Debug, Clone, PartialEq)]
pub enum TriggerEvent {
    /// `spawn_level_logic_error_if_needed` (frame2.js:14840–14851) for a
    /// trigger that does not exist (actions.js:101): the log line and,
    /// with `enable_level_logic_errors`, the chat line.
    TriggerNotFound,
    /// The runner's `catch` (actions.js:6486–6493): `ReportCaughtError`
    /// and `spawn_level_logic_error_if_needed` with
    /// `"Trigger "+uid+", Action #"+(position+1)`, here the trigger's
    /// `uid` text, the action number and the line of actions.js that
    /// threw.
    ActionError(String, f64, u32),
    /// `trace("Trigger "+a+" call")` with `debug_mode` (actions.js:110).
    DebugCall(UseTarget),
    /// `trace(" - action "+position+": "+type, …)` with `debug_mode`
    /// (actions.js:130): the position, the type and both targets as text
    /// (the locals `$ОIo1o` and `$сp0pН`, actions.js:126–127).
    DebugAction(f64, f64, String, String),
    /// `last_error` takes this text (actions.js:397), which the mission
    /// failed screen shows.
    LastError(String),
    /// `$ММ.$рОеAо()` (actions.js:402): the match connection closes.
    Disconnect,
    /// `trace("unknown command: "+type)`, once per type
    /// (actions.js:6451–6455).
    UnknownAction(f64),
    /// The runner stopped where its translation ends: the case label of
    /// the action and the line of actions.js.
    Stopped(Option<u32>, u32),
    /// `play_sound(t_door1_start, x+w/2, y+h/2, door)` for this door
    /// (actions.js:155–161).
    DoorStartSound(f64, f64, f64),
    /// `$ММ.Event(…, onshot, "", "")` (frame2.js:35543–35552): the local
    /// player's gun ran this `onshot` trigger in a match.
    SendGunTrigger(UseTarget),
    /// `$ММ.Event(…, onshot, "", power*100)` (frame2.js:29313–29327): the
    /// local player's projectile ran this door `onshot` trigger in a
    /// match, with this power times 100.
    SendDoorTrigger(f64, f64),
    /// `trace(text)` (actions.js:805, 813): debug output.
    DebugText(&'static str),
    /// `game.addChildAt(new player,game.numChildren)` and `no_mouse` of
    /// it (actions.js:752–753): the clip of a copied character.
    NewCharacterClip,
    /// `copy.gui.txt1.text=source.gui.txt1.text` (actions.js:839): the
    /// copy at this player index shows the label of this one.
    CopyLabel(f64, f64),
    /// `$TОIAM(name)` (frame2.js:43689–43716): the voice line of this
    /// sound name, with `nonmute`.
    Voice(String),
    /// `$OcОAp(regions[index], state)` (frame2.js:37847–37857): the
    /// button clip of this region index restarts its animation in this
    /// state, at frame 1 for state 1 and 31 otherwise; only the button
    /// animation (frame2.js:28274–28305), a display step, reads it.
    RegionButton(f64, f64),
    /// `decors[index].gotoAndStop(label)` (actions.js:1159): the
    /// decoration's clip shows this frame.
    DecorFrame(f64, String),
    /// `spawn_level_logic_error_if_needed(new Error(), "Trigger "+uid+",
    /// Action #"+number+": Character with ID \""+A+"\" wasn't found.")`
    /// (actions.js:5150, 5185, 5482): the trigger's `uid`, the action
    /// number and A as text; the log line, and with
    /// `enable_level_logic_errors` the chat line.
    CharacterNotFound(String, f64, String),
    /// The children of flare `index` take `new ColorTransform(r,g,b)`
    /// (actions.js:4594–4596); display only.
    FlareColor(f64, f64, f64, f64),
    /// `sky.transform.colorTransform=new ColorTransform(r,g,b)`
    /// (actions.js:2938): the sky is tinted by these multipliers; display
    /// only.
    SkyColor(f64, f64, f64),
    /// The bitmap of decoration `index` takes the custom image of this id
    /// once it is loaded (actions.js:1186–1201).
    DecorBitmap(f64, f64),
    /// `SpriteSheets.$сOАMe(decors[index])` (actions.js:1208,
    /// spritesheets.js:435–455): the cached occlusion radius of the clip,
    /// its parents and its children is cleared.
    DecorShapes(f64),
    /// `guns[index].sou` becomes `null` (`None`) or
    /// `DefineSoundSource(name)` (actions.js:3494, 3504): the sound this
    /// gun plays when it fires, which the simulation reads only as
    /// [`crate::integration::Gun::has_sound`].
    GunSound(f64, Option<String>),
    /// `$ММ.Event(RELIABLE_RESSURECT, x, y, health)` (actions.js:1603):
    /// the local player, dead before case 59 gave it health, tells the
    /// match it is back at this position with this health; network only.
    SendResurrect(f64, f64, f64),
    /// `decors[index].on_move()` (actions.js:3269, 3280, 3893, 3910,
    /// 3939): the decoration's sprites in other layers follow its place,
    /// scale and turn; display only, beyond the position frame 76 copies
    /// ([`crate::map_load::decor::DecorRecord::moved_position`]).
    DecorOnMove(f64),
    /// The tint case 232 gives decoration `index` and each of its
    /// children: `transform.colorTransform` with these red, green and
    /// blue multipliers and `_use_color_transform` (actions.js:3233–3243);
    /// display only.
    DecorTint(f64, f64, f64, f64),
    /// `$ММ.Event(RELIABLE_VAR_SYNC, kind, name, value)` (actions.js:3117,
    /// 3134, 3151, 3168, 3185): in a match, a map with the `var_sync` mark
    /// sends the value of the level variable of this name, as this kind
    /// (`r`, `d`, `x`, `n` or `l`); network only.
    SyncVariable(&'static str, String, crate::level_variables::VariableValue),
    /// `mens[index].gui.txt1.text=nick` (actions.js:1449): the label
    /// above the character shows this name; display only.
    NickLabel(f64, String),
    /// `play_sound(DefineSoundSource(name), x, y)` (actions.js:3782): the
    /// library's sound of this name plays at this place, on the next
    /// channel; `None` for a name that is no text, which only a sound
    /// nobody hears leaves without a throw.
    NamedSound(Option<String>, f64, f64),
    /// `update_player_color_mp(mens[index], true)` (`$1loHе`,
    /// frame2.js:2786–2843, called at actions.js:2702): the part clips of
    /// the character take the filters of its palette; display only.
    PlayerColors(f64),
    /// `surf_lnk[index].graphics.draw_operations[0][1][0]=color`
    /// (actions.js:1891): the surface link is drawn in this color;
    /// display only.
    SurfaceLinkColor(f64, String),
    /// `guns[index].filters=new Array(color_filter)` (actions.js:4705):
    /// the gun's clip is drawn through the filter
    /// [`crate::contact::State::color_filter`] holds now; display only.
    GunColorFilter(f64),
}
