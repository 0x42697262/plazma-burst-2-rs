#!/bin/sh
set -eu
root=${1:?supply a fresh absolute capture directory}
case "$root" in /*) ;; *) exit 2 ;; esac
mkdir "$root"
export PB2_MAPS="$PWD/maps/test"
compare_scene() {
    rate=$1
    quality=$2
    length=$3
    sequence=$4
    map=$5
    directory="$root/$rate-$quality-$sequence"
    mkdir "$directory"
    for attempt in first second; do
        output="$directory/$attempt"
        timeout 180 node tools/oracle/whole.ts "$output" "$rate" "$quality" "$length" "$sequence" "$map"
        node tools/oracle/check-recording.ts "$output/$sequence.pb2trace" "$rate" "$quality" "$length" "$sequence" "$map"
    done
    cmp "$directory/first/$sequence.pb2trace" "$directory/second/$sequence.pb2trace"
    echo "$rate $quality $map $sequence matched"
}
compare_scene 20 lite 60 jump corridor
compare_scene 30 lite 90 entry overlap
compare_scene 20 full 40 wall wall
compare_scene 60 lite 120 jump corridor
