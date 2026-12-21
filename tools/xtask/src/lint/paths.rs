use crate::lint::verify;
#[test]
fn paths() -> syn::Result<()> {
    for source in [
        "use super::item;",
        "fn demo(){self::item();}",
        "#[path=\"other.rs\"] mod other;",
        "use crate::module::*;",
    ] {
        verify("use crate::item::{self, Name};", source, false)?;
    }
    Ok(())
}
