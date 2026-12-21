//! Workspace checks run by cargo xtask lint.
#[cfg(not(target_arch = "wasm32"))]
mod lint;
#[cfg(not(target_arch = "wasm32"))]
mod workspace;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if !std::env::args().skip(1).eq(["lint"]) {
        return Err("Usage: cargo xtask lint".into());
    }
    workspace::check()
}

#[cfg(target_arch = "wasm32")]
fn main() {}
