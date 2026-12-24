#!/bin/sh
# Regenerate every generated file from its sources, in the order they depend on each other:
# the split layout, the names map, the checklist, the progress page and the names page.
# Run it after a translation, and to settle a merge conflict in a generated file
# (checklist/functions.tsv, docs/progress.md, docs/names.md, names/map.jsonl,
# names/proposals.jsonl): take either side of the conflict, then run this.
set -eu
cd "$(dirname "$0")/.."
node tools/inventory/split.ts --write
if test -f game/scripts/frame2.js && test -f flash/pb2_re34_fla/MainTimeline.as; then
    node tools/naming/propose.ts --write
else
    echo "Kept names/map.jsonl as it is: regenerating it needs game/ and flash/ (sh tools/setup.sh)"
fi
node tools/inventory/checklist.ts --write
node tools/inventory/progress.ts --write
node tools/naming/document.ts --write
