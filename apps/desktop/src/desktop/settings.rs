use pb2_sim::{MovementInput, MovementKey, PhysicsQuality, Rate};
use serde::Deserialize;
use std::{collections::HashSet, path::PathBuf};
use winit::{event::MouseButton, keyboard::KeyCode};

/// HTML5 bindings from game/scripts/frame2.js:27189–27192,27213–27217,27396–27397.
/// `flash/pb2_re34_fla/MainTimeline.as:24915–24922,24941–24946,25060–25061`
/// also includes Control for crouch. HTML5 omits that alias.
const DEFAULTS: &str = r#"{
  "version":1,"rate":60,"physics":"full","window":[1600,800],
  "bindings":{
    "left":["KeyA","ArrowLeft"],"right":["KeyD","ArrowRight"],
    "jump":["KeyW","ArrowUp","Space"],"crouch":["KeyS","ArrowDown"],
    "blade":"Left","restart":"KeyR"
  }
}"#;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    rate: u32,
    physics: String,
    window: [u32; 2],
    bindings: Bindings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bindings {
    #[serde(default = "default_limp")]
    limp: Vec<KeyCode>,
    #[serde(default = "default_kinetic")]
    kinetic: Vec<KeyCode>,
    #[serde(default = "default_toggle")]
    toggle: Vec<KeyCode>,
    #[serde(default = "default_enable")]
    enable: Vec<KeyCode>,
    #[serde(default = "default_disable")]
    disable: Vec<KeyCode>,
    left: Vec<KeyCode>,
    right: Vec<KeyCode>,
    jump: Vec<KeyCode>,
    crouch: Vec<KeyCode>,
    pub(crate) blade: MouseButton,
    pub(crate) restart: KeyCode,
}

fn default_limp() -> Vec<KeyCode> {
    vec![KeyCode::KeyX]
}

fn default_kinetic() -> Vec<KeyCode> {
    vec![KeyCode::KeyC]
}

fn default_toggle() -> Vec<KeyCode> {
    vec![KeyCode::KeyZ]
}

fn default_enable() -> Vec<KeyCode> {
    vec![KeyCode::PageUp]
}

fn default_disable() -> Vec<KeyCode> {
    vec![KeyCode::PageDown]
}

impl Bindings {
    fn actions(&self) -> [(MovementKey, &[KeyCode]); 9] {
        [
            (MovementKey::Limp, &self.limp),
            (MovementKey::Kinetic, &self.kinetic),
            (MovementKey::Toggle, &self.toggle),
            (MovementKey::Enable, &self.enable),
            (MovementKey::Disable, &self.disable),
            (MovementKey::Left, &self.left),
            (MovementKey::Right, &self.right),
            (MovementKey::Jump, &self.jump),
            (MovementKey::Crouch, &self.crouch),
        ]
    }

    /// Shared release flags in game/scripts/frame2.js:27793–27800 and
    /// `flash/pb2_re34_fla/MainTimeline.as:25391–25406`.
    pub(crate) fn update(&self, key: KeyCode, pressed: bool, input: &mut MovementInput) {
        for (action, aliases) in self.actions() {
            if aliases.contains(&key) {
                input.set(action, pressed);
            }
        }
    }
}

pub(crate) struct Profile {
    pub(crate) rate: Rate,
    pub(crate) physics: PhysicsQuality,
    pub(crate) window: [u32; 2],
    pub(crate) bindings: Bindings,
}

impl Profile {
    fn load(path: Option<PathBuf>) -> Result<Self, String> {
        let Some(path) = path else {
            return Self::parse(DEFAULTS);
        };
        if !path.is_absolute() {
            return Err("PB2_SETTINGS requires an absolute JSON path".into());
        }
        let source = std::fs::read_to_string(&path)
            .map_err(|error| format!("{} — {error}", path.display()))?;
        Self::parse(&source).map_err(|error| format!("{} — {error}", path.display()))
    }

