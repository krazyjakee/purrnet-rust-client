# Compatibility and release checklist

## Supported configurations

| Path | Tested platform | Toolchain and runtime |
| --- | --- | --- |
| [Offline reader and demo](../README.md#try-it-in-a-terminal) | Ubuntu x86_64 in CI, Intel macOS 26.7.3 locally | Rust 1.95 and stable in CI, Rust 1.100.0 locally. The library has no runtime dependencies. The example uses Bevy ECS 0.20.1. |
| [Native Walk](../native/README.md) | Intel macOS 26, x86_64 | Rust 1.100.0 locally, stable in CI. The native manifest requires at least 1.97.1. Bevy 0.20.1, Apple Clang 21 locally, CMake 4.5.2 and Ninja 1.13.2. |

Both paths target [Cheetah v0.58.0](https://github.com/PurrNet/Cheetah/commit/c7f502eff09d92c3b96dc730e2e968fc33b24b5f), native ABI 70 and little-endian view version 6. Only the native path links Cheetah. Apple Silicon, Linux and Windows native clients remain unverified. Hosted rooms, public servers and web builds are outside this release.

The client uses its own semantic version. During 0.x, use a minor bump for incompatible public API or supported-contract changes and a patch for compatible fixes. Record the Cheetah commit, ABI, packet version, Bevy version and compiler minimums separately in each release. Match ABI before native calls and packet version before decoding. Resolve fields per build and run matching simulations on both machines. A new upstream tag requires regenerating fixtures and rerunning C parity and gameplay tests even if its ABI stays the same.

## Build and distribution

Follow the [pinned game and C build](../sample/README.md), then the [two-player tutorial](../native/README.md). CMake builds `bin/purrc`, `engine/libpurr.a` and `platform/libpurr_platform.a` under the selected build directory. The generated `sample/game.h`, `game.c` and `game_identity.c` are build inputs. The desktop command produces `native/target/debug/examples/desktop`. The two players can run that same executable. Cheetah and the sample are statically linked. There is no separate Cheetah dylib, data pack, game source, compiler or credential to install beside the executable. The Apple system frameworks come from macOS. This repository distributes source and provides no signed binary.

Before distributing any binary, inventory the actual target and features. Include the project's [MIT notice](../LICENSE) and the [pinned Cheetah MIT notice](https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/LICENSE). Retain the bundled [musl copyright file](https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/engine/src/math64/COPYRIGHT.h), the individual [math kernel notices](https://github.com/PurrNet/Cheetah/tree/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/engine/src/math64) and the [LiteNetLib notice](https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/src/rtc/lite.c#L1-L16). Disabling rooms at runtime does not establish which code the linker included.

Inventory the Rust side with the locked graph and inspect the license and notice files in each selected source package.

```sh
cargo metadata --locked --format-version 1 --manifest-path native/Cargo.toml --features desktop --filter-platform x86_64-apple-darwin > "$work/dependencies.json"
otool -L native/target/debug/examples/desktop
```

Record the chosen license for alternatives and satisfy both parts of combined terms. For example, `dpi` declares Apache-2.0 AND MIT. Include required [MIT](https://opensource.org/license/mit) notices and the [Apache 2.0](https://www.apache.org/licenses/LICENSE-2.0) license, preserve applicable notices and attribution, and mark modified files. Retain the [Unicode notice](https://spdx.org/licenses/Unicode-3.0.html) for `unicode-ident`. Keep [zlib notices](https://spdx.org/licenses/Zlib.html) in source distributions and mark altered sources. Recheck this inventory whenever the lockfile or target changes.

## Release gate

- [ ] From a clean checkout, follow the tutorial. Verify that CI builds the C host and both Rust paths, launches the pair, and passes the [network scenarios](../native/README.md#reproduce-the-network-checks). Check movement and wave feedback in two actual windows separately.
- [ ] Run [all local checks](../CONTRIBUTING.md) and review the [safety boundary](native-safety.md) for any new FFI or session behavior.
- [ ] Review `cargo package --locked --list` and `cargo package --locked` at the root. The first crate is the safe reader, its offline example, tests, fixtures, license, README and changelog. The native companion stays in the repository. Verify that generated games, private data and build products stay outside the package.
- [ ] Update the [changelog](../CHANGELOG.md), compatibility table, version, notices and documentation links. Review any binary packaging separately.
- [ ] Obtain a release decision after the checks pass. Both manifests keep `publish = false` until a deliberate release change. No publication is part of this checklist run.
