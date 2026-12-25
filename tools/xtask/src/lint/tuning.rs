use crate::lint::original_lines::OriginalLines;
use crate::lint::{check, verify};
#[test]
fn tuning() -> syn::Result<()> {
    verify(
        "/// Cited in mapping/.\nconst SIZE:usize=2;",
        "/// Missing from mapping/.\nconst LIMIT:usize=2;",
        true,
    )?;
    assert!(check("const LIMIT:usize=2;", None, &OriginalLines::default())?.is_empty());
    Ok(())
}
