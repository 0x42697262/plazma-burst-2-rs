//! `measureText` against the pinned browser's: `fixtures/chrome-measures.json`
//! holds each text of tools/oracle/text-measure.ts in each font and each
//! alignment, its width and its `actualBoundingBox` fields as the hex of
//! their bits.
use pb2_text::{Align, WebFonts, parse_font};

/// A number of the fixture, the hex of its bits.
fn number(text: &str) -> Result<f64, String> {
    u64::from_str_radix(text, 16)
        .map(f64::from_bits)
        .map_err(|error| error.to_string())
}

/// Every width and ink box equals the browser's, to the bit.
#[test]
fn the_measures_match_the_browsers() -> Result<(), String> {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/chrome-measures.json"),
    )
    .map_err(|error| error.to_string())?;
    let rows: Vec<Vec<String>> = parse_rows(&text)?;
    let mut fonts = WebFonts::default();
    let mut differences = Vec::new();
    for row in &rows {
        let [font, align, measured, width, left, right, ascent, descent] = row.as_slice() else {
            return Err(format!("a row of {} values", row.len()));
        };
        let (size, family) = parse_font(font).ok_or("a font")?;
        let align = Align::of(align).ok_or("an alignment")?;
        let loaded = fonts.family(family).ok_or("a family")?;
        let found = loaded.measure(measured, size);
        let ink = loaded.ink_box(measured, size, align);
        let produced = [
            f64::from(found.width),
            ink.left,
            ink.right,
            ink.ascent,
            ink.descent,
        ];
        let wanted = [
            number(width)?,
            number(left)?,
            number(right)?,
            number(ascent)?,
            number(descent)?,
        ];
        if produced.map(f64::to_bits) != wanted.map(f64::to_bits) {
            differences.push(format!(
                "{font} {measured:?}: wanted {wanted:?}, produced {produced:?}"
            ));
        }
    }
    assert!(
        differences.is_empty(),
        "{} of {} differ:\n{}",
        differences.len(),
        rows.len(),
        differences.join("\n")
    );
    Ok(())
}

/// The fixture's rows: a JSON array of arrays of strings.
fn parse_rows(text: &str) -> Result<Vec<Vec<String>>, String> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut characters = text.trim().chars().peekable();
    let mut depth = 0;
    while let Some(character) = characters.next() {
        match character {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 1 {
                    rows.push(std::mem::take(&mut row));
                }
            }
            '"' => {
                let mut value = String::new();
                while let Some(inner) = characters.next() {
                    match inner {
                        '"' => break,
                        '\\' => match characters.next() {
                            Some('u') => {
                                let code: String = characters.by_ref().take(4).collect();
                                let number = u32::from_str_radix(&code, 16)
                                    .map_err(|error| error.to_string())?;
                                value.push(char::from_u32(number).ok_or("a character")?);
                            }
                            Some(escaped) => value.push(escaped),
                            None => return Err("an unended escape".to_owned()),
                        },
                        other => value.push(other),
                    }
                }
                row.push(value);
            }
            _ => {}
        }
    }
    Ok(rows)
}
