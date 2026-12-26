#!/bin/sh
# Sample LoadMap (tools/oracle/load-map.ts) for every authored test map and
# campaign level 25 (c24a), one Chrome at a time.
# Usage: sh tools/oracle/load-map-capture.sh <absolute directory> [map ...]
# PB2_LOAD_MAP_MODE=lite loads with light physics on (whole.ts mode lite).
set -eu
root=${1:?supply an absolute output directory}
case "$root" in /*) ;; *) exit 2 ;; esac
shift
mkdir -p "$root"
export PB2_MAPS="$PWD/maps/test"
export FLASH_SCRIPTS="$PWD/flash"
export PB2_LOAD_MAP=1
boot_retry_status=75
maps="$*"
if test -z "$maps"; then
    maps="$(node -e 'import("#oracle/authored").then(module => console.log(module.maps.join(" ")))') c24a"
fi
failed=0
for name in $maps; do
    destination="$root/$name"
    if test -f "$destination/load-map.bin.gz"; then continue; fi
    attempt=0
    while :; do
        rm -rf "$destination"
        status=0
        timeout 1800 node tools/oracle/whole.ts "$destination" 60 "${PB2_LOAD_MAP_MODE:-full}" 1 entry "$name" || status=$?
        if test "$status" -eq 0; then echo "$name captured"; break; fi
        attempt=$((attempt + 1))
        if test "$status" -ne "$boot_retry_status" || test "$attempt" -ge 10; then
            echo "$name failed" >&2
            failed=1
            break
        fi
    done
done
exit "$failed"
