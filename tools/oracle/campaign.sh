#!/bin/sh
set -eu
root=${1:?supply an unused absolute directory}
case "$root" in /*) ;; *) exit 2 ;; esac
mkdir "$root"
tools/fetch_campaign --check
export FLASH_SCRIPTS="$PWD/flash"
capture() {
    name=$1
    for attempt in 1 2 3; do
        folder="$root/$name-$attempt"
        if timeout 90 node tools/oracle/whole.ts "$folder" 60 full 1 entry "$name"; then
            cp "$folder/static.json" "$root/$name.json"
            echo "$name captured"
            return
        fi
    done
    echo "$name failed" >&2
    return 1
}
failed=0
for index in $(seq 0 2 40); do
    capture "c${index}a" &
    worker=$!
    capture "c$((index+1))a" || failed=1
    wait "$worker" || failed=1
done
exit "$failed"
