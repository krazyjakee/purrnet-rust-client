# Walk native client

Follow the [sample build](../sample/README.md) on Intel macOS first. In the same shell at the repository root, set the paths and run two local matches.

```sh
export CHEETAH_SRC="$src" CHEETAH_BUILD="$build"
cargo run --locked --manifest-path native/Cargo.toml --example local
```

Use Rust 1.97.1 or newer. Expect two lines ending in owned player data, each at verified tick 120 or later. Each match holds D and checks movement before shutdown. The program fails if the player is missing or the simulation stalls.

This crate is opt-in through its own manifest. The build script compiles the bridge against the source headers, selects the game generated in `$CHEETAH_BUILD/sample` and statically links the game and both Cheetah libraries. To change the sample, rebuild that directory and rerun Cargo. A game with different fields needs a compatible adapter. There is no library search path to configure at runtime.

The root crate and offline example use neither these environment variables nor this manifest.
