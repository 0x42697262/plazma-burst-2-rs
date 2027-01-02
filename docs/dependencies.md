# Dependencies

Every crate the workspace depends on, who uses it and why. Versions live once, in the
workspace `Cargo.toml` (`[workspace.dependencies]`), except the desktop window's and the lint
tool's, which only their crate uses. `cargo deny` checks licenses, advisories and duplicates.
The translated game itself (`crates/game`) depends on `pb2_js_number` and `pb2_text`
alone ([style](style.md) §11).

## Workspace crates

| Crate | Used by | Purpose |
|---|---|---|
| `pb2_js_number` (`crates/js_number`) | `pb2_game` | JavaScript number semantics: `ToInt32`, rounding, the `Math` functions as V8 computes them |
| `pb2_text` (`crates/text`) | `pb2_game`, `apps/desktop` | The canvas's text shaping and measurement in the page's web fonts (`measureText`, a graphics' bounds after `writeText`: words, bidirectional runs, script runs, default ignorables hidden), equal to the pinned browser's to the bit (`chrome_measures`); the app draws its text from this one shaping |
| `pb2_game` (`crates/game`) | `apps/desktop` | The translated game |
| `pb2_map_format` (`crates/map_format`) | its own binary `campaign_inventory` | Map XML reading and the campaign inventory |
| `pb2_asset_import` (`crates/asset_import`) | `crates/preview`, `tools/asset_import` | Sprite sheets and media of `assets/` |
| `pb2_preview` (`crates/preview`) | `tools/asset_import` | Previews of imported assets |

## External crates

| Crate | Version | Used by | Purpose |
|---|---|---|---|
| `skrifa` | `=0.46.2` | `crates/text`, `apps/desktop` (its tests) | Glyph outlines, hinting (`HintingInstance`) and hinted advances of the page's web fonts |
| `read-fonts` | `=0.43.3` | `crates/text` (read through `skrifa::raw`, declared to hold the pin) | The font tables `skrifa` does not wrap: the positioning table's kerning (`GPOS`), the substitution table (`GSUB`) and the glyph classes (`GDEF`) |
| `unicode-bidi` | `=0.3.18` | `crates/text` | The Unicode bidirectional algorithm, for the visual runs of a text that may hold right to left characters (Blink's `BidiParagraph` uses ICU; this is the version the pinned Chrome vendors, Unicode 16) |
| `unicode-script` | `0.5` | `crates/text` | The Unicode `Script` property, for a word's script runs and the script tags its fonts' layout is looked up by |
| `unicode-properties` | `0.1` (`general-category`) | `crates/text` | The Unicode general category: the marks of a font without glyph classes, the Arabic joining types the table leaves to it |
| `tiny-skia` | `0.11` | `apps/desktop` | Pixel buffers (`Pixmap`) and PNG reading and writing in the screenshot tests; the drawing itself is the port of Skia in `display/` |
| `num-traits` | `0.2` | `apps/desktop`, `crates/text` | Checked numeric conversions (`ToPrimitive`) in place of `as` casts |
| `serde_json` | `1` (`float_roundtrip`) | `apps/desktop`, `crates/asset_import`, `crates/map_format`, `tools/xtask`, the tests of `crates/game` | Settings, sprite sheet data, oracle samples and fixtures; `float_roundtrip` keeps every captured double exact |
| `libm` | `0.2` | `crates/js_number` | `fma`, `scalbn` and the other C math functions the number semantics need, the same on every host and on WASI |
| `png` | `0.17` | `crates/asset_import` | Decoding the game's images into `assets/` |
| `png` | `=0.18.1` | `apps/desktop` (not on WASI) | The PNG reader of the pinned Chrome, for textures |
| `turbojpeg` | `=1.6.0` | `apps/desktop` (not on WASI) | Statically linked libjpeg-turbo for JPEG textures |
| `font8x8` | `0.3` | `apps/desktop` (not on WASI) | The bitmap font of the window's overlay lines (stops, errors) |
| `winit` | `0.30` | `apps/desktop` (not on WASI) | The window and its input events |
| `pixels` | `0.15` | `apps/desktop` (not on WASI) | Presenting the drawn frame in the window |
| `getrandom` | `0.4` | `apps/desktop` (not on WASI) | The operating system's seed of a session's `Math.random` generator |
| `jiff` | `1.1` | `apps/desktop` (not on WASI) | The system time zone, for the dates the game reads from `Date` |
| `syn`, `proc-macro2` | `2`, `1` | `tools/xtask` | Parsing the Rust sources for `cargo xtask lint` |
| `ra-ap-rustc_lexer` | `=0.165.0` | `tools/xtask` | Rust's own lexer, for the comments and literals the lint checks (pinned: its API changes between releases) |
| `serde` | `1` | (declared, no member uses it on this branch) | |
| `criterion` | `0.8.2` | (declared, no member uses it on this branch) | Benchmarks |
| `stats_alloc` | `0.1.10` | (declared, no member uses it on this branch) | Allocation counting in the no-allocation tests |
| `flate2` | `1.1.11` | (declared, no member uses it on this branch) | Compressed fixtures |

## Why `skrifa` and `read-fonts` are pinned

The desktop app draws text to equal the pinned browser (Chrome for Testing 156.0.8078.4) pixel
for pixel. On Linux that Chrome loads every web font through Skia's Fontations backend, which
is `skrifa` and `read-fonts` compiled into the browser: the hinted outlines, the hinted
advances (Skia's `generateMetrics` takes the advance the hinting adjusts) and the autohinter's
results come from these crates. The versions are the ones Chromium vendors at that tag
(`third_party/rust/chromium_crates_io/Cargo.lock`: `skrifa` 0.46.2, `read-fonts` 0.43.3). Another
version can move a hinted point or an advance by a pixel, and the text comparisons
(`the_text_fields_match_the_browsers`, `the_cases_match_the_browsers`) would then fail. Move the
pin only together with the pinned browser. `crates/text` measures with the same versions,
so the game's measured texts (the HUD's team captions) equal the browser's
(`the_measures_match_the_browsers`).

## Bundled fallback fonts

`crates/text` also embeds two system fonts the pinned browser falls back to
for characters the page's web fonts lack (`assets/fallback-fonts/`, with
their SIL Open Font License 1.1 text and a README saying how the browser
picks them): Noto Sans Hebrew 3.001 (Hebrew, in every web font) and Noto
Nastaliq Urdu 4.000 (Arabic, in `EuropeExt`). `apps/desktop` loads two more
fonts from the same `noto-fonts` package in `assets/fallback-fonts/`:
Noto Sans Bold 2.015 (`bold Tahoma` chat lines and chat input) and
Noto Sans Regular 2.015 (`Arial` / `sans-serif` spawn text). They are not
the game's; `tools/assets/convert.ts` keeps the folder as it is.

## Desktop image decoders

The tracked image files are JPEG (47) and PNG (64: 33 RGB8, 31 RGBA8).
Both decode in process, with no runtime tools. The sound library currently
checks file presence only; it does not invoke a sound decoder.

* Blink 156.0.8078.4 (`jpeg_image_decoder.cc:194–203,546–556`) uses
  `JDCT_ISLOW`, fancy chroma upsampling and a progress monitor rejecting
  scan 100. `turbojpeg-sys` 1.2.0 builds libjpeg-turbo 3.1.0 from source
  with CMake, static by default (no system package discovery). The fresh
  decompressor leaves `FASTDCT` off, sets `FASTUPSAMPLE` off and permits
  at most 99 scans (`turbojpeg.c:163,2230–2231`). NASM is optional for SIMD
  on x86. A C toolchain and CMake are needed only at build time.
* Blink's `png_image_decoder.cc:24–29` calls `SkPngRustDecoder::Decode`.
  Chromium's `third_party/rust/chromium_crates_io/Cargo.lock` pins `png`
  0.18.1. At Skia `95ee33d7ec77`, `rust/png/FFI.rs:379–431,583–624`
  skips text chunks with the normal checksum and allocation defaults,
  expands RGB and grayscale transparency, and leaves indexed and RGBA
  data intact. The swizzle to 8-bit RGBA takes the high bytes and
  premultiplies once, rounding to nearest (`src/codec/SkSwizzler.cpp`).
  The shipped PNGs have no profile or animation chunks.
