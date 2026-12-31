# Walk native safety review

This review covers [Cheetah v0.58.0](https://github.com/PurrNet/Cheetah/commit/c7f502eff09d92c3b96dc730e2e968fc33b24b5f), embed ABI 70, little-endian v6 views and the linked Walk game on x86_64 macOS. The [root reader](../src/lib.rs) still forbids unsafe code. It reads only the entity table. The separate [native crate](../native/README.md) trusts the pinned compiler, generated game and runtime to obey their C contracts.

## Trust boundaries

Walk is a two-player loopback demo. Other processes on this computer can contact the listener. Use it with trusted local peers. A matching game hash checks build compatibility and gives no assurance of a peer's identity. The simulation derives the wave sender from the session and accepts only keyboard values of −1, 0 or 1 on each movement axis. Invalid axes become zero.

The [sample build](../sample/README.md) and CI verify the source archive before extraction. CI also checks the macOS wheel hashes in [walk-requirements.txt](../.github/walk-requirements.txt). Review any changed archive against the pinned upstream commit before updating its digest. Keep the source, compiler, headers and generated code in trusted directories. The build script executes and links local build inputs.

## Ownership and calls

| Boundary | Invariant and error path |
| --- | --- |
| [Build](../native/build.rs) and [C bridge](../native/bridge.c) | Compile against both pinned include trees. C owns the descriptor, status and input layouts. The header asserts ABI 70. Missing game sources, libraries or embed callbacks stop the build with a path or a rebuild instruction. Static linking keeps the library and game loaded for the life of the process. |
| [Host creation](../native/src/lib.rs) | An atomic lease excludes a second owner. Query `purr_embed_abi` before using any versioned layout. Pass bounded arguments from a closed set of modes, with NUL-terminated heap buffers and a trailing null pointer. Keep both vectors alive until after destruction. A null handle releases the lease. Once creation succeeds, schema or port failure drops the initialized owner. |
| Frame, status and shutdown | The opaque pointer prevents sending or sharing the host across threads. Status writes separate stack values. Frame calls are synchronous, use finite dimensions and a bounded delta, and take exclusive access. An opening listener needs one zero-time frame before the UDP bind can be checked. A connecting player may still be waiting after that. Drop destroys exactly once before releasing arguments and the lease. |
| Schema, view and verified view | Check pointer, nonzero length and slice limit before constructing each slice. Schema storage is stable for the linked build. Frame and verified reads borrow the owner exclusively until their last use. Neither teardown nor a buffer-replacing call can overlap a borrow. A missing verified view outside a match is an error. |
| [Position adapter](../native/src/position.rs) | The [C lookup](../native/position.c) frees the parsed schema after copying numeric metadata. Check the game hash, field shape and size, section lengths, stride, count, row references and offsets before copying positions. The C parity helper only borrows data during tests. Walk accepts at most two players, requires distinct keys and rejects non-finite positions. A missing section yields no players. A malformed view preserves the prior scene. |
| [Wave adapter](../native/src/action.rs) | The host owns the cached [C builder](../native/action.c) and parsed schema. Submission happens while the builder owns the payload. Dropping the owner frees both allocations. Copy rejection text before any other command. The event reader validates the build, phase, slot and value bounds before updating either sequence. It rejects batches above 16,384 waves before allocating event storage for them. Output capacity is counted in records. A short buffer triggers a fresh read before deduplication. C and Rust assert the sizes and final field offsets of shared records. |
| [Bevy plugin](../native/src/desktop.rs) and [window](../native/examples/desktop.rs) | The host and software surface are non-send values on the app thread. The window system obtains handles on that thread and retains the primary window through the surface. Only copied players, positions and notices enter the scene. The plugin checks that positions remain finite after conversion to pixels and summarizes wave bursts after four events per frame. The sample has a single primary window. Dropping the app releases the surface. |

## Checks and limits

Run [cargo-audit](https://rustsec.org/) from the repository root for both dependency sets. The native crate has a separate lockfile.

```sh
cargo audit --file Cargo.lock
cargo audit --file native/Cargo.lock
```

- Native unit tests cover incompatible ABI, null and empty buffers, second owners on the same and another thread, two sessions, invalid frame timing, changed builds, malformed sections, rejected IDs and repeated commands. Compile-fail examples exercise thread affinity and a borrow across frames.
- The [multiplayer check](../tools/check-multiplayer.sh) covers bind failure, timeout, lost host, incompatible builds, late joins and two reconnects. A reconnect can reuse a player number and restart wave numbering. Walk accepts increasing wave IDs. Each slot tracks the latest (join generation, ID) separately for predictions and confirmations. A newer prediction cannot hide a delayed confirmation. Older or repeated events within a phase are ignored. Reset feedback at the start of a new match.
- Session diagnostics map numeric reasons to local text. Avoid logging peer messages, private paths, raw frame bytes or credentials in bug reports. The sample takes no account keys or tokens. Build diagnostics can include local paths.
- The guard covers this linked copy of the wrapper. Do not mix it with independent C host owners in the same process. Forgetting the owner leaks the lease. Process abort cannot run Rust destructors. There is no dynamic library loading, hot reload, asynchronous stepping or recovery from a native crash. A new build requires a restart.
- Verified views may interpolate between confirmed ticks. After input settles, the driver compares visible player identities, ownership and positions at a common verified tick. It reads wave confirmations from normal frames and checks the sender, join generation and command ID. The offline reader retains the narrower [validation contract](native-interface.md).
