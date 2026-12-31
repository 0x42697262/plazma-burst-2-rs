//! A gun's `sou`, the sound source it plays when it fires: the page's
//! source of a library sound its class names, one a trigger defines for
//! it, `null` or `undefined`.
use alloc::string::String;

/// A gun's `sou`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum FiringSound {
    /// `undefined`: the class's script gives none.
    #[default]
    Undefined,
    /// `null`: the class's script or a trigger gave no sound.
    Null,
    /// The page's sound source of this library sound, a property of the
    /// root that the sound list defines (`DefineSoundSource` of the name
    /// after `new`), which every gun whose class names it shares.
    Library(&'static str),
    /// `DefineSoundSource(name)` of a trigger: a source of this gun
    /// alone.
    Defined(String),
}

impl FiringSound {
    /// `sou != null`, which reads as the source's truth too: a source is
    /// an object.
    #[must_use]
    pub fn is_set(&self) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Library(_) | Self::Defined(_) => true,
        }
    }

    /// The source's `resource_name`, the library's id its `play` starts;
    /// `None` without a source.
    #[must_use]
    pub fn resource_name(&self) -> Option<&str> {
        match self {
            Self::Undefined | Self::Null => None,
            Self::Library(name) => Some(name),
            Self::Defined(name) => Some(name.as_str()),
        }
    }
}
