#!/bin/sh
# The fast gate to run before each commit: formatting, the style lints, clippy and the tests
# (replays included) of the Cargo packages changed since HEAD and of those that depend on them,
# the Node tests of the changed tools, and the checks that the generated files are current.
# tools/ci.sh is the full gate: run it at the end of a session (GitHub Actions runs it on every
# push). Selection: tools/check/changed.ts. Usage: sh tools/check.sh
set -eu
cd "$(dirname "$0")/.."
# Caps for the 30 GB host, a test binary runs one Node reader at a time (3 GB heap): six compiler jobs and
# four tests at once. Set CARGO_BUILD_JOBS, NEXTEST_TEST_THREADS or RUST_TEST_THREADS to override.
CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-6}"
NEXTEST_TEST_THREADS="${NEXTEST_TEST_THREADS:-4}"
RUST_TEST_THREADS="${RUST_TEST_THREADS:-4}"
export CARGO_BUILD_JOBS NEXTEST_TEST_THREADS RUST_TEST_THREADS
packages=$(node tools/check/changed.ts packages)
library_packages=$(node tools/check/changed.ts library-packages)
node_tests=$(node tools/check/changed.ts node-tests)
cargo fmt --all --check
cargo xtask lint
if test -n "$packages"; then
    echo "Packages: $packages"
    # shellcheck disable=SC2086
    cargo clippy --locked $packages --all-targets --all-features -- -D warnings
    skipped_replays="${CARGO_TARGET_DIR:-target}/tmp/skipped-replays"
    rm -rf "$skipped_replays"
    if cargo nextest --version >/dev/null 2>&1; then
        # shellcheck disable=SC2086
        cargo nextest run --locked $packages --all-features --no-fail-fast
        if test -n "$library_packages"; then
            # shellcheck disable=SC2086
            cargo test --locked $library_packages --all-features --doc
        fi
    else
        # shellcheck disable=SC2086
        cargo test --locked $packages --all-features
    fi
    if test -d "$skipped_replays"; then
        echo "Skipped $(ls "$skipped_replays" | wc -l) replays: no committed fixture or local capture holds their samples"
    fi
else
    echo "No Cargo package changed"
fi
if test -n "$node_tests"; then
    # shellcheck disable=SC2086
    node --test $node_tests
fi
node tools/inventory/split.ts
if test -f game/scripts/frame2.js && test -f flash/pb2_re34_fla/MainTimeline.as; then
    node tools/naming/propose.ts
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
echo "check.sh: passed"
