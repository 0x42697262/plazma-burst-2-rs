//! The command line: one absolute path to the HTML5 build's
//! `flash_export` directory.
use std::path::PathBuf;

/// The window's size in screen pixels: the stage at twice its size.
const WINDOW: [u32; 2] = [1600, 800];

/// What the window needs from the command line.
#[derive(Debug)]
pub(crate) struct Settings {
    /// The `flash_export` directory.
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
        let assets = PathBuf::from(arguments.next().unwrap_or_default());
        if !assets.is_absolute() || !assets.is_dir() || arguments.next().is_some() {
            return Err("Supply one absolute flash_export directory".to_owned());
        }
        Ok(Self {
            assets,
            window: WINDOW,
        })
    }
}

#[cfg(test)]
mod tests {
    /// A relative path, a missing one and two paths are refused.
    #[test]
    fn one_absolute_directory() {
        use crate::desktop::settings::Settings;
        use std::ffi::OsString;
        assert!(Settings::collect(Vec::<OsString>::new().into_iter()).is_err());
        assert!(Settings::collect(vec![OsString::from("flash_export")].into_iter()).is_err());
        let root = std::env::temp_dir().into_os_string();
        assert!(Settings::collect(vec![root.clone(), root.clone()].into_iter()).is_err());
        assert!(Settings::collect(vec![root].into_iter()).is_ok());
    }
}
