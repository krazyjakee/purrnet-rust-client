#!/bin/sh
set -eu

if [ "$#" -ne 2 ]; then
    echo "usage: $0 CHEETAH_SOURCE BUILD_DIR" >&2
    exit 2
fi

src=$1
build=$2
cmake -S "$src" -B "$build" -G Ninja -DCMAKE_BUILD_TYPE=Release -DPURR_VERSION=0.58.0
cmake --build "$build" --target purrc purr_platform

mkdir -p "$build/sample"
"$build/bin/purrc" "$(dirname "$0")/game.purr" -o "$build/sample" --name game --embed --no-line
