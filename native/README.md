# Walk native client

Follow the [sample build](../sample/README.md) on Intel macOS first. In the same shell at the repository root, set the paths and run two local matches.

```sh
export CHEETAH_SRC="$src" CHEETAH_BUILD="$build"
cargo run --locked --manifest-path native/Cargo.toml --example local
```

Use Rust 1.97.1 or newer. Expect two lines ending in owned player data, each at verified tick 120 or later. Each match holds D and checks movement before shutdown. The program fails if the player is missing or the simulation stalls.

This crate is opt-in through its own manifest. The build script compiles the bridge against the source headers, selects the game generated in `$CHEETAH_BUILD/sample` and statically links the game and both Cheetah libraries. To change the sample, rebuild that directory and rerun Cargo. A game with different fields needs a compatible adapter. There is no library search path to configure at runtime.

The root crate and offline example use neither these environment variables nor this manifest.

## Two players on one Mac

Start from a fresh checkout and finish the [sample build and C check](../sample/README.md) and local command above. You need the macOS SDK, a graphical session, and Python 3.9+ for the automated test. From the repository root, build the window once. This puts a standalone executable in a known location even if you normally override Cargo's target directory.

```sh
cargo build --locked --manifest-path native/Cargo.toml --features desktop --example desktop --target-dir native/target
```

With no arguments, `native/target/debug/examples/desktop` runs one local player. For two players, run the following in a terminal and wait for **in match | players 1**.

```sh
env -u PURR_RELAY PURR_HIDDEN=1 native/target/debug/examples/desktop host 49875
```

In a second terminal at the same repository root, run

```sh
native/target/debug/examples/desktop join 49875
```

The host uses Cheetah's [loopback mode](https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/src/rooms.c#L1156-L1164). It binds UDP on 127.0.0.1. The host checks the environment to keep LAN and hosted rooms off. The joiner connects to 127.0.0.1 on that same port.

1. Move the windows side by side. Both should report two players. Teal is yours, amber is the other player. Press **A** briefly on the host and **W** on the joiner. The left player should move left and the right one up in both views. The focused window supplies WASD to Cheetah, which routes movement through each entity's Owner. A game unit maps to 64 logical pixels, with +X right and +Y up. The camera stays at the origin.
2. Tap **Space** to wave. The terminal and title distinguish a predicted wave from a verified one. Both may arrive in one frame. Only the game accepts commands and assigns senders. A new join gets a new generation even if the player number is reused. Repeated feedback for a given player, generation, phase and command ID is ignored.
3. Close the joiner. The host should return to one player. Move it, then repeat the join command twice, closing the joiner between runs. Its first view should include the host's current position. Try another wave after reconnecting.
4. Close the host and wait for the other window to report a disconnect. Restart the host on the same port and press **R** in the disconnected window to retry. Close both windows to end the test.

If the port is busy, choose another nonzero port in both commands. For timeouts, wait for the host's one-player title, check the port and retry. A build mismatch requires rebuilding both clients from the same game and toolchain. A schema error means the adapter and the linked game disagree. Check `Player.position` and the wave fields and regenerate the game. A failed view read keeps the last good scene.

## Reproduce the network checks

In the shell with both Cheetah paths exported, run

```sh
tools/check-multiplayer.sh
```

The test builds a deliberately different simulation in a temporary directory, then builds the matching pair. It drives two headless processes over UDP with an automatically selected port. Each request advances a frame of 1/60 s. It tests a baseline and 100 ms of added latency each way with 10% loss on the joiner. The delayed run follows the real socket clock. A dropped host farewell can trigger a timeout. Both paths must permit a retry.

After a late join, the driver moves each player separately and then both together. Once input settles, the peers must agree on player identities and positions at the same verified tick, within 0.001 game units.

Player 2 waves on the first join and again after two reconnects. Both times the command ID is 1. Each connected client must confirm that player's wave exactly once, first for join generation 1 and then for generation 3.

The driver also checks a busy port, a missing host and a mismatched simulation. Each reply and phase has a timeout. On failure it prints the phase, recent exchanges and native diagnostics. It reaps child processes on exit. This headless check leaves keyboard and drawing checks to the two-window walkthrough.
