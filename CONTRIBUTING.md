# Contributing

Start with the [offline demo](README.md#try-it-in-a-terminal). See the [implementation plan](docs/implementation-plan.md) for milestones and the [Walk tutorial](native/README.md) for native development.

## Local checks

Use Rust 1.95 or newer. With rustup, install the check tools once with `rustup component add rustfmt clippy`.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --doc
cargo doc --locked --no-deps
cargo run --locked --example bevy
```

The separate documentation test runs the public API example. For changes to frame handling, also run the [Cheetah comparison](docs/native-interface.md#reproduce-the-sample-data). The default Rust checks use the committed samples.

For native changes, build the [sample](sample/README.md) and set the variables in the [tutorial](native/README.md). Then run the following from the root on an Intel Mac.

```sh
sample/check.sh "$CHEETAH_SRC" "$CHEETAH_BUILD"
(
    cd native
    cargo fmt --check
    cargo clippy --locked --all-features --all-targets -- -D warnings
    cargo test --locked --all-features --all-targets
    cargo test --locked --doc
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --all-features
    cargo run --locked --example local
)
tools/check-multiplayer.sh
cargo build --manifest-path native/Cargo.toml --locked --features desktop --example desktop --target-dir native/target
tools/check-windows.sh
```

The last check requires a desktop session. It waits for both window processes to report two players and then stops them. Follow the keyboard walkthrough separately when changing input or drawing code.

## Sending a change

1. Fork the repository and create a branch for one change.
2. Describe the developer-visible result. For a bug, add a test that reproduces it.
3. Link the relevant upstream version for any layout change. Keep game-specific assumptions in examples.
4. Open a pull request with the checks you ran. Contributions use the [MIT license](LICENSE).

For bug reports, share a minimal synthetic example, your operating system, `rustc -V` and the relevant versions. Keep private game builds, player data and service credentials out of issues and commits.
