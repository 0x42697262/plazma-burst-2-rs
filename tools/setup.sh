#!/bin/sh
# Set up a checkout to translate and check functions. Safe to run again: each step
# checks first and only does what is missing.
# Usage: sh tools/setup.sh [--no-smoke]
# Downloads go to PB2_CACHE (default ~/.cache/pb2rs); nothing is installed system-wide.
# PB2_GAME (a copy of game/) and FLASH_SCRIPTS (a Flash 1.59 script export) skip those downloads.
# A step that needs you (a system package, Node) is listed at the end; the exit status is
# then 1. Without --no-smoke it ends with a replay test and one oracle capture of a test map.
set -eu
cd "$(dirname "$0")/.."
smoke=1
for argument in "$@"; do
    case "$argument" in
        --no-smoke) smoke=0 ;;
        *) echo "Usage: sh tools/setup.sh [--no-smoke]" >&2; exit 2 ;;
    esac
done
cache=${PB2_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/pb2rs}
node_major=26
wasmtime_version=51.0.0
nextest_version=0.9.154
chrome_version=156.0.8078.4
ffdec_version=26.6.0
swf_url=https://www.plazmaburst2.com/pb2/pb2_re34.swf
swf_sha256=7527f07d3eeb2f2e6805b8779189cf9c3d0adbb6b319d703f707e3480caff22b
boot_retry_status=75
left=""
have_node=0
have_game=0
have_flash=0
have_chrome=0
have_certificate=0
chromium=""

ok() { echo "ok    $1"; }
need() {
    echo "TODO  $1"
    left="$left
  - $1"
}
present() { command -v "$1" >/dev/null 2>&1; }
download() {
    curl --fail --location --silent --show-error --retry 3 --connect-timeout 20 --max-time 1800 \
        -o "$2.part" "$1"
    mv "$2.part" "$2"
}
sha256() {
    if present sha256sum; then sha256sum "$1" | cut -d ' ' -f 1; else shasum -a 256 "$1" | cut -d ' ' -f 1; fi
}

mkdir -p "$cache/bin" target
system=$(uname -s)
machine=$(uname -m)

tools_missing=""
for tool in curl unzip tar xz openssl; do
    if ! present "$tool"; then tools_missing="$tools_missing $tool"; fi
done
if test -z "$tools_missing"; then
    ok "command line tools (curl, unzip, tar, xz, openssl)"
else
    need "install:$tools_missing (Debian, Ubuntu, WSL: sudo apt-get install -y curl unzip xz-utils openssl)"
fi
if test "$system" = Linux; then
    if present pkg-config && pkg-config --exists alsa; then
        ok "ALSA headers for the desktop app"
    else
        need "install the ALSA headers the desktop app links: sudo apt-get install -y pkg-config libasound2-dev"
    fi
fi
if present djpeg; then
    ok "libjpeg-turbo, which decodes the desktop app's JPEG textures"
else
    need "install djpeg (Debian, Ubuntu, WSL: sudo apt-get install -y libjpeg-turbo-progs)"
fi
if present ffmpeg; then
    ok "FFmpeg, which decodes the desktop app's textures from assets/"
else
    need "install FFmpeg, which decodes the desktop app's textures from assets/ (Debian, Ubuntu, WSL: sudo apt-get install -y ffmpeg)"
fi
if test -f assets/manifest.json; then
    ok "assets/ (the game's media, in the repository)"
else
    need "assets/ is missing: check out the repository again (it is tracked)"
fi

channel=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
if ! present rustup; then
    need "install rustup (https://rustup.rs), then run this again: it installs Rust $channel"
else
    installed_targets=$(rustup target list --installed --toolchain "$channel" 2>/dev/null || true)
    installed_components=$(rustup component list --installed --toolchain "$channel" 2>/dev/null || true)
    if echo "$installed_targets" | grep -qx wasm32-wasip1 &&
        echo "$installed_components" | grep -q '^clippy' &&
        echo "$installed_components" | grep -q '^rustfmt'; then
        ok "Rust $channel with clippy, rustfmt and wasm32-wasip1"
    else
        rustup toolchain install "$channel" --profile minimal --component clippy,rustfmt --target wasm32-wasip1
        ok "Rust $channel installed"
    fi
fi

if present node && test "$(node -p 'process.versions.node.split(".")[0]')" = "$node_major"; then
    have_node=1
    ok "Node $(node --version)"
else
    need "install Node $node_major (https://nodejs.org, or: fnm install $node_major, nvm install $node_major), then run this again"
fi

