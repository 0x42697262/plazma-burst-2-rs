//! A gun's `sou`, the sound source it plays when it fires: the page's
//! source of a library sound its class names, one a trigger defines for
//! it, `null` or `undefined`.
use crate::sound_library::{DEFAULT_CUSTOM_VOLUME, library_custom_volume};
use alloc::string::String;

/// A gun's `sou`.
#[derive(Debug, Default, Clone, PartialEq)]
pub enum FiringSound {
    /// `undefined`: the class's script gives none.
    #[default]
    Undefined,
    /// `null`: the class's script or a trigger gave no sound.
    Null,
    /// The page's sound source of this library sound, a property of the
    /// root that the sound list defines (`DefineSoundSource` of the name
    /// after `new`), which every gun whose class names it shares; its
    /// `custom_volume` is the one the sound declarations set for it.
    Library(&'static str),
    /// `DefineSoundSource(name)` of a trigger (with `custom_volume` 1), or
    /// a sound source with its own `resource_name` and `custom_volume`.
    Defined(String, f64),
}

impl FiringSound {
    /// A new `DefineSoundSource(name)` with default `custom_volume` 1.
    #[must_use]
    pub const fn defined(name: String) -> Self {
        Self::Defined(name, DEFAULT_CUSTOM_VOLUME)
    }

    /// `sou != null`, which reads as the source's truth too: a source is
    /// an object.
    #[must_use]
    pub fn is_set(&self) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Library(_) | Self::Defined(_, _) => true,
        }
    }

    /// The source's `resource_name`, the library's id its `play` starts;
    /// `None` without a source.
    #[must_use]
    pub fn resource_name(&self) -> Option<&str> {
        match self {
            Self::Undefined | Self::Null => None,
            Self::Library(name) => Some(name),
            Self::Defined(name, _) => Some(name.as_str()),
        }
    }

    /// The source's `custom_volume`: the declared volume for a library
    /// source, the stored volume for a defined source, or 1 without a
    /// source.
    #[must_use]
    pub fn custom_volume(&self) -> f64 {
        match self {
            Self::Undefined | Self::Null => DEFAULT_CUSTOM_VOLUME,
            Self::Library(name) => library_custom_volume(name),
            Self::Defined(_, volume) => *volume,
        }
    }
}
