#!/bin/sh
set -eu

if [ "$#" -ne 2 ]; then
    echo "usage: $0 CHEETAH_SOURCE BUILD_DIR" >&2
    exit 2
fi

src=$1
build=$2
game=$build/sample
clang -std=c17 -DPURR_HAS_EMBED=1 -fno-fast-math -ffp-contract=off -fno-optimize-sibling-calls \
    -I"$src/engine/include" -I"$src/platform/include" -I"$game" \
    "$(dirname "$0")/check.c" "$game/game.c" "$game/game_identity.c" \
    "$build/platform/libpurr_platform.a" "$build/engine/libpurr.a" \
    -framework Security -framework CoreFoundation -o "$game/check"
exec "$game/check"