if test "$have_node" = 1; then
    if test -L node_modules; then
        ok "node_modules is a link to another checkout: left alone"
    elif node -e '
        const { existsSync, readFileSync } = require("node:fs");
        const lock = JSON.parse(readFileSync("package-lock.json", "utf8"));
        for (const [path, entry] of Object.entries(lock.packages)) {
          if (!path) continue;
          const manifest = path + "/package.json";
          if (!existsSync(manifest) || JSON.parse(readFileSync(manifest, "utf8")).version !== entry.version)
            process.exit(1);
        }' 2>/dev/null; then
        ok "npm packages match package-lock.json"
    else
        npm ci --ignore-scripts
        ok "npm packages installed"
    fi
    if test -n "${PB2_GAME:-}"; then
        fetch_status=0
        tools/fetch_game --from "$PB2_GAME" || fetch_status=$?
    else
        fetch_status=0
        tools/fetch_game || fetch_status=$?
    fi
    if test "$fetch_status" = 0; then
        have_game=1
        ok "game/ (the pinned HTML5 build, every file checked)"
    else
        need "game/: tools/fetch_game failed (see above). It downloads the pinned build from plazmaburst2.com; with a copy of another checkout's game/, set PB2_GAME to it"
    fi
fi

if test -e flash; then
    if test "$have_game" = 1; then
        have_flash=1
        ok "flash/ (Flash 1.59 decompile, checked by tools/fetch_game)"
    fi
elif test "$have_game" = 1 && test -n "${FLASH_SCRIPTS:-}"; then
    if tools/fetch_game --flash "$FLASH_SCRIPTS"; then
        have_flash=1
        ok "flash/ linked to FLASH_SCRIPTS"
    else
        need "flash/: FLASH_SCRIPTS does not hold the pinned Flash 1.59 decompile (see above)"
    fi
elif test "$have_game" = 1 && present java; then
    flash_root="$cache/flash-1.59"
    if ! test -f "$flash_root/scripts/pb2_re34_fla/MainTimeline.as"; then
        ffdec_root="$cache/ffdec-$ffdec_version"
        if ! test -f "$ffdec_root/ffdec.jar"; then
            download "https://github.com/jindrapetrik/jpexs-decompiler/releases/download/version$ffdec_version/ffdec_$ffdec_version.zip" \
                "$cache/ffdec.zip"
            rm -rf "$ffdec_root"
            unzip -q "$cache/ffdec.zip" -d "$ffdec_root"
            rm -f "$cache/ffdec.zip"
        fi
        swf="$cache/pb2_re34.swf"
        if ! test -f "$swf" || test "$(sha256 "$swf")" != "$swf_sha256"; then download "$swf_url" "$swf"; fi
        if test "$(sha256 "$swf")" != "$swf_sha256"; then
            echo "pb2_re34.swf changed on the server: expected SHA-256 $swf_sha256" >&2
            exit 1
        fi
        echo "Decompiling the Flash 1.59 scripts with JPEXS FFDec $ffdec_version (a few minutes; log in $cache/ffdec.log)"
        rm -rf "$flash_root.part"
        java -Djava.awt.headless=true -jar "$ffdec_root/ffdec.jar" -cli -export script "$flash_root.part" "$swf" \
            >"$cache/ffdec.log" 2>&1
        mv "$flash_root.part" "$flash_root"
    fi
    if tools/fetch_game --flash "$flash_root/scripts"; then
        have_flash=1
        ok "flash/ linked to $flash_root/scripts"
    else
        need "flash/: the decompile in $flash_root differs from the pinned one. FFDec gives up on a method after one minute, and the pinned copy has EXEC_TRIGGER timed out: on a much faster or slower machine the output differs. Ask a contributor for the scripts folder and set FLASH_SCRIPTS to it"
    fi
else
    need "flash/: install Java 21 and run this again (it decompiles pb2_re34.swf with JPEXS FFDec $ffdec_version), or set FLASH_SCRIPTS to an FFDec script export's scripts folder. Names and oracle captures need it"
fi
if test "$have_flash" = 1; then
    node tools/oracle/names.ts
    tools/fetch_campaign --check
    ok "names.json and the campaign maps agree with game/ and flash/"
fi

if test -x "$cache/bin/wasmtime" && "$cache/bin/wasmtime" --version | grep -q "^wasmtime $wasmtime_version "; then
    ok "wasmtime $wasmtime_version in $cache/bin"
elif present wasmtime && wasmtime --version | grep -q "^wasmtime $wasmtime_version "; then
    ok "wasmtime $wasmtime_version on PATH"
else
    case "$machine" in arm64) wasmtime_machine=aarch64 ;; *) wasmtime_machine=$machine ;; esac
    case "$system" in Darwin) wasmtime_system=macos ;; *) wasmtime_system=linux ;; esac
    wasmtime_name="wasmtime-v$wasmtime_version-$wasmtime_machine-$wasmtime_system"
    if ! test -x "$cache/$wasmtime_name/wasmtime"; then
        download "https://github.com/bytecodealliance/wasmtime/releases/download/v$wasmtime_version/$wasmtime_name.tar.xz" \
            "$cache/wasmtime.tar.xz"
        tar -xJf "$cache/wasmtime.tar.xz" -C "$cache"
        rm -f "$cache/wasmtime.tar.xz"
    fi
    ln -sf "$cache/$wasmtime_name/wasmtime" "$cache/bin/wasmtime"
    ok "wasmtime $wasmtime_version in $cache/bin"
fi

if test -x "$cache/bin/cargo-nextest" && "$cache/bin/cargo-nextest" --version | grep -q "^cargo-nextest $nextest_version "; then
    ok "cargo-nextest $nextest_version in $cache/bin (tools/ci.sh runs the native tests with it)"
