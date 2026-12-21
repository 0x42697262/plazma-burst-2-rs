//! Local atlas conversion. Only this adapter reads or writes files.
#![forbid(unsafe_code)]
mod paths;
mod text;
use pb2_asset_import::Atlas;
use pb2_preview::read;
use std::{env, fs::File, io::Write, path::Path, process::ExitCode};

fn run() -> Result<(), String> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let [root, options @ ..] = arguments.as_slice() else {
        return Err(text::USAGE.into());
    };
    let directory = Path::new(root);
    if !directory.is_absolute() {
        return Err(text::USAGE.into());
    }
    let mut total = 0usize;
    for sheet in paths::SHEETS {
        if options.first().is_some_and(|selected| selected != sheet) {
            continue;
        }
        let metadata = read(
            &directory.join(sheet).with_extension(pb2_preview::METADATA),
            pb2_preview::MAX_METADATA,
        )?;
        let image = directory.join(sheet).with_extension(pb2_preview::IMAGE);
        let name = image
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(text::USAGE)?;
        let pixels = read(&image, pb2_preview::MAX_IMAGE)?;
        let atlas = Atlas::decode(
            std::str::from_utf8(&metadata).map_err(|_| text::ENCODING)?,
            name,
            &pixels,
        )
        .map_err(|error| format!("{sheet} {error:?}"))?;
        let count = atlas
            .parts()
            .iter()
            .map(|part| part.frames.len())
            .sum::<usize>();
        total = total.saturating_add(count);
        println!("{sheet}  {:?}  {count} frames", atlas.dimensions());
        if options.is_empty() {
            continue;
        }
        let [_, symbol, ordinal, output] = options else {
            return Err(text::USAGE.into());
        };
        let number = ordinal
            .to_str()
            .and_then(|value| value.parse().ok())
            .ok_or(text::USAGE)?;
        let symbol = symbol.to_str().ok_or(text::USAGE)?;
        let output = Path::new(output);
        if !output.is_absolute()
            || output
                .extension()
                .is_none_or(|extension| extension != pb2_preview::IMAGE)
        {
            return Err(text::USAGE.into());
        }
        let encoded = convert(&atlas, sheet, symbol, number)?;
        File::create_new(output)
            .and_then(|mut file| file.write_all(&encoded))
            .map_err(|error| error.to_string())?;

        return Ok(());
    }
    if total == 0 {
        return Err(text::MISSING.into());
    }
    println!("{total} frames");
    Ok(())
}

fn convert(atlas: &Atlas, sheet: &str, symbol: &str, number: usize) -> Result<Vec<u8>, String> {
    #[cfg(not(feature = "spawn-preview"))]
    let _ = sheet;
    #[cfg(feature = "spawn-preview")]
    if sheet == pb2_preview::SKINS && matches!(symbol, paths::SPAWN | paths::PSI | paths::POSE) {
        let equipment = if symbol == paths::PSI {
            pb2_sim::Equipment::EmptyHands
        } else {
            pb2_sim::Equipment::Armed
        };
        let skin = u16::try_from(number).map_err(|_| text::USAGE)?;
        let pose = if symbol == paths::POSE {
            pb2_preview::preview::read_pose(skin, std::io::stdin().lock())?
        } else {
            pb2_sim::SpawnPose::new(skin).ok_or(text::MISSING)?
        };
        return pb2_preview::preview::render(atlas, &pose, equipment);
    }
    let frame = atlas.frame(symbol, number).ok_or(text::MISSING)?;
    println!("{frame:?}");
    atlas
        .extract(frame)
        .map_err(|error| format!("{error:?}"))?
        .ok_or_else(|| text::BLANK.into())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
