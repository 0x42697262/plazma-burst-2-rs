//! The game's save file: the text the page keeps in the browser's stored
//! item of the game (`JSON.stringify` of its `data` object). The window
//! reads it at the start and writes it when the game saves or a setting
//! changes. `PB2_SAVE` names the file; by default it is
//! `pb2_desktop/plazma_burst2.json` in the user's configuration folder.
//! A copy of the browser's item can be put there to play with its
//! settings.
use pb2_game::page::settings::{SaveData, SaveValue};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// The variable that names the save file.
const SAVE_VARIABLE: &str = "PB2_SAVE";

/// The save's folder and file under the configuration folder.
const SAVE_FILE: &str = "pb2_desktop/plazma_burst2.json";

/// The text `String(object)` gives an object.
const OBJECT_TEXT: &str = "[object Object]";

/// The save file and the object read from it.
#[derive(Debug, Clone)]
pub(crate) struct SaveFile {
    path: Option<PathBuf>,
    object: Map<String, Value>,
}

impl SaveFile {
    /// The save of `PB2_SAVE` or the default path; an empty save where the
    /// file is missing or unreadable (the page's `{}`).
    pub(crate) fn open() -> Self {
        let path = std::env::var_os(SAVE_VARIABLE)
            .map(PathBuf::from)
            .or_else(default_path);
        let object = path.as_deref().map(read).unwrap_or_default();
        Self { path, object }
    }

    /// The save's values for the page.
    pub(crate) fn data(&self) -> SaveData {
        self.object
            .iter()
            .map(|(key, value)| (key.clone(), to_save_value(value)))
            .collect()
    }

    /// Take the page's values into the save and write it. A value the page
    /// holds as an array or object keeps the file's own.
    ///
    /// # Errors
    /// The file's error text.
    pub(crate) fn write(&mut self, data: &SaveData) -> Result<(), String> {
        for (key, value) in data {
            if let Some(json) = to_json(value) {
                self.object.insert(key.clone(), json);
            }
        }
        self.object.remove("");
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        let text = serde_json::to_string(&self.object).map_err(|error| error.to_string())?;
        std::fs::write(path, text).map_err(|error| format!("{} — {error}", path.display()))
    }
}

/// `$XDG_CONFIG_HOME` or `~/.config`, with the save's file.
fn default_path() -> Option<PathBuf> {
    let folder = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(folder.join(SAVE_FILE))
}

/// The object of the file at `path`, empty where it has none.
fn read(path: &Path) -> Map<String, Value> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    match serde_json::from_str(&text) {
        Ok(Value::Object(object)) => object,
        _ => Map::new(),
    }
}

/// A JSON value as the page holds it.
fn to_save_value(value: &Value) -> SaveValue {
    match value {
        Value::Null => SaveValue::Null,
        Value::Bool(flag) => SaveValue::Boolean(*flag),
        Value::Number(number) => SaveValue::Number(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => SaveValue::Text(text.clone()),
        Value::Array(items) => SaveValue::Object(array_text(items)),
        Value::Object(_) => SaveValue::Object(OBJECT_TEXT.into()),
    }
}

/// `String(array)`: the items' texts joined by commas, `null` as empty.
fn array_text(items: &[Value]) -> String {
    items
        .iter()
        .map(|item| match item {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            Value::Array(inner) => array_text(inner),
            Value::Object(_) => OBJECT_TEXT.into(),
            Value::Bool(_) | Value::Number(_) => item.to_string(),
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// The JSON of a page value as `JSON.stringify` writes it (a NaN or
/// infinite number as `null`); `None` for an array or object.
fn to_json(value: &SaveValue) -> Option<Value> {
    let json = match value {
        SaveValue::Number(number) => {
            serde_json::Number::from_f64(*number).map_or(Value::Null, Value::Number)
        }
        SaveValue::Boolean(flag) => Value::Bool(*flag),
        SaveValue::Text(text) => Value::String(text.clone()),
        SaveValue::Null => Value::Null,
        SaveValue::Object(_) => return None,
    };
    Some(json)
}