elif present cargo-nextest && cargo-nextest --version | grep -q "^cargo-nextest $nextest_version "; then
    ok "cargo-nextest $nextest_version on PATH"
else
    case "$system-$machine" in
        Linux-x86_64) nextest_platform=linux ;;
        Linux-aarch64 | Linux-arm64) nextest_platform=linux-arm ;;
        Darwin-*) nextest_platform=mac ;;
        *) nextest_platform="" ;;
    esac
    if test -n "$nextest_platform"; then
        download "https://get.nexte.st/$nextest_version/$nextest_platform" "$cache/nextest.tar.gz"
        tar -xzf "$cache/nextest.tar.gz" -C "$cache/bin"
        rm -f "$cache/nextest.tar.gz"
        ok "cargo-nextest $nextest_version in $cache/bin (tools/ci.sh runs the native tests with it)"
    else
        ok "no cargo-nextest for $system-$machine: tools/ci.sh runs the native tests with cargo test"
    fi
fi

if test "$system-$machine" != Linux-x86_64; then
    need "the oracle (Chrome $chrome_version) runs on Linux x86_64 only: use WSL2 or a Linux machine for captures"
elif test -n "${PB2_CHROMIUM:-}" && "$PB2_CHROMIUM" --version 2>/dev/null | grep -q " $chrome_version"; then
    chromium=$PB2_CHROMIUM
    have_chrome=1
    ok "Chrome for Testing $chrome_version from PB2_CHROMIUM"
else
    chrome_root="$cache/chrome-headless-shell-$chrome_version"
    chromium="$chrome_root/chrome-headless-shell-linux64/chrome-headless-shell"
    if ! test -x "$chromium"; then
        download "https://storage.googleapis.com/chrome-for-testing-public/$chrome_version/linux64/chrome-headless-shell-linux64.zip" \
            "$cache/chrome.zip"
        rm -rf "$chrome_root"
        unzip -q "$cache/chrome.zip" -d "$chrome_root"
        rm -f "$cache/chrome.zip"
    fi
    if "$chromium" --version 2>/dev/null | grep -q " $chrome_version"; then
        have_chrome=1
        ok "Chrome for Testing headless shell $chrome_version"
    else
        need "Chrome cannot start: install its libraries (Debian, Ubuntu, WSL: sudo apt-get install -y libnss3 libatk-bridge2.0-0 libxkbcommon0 libxcomposite1 libxdamage1 libxrandr2 libgbm1 libpango-1.0-0 libcairo2 libasound2), then run this again"
    fi
fi

if test -f target/localhost.crt && test -f target/localhost.key &&
    openssl x509 -checkend 3600 -noout -in target/localhost.crt >/dev/null 2>&1; then
    have_certificate=1
    ok "loopback TLS certificate target/localhost.crt"
elif present openssl; then
    openssl req -x509 -newkey rsa:2048 -nodes -subj /CN=localhost -days 2 \
        -keyout target/localhost.key -out target/localhost.crt 2>/dev/null
    have_certificate=1
    ok "loopback TLS certificate made (valid for 2 days; run this again after)"
fi

{
    echo "# Written by tools/setup.sh; load with: . $cache/env.sh"
    echo "export PATH=\"$cache/bin:\$PATH\""
    if test "$have_chrome" = 1; then echo "export PB2_CHROMIUM=\"$chromium\""; fi
} >"$cache/env.sh"
ok "environment in $cache/env.sh"

if test "$smoke" = 1 && present cargo && test "$have_node" = 1; then
    echo "Smoke check 1 of 2: the replays of tests/replay.rs (the committed fixtures, the rest skipped)"
    cargo test --locked -p pb2_game --all-features --test replay
    ok "replay test"
    if test "$have_game$have_flash$have_chrome$have_certificate" = 1111; then
        echo "Smoke check 2 of 2: an oracle capture of maps/test/floor.xml, 8 ticks at 60 FPS"
        df -h . | tail -1
        rm -rf target/setup-smoke
        mkdir -p target/setup-smoke
        boots=0
        while :; do
            status=0
            PB2_CHROMIUM=$chromium timeout 600 node tools/oracle/whole.ts target/setup-smoke/floor 60 full 8 entry floor ||
                status=$?
            if test "$status" -ne "$boot_retry_status" || test "$boots" -ge 5; then break; fi
            boots=$((boots + 1))
            rm -rf target/setup-smoke/floor
        done
        if test "$status" -ne 0; then
            echo "The capture failed with status $status" >&2
            exit 1
        fi
        node tools/oracle/check-recording.ts target/setup-smoke/floor/entry.pb2trace 60 full 8 entry floor
        ok "oracle capture target/setup-smoke/floor/entry.pb2trace"
    else
        need "the oracle capture smoke check: it needs game/, flash/, Chrome and the certificate (see above)"
    fi
fi

if test -n "$left"; then
    echo "Left to do:$left"
    exit 1
fi
echo "Ready. Load the environment with: . $cache/env.sh"
