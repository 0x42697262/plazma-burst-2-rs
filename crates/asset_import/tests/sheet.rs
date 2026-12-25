//! Synthetic one-pixel sheet tests without original game data.
#![forbid(unsafe_code)]
#![cfg(feature = "sprite-sheets")]

use pb2_asset_import::{Atlas, ImportError};

const IMAGE: &str = "scene.png";
const SYMBOL: &str = "test-part_instance_1";
const RECORD: &str = r#"{"schema_version": 1, "image": "scene.png", "parts": [{"symbol": "test-part_instance_1", "line": 5, "frames": [[0,0,0,0,0,0,0],[0,0,1,1,0,0.25,-0.75],[0,0,1,1,0,0.25,-0.75]]}]}"#;
const PIXEL: [u8; 4] = [17, 41, 69, 121];

fn sheet() -> Result<Vec<u8>, png::EncodingError> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&PIXEL)?;
    writer.finish()?;
    Ok(bytes)
}

#[test]
fn original_frame_numbers_include_blanks_and_repeats() -> Result<(), ImportError> {
    const SECOND: usize = 2;
    const THIRD: usize = 3;
    let atlas = Atlas::decode(RECORD, IMAGE, &sheet().map_err(|_| ImportError::Image)?)?;
    assert_eq!(atlas.frame(SYMBOL, 0), None);
    assert_eq!(
        atlas.extract(atlas.frame(SYMBOL, 1).ok_or(ImportError::Frame)?)?,
        None
    );
    let visible = atlas.frame(SYMBOL, SECOND).ok_or(ImportError::Frame)?;
    assert_eq!(Some(visible), atlas.frame(SYMBOL, THIRD));
    assert_eq!(
        visible.registration_horizontal.to_bits(),
        0.25_f64.to_bits()
    );
    assert_eq!(
        visible.registration_vertical.to_bits(),
        (-0.75_f64).to_bits()
    );
    let exported = atlas.extract(visible)?.ok_or(ImportError::Frame)?;
    let mut reader = png::Decoder::new(exported.as_slice())
        .read_info()
        .map_err(|_| ImportError::Image)?;
    let mut actual = [0; PIXEL.len()];
    reader
        .next_frame(&mut actual)
        .map_err(|_| ImportError::Image)?;
    assert_eq!(actual, PIXEL);
    Ok(())
}

#[test]
fn expressions_in_frame_data_are_rejected() -> Result<(), png::EncodingError> {
    let input = RECORD.replace("0.25", "calculate()");
    assert_eq!(
        Atlas::decode(&input, IMAGE, &sheet()?).err(),
        Some(ImportError::Metadata)
    );
    Ok(())
}

#[test]
fn source_rectangle_cannot_overflow() -> Result<(), png::EncodingError> {
    let input = RECORD.replace("[0,0,1,1", "[4294967295,0,1,1");
    assert_eq!(
        Atlas::decode(&input, IMAGE, &sheet()?).err(),
        Some(ImportError::Frame)
    );
    Ok(())
}

#[test]
fn declaration_cannot_choose_a_different_image() -> Result<(), png::EncodingError> {
    assert_eq!(
        Atlas::decode(RECORD, "other.png", &sheet()?).err(),
        Some(ImportError::WrongImage)
    );
    Ok(())
}
