# Campaign cache

Follow the [oracle setup](../../tools/oracle/README.md) to verify the local game first. Use `tools/fetch_campaign --check` to compare every
committed file to the pinned build. On a clean extraction use `tools/fetch_campaign`
without arguments. Existing files are never overwritten.

The level selector iterates 42 entries and displays their one-based numbers
(frame2.js:2369, screens/Campaign.js:201,264–270). Difficulty.js:139,172,207,242
requests the zero-based identifier wrapped in c and a. The HTML5 loader at
frame2.js:19956–19980 uses the preloaded value when present. All 42 are present.
The URL-encoded POST at 19981–20004 is a cache miss path. A public request for
each of the first two levels returned the unpublished marker.

Each .map holds the exact UTF-8 string value passed to the loader, without an
added newline. The manifest records the build and extraction date once for the
set. Each entry gives the source URL of its literal and the assignment line in
frame2.js:19859–19949. Level 41 uses an inline literal at 19946. The other
values come from _strings.js. Preserve the original packed format.
