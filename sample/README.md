# Walk

[game.purr](game.purr) runs at 60 ticks per second. A local match starts with one player at the origin. A second player can join at (1, 0). Each gets an `Owner` and a `Player` component, and leaving removes that player's entity.

Hold **A/D** to move left/right and **W/S** to move up/down. Each axis moves one unit per second. The host can read `Player.position` as a `float2` in the active schema, with positive X right and positive Y up.

The [MIT-licensed sample](../LICENSE) requires no assets, keys or accounts. Cheetah has its [own license](https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/LICENSE).

## Clean build on macOS x86_64

Use Apple Clang with the macOS SDK, CMake 3.25 or newer, Ninja, curl and tar. Run these commands from the client root in one shell. Each run starts in a fresh temporary directory with the full source of [Cheetah v0.58.0](https://github.com/PurrNet/Cheetah/commit/c7f502eff09d92c3b96dc730e2e968fc33b24b5f).

```sh
work=$(mktemp -d)
src="$work/Cheetah"
build="$work/build"
rev=c7f502eff09d92c3b96dc730e2e968fc33b24b5f
(
    set -e
    test -n "$work"
    mkdir "$src"
    curl --proto '=https' -fL "https://codeload.github.com/PurrNet/Cheetah/tar.gz/$rev" -o "$work/source.tar.gz"
    echo "67add40e57e509ab61a0b32803fbe8d241e05a932fae58145017778fd51e53ed  $work/source.tar.gz" | shasum -a 256 -c -
    tar -xzf "$work/source.tar.gz" -C "$src" --strip-components=1
    sample/build.sh "$src" "$build"
)
```

[build.sh](build.sh) builds the compiler and native libraries together with `PURR_VERSION=0.58.0`. It runs `bin/purrc` with `--embed` to generate the following files under `$build/sample`.

| File | Host use |
| --- | --- |
| `game.h` | Include before `purr/run.h` to define the linked game's API table. |
| `game.c` | Compile the simulation, layout and embed callbacks. |
| `game_identity.c` | Compile the simulation identity used to compare builds. |

There is no asset pack. After editing the game, repeat the build and relink the host. Keep generated files outside the repository.

## Check the native C host

With the same shell variables, run

```sh
sample/check.sh "$src" "$build"
```

[check.sh](check.sh) contains the full C17 compile and link command. It adds the engine and platform include directories, links `platform/libpurr_platform.a` and `engine/libpurr.a` from the build with Apple's Security and CoreFoundation frameworks, then runs `$build/sample/check`. The game is linked into that executable. Keep `-DPURR_HAS_EMBED=1` so `purr/run.h` exposes its embed callbacks.

[check.c](check.c) checks ABI 70 before using the layouts in `purr/embed.h`. It checks the generated input sanitizer with invalid axes, including infinities and NaN. It starts a local match with `--start`, parses the schema, holds D for six frames and uses `purr/embed_view.h` to find the entity row for the sole Player. It checks ownership and movement, releases the schema and destroys the host. A failed check exits nonzero. Expect a line like

```text
ABI 70, connected, schema OK, tick 4, owned Player.position = (0.033, 0.000)
```

Six frame calls need not advance the displayed view by six ticks. The check uses the tick in the view and verifies that X increased while Y stayed zero.
