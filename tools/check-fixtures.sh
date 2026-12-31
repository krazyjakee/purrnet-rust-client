#!/bin/sh
# Pass a local PurrNet/Cheetah checkout. Only write to a temporary directory.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
src=$(cd "${1:?Pass the path to PurrNet/Cheetah v0.58.0}" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"
case $(uname -s) in
    Darwin) strip=-Wl,-dead_strip ;;
    Linux) strip=-Wl,--gc-sections ;;
    *) echo "Use Linux or macOS for this check." >&2; exit 1 ;;
esac
clang -std=c17 -O2 -ffunction-sections -fdata-sections "$strip" \
    -I"$src/engine/include" -I"$src/platform/include" \
    "$root/tools/fixtures.c" "$src/engine/src/embed_game.c" \
    "$src/platform/src/embed_view.c" -o generate
./generate
for file in player-and-item.bin player.bin; do
    cmp "$file" "$root/tests/fixtures/$file"
done
echo "Both fixtures match the Cheetah writer."
