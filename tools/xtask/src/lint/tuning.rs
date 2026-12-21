use crate::lint::{check, verify};
#[test]
fn tuning() -> syn::Result<()> {
    verify(
        "/// game/scripts/frame2.js:45\nconst SIZE:usize=2;",
        "/// Missing source\nconst SIZE:usize=2;",
        true,
    )?;
    assert!(check("const SIZE:usize=2;", false)?.is_empty());
    Ok(())
}
