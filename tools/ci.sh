#!/bin/sh
set -eu
# Caps for the 30 GB host, a test binary runs one Node reader at a time (3 GB heap): six compiler jobs and
# four tests at once. Set CARGO_BUILD_JOBS, NEXTEST_TEST_THREADS or RUST_TEST_THREADS to override.
CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-6}"
NEXTEST_TEST_THREADS="${NEXTEST_TEST_THREADS:-4}"
RUST_TEST_THREADS="${RUST_TEST_THREADS:-4}"
export CARGO_BUILD_JOBS NEXTEST_TEST_THREADS RUST_TEST_THREADS
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo xtask lint
node --test tools/oracle/function-samples.test.ts tools/oracle/gun-scripts.test.ts tools/oracle/filter-blurs.test.ts tools/oracle/sprite-frames.test.ts tools/oracle/test.ts tools/oracle/recording.test.ts tools/oracle/evidence.test.ts tools/oracle/page-tasks.test.ts tools/oracle/lobby-clock.test.ts tools/oracle/screenshot-input.test.ts tools/inventory/test.ts tools/inventory/split.test.ts tools/inventory/first-functions.test.ts tools/naming/test.ts tools/mapping/test.ts tools/check/test.ts tools/assets/test.ts
node tools/inventory/split.ts
if test -f game/scripts/frame2.js && test -f flash/pb2_re34_fla/MainTimeline.as; then
    node tools/naming/propose.ts
else
    echo "Skipped the names map check: it needs game/ and flash/ (sh tools/setup.sh)"
fi
node tools/naming/document.ts
node tools/inventory/progress.ts
node tools/inventory/gaps.ts
node tools/mapping/check.ts
node tools/assets/convert.ts
node tools/inventory/check.ts
checklist_file=$(mktemp)
trap 'rm -f "$checklist_file"' EXIT
node tools/inventory/checklist.ts >"$checklist_file"
cmp checklist/functions.tsv "$checklist_file"
skipped_replays="${CARGO_TARGET_DIR:-target}/tmp/skipped-replays"
rm -rf "$skipped_replays"
if cargo nextest --version >/dev/null 2>&1; then
    # nextest runs the test binaries side by side (8.7 min instead of 13 here); it skips doctests.
    cargo nextest run --locked --workspace --all-features --no-fail-fast
    cargo test --locked --workspace --all-features --doc
else
    cargo test --locked --workspace --all-features
fi
if test -d "$skipped_replays"; then
    echo "Skipped $(ls "$skipped_replays" | wc -l) replays: no committed fixture or local capture holds their samples (tools/oracle/README.md):"
    ls "$skipped_replays" | sed 's/\.txt$//; s/--/ /'
fi
export CARGO_TARGET_WASM32_WASIP1_RUNNER=wasmtime
cargo test --locked --workspace --all-features --target wasm32-wasip1
