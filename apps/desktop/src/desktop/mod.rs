//! The desktop window: one level of the translated game `pb2_game`
//! ([`game`]), drawn with the HTML5 build's textures ([`media`]) and the
//! settings of the command line ([`settings`]).
#[cfg(feature = "audio")]
mod audio;
mod game;
mod media;
mod overlay;
mod settings;

/// Width of the stage, in pixels.
const WIDTH: u32 = 800;
/// Height of the stage, in pixels.
const HEIGHT: u32 = 400;

/// Open the window on the level of `PB2_MAP`.
pub(super) fn run() -> Result<(), String> {
    let settings = settings::Settings::load()?;
    game::run(&settings)
}
