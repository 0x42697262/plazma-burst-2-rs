#!/bin/sh
set -eu
action=${1:?choose capture or replay}
subset=${3:-all}
root=${2:?supply an absolute output directory}
case "$root" in /*) ;; *) exit 2 ;; esac
case "$action" in
    strict) mkdir "$root"; action=capture; attempts=1 ;;
    capture) mkdir "$root" ;;
    resume) test -d "$root"; action=capture ;;
    replay) test -d "$root" ;;
    *) exit 2 ;;
esac
boot_retry_status=75
boot_retries=10
export PB2_MAPS="$PWD/maps/test"
export FLASH_SCRIPTS="$PWD/flash"
run_test() {
    result=$(cargo test --locked -q -p pb2_sim --lib --all-features "$@" "$filter" -- --ignored --nocapture)
    printf '%s\n' "$result" | grep 'test result: ok. 1 passed;'
}
scene_run() {
    export PB2_SCENE="$1"
    map=$2
    sequence=$3
    length=$4
    destination="$PB2_MOVEMENT/$PB2_SCENE"
    filter=observed_movement
    runner="wasmtime --dir=$PB2_MOVEMENT::/move --env=PB2_MOVEMENT=/move --env=PB2_SCENE=$PB2_SCENE"
    if test "$map" = floor; then
        destination=$PB2_FALL
        filter=observed_fall
        runner="wasmtime --dir=$PB2_FALL::/fall --env=PB2_FALL=/fall"
    fi
    echo "$rate $mode $PB2_SCENE"
    capture_timeout=240
    if test "${PB2_SNAPSHOTS:-}" = 1; then
        capture_timeout=3600
        if test -n "${PB2_SCAN_ROOT:-}"; then
            export PB2_WINDOW_PLAN="$PB2_SCAN_ROOT/${destination#"$root"/}/windows.json"
        fi
    fi
    if test "$action" = capture && test -s "$destination/coverage.json.gz" &&
       grep -q '"complete": true' "$destination/manifest.json" &&
       node tools/oracle/check-recording.ts "$destination/$sequence.pb2trace" "$rate" "$mode" "$length" "$sequence" "$map"; then
        return
    fi
    if test "$action" = capture; then
        if test -d "$destination"; then mv "$destination" "$destination.incomplete-$$"; fi
        mkdir -p "$(dirname "$destination")"
        attempt=1
        boots=0
        while :; do
            status=0
            timeout "$capture_timeout" node tools/oracle/whole.ts "$destination" "$rate" "$mode" "$length" "$sequence" "$map" || status=$?
            if test "$status" -eq 0; then break; fi
            if test -d "$destination"; then mv "$destination" "$destination.failed-$$-$attempt-$boots"; fi
            if test "$status" -eq "$boot_retry_status"; then
                boots=$((boots + 1))
                if test "$boots" -ge "$boot_retries"; then exit 1; fi
                continue
            fi
            if test "$attempt" -ge "${attempts:-3}"; then exit 1; fi
            attempt=$((attempt + 1))
        done
    fi
    node tools/oracle/check-recording.ts "$destination/$sequence.pb2trace" "$rate" "$mode" "$length" "$sequence" "$map"
    if test "$action" = replay; then
        run_test
        CARGO_TARGET_WASM32_WASIP1_RUNNER="$runner --dir=$PB2_MAPS::/maps --env=PB2_MAPS=/maps" run_test --target wasm32-wasip1
    fi
}
setting_run() {
    export PB2_MOVEMENT="$root/move-$rate-$mode"
    export PB2_FALL="$root/fall-b/$rate-$mode"
    if test "$subset" = all || test "$subset" = controls; then
        scene_run blade blade blade 42
        scene_run clock clock clock 48
        for extra in aliases limp slow kinetic tap; do
            scene_run "$extra" "$extra" "$extra" 72
        done
        if test "$subset" = controls; then return; fi
    fi
    if test "$subset" != geometry; then
        for extra in pointer pinch squeeze strike headhit overlap; do
            scene_run "$extra" "$extra" entry 90
        done
        if test "$subset" = stability; then return; fi
    fi
    for extra in shelves stagger; do
        scene_run "$extra" "$extra" entry 48
    done
    if test "$subset" = geometry; then return; fi
    duration=$((rate * 2))
    jumps=$((rate * 3))
    if test "$rate" = 60; then jumps=$duration; fi
    scene_run floor floor entry 90
    scene_run walk corridor walk "$duration"
    scene_run jump corridor jump "$jumps"
    scene_run crouch corridor crouch "$duration"
    scene_run wall wall wall "$duration"
    scene_run ceiling ceiling jump "$duration"
    scene_run edge edge walk "$duration"
    scene_run corner corner walk "$duration"
    scene_run rebound rebound jump 12
    for variant in deep tie lip; do
        scene_run "$variant" "$variant" entry 12
    done
}

workers=""
for rate in ${PB2_RATES:-20 30 60}; do
    for mode in full lite; do
        if test "$action" = capture; then
            setting_run >"$root/$rate-$mode.log" 2>&1 &
            workers="$workers $!"
        else
            setting_run
        fi
    done
    status=0
    for worker in $workers; do
        wait "$worker" || status=1
    done
    if test "$status" != 0; then exit "$status"; fi
    workers=""
done
