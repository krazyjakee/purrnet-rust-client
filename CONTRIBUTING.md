# Contributing

Start with the [offline demo](README.md#try-it-in-a-terminal). The [plan](docs/implementation-plan.md) identifies the next milestone. A good first contribution is a test that changes row order while keeping both entity keys and updating the parent reference.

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

## Sending a change

1. Fork the repository and create a branch for one change.
2. Describe the developer-visible result. For a bug, add a test that reproduces it.
3. Link the relevant upstream version for any layout change. Keep game-specific assumptions in examples.
4. Open a pull request with the checks you ran. Contributions use the [MIT license](LICENSE).

For bug reports, share a minimal synthetic example, your operating system, `rustc -V` and the relevant versions. Keep private game builds, player data and service credentials out of issues and commits.
