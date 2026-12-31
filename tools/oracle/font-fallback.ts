/**
 * Prints the fonts the pinned browser draws each text of `TEXTS` with, in
 * each web font of the page (`game/fonts/`, loaded as the page's
 * `@font-face` rules load them): the browser's own answer
 * (`CSS.getPlatformFontsForNode` of an element holding the text in that
 * font, with its glyph count per font), and `navigator.language`, the
 * locale the system fallback (fontconfig's sort for that language,
 * ui/gfx/font_fallback_linux.cc) is asked with.
 *
 *     PB2_CHROMIUM=<headless shell> node tools/oracle/font-fallback.ts
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { launch } from "#oracle/browser";

/** The page's web fonts: family and file. */
const FONTS = [
  ["EuropeExt", "EuropeExtNonBold.otf"],
  ["DejaVuSansMono", "DejaVuSansMono.ttf"],
  ["Roboto", "Roboto.ttf"],
] as const;

/** Names in Hebrew, in Arabic, mixed with Latin, and the two together. */
export const TEXTS = ["שלום", "דוד כהן", "Proxy דוד", "مرحبا", "علي (لا)", "Ali علي", "שלום مرحبا"];

const browser = await launch(false, 0, true);
try {
  const page = await browser.newPage();
  const fonts = FONTS.map(([family, file]) => ({
    family,
    data: readFileSync(join("game/fonts", file)).toString("base64"),
  }));
  const language = await page.evaluate(async ([faces, texts]) => {
    for (const { family, data } of faces) {
      const bytes = Uint8Array.from(atob(data), (character) => character.charCodeAt(0));
      const face = new FontFace(family, bytes.buffer);
      await face.load();
      document.fonts.add(face);
    }
    for (const { family } of faces)
      for (const text of texts) {
        const element = document.createElement("div");
        element.style.font = "30px " + family;
        element.textContent = text;
        document.body.append(element);
      }
    return navigator.language;
  }, [fonts, TEXTS] as const);
  const session = await page.context().newCDPSession(page);
  await session.send("DOM.enable");
  await session.send("CSS.enable");
  const { root } = await session.send("DOM.getDocument", { depth: -1 });
  const { nodeIds } = await session.send("DOM.querySelectorAll", { nodeId: root.nodeId, selector: "body > div" });
  console.log("navigator.language " + language);
  let index = 0;
  for (const { family } of fonts)
    for (const text of TEXTS) {
      const nodeId = nodeIds[index++];
      const { fonts: used } = await session.send("CSS.getPlatformFontsForNode", { nodeId });
      const names = used.map((font) => font.familyName + " (" + font.postScriptName + ", " + font.glyphCount + (font.isCustomFont ? ", web" : "") + ")");
      console.log(family + "\t" + JSON.stringify(text) + "\t" + names.join("; "));
    }
} finally {
  await browser.close();
}
