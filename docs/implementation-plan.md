# Implementation plan

**[Walk tutorial](../native/README.md)** — Run two copies of a small game on one machine. Move a player in one window and see the same movement in the other. When one player leaves, their character disappears from the other window.

This plan targets desktop Bevy and a matching Cheetah game. Keep the Rust frame reader usable without Bevy, a native compiler or a running game. Work through the stages in order so that a rendering bug can be isolated from a connection failure.

## 0. Read a frame offline · complete

- [x] Pin Cheetah v0.58.0 and generate two small frames with the upstream writer.
- [x] Decode the header and entity table in safe Rust. Reject invalid lengths, parent indices and versions.
- [x] Mirror two frames into Bevy ECS and check that the surviving player keeps its Bevy ID.

**Check** — Run `cargo test --locked --all-targets` and the [fixture comparison](native-interface.md#reproduce-the-sample-data).

## 1. Run a local Cheetah game · complete

- [x] Build a tiny redistributable sample with one player and a position. Record the compiler version, source, commands and required game files.
- [x] Prove how to link the native host on one desktop target using a minimal C program. Confirm ABI 70, a nonempty schema and an active local match.
- [x] Isolate native calls in an optional binding crate. Give the safe wrapper exclusive ownership of the host. Tie frame lifetimes to the wrapper and keep the reader free of unsafe code.
- [x] Return actionable errors for missing game files, incompatible ABI and missing embed support.

**Done when** a Rust command advances at least 120 ticks, reads a real player row, shuts down and starts a second session cleanly. The existing offline demo must still run with no native dependencies.

## 2. Draw a moving player · complete

- [x] Read a position using the game's schema. Check field kind, stride, row and offset against the reference reader. Discard cached offsets on a new build.
- [x] Add a Bevy plugin that gathers input, advances one frame, then updates the scene in that order. Keep rendering separate from simulation rules.
- [x] Map the game's units and axes to Bevy. Handle a missing component, a removed entity and a world reset.

**Done when** a minimal window shows one controllable shape. Reordering rows preserves its Bevy ID. Changing the schema produces a clear error or a fresh mapping.

## 3. Join a second process · complete

- [x] Start one player host on an explicit local port and connect a separate process with the same game build. Expose connecting, in-match, disconnected and failed states.
- [x] Send each player's input only for their own character. Test one game-defined command and distinguish predicted effects from verified outcomes.
- [x] Exercise leave, late join, reconnect, an unavailable host and mismatched builds. Clear stale entities between sessions.

**Done when** both windows agree on player positions at the same verified tick after input stops. Each player controls only their character. Reconnecting creates no duplicate avatars.

## 4. Prepare the first public release

Follow the [release checklist](release.md). Publication remains disabled.

- [x] Automate a repeatable two-process test with delay and packet loss. Check that a verified action fires only once.
- [x] Document tested operating systems, Cheetah versions, build steps and native library distribution terms. Add clean-machine checks on each claimed platform.
- [x] Review the unsafe boundary and public errors. Publish a runnable tutorial, change log and version policy before enabling crate publication.

**Done when** a developer can reproduce the two-player test from a fresh checkout using only the published instructions.

## Beyond the first release

See the [research decisions](research.md) on hosted rooms, web builds and broader component support. Lion interoperability and writing Cheetah simulation rules in Rust would require independent design work. No stage here assumes either capability.
