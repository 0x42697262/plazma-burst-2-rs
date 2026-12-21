use crate::lint::verify;
#[test]
fn conditions() -> syn::Result<()> {
    verify(
        "fn test(){let value=if flag{1}else{2};}",
        "fn test(){call(if flag{1}else{2});}",
        false,
    )?;
    verify(
        "fn test()->usize{if flag{1}else{2}}",
        "fn test(){let value=if flag{if next{1}else{2}}else{3};}",
        false,
    )
}