    fn parse(source: &str) -> Result<Self, String> {
        const VERSION: u32 = 1;
        const MAX_SIZE: u32 = 8192;
        let file: File = serde_json::from_str(source).map_err(|error| error.to_string())?;
        let mut errors = Vec::new();
        if file.version != VERSION {
            errors.push("Expected settings version 1".to_owned());
        }
        let rate = match file.rate {
            20 => Rate::Twenty,
            30 => Rate::Thirty,
            60 => Rate::Sixty,
            _ => {
                errors.push("rate must be 20, 30 or 60".to_owned());
                Rate::Sixty
            }
        };
        let physics = match file.physics.as_str() {
            "full" => PhysicsQuality::Full,
            "lite" => PhysicsQuality::Lite,
            _ => {
                errors.push("physics must be full or lite".to_owned());
                PhysicsQuality::Full
            }
        };
        let [width, height] = file.window;
        if !(crate::desktop::WIDTH..=MAX_SIZE).contains(&width)
            || !(crate::desktop::HEIGHT..=MAX_SIZE).contains(&height)
        {
            errors.push("window must be between 800x400 and 8192x8192".to_owned());
        }
        let mut used = HashSet::from([
            KeyCode::Escape,
            KeyCode::F1,
            KeyCode::F2,
            KeyCode::F3,
            KeyCode::F4,
            KeyCode::F5,
            KeyCode::F6,
        ]);
        if !used.insert(file.bindings.restart) {
            errors.push("Reserved restart key".to_owned());
        }
        for (action, keys) in file.bindings.actions() {
            if keys.is_empty() {
                errors.push(format!("Missing binding for {action:?}"));
            }
            for key in keys {
                if !used.insert(*key) {
                    errors.push(format!("Duplicate or reserved binding {key:?}"));
                }
            }
        }
        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }
        Ok(Self {
            rate,
            physics,
            window: file.window,
            bindings: file.bindings,
        })
    }
}

pub(crate) const CAMPAIGN_SCENE: &str = "c24a";
pub(crate) const FLOOR_SCENE: &str = "floor";
pub(crate) const CORRIDOR_SCENE: &str = "corridor";
pub(crate) const DEMO_SCENE: &str = "demo";

/// Validated once, before loading the stage or creating a window.
pub(crate) struct Settings {
    pub(crate) assets: PathBuf,
    pub(crate) frame: Option<PathBuf>,
    #[cfg(feature = "play")]
    pub(crate) scene: String,
    #[cfg(feature = "debug-views")]
    pub(crate) debug: bool,
    #[cfg(feature = "debug-views")]
    pub(crate) replay: Option<PathBuf>,
    pub(crate) profile: Profile,
}

