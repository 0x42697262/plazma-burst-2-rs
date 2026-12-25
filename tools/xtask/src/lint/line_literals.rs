use crate::lint::check;
use crate::lint::original_lines::{OriginalLines, collect_parameters};
use std::collections::BTreeSet;

/// The lines the mapping would cite, and the parameters of `source`'s own
/// functions.
fn original(source: &str) -> syn::Result<OriginalLines> {
    let mut lines = OriginalLines {
        lines: BTreeSet::from([104, 2571, 12694, 36060, 78]),
        ..OriginalLines::default()
    };
    collect_parameters(&syn::parse_file(source)?, &mut lines.parameters);
    Ok(lines)
}

fn errors(source: &str) -> syn::Result<usize> {
    Ok(check(source, None, &original(source)?)?.len())
}

#[test]
fn a_mapped_line_given_as_a_line_is_refused() -> syn::Result<()> {
    assert_eq!(
        errors("fn load() -> Result<(), LoadError> { Err(LoadError::Thrown(12694)) }")?,
        1
    );
    assert_eq!(errors("fn stop() -> Stop { Stop::Untranslated(2571) }")?, 1);
    assert_eq!(
        errors("/// The cell loop.\nconst CELL_LOOP_LINE: u32 = 36060;")?,
        1
    );
    assert_eq!(
        errors("fn read(side: u8, line: u32) {}\nfn run() { read(1, 2571); }")?,
        1
    );
    assert_eq!(
        errors("fn run(turn: bool) { let line = if turn { 2571 } else { 12694 }; }")?,
        2
    );
    assert_eq!(
        errors("fn run() { let sites = Lines { first_line: 2571 }; }")?,
        1
    );
    assert_eq!(
        errors("fn hit_line(head: bool) -> (u32, u32) { (2571, 12694) }")?,
        2
    );
    Ok(())
}

#[test]
fn the_games_own_numbers_stay() -> syn::Result<()> {
    assert_eq!(
        errors("fn load() -> Result<(), LoadError> { Err(LoadError::Thrown(Site::ThirdPass1)) }")?,
        0
    );
    assert_eq!(
        errors("fn run(case: u32) { match case { 104 => run(105), _ => {} } }")?,
        0
    );
    assert_eq!(
        errors("fn run() { stop_address::set(level, 12694.0); }")?,
        0
    );
    assert_eq!(
        errors("fn run() -> LoadError { LoadError::Trigger(Some(104), Site::Case104) }")?,
        0
    );
    assert_eq!(
        errors("/// The longest line of the text.\nconst LAST_ERROR_LINE: usize = 78;")?,
        0
    );
    assert_eq!(
        errors("fn read(line: u32, side: u8) {}\nfn run() { read(Site::Read1, 104); }")?,
        0
    );
    assert_eq!(errors("/// A frame.\nconst FRAME: u32 = 2571;")?, 0);
    assert_eq!(errors("fn run() { let deadline = 12694; }")?, 0);
    Ok(())
}
