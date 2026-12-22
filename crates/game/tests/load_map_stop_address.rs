//! The loader's stop address `$Мe0ТIp` and the `catch`'s error text
//! (frame2.js:14483–14520). `replay_load_map` compares the address with
//! the original at each checkpoint where a capture recorded it.
#![cfg(feature = "physics")]

use pb2_game::map_load::finish::{ErrorReport, compose_last_error};
use pb2_game::map_load::stop_address::StopAddress;

/// The address starts as the text `"0"` (frame2.js:10543) and is
/// written into the text as `String()` writes it.
#[test]
fn the_address_reads_as_javascript_writes_it() {
    assert_eq!(StopAddress::default().to_text(), "0");
    assert_eq!(StopAddress::Number(15.1).to_text(), "15.1");
    assert_eq!(StopAddress::Number(1004.0).to_text(), "1004");
}

/// The text as the `catch` builds it, with a line over 78 UTF-16 units
/// split and the rest put on the next line.
#[test]
fn the_error_text_splits_long_lines() {
    let report = ErrorReport {
        cur_loading: "c24a",
        code: None,
        message: "Cannot read properties of undefined (reading 'x')",
        stop_address: "4002; gun_rifle",
        map_length: 1234,
        viewer: "undefined",
        engine: "\"Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko)\"",
    };
    let text = compose_last_error(&report);
    let expected = "Map \"c24a\" start failed due to error.\n\nError message: Cannot read properties of undefined (reading 'x')\nLoadMap_StopAddress: 4002; gun_rifle\nMap size: 1234 bytes | Viewer: undefined\nJS Engine: \"Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Ge\ncko)\"";
    assert_eq!(text.as_deref(), Some(expected));
    let coded = compose_last_error(&ErrorReport {
        code: Some("7"),
        ..report
    });
    assert!(
        coded
            .unwrap_or_default()
            .contains("Error code: 7\nError message: Cannot")
    );
}
