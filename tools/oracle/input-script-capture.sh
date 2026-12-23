#!/bin/sh
# Play a .pb2ml recording as an input script (tools/oracle/input-script.ts)
# twice, check that both traces are byte-identical, then sample the whole
# frame on every tick of that run, a segment of ticks per browser, each
# segment checked tick by tick against the first run.
# Usage: sh tools/oracle/input-script-capture.sh <file.pb2ml> <absolute new root> [segment ticks] [input-script.ts flags...]
# Writes <root>/runs/first, <root>/runs/second and <root>/samples/<first>-<end>.
# PB2_SAMPLE_EVERY=<n> samples only the segments whose first tick is a multiple of n.
# Samples are read without debug-evaluate's side effect check (function-samples.ts
# PB2_SIDE_EFFECT_CHECK); the --reference check shows a sampled run is the same run.
set -eu
recording=${1:?supply a .pb2ml file}
root=${2:?supply an absolute output directory}
segment=${3:-100}
shift 3 || shift $#
case "$root" in /*) ;; *) exit 2 ;; esac
export FLASH_SCRIPTS="$PWD/flash"
boot_retry_status=75
attempt_run() {
    output=$1
    shift
    boots=0
    while :; do
        status=0
        timeout 7200 node tools/oracle/input-script.ts "$recording" "$output" "$@" || status=$?
        if test "$status" -eq 0; then return 0; fi
        if test -d "$output"; then mv "$output" "$output.failed-$$-$boots"; fi
        if test "$status" -ne "$boot_retry_status"; then return 1; fi
        boots=$((boots + 1))
        if test "$boots" -ge 10; then return 1; fi
    done
}
mkdir -p "$root/runs" "$root/samples"
for run in first second; do
    if ! test -f "$root/runs/$run/input.pb2trace"; then
        rm -rf "$root/runs/$run"
        attempt_run "$root/runs/$run" "$@"
    fi
done
cmp "$root/runs/first/input.pb2trace" "$root/runs/second/input.pb2trace"
ticks=$(node -e 'console.log(JSON.parse(require("fs").readFileSync(process.argv[1], "utf8").split("\n")[0]).ticks.length)' "$root/runs/first/input.pb2trace")
echo "$(basename "$recording"): $ticks ticks, both runs identical"
every=${PB2_SAMPLE_EVERY:-$segment}
first=0
while test "$first" -lt "$ticks"; do
    end=$((first + segment))
    if test "$end" -gt "$ticks"; then end=$ticks; fi
    destination="$root/samples/$first-$end"
    if test $((first % every)) -eq 0 && ! grep -qs '"complete": true' "$destination/manifest.json"; then
        rm -rf "$destination"
        PB2_SIDE_EFFECT_CHECK=0 PB2_SCOPE=whole PB2_SNAPSHOTS=1 PB2_SAMPLE_RANGE="$first-$end" \
            attempt_run "$destination" --reference "$root/runs/first/input.pb2trace" "$@"
        echo "sampled $destination"
    fi
    first=$end
done
