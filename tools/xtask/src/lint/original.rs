use crate::lint::original_lines::OriginalLines;
use crate::lint::{check, verify};

/// A line that refers to the original, put together here so that this
/// file itself names nothing of the original.
fn seeded(parts: &[&str]) -> String {
    parts.concat()
}

#[test]
fn citations_of_the_original() -> syn::Result<()> {
    verify(
        "/// Original: V8 `Smi::kMaxValue`, src/objects/smi.h\nconst SIZE:usize=2;",
        &seeded(&[
            "/// Orig",
            "inal: `math_abs`, game/scr",
            "ipts/frame2.j",
            "s:5443\nconst SIZE:usize=2;",
        ]),
        false,
    )?;
    verify(
        "/// Plain words.\nconst SIZE:usize=2;",
        &seeded(&["/// Fla", "sh: `MathAbs`\nconst SIZE:usize=2;"]),
        false,
    )
}

#[test]
fn files_of_the_original() -> syn::Result<()> {
    verify(
        "/// The `game` script.\nconst SIZE:&str=\"game\";",
        &seeded(&["/// Read in actions.", "js.\nconst SIZE:usize=2;"]),
        false,
    )?;
    verify(
        "const SIZE:&str=\"main\";",
        &seeded(&["const SIZE:&str=\"MainTimeline.a", "s\";"]),
        false,
    )
}

#[test]
fn obfuscated_identifiers() -> syn::Result<()> {
    verify(
        "macro_rules! twice { ($value:expr) => { $value }; }",
        &seeded(&["const SIZE:&str=\"$", "\u{41c}\u{41c}\";"]),
        false,
    )?;
    assert!(
        !check(
            &seeded(&["/// The global `$", "lOMO1I`.\nconst SIZE:usize=2;"]),
            None,
            &OriginalLines::default()
        )?
        .is_empty()
    );
    assert!(
        check(
            "/// The `$crate` path.\nconst SIZE:usize=2;",
            None,
            &OriginalLines::default()
        )?
        .is_empty()
    );
    Ok(())
}
