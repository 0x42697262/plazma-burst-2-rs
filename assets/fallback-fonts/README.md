# Fallback fonts

The system fonts the pinned browser (Chrome for Testing 156.0.8078.4 on
the oracle's Linux host) draws a character with when the page's web font
lacks it. They are not the game's: they are added by hand and
`tools/assets/convert.ts` keeps this folder as it is.

| File | Font | Version | License | Drawn for |
|---|---|---|---|---|
| `NotoSansHebrew-Regular.ttf` | Noto Sans Hebrew Regular | 3.001 | SIL Open Font License 1.1 (`OFL.txt`) | Hebrew, in every web font of the page |
| `NotoNastaliqUrdu-Regular.ttf` | Noto Nastaliq Urdu Regular | 4.000 | SIL Open Font License 1.1 (`OFL.txt`) | Arabic, in `EuropeExt` (the name labels' font); `DejaVuSansMono` and `Roboto` hold Arabic |
| `NotoSans-Bold.ttf` | Noto Sans Bold | 2.015 | SIL Open Font License 1.1 (`OFL.txt`) | System `bold Tahoma` (chat lines and chat input box; `fc-match "Tahoma:bold"`) |
| `NotoSans-Regular.ttf` | Noto Sans Regular | 2.015 | SIL Open Font License 1.1 (`OFL.txt`) | System `Arial` / `sans-serif` (`SpawnText` bubbles and plain UI text; `fc-match "sans-serif"`) |

All four come from the host's `noto-fonts` package (2026.08.01), unchanged.

How the browser picks them: `gfx::GetFallbackFontForChar`
(`ui/gfx/font_fallback_linux.cc` at the pinned tag) sorts every font with
fontconfig (`FcFontSort` of a pattern holding only the locale, `en-US`
here, and `scalable`, after the configuration's substitutions), keeps the
TrueType and CFF files it can read, and takes the first whose character
set holds the character. `node tools/oracle/font-fallback.ts` prints the
fonts the browser itself used for Hebrew and Arabic names in each web font
(`CSS.getPlatformFontsForNode`); `fc-match -a ':lang=en-US:scalable=true'`
gives the same order (Noto Sans Hebrew is the first font with U+05D0,
Noto Nastaliq Urdu the first with U+0628).
