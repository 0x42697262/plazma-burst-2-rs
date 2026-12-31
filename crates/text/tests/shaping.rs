//! The canvas's text preparation and `HarfBuzz`'s handling of default
//! ignorables and right to left runs, on the page's fonts.
use pb2_text::WebFonts;
use pb2_text::shaping::Shaped;
use skrifa::{FontRef, MetadataProvider};

/// The glyph of `character` in the font file `file` of `assets/fonts`.
fn glyph(file: &[u8], character: char) -> Result<u32, String> {
    let font = FontRef::new(file).map_err(|error| error.to_string())?;
    font.charmap()
        .map(character)
        .map(skrifa::GlyphId::to_u32)
        .ok_or_else(|| format!("no glyph for {character:?}"))
}

/// Roboto's file.
const ROBOTO: &[u8] = include_bytes!("../../../assets/fonts/Roboto.ttf");

/// `EuropeExt`'s file.
const EUROPE: &[u8] = include_bytes!("../../../assets/fonts/EuropeExtNonBold.otf");

/// Each item's glyphs, in visual order.
fn glyphs(shaped: &Shaped) -> Vec<Vec<u32>> {
    shaped
        .words
        .iter()
        .map(|word| {
            word.runs
                .iter()
                .flatten()
                .map(|glyph| glyph.glyph)
                .collect()
        })
        .collect()
}

/// A zero width joiner is hidden as the font's space with no advance,
/// and the pair around it is kerned as if it were not there; a zero
/// width space, a soft hyphen and a mark of direction become word breaks
/// of their own, so no kerning crosses them.
#[test]
fn default_ignorables_are_hidden() -> Result<(), String> {
    let mut fonts = WebFonts::default();
    let font = fonts.family("EuropeExt").ok_or("no font")?;
    let kerned = font.measure("AV", 30.0).width;
    let joined = font.shape("A\u{200D}V", 30.0, 0.0);
    assert_eq!(joined.words.len(), 1);
    let space = glyph(EUROPE, ' ')?;
    assert_eq!(
        glyphs(&joined),
        vec![vec![glyph(EUROPE, 'A')?, space, glyph(EUROPE, 'V')?]]
    );
    assert!((joined.width() - kerned).abs() < f32::EPSILON);
    for broken in ["A\u{200B}V", "A\u{AD}V", "A\u{200E}V", "A\u{FEFF}V"] {
        let shaped = font.shape(broken, 30.0, 0.0);
        assert_eq!(shaped.words.len(), 3, "{broken:?}");
        assert!(shaped.width() > kerned, "{broken:?}");
    }
    Ok(())
}

/// A right to left run's words come in reverse order and its glyphs in
/// visual order, its brackets mirrored, between the left to right words.
#[test]
fn right_to_left_runs_are_reordered_and_mirrored() -> Result<(), String> {
    let mut fonts = WebFonts::default();
    let font = fonts.family("Roboto").ok_or("no font")?;
    let shaped = font.shape("ok دار (زر) ok", 30.0, 0.0);
    let ok = vec![glyph(ROBOTO, 'o')?, glyph(ROBOTO, 'k')?];
    let space = vec![glyph(ROBOTO, ' ')?];
    let house = vec![
        glyph(ROBOTO, 'ر')?,
        glyph(ROBOTO, 'ا')?,
        glyph(ROBOTO, 'د')?,
    ];
    let bracketed = vec![
        glyph(ROBOTO, '(')?,
        glyph(ROBOTO, 'ر')?,
        glyph(ROBOTO, 'ز')?,
        glyph(ROBOTO, ')')?,
    ];
    assert_eq!(
        glyphs(&shaped),
        vec![
            ok.clone(),
            space.clone(),
            bracketed,
            space.clone(),
            house,
            space,
            ok
        ]
    );
    Ok(())
}

/// Arabic letters that join take their initial and final forms (not the
/// character map's isolated glyph), a zero width non-joiner keeps them
/// apart, and lam with alef becomes one glyph.
#[test]
fn arabic_letters_join() -> Result<(), String> {
    let mut fonts = WebFonts::default();
    let font = fonts.family("Roboto").ok_or("no font")?;
    let beh = glyph(ROBOTO, 'ب')?;
    let joined = glyphs(&font.shape("بب", 30.0, 0.0));
    let [word] = joined.as_slice() else {
        return Err(format!("{joined:?}"));
    };
    assert_eq!(word.len(), 2);
    assert!(word.iter().all(|found| *found != beh), "{word:?}");
    let apart = glyphs(&font.shape("ب\u{200C}ب", 30.0, 0.0));
    let space = glyph(ROBOTO, ' ')?;
    assert_eq!(apart, vec![vec![beh, space, beh]]);
    let ligature = glyphs(&font.shape("لا", 30.0, 0.0));
    assert_eq!(ligature.first().map(Vec::len), Some(1), "{ligature:?}");
    Ok(())
}

/// Noto Sans Hebrew, the browser's fallback font for Hebrew.
const HEBREW: &[u8] = include_bytes!("../../../assets/fallback-fonts/NotoSansHebrew-Regular.ttf");

/// The characters a web font lacks are shaped in the fallback font, as
/// a run of their own: `Proxy דוד` in `EuropeExt` is `Proxy` in face 0,
/// the space item in face 0, and `דוד` in face 1 in visual order (right
/// to left), where the web font alone would give `.notdef`.
#[test]
fn hebrew_falls_back_to_noto_sans_hebrew() -> Result<(), String> {
    let mut fonts = WebFonts::default();
    let font = fonts.family("EuropeExt").ok_or("no EuropeExt")?;
    let shaped = font.shape("Proxy דוד", 30.0, 0.0);
    let faces: Vec<Vec<usize>> = shaped
        .words
        .iter()
        .map(|word| word.runs.iter().flatten().map(|glyph| glyph.face).collect())
        .collect();
    let last = shaped.words.last().ok_or("no words")?;
    let hebrew: Vec<u32> = last
        .runs
        .iter()
        .flatten()
        .map(|glyph| glyph.glyph)
        .collect();
    let dalet = glyph(HEBREW, 'ד')?;
    let vav = glyph(HEBREW, 'ו')?;
    assert_eq!(hebrew, vec![dalet, vav, dalet]);
    assert_eq!(faces.last(), Some(&vec![1, 1, 1]));
    assert!(
        faces
            .iter()
            .take(faces.len() - 1)
            .flatten()
            .all(|face| *face == 0)
    );
    assert!(glyph(EUROPE, 'ד').is_err());
    Ok(())
}

/// Arabic in `EuropeExt` falls back to Noto Nastaliq Urdu, whose
/// positioning moves glyphs off the baseline: its letters joined by
/// cursive attachment step up the line from the last to the first, and
/// its vowel marks take no advance and sit on their letters by offsets.
#[test]
fn nastaliq_positions_its_letters_and_marks() -> Result<(), String> {
    let mut fonts = WebFonts::default();
    let font = fonts.family("EuropeExt").ok_or("no EuropeExt")?;
    let shaped = font.shape("بِسْمِ", 30.0, 0.0);
    let glyphs: Vec<_> = shaped
        .words
        .iter()
        .flat_map(|word| word.runs.iter().flatten())
        .collect();
    assert!(glyphs.iter().all(|glyph| glyph.face == 2));
    assert!(glyphs.iter().any(|glyph| glyph.vertical_offset != 0));
    assert!(
        glyphs
            .iter()
            .any(|glyph| glyph.advance == 0 && glyph.horizontal_offset != 0)
    );
    Ok(())
}
