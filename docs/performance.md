# Frame performance audit

These measurements compare the client at `b561380` with the optimized reader, Bevy mirror and Walk adapters on Intel macOS. The table shows median thread CPU time per operation in release builds. The results describe isolated operations. Rendering, network latency and whole-game frame rates require separate measurements.

| Operation | Before | After | Speedup |
| --- | ---: | ---: | ---: |
| Mirror two unchanged entities | 3.70 µs | 0.10 µs | 37× |
| Mirror 4,096 unchanged entities | 1.04 ms | 0.23 ms | 4.5× |
| Read one player among two entities, returning a new vector | 316 ns | 149 ns | 2.1× |
| Read one player among 4,096 entities, returning a new vector | 25.64 µs | 5.55 µs | 4.6× |
| Queue a wave on a warm local host | 149.64 µs | 1.95 µs | 77× |

## What changed

- The [mirror](../examples/bevy.rs) stages incoming ownership in the existing key map. A single pass over the map handles spawning, changes, counting and despawning. Replaying a frame leaves Bevy change ticks alone. Duplicate keys discard the staged values before the world changes.
- [EntityTable](../src/lib.rs) still checks every parent when parsing a frame. After that scan, `entity(index)` decodes just the referenced row in constant time. [PositionMap](../native/src/position.rs) no longer copies the entire entity table. With a reused output vector, `read_into` took 53 ns for the small case and 5.23 µs for the large case. It returns the parsed table so callers can also read the tick.
- [Wave commands](../native/action.c) reuse a host-owned schema and command builder after the first command. The first call pays the setup cost and the host keeps that memory until shutdown. [Feedback](../native/src/action.rs) can return a borrowed slice of new events, compacted in place.
- The [desktop plugin](../native/src/desktop.rs) reuses player and status buffers and matches the two Walk slots by key. The [window](../native/examples/desktop.rs) skips presentation when the viewport, ownership and rounded pixel positions match the last image. In a 130-update local check it presented five images covering startup, player appearance, movement, resize and return to center. A subpixel move that left pixels unchanged caused no presentation. The simulation kept stepping.

## Measurement method

The local harness used Rust 1.100.0, Bevy ECS 0.20.1 and the same Cheetah 0.58.0 Walk build for both revisions. Each number is the median of three runs, each taking the median of nine batches. The harness used the macOS thread CPU clock and `std::hint::black_box` on inputs and results. It ran one test at a time and reversed the comparison order on the second run.

- Mirror a warmed world repeatedly using copies of the fixture player row with unique birth numbers. Omit terminal output on both revisions. Use 100,000 small or 200 large frames per batch.
- Build a frame with one Player component referencing the last entity. Resolve the schema outside the timer. Include packet validation and decoding in each of 500,000 small or 3,000 large reads per batch.
- Start a local host, advance 15 frames, then send 1,000 increasing IDs per batch. Time only `Host::act`, advancing the game by 1/60 s between submissions.

For regression coverage run `cargo test --locked --all-targets` and the [native checks](../CONTRIBUTING.md#local-checks). Tests check storage reuse, scene and event correctness, and Bevy change ticks without machine-dependent timing thresholds.
