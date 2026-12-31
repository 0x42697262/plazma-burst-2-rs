//! The desktop window on the translated game `pb2_game`.
//!
//! It draws with `tiny-skia` and ports of the pinned browser's Skia where
//! the canvas's pixels differ. Text in the page's web fonts is shaped and
//! measured by `pb2_text`, which takes its glyph outlines, hinting and
//! metrics from `skrifa` (with `read-fonts`)
//! at the versions the pinned Chrome vendors in `third_party/rust`
//! (0.46.2 and 0.43.3, pinned with `=`): its Linux build loads every web
//! font through Skia's Fontations backend, so the same crates give the
//! same hinted outlines; a newer version may move a glyph's edges.
#[cfg(not(target_arch = "wasm32"))]
mod desktop;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    match desktop::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() -> Result<(), String> {
    Err("The desktop window requires a native target".into())
}
