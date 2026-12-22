use crate::workspace::allowed;
#[test]
fn dependency_boundaries() {
    assert!(allowed("pb2_game", "pb2_js_number", true));
    assert!(allowed("pb2_js_number", "libm", false));
    assert!(!allowed("pb2_desktop", "pb2_preview", true));
    assert!(allowed("pb2_desktop", "pb2_game", true));
    assert!(!allowed("pb2_game", "pb2_desktop", true));
    assert!(!allowed("pb2_map_format", "xtask", true));
    assert!(!allowed("pb2_js_number", "serde", false));
    assert!(!allowed("pb2_asset_import", "std", false));
}
