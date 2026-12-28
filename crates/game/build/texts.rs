//! The texts of the game build that are behavior: where a map can make the
//! game turn one of its own functions into text, the Rust code needs that
//! exact text. The Rust sources hold none of them; this writes each as a
//! constant from the build's texts table, `mapping/<build>/texts.json`.
use crate::json::Json;
use std::fmt::Write;

/// The Rust source of the constants, from the texts table's JSON.
///
/// # Errors
/// The table has no `texts` array, or an entry has no `constant`, `what`
/// or `text`.
pub(crate) fn source(table: &Json) -> Result<String, String> {
    let Some(Json::Array(texts)) = table.get("texts") else {
        return Err(String::from("the texts table has no texts"));
    };
    let mut source = String::new();
    for entry in texts {
        let field = |key: &str| {
            entry
                .get(key)
                .and_then(Json::as_text)
                .ok_or_else(|| format!("a text of the texts table has no {key}"))
        };
        let (constant, what, text) = (field("constant")?, field("what")?, field("text")?);
        writeln!(source, "/// {what}.").map_err(|error| error.to_string())?;
        writeln!(source, "pub const {constant}: &str = {text:?};")
            .map_err(|error| error.to_string())?;
    }
    Ok(source)
}
