#!/bin/sh
# Build two different simulations without modifying the developer's game.
set -eu
cd "$(dirname "$0")/.."
build=$(cd "${CHEETAH_BUILD:?Run sample/build.sh and export CHEETAH_BUILD}" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
ln -s "$build/engine" "$tmp/engine"
ln -s "$build/platform" "$tmp/platform"
mkdir "$tmp/sample"
sed 's/controls.direction \* time.dt/controls.direction * (time.dt * 2)/' sample/game.purr > "$tmp/game.purr"
"$build/bin/purrc" "$tmp/game.purr" -o "$tmp/sample" --name game --embed --no-line
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/native/target}"
build_peer() {
    cargo build --locked --manifest-path native/Cargo.toml --example peer
}
(export CHEETAH_BUILD="$tmp"; build_peer)
cp "$CARGO_TARGET_DIR/debug/examples/peer" "$tmp/other"
build_peer
unset PURR_RELAY
export PURR_HIDDEN=1
python3 tools/multiplayer.py "$CARGO_TARGET_DIR/debug/examples/peer" "$tmp/other"
