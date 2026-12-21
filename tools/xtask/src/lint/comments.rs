use crate::lint::verify;
#[test]
fn comments() -> syn::Result<()> {
    verify(
        "/// Doc\nfn good(){let text=r#\"//\"#;}",
        "// comment",
        false,
    )?;
    verify("/** Doc */ fn good(){}", "/* comment */", false)
}
