//! What the trigger runner and its actions hand to the display, the sound
//! and the log; none of it is read back by the simulation.
use crate::region::UseTarget;
use crate::site::Site;
use alloc::string::String;

/// One call of the trigger runner across the simulation boundary.
#[derive(Debug, Clone, PartialEq)]
pub enum TriggerEvent {
    /// `spawn_level_logic_error_if_needed` for a trigger that does not
    /// exist: the log line and, with `enable_level_logic_errors`, the
    /// chat line.
    TriggerNotFound,
    /// The runner's `catch`: `ReportCaughtError` and
    /// `spawn_level_logic_error_if_needed` with
    /// `"Trigger "+uid+", Action #"+(position+1)`, here the trigger's
    /// `uid` text, the action number and the line of the original that
    /// threw.
    ActionError(String, f64, Site),
    /// `trace("Trigger "+a+" call")` with `debug_mode`.
    DebugCall(UseTarget),
    /// `trace(" - action "+position+": "+type, …)` with `debug_mode`:
    /// the position, the type and both targets as text.
    DebugAction(f64, f64, String, String),
    /// `last_error` takes this text, which the mission failed screen
    /// shows.
    LastError(String),
    /// `multiplayer.close_connection()`: the match connection
    /// closes.
    Disconnect,
    /// `trace("unknown command: "+type)`, once per type.
    UnknownAction(f64),
    /// The runner stopped where its translation ends: the case label of
    /// the action and the line of the original.
    Stopped(Option<u32>, Site),
    /// `play_sound(t_door1_start, x+w/2, y+h/2, door)` for this
    /// door.
    DoorStartSound(f64, f64, f64),
    /// `multiplayer.Event(…, onshot, "", "")`: the local player's gun
    /// ran this `onshot` trigger in a match.
    SendGunTrigger(UseTarget),
    /// `multiplayer.Event(…, onshot, "", power*100)`: the local player's
    /// projectile ran this door `onshot` trigger in a match, with this
    /// power times 100.
    SendDoorTrigger(f64, f64),
    /// `trace(text)`: debug output.
    DebugText(&'static str),
    /// `sky.transform.colorTransform=new ColorTransform(r,g,b)` with these
    /// multipliers as the level variables held them (cases 195 to 197);
    /// display only.
    SkyMultipliers([crate::level_variables::VariableValue; 3]),
    /// `decors[index].mask=decors[mask]` (case 293), `None` for
    /// `undefined`; display only.
    DecorMask(usize, Option<usize>),
    /// `set_hud_alpha(alpha)`: the HUD's health box, vehicle health bar,
    /// weapon bar, energy bar, sound, quality and music buttons and the
    /// crosshair layer take this opacity; display only.
    HudAlpha(f64),
    /// Case 169's loader posts to the map URL request page: the variable
    /// that takes the answer ([`crate::trigger::answer_map_url_request`]),
    /// the URL asked for, the map's id, the login and whether a guest asks;
    /// the host adds the password, which the state does not keep. Network
    /// only.
    MapUrlRequest {
        /// The level variable the answer goes to.
        variable: String,
        /// The URL, as the level variable held it.
        url: crate::level_variables::VariableValue,
        /// `map_id`, `MP_map_name`.
        map_id: String,
        /// `login`, `def_login`.
        login: String,
        /// `as_guest` is `"1"`, not `""`.
        as_guest: bool,
    },
    /// `trace(text)` of a text an action built, such as the speech call
    /// of cases 202 and 203: debug output.
    TraceText(String),
    /// `game.addChildAt(new player,game.numChildren)` and `no_mouse` of
    /// it: the clip of a copied character.
    NewCharacterClip,
    /// `copy.gui.txt1.text=source.gui.txt1.text`: the copy at this
    /// player index shows the label of this one.
    CopyLabel(f64, f64),
    /// `dialog_talk(name)`: the voice line of this sound name, with
    /// `nonmute`.
    Voice(String),
    /// `dialog_talk`'s `catch`: `ReportCaughtError(error)` and
    /// `trace(error)`, which write only the error list the error screen
    /// reads.
    TalkError,
    /// `restart_button(regions[index], state)`: the button clip of
    /// this region index restarts its animation in this state, at
    /// frame 1 for state 1 and 31 otherwise; only the button
    /// animation, a display step, reads it.
    RegionButton(f64, f64),
    /// `decors[index].gotoAndStop(label)`: the decoration's clip
    /// shows this frame; the `on_move` its frame logic runs after the
    /// change reads the placement.
    DecorFrame(f64, String, crate::map_load::decor::DecorPlacement),
    /// `spawn_level_logic_error_if_needed(new Error(), "Trigger "+uid+", Action #"+number+": Character with ID \""+A+"\" wasn't found.")`:
    /// the trigger's `uid`, the action number and A as text; the log
    /// line, and with `enable_level_logic_errors` the chat line.
    CharacterNotFound(String, f64, String),
    /// The children of flare `index` take
    /// `new ColorTransform(r,g,b)`; display only.
    FlareColor(f64, f64, f64, f64),
    /// `sky.transform.colorTransform=new ColorTransform(r,g,b)`: the sky
    /// is tinted by these multipliers; display only.
    SkyColor(f64, f64, f64),
    /// The bitmap of decoration `index` takes the custom image of this id
    /// once it is loaded.
    DecorBitmap(f64, f64),
    /// `SpriteSheets.forget_occlusion(decors[index])`: the cached
    /// occlusion radius of the clip, its parents and its children is
    /// cleared.
    DecorShapes(f64),
    /// `guns[index].sou` becomes `null` (`None`) or
    /// `DefineSoundSource(name)`: the sound this gun plays when it
    /// fires, which the simulation reads only as
    /// [`crate::integration::Gun::has_sound`].
    GunSound(f64, Option<String>),
    /// `multiplayer.Event(RELIABLE_RESSURECT, x, y, health)`: the local
    /// player, dead before case 59 gave it health, tells the match it is
    /// back at this position with this health; network only.
    SendResurrect(f64, f64, f64),
    /// `decors[index].on_move()`: the decoration's sprites in other
    /// layers follow its place, scale and turn; display only, beyond the
    /// position frame 76 copies
    /// ([`crate::map_load::decor::DecorRecord::moved_position`]), from
    /// the placement it reads.
    DecorOnMove(f64, crate::map_load::decor::DecorPlacement),
    /// The tint case 232 gives decoration `index` and each of its
    /// children: `transform.colorTransform` with these red, green and blue
    /// multipliers and `_use_color_transform`; display only.
    DecorTint(f64, f64, f64, f64),
    /// `multiplayer.Event(RELIABLE_VAR_SYNC, kind, name, value)`: in a
    /// match, a map with the `var_sync` mark sends the value of the level
    /// variable of this name, as this kind (`r`, `d`, `x`, `n` or `l`);
    /// network only.
    SyncVariable(&'static str, String, crate::level_variables::VariableValue),
    /// `mens[index].gui.txt1.text=nick`: the label above the
    /// character shows this name; display only.
    NickLabel(f64, String),
    /// `mens[index].gui.txt1.text=value`: the label above the character
    /// holds this value as it is (the text field keeps a number or an
    /// array as given); display only.
    CharacterLabel(f64, crate::level_variables::VariableValue),
    /// `vehicles[index].gui.txt1.text=value`, as
    /// [`TriggerEvent::CharacterLabel`] for a vehicle; display only.
    VehicleLabel(f64, crate::level_variables::VariableValue),
    /// `play_sound(DefineSoundSource(name), x, y)`: the library's sound
    /// of this name plays at this place, on the next channel; `None` for
    /// a name that is no text, which only a sound nobody hears leaves
    /// without a throw.
    NamedSound(Option<String>, f64, f64),
    /// `update_player_color_mp(mens[index], true)`
    /// (`update_player_color_mp`, called): the part clips of the
    /// character take the filters of its palette; display only.
    PlayerColors(f64),
    /// `surf_lnk[index].graphics.draw_operations[0][1][0]=color`:
    /// the surface link is drawn in this color; display only.
    SurfaceLinkColor(f64, String),
    /// `guns[index].filters=new Array(color_filter)`: the gun's clip is
    /// drawn through the filter [`crate::contact::State::color_filter`]
    /// holds now; display only.
    GunColorFilter(f64),
    /// `mens[index].gui.txt1.visible`: the character's label shows or
    /// hides (case 346); display only.
    NickLabelShown(f64, bool),
    /// `decors[index].filters=new Array(color_filter)`: the decoration is
    /// drawn through the filter [`crate::contact::State::color_filter`]
    /// holds now (case 408), which the event carries; display only.
    DecorColorFilter(f64, crate::trigger::filters::ColorFilter),
    /// `nrg.visible`: the time shift energy bar shows or hides (cases 261
    /// and 262), as `hud.energy_visible` keeps it for the loop; the
    /// display follows it.
    EnergyBarShown(bool),
    /// `mens[index].gui.alpha=alpha`: the character's label and bars fade;
    /// display only.
    GuiAlpha(f64, f64),
    /// A sprite of [`crate::map_load::level::Level::sprites`] is added to
    /// a layer (case 383); display only.
    SpriteAdded(usize, SpriteLayer),
    /// A sprite of [`crate::map_load::level::Level::sprites`] in a layer
    /// that case 383 adds to another leaves its layer first; display
    /// only.
    SpriteDetached(usize, SpriteLayer),
    /// A property of a layer that the prototype sprite of
    /// `trigger_sprites` was added to, which cases 413 to 415, 419 and
    /// 433 set through its `parent`, and the number it takes (the opacity
    /// already divided by 100); display, and for `game` also the clip's
    /// place and scale the frame reads.
    LayerChanged(SpriteLayer, LayerProperty, f64),
    /// A drawing call on the `graphics` of a sprite of
    /// [`crate::map_load::level::Level::sprites`]; display only.
    SpriteDrawn(usize, SpriteDrawing),
}

/// The layer case 383 adds a sprite to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpriteLayer {
    /// `graphics_3d`: B floors to 1 or less.
    World,
    /// `game`: B floors to 2.
    Game,
    /// `graphics_3d_front`: anything else, NaN included.
    Front,
}

/// The display property of a layer that [`TriggerEvent::LayerChanged`]
/// sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerProperty {
    /// `x`.
    Horizontal,
    /// `y`.
    Vertical,
    /// `rotation`.
    Rotation,
    /// `scaleX`.
    ScaleHorizontal,
    /// `scaleY`.
    ScaleVertical,
    /// `alpha`.
    Opacity,
}

/// A call on a sprite's `graphics`, with its arguments.
#[derive(Debug, Clone, PartialEq)]
pub enum SpriteDrawing {
    /// `moveTo(x, y)`.
    MoveTo(f64, f64),
    /// `lineTo(x, y)`.
    LineTo(f64, f64),
    /// `beginFill(color)`.
    BeginFill(String),
    /// `endFill()`.
    EndFill,
    /// `clear()`.
    Clear,
    /// `drawRect(x, y, width, height)`.
    DrawRect(f64, f64, f64, f64),
    /// `drawCircle(x, y, radius)`.
    DrawCircle(f64, f64, f64),
    /// `setStokeStyle(width, color)`.
    StrokeStyle(f64, String),
}
