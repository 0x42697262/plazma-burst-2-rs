use crate::lint::verify;
#[test]
fn parameters() -> syn::Result<()> {
    for source in [
        "struct Test<T>(T);",
        "fn test<'a>(){}",
        "fn test<const N:usize>(){}",
    ] {
        verify("fn test<'world,Value>(arg:&'world Value){}", source, false)?;
    }
    Ok(())
}
