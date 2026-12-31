#!/bin/sh
# Exercise the tutorial's two window processes on a Mac with a desktop session.
set -eu
game=${1:-native/target/debug/examples/desktop}
tmp=$(mktemp -d)
host=
join=
cleanup() {
    for pid in "$join" "$host"; do
        if [ -n "$pid" ]; then
            kill "$pid" 2>/dev/null || true
            wait "$pid" || true
        fi
    done
    cat "$tmp"/*.log
    rm -rf "$tmp"
}
trap cleanup EXIT
port=$(python3 -c 'import socket
with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
    s.bind(("127.0.0.1", 0))
    print(s.getsockname()[1])')
wait_for_players() {
    count=0
    until grep -Fq "in match | players $3" "$2"; do
        if ! kill -0 "$1" 2>/dev/null || [ "$count" -ge 60 ]; then
            echo "Expected $3 players in $2" >&2
            exit 1
        fi
        count=$((count+1))
        sleep 0.5
    done
}
env -u PURR_RELAY PURR_HIDDEN=1 "$game" host "$port" > "$tmp/host.log" 2>&1 &
host=$!
wait_for_players "$host" "$tmp/host.log" 1
"$game" join "$port" > "$tmp/join.log" 2>&1 &
join=$!
wait_for_players "$join" "$tmp/join.log" 2
wait_for_players "$host" "$tmp/host.log" 2
kill -0 "$host" "$join"
