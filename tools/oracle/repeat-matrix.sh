#!/bin/sh
set -eu
root=${1:?supply a new absolute directory}
case "$root" in /*) ;; *) exit 2 ;; esac
mkdir "$root"
for pass in first second; do
    df -h .
    sh tools/oracle/matrix.sh strict "$root/$pass"
done
for pass in first second; do
    (cd "$root/$pass" && find . -name '*.pb2trace' | LC_ALL=C sort) >"$root/$pass.list"
done
node tools/oracle/differences.ts "$root/first" "$root/second"
expected=$(find crates/sim/tests/fixtures/whole -name '*.pb2' | wc -l)
test "$(wc -l <"$root/first.list")" -eq "$((expected * 6))"