impl Settings {
    pub(crate) fn load() -> Result<Self, String> {
        Self::collect(std::env::args_os().skip(1), |name| std::env::var_os(name))
    }
    fn collect(
        mut arguments: impl Iterator<Item = std::ffi::OsString>,
        mut read: impl FnMut(&str) -> Option<std::ffi::OsString>,
    ) -> Result<Self, String> {
        let mut errors = Vec::new();
        let assets = PathBuf::from(arguments.next().unwrap_or_default());
        if !assets.is_absolute() || !assets.is_dir() || arguments.next().is_some() {
            errors.push("Supply one absolute flash_export directory".to_owned());
        }
        let frame = read("PB2_FRAME").map(PathBuf::from);
        if frame
            .as_ref()
            .is_some_and(|path| !path.is_absolute() || path.is_file())
        {
            errors.push("PB2_FRAME requires an absolute directory path".to_owned());
        }
        let debug = match read("PB2_DEBUG").as_deref().map(std::ffi::OsStr::to_str) {
            None | Some(Some("0")) => false,
            Some(Some("1")) => true,
            _ => {
                errors.push("PB2_DEBUG must be 0 or 1".to_owned());
                false
            }
        };
        if debug && !cfg!(feature = "debug-views") {
            errors.push("PB2_DEBUG requires the debug-views feature".to_owned());
        }
        let replay = read("PB2_REPLAY").map(PathBuf::from);
        if let Some(path) = &replay {
            if !debug {
                errors.push("PB2_REPLAY requires PB2_DEBUG=1".to_owned());
            }
            if !path.is_absolute() || !path.is_file() {
                errors.push("PB2_REPLAY requires an absolute file path".to_owned());
            }
        }
        let selected = read("PB2_SCENE");
        let scene = selected
            .as_deref()
            .unwrap_or_else(|| std::ffi::OsStr::new(CAMPAIGN_SCENE))
            .to_str()
            .unwrap_or_default();
        if !matches!(
            scene,
            CAMPAIGN_SCENE | FLOOR_SCENE | CORRIDOR_SCENE | DEMO_SCENE
        ) {
            errors.push("Unknown PB2_SCENE".to_owned());
        }
        if selected.is_some() && !cfg!(feature = "play") {
            errors.push("PB2_SCENE requires the play feature".to_owned());
        }
        let profile = match Profile::load(read("PB2_SETTINGS").map(PathBuf::from)) {
            Ok(profile) => profile,
            Err(message) => {
                errors.push(message);
                return Err(errors.join("\n"));
            }
        };
        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }
        Ok(Self {
            assets,
            frame,
            profile,
            #[cfg(feature = "play")]
            scene: scene.to_owned(),
            #[cfg(feature = "debug-views")]
            debug,
            #[cfg(feature = "debug-views")]
            replay,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::desktop::settings::{DEFAULTS, Profile};
    #[test]
    fn aggregate_startup_errors() {
        let mut seen = std::collections::HashSet::new();
        let result = crate::desktop::settings::Settings::collect(std::iter::empty(), |name| {
            assert!(seen.insert(name.to_owned()));
            Some("invalid".into())
        });
        let message = result.err().unwrap_or_default();
        for field in [
            "flash_export",
            "PB2_SETTINGS",
            "PB2_FRAME",
            "PB2_REPLAY",
            "PB2_DEBUG",
            "PB2_SCENE",
        ] {
            assert!(message.lines().any(|line| line.contains(field)));
        }
    }
    #[test]
    fn shared_release() -> Result<(), String> {
        use pb2_sim::{Horizontal, MovementInput};
        use winit::keyboard::KeyCode;
        let keys = Profile::parse(DEFAULTS)?.bindings;
        let mut input = MovementInput::default();
        keys.update(KeyCode::KeyA, true, &mut input);
        keys.update(KeyCode::ArrowLeft, true, &mut input);
        assert!(matches!(input.sample().0, Horizontal::Left));
        keys.update(KeyCode::KeyA, false, &mut input);
        assert!(!matches!(input.sample().0, Horizontal::Left));
        Ok(())
    }

    #[test]
    fn validate_profile() -> Result<(), String> {
        let legacy = Profile::parse(DEFAULTS)?;
        assert_eq!(legacy.bindings.limp, [winit::keyboard::KeyCode::KeyX]);
        let remapped = DEFAULTS.replace("\"blade\"", "\"limp\":[\"KeyB\"],\"blade\"");
        assert_eq!(
            Profile::parse(&remapped)?.bindings.limp,
            [winit::keyboard::KeyCode::KeyB]
        );
        assert!(Profile::parse(&remapped.replace("KeyB", "KeyC")).is_err());
        for (from, to) in [
            ("KeyD", "KeyA"),
            ("KeyA", "Unknown"),
            ("full", "low"),
            ("1600", "0"),
            ("60,", "40,"),
            ("version\":1", "version\":2"),
        ] {
            assert!(Profile::parse(&DEFAULTS.replace(from, to)).is_err());
        }
        Ok(())
    }
}
