//! The command line, which takes no argument: the window reads the game's
//! media from the repository's `assets/`.
use std::path::PathBuf;

/// The window's size in screen pixels: the stage at twice its size.
const WINDOW: [u32; 2] = [1600, 800];

/// The repository's `assets/`, from this crate's folder.
const ASSETS: &str = "../../assets";

/// What the window needs from the command line.
#[derive(Debug)]
pub(crate) struct Settings {
    /// The `assets/` directory.
    pub(crate) assets: PathBuf,
    /// The window's size in screen pixels.
    pub(crate) window: [u32; 2],
}

impl Settings {
    /// The settings of this process's arguments.
    pub(crate) fn load() -> Result<Self, String> {
        Self::collect(std::env::args_os().skip(1))
    }

    fn collect(mut arguments: impl Iterator<Item = std::ffi::OsString>) -> Result<Self, String> {
        if arguments.next().is_some() {
            return Err("The game takes no arguments: it reads assets/".to_owned());
        }
        Ok(Self {
            assets: default_assets(),
            window: WINDOW,
        })
    }
}

/// The repository's `assets/`.
pub(crate) fn default_assets() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(ASSETS)
}

#[cfg(test)]
mod tests {
    /// No argument gives `assets/`; any argument is refused.
    #[test]
    fn no_argument_reads_assets() {
        use crate::desktop::settings::Settings;
        use std::ffi::OsString;
        let settings = Settings::collect(Vec::<OsString>::new().into_iter());
        assert!(settings.is_ok_and(|settings| settings.assets.join("images").is_dir()));
        assert!(Settings::collect(vec![OsString::from("flash_export")].into_iter()).is_err());
    }
}
