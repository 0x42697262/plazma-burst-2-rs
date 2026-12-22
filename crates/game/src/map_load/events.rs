//! What the map loader does on screen, in the user interface and on the
//! network. None of it is read by the simulation; the properties the
//! loader writes on the objects it shows are kept in
//! [`crate::map_load::level::Level`].
use crate::map_load::level::ClipRef;
use alloc::vec::Vec;

/// One loader event, in the order the original performs it.
#[derive(Debug, PartialEq)]
pub enum MapEvent {
    /// `Mouse.hide()` or `Mouse.show()` (frame2.js:10592–10595).
    MouseVisible(bool),
    /// `setTimeout(…, 2000)` (10597–10607): after two seconds, award
    /// badge 23 in multiplayer, or 24 when a custom map is forced.
    BadgeTimer,
    /// The screen edge clip `pb<edge>` goes to a frame of the blood mode
    /// (frame2.js:20542, 20561); its opacity and visibility are
    /// [`crate::contact::State::screen_edges`].
    BloodOverlayFrame {
        /// The edge, 0 to 4.
        edge: f64,
        /// The frame.
        frame: f64,
    },
    /// The shape that holds background drawings, `m_shape`, and the front
    /// one are made (10680–10689).
    BackgroundShapesMade,
    /// The loader's deadline passed in multiplayer: the connection is
    /// closed (`$ММ.$рОеAо()`, 10709–10710).
    Disconnect,
    /// A background is drawn into the shape a [`ClipRef`] or the front
    /// or back background shape names (10787–11054).
    Background {
        /// The background's index in `bgx`.
        index: f64,
        /// It is drawn in front of the characters.
        foreground: bool,
        /// The sprite it is drawn into, when not a background shape.
        sprite: Option<ClipRef>,
        /// The tile's offset, `u` and `v` (10841–10860).
        offset: (f64, f64),
    },
    /// The debugging NaN watch on a region's `x` and `y` (11195–11199).
    NanTracking(f64),
    /// A clip is made and added to the display list.
    ClipMade(ClipRef),
    /// The `origin` marker of a vehicle clip is hidden.
    VehicleOriginHidden(ClipRef),
    /// The name label `gui` of a vehicle clip is hidden.
    VehicleGuiHidden(ClipRef),
    /// The assembly of a barrel clip placed its ten glass pieces
    /// (spritesheets.js:1820–1829).
    BarrelGlass {
        /// The barrel's index.
        barrel: f64,
        /// The pieces' offsets.
        offsets: Vec<(f64, f64)>,
    },
    /// `ChatNewMsg` reports a box with an attribute that is not a number
    /// (10777).
    WallError {
        /// The box index.
        index: f64,
        /// Its `x`, `y`, `w` and `h`.
        values: [f64; 4],
    },
    /// An event of a simulation function the loader calls, such as
    /// `redraw_psi` or `spawn_player_immediately`.
    Simulation(crate::contact::Event),
    /// A character clip shows frame 2 and hides the blood on its toe
    /// (frame2.js:7837–7839).
    CharacterFrame(f64),
    /// A character clip hides the second line of its label
    /// (frame2.js:8233).
    CharacterLabelHidden(f64),
    /// The debugging NaN watch on a character's `x`, `y` and two other
    /// properties (frame2.js:7704–7710); `$p1TоА` is never set, so this is
    /// a dead candidate.
    CharacterNanTracking(f64),
    /// `mc.$Hpc1е(blending)` (frame2.js:7577–7590): the blending of the
    /// clips on both lower arms of a character.
    ArmBlending {
        /// The character's index.
        character: usize,
        /// The blending mode.
        blending: crate::map_load::char_props::Blending,
    },
    /// `update_player_color_sp(mc, i3)` (`$0cТeо`, frame2.js:2654–2683)
    /// in single player: the part clips' color filters of skin `skin`.
    SkinColors {
        /// The character's index.
        character: usize,
        /// The skin, the global `i3`.
        skin: f64,
    },
    /// `sky.gotoAndStop(frame)` of a `sky` setting (frame2.js:11972).
    SkyFrame(f64),
    /// `new_active` is shown and played from frame 1 (11988–11989,
    /// 12004–12005).
    CasualShown,
    /// A song's address is requested (frame2.js:752–866).
    SongRequest(alloc::string::String),
    /// A decoration clip is made and added at a depth (11776–11786).
    DecorMade {
        /// Its index in `decors`.
        index: f64,
        /// `$pHOpeH`.
        depth: f64,
    },
    /// A bitmap is made for a decoration showing custom image `id`, and
    /// filled once the image is loaded (11712–11719).
    DecorBitmap(f64),
    /// A decoration clip goes to a frame label, which runs its frame
    /// change logic (11809, 11815).
    DecorFrame {
        /// Its index in `decors`.
        index: f64,
        /// The label.
        label: alloc::string::String,
    },
    /// `if(mc.on_move) mc.on_move()` (11825–11826): the method its frame
    /// logic may define moves its sprites.
    DecorMoved(f64),
    /// The multiplayer interface is cleared and remade (`HUD.$ТНООH`,
    /// frame2.js:1232).
    HudReset,
    /// A character got into a vehicle: it becomes transparent, and the
    /// vehicle's label takes a color; for the local player its health
    /// bar is shown (frame2.js:14757–14779).
    EnteredVehicle {
        /// The character's index.
        character: f64,
        /// The vehicle's index.
        vehicle: f64,
        /// The label's color.
        label: crate::map_load::third_pass::VehicleLabel,
    },
    /// A lens flare clip is made for flare `index` (frame2.js:12891).
    FlareMade(f64),
    /// The light map's shapes are added to the screen (12947–12949).
    LightShapesAdded,
    /// The sprite of background attachment `index` is added to the screen
    /// (12991).
    AttachmentSpriteAdded(usize),
    /// The clip of water `index` is added to the screen (13007).
    WaterShown(f64),
    /// A texture clip is added to the screen (13068–13133).
    TextureMade(crate::map_load::level::TextureClip),
    /// The shapes `m_shape` and `$oАpеeМ` are made new (frame2.js:13149–13150).
    EdgeShapesMade,
    /// Their graphics are made (13154–13155); never, as the test that
    /// guards it is always false.
    EdgeShapeGraphics,
    /// A panel strip or corner is drawn into `m_shape` (13193–13358), or
    /// onto a box's top edge (13436–13771).
    Panel {
        /// The library bitmap.
        texture: &'static str,
        /// The fill matrix's translation.
        translate: (f64, f64),
        /// The four corners in drawing order.
        corners: [(f64, f64); 4],
    },
    /// The name label of a vehicle clip shows a text, `gui.txt1.text`
    /// (frame2.js:15185, 15225, 15293, 15344, 15381, 15413, 15466, 15474).
    VehicleLabel {
        /// The vehicle clip.
        vehicle: ClipRef,
        /// The text.
        text: alloc::string::String,
    },
    /// The body of a vehicle clip is flipped by its facing,
    /// `carbody.scaleY=side` (frame2.js:15187, 15288, 15384, 15477).
    VehicleBodyScaled {
        /// The vehicle clip.
        vehicle: ClipRef,
        /// The new `scaleY`.
        scale: f64,
    },
    /// A walker's leg clips `leg1` and `leg2` are put at its origin and
    /// they and `leg1b` and `leg2b` are flipped by its facing,
    /// `scaleX=side` (frame2.js:15277–15286).
    WalkerLegsPlaced {
        /// The vehicle clip.
        vehicle: ClipRef,
        /// The new `scaleX`.
        side: f64,
    },
    /// A crate clip's assembly placed its wooden pieces `g0` to `g9`
    /// (game/scripts/spritesheets.js:1903–1913).
    CratePiecesPlaced {
        /// The vehicle clip.
        vehicle: ClipRef,
        /// The pieces as placed, hidden by the clip's first frame.
        pieces: Vec<crate::map_load::level::CratePiece>,
    },
    /// A custom image is downloaded and its approval is asked
    /// (frame2.js:582–686): a `Loader` loads `url` with the login
    /// variables `l` and `p` when `def_login` is set, then fills the
    /// image and runs the callbacks queued for it, or on an error runs
    /// its failure callbacks; a second request loads `approval_url`, and
    /// an answer `"no"` clears `$HlОеН`.
    CustomImageRequested {
        /// The image's id, `parseInt` of the element's `id`.
        id: f64,
        /// `width`, `parseInt` of the element's `width`.
        width: f64,
        /// `height`, `parseInt` of the element's `height`.
        height: f64,
        /// The image's address.
        url: alloc::string::String,
        /// The approval check's address.
        approval_url: alloc::string::String,
        /// `$оОМlA`: once loaded, the image takes its bitmap's width and
        /// height (frame2.js:597–601).
        fits_bitmap: bool,
    },
    /// A background is drawn with the missing image's bitmap until custom
    /// image `image` is loaded; then its bitmap, tinted when `tint` is
    /// set, replaces it and the shape redraws (frame2.js:10952–10985).
    BackgroundCustomImage {
        /// The background's index in `bgx`.
        index: f64,
        /// The custom image's id.
        image: f64,
        /// `parseInt(c.substr(1),16)` of a seven-unit `c`, whose bytes
        /// times 2/255 multiply red, green and blue; `None` for any other
        /// `c`.
        tint: Option<f64>,
    },
    /// What the blocks from frame2.js:13377 to the end of the loader do
    /// on screen, in the interface, on the network and in sound.
    Light(crate::map_load::lighting::LightEvent),
    /// A character showing a custom skin waits for its image: the
    /// callback queued on custom image `image` (`$1рТ1М`,
    /// frame2.js:9208–9250) runs
    /// [`crate::map_load::char_props::custom_character_loaded`] once the
    /// image is loaded, unless it failed.
    CustomCharacterQueued {
        /// The character's index in `mens`.
        character: usize,
        /// The custom image's id.
        image: f64,
    },
    /// Reading the skin properties of custom image `image` threw: the
    /// error is traced once and `spawn_level_logic_error_if_needed`
    /// logs `"Skin parse failed for c"` and the id with the error's
    /// message (frame2.js:535–537).
    SkinParseFailed(f64),
}
