# PurrNet Rust Client

[![CI](https://github.com/krazyjakee/purrnet-rust-client/actions/workflows/ci.yml/badge.svg)](https://github.com/krazyjakee/purrnet-rust-client/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Bring a [PurrNet Cheetah](https://github.com/PurrNet/Cheetah) game into a Rust or Bevy app. The goal is to let Cheetah run the multiplayer simulation while Bevy handles controls, graphics and sound.

**Development preview.** Try the offline Bevy example below on a machine with Rust. On an Intel Mac, [build Walk and play in two windows](https://github.com/krazyjakee/purrnet-rust-client/blob/main/native/README.md). Cheetah runs the match on loopback UDP. Bevy collects input and displays the players.

## Try it in a terminal

Install [Rust](https://rustup.rs/) 1.95 or newer and Git. The first build downloads Bevy's entity system. You can leave the graphics drivers, game server and PurrNet account out of this walkthrough.

```sh
git clone https://github.com/krazyjakee/purrnet-rust-client.git
cd purrnet-rust-client
cargo run --locked --example bevy
```

After the build, you should see two lines. The example exits without opening a window.

```text
Tick 100 | visible 2 | spawned 2 | removed 0 | owned here 1
Tick 101 | visible 1 | spawned 0 | removed 1 | owned here 1
```

At tick 100, Bevy creates a player and an item. A tick later, the item disappears. **The player keeps the same Bevy entity**, so a camera attached to that entity could keep following it.

The [example](examples/bevy.rs) uses two tiny [sample frames](tests/fixtures) generated with Cheetah's C writer. Try adding another `mirror.apply(&mut world, SECOND)?;` just before the last line of `main`. On the repeated frame, both counts for spawned and removed should be zero.

## Where to go next

| I want to… | Start here |
| --- | --- |
| Understand what Cheetah does and how it differs from Lion | [PurrNet for Bevy developers](https://github.com/krazyjakee/purrnet-rust-client/blob/main/docs/purrnet.md) |
| Follow one frame through the example | [Bevy walkthrough](https://github.com/krazyjakee/purrnet-rust-client/blob/main/docs/bevy.md) |
| Read the binary layout or check a version | [Native integration reference](https://github.com/krazyjakee/purrnet-rust-client/blob/main/docs/native-interface.md) |
| Host and join a local match | [Two-player tutorial](https://github.com/krazyjakee/purrnet-rust-client/blob/main/native/README.md) |
| Check supported versions and packaging | [Release checklist](https://github.com/krazyjakee/purrnet-rust-client/blob/main/docs/release.md) |
| Review native calls and failure cases | [Safety review](https://github.com/krazyjakee/purrnet-rust-client/blob/main/docs/native-safety.md) |
| Run checks or make a first contribution | [Contributing](https://github.com/krazyjakee/purrnet-rust-client/blob/main/CONTRIBUTING.md) |

## Project scope

The [Rust library](src/lib.rs) has no runtime dependencies. Bevy ECS 0.20.1 is a development dependency for the example. Run `cargo doc --no-deps --open` for the local API reference. There is no crates.io release yet.

This independent project targets [Cheetah v0.58.0](https://github.com/PurrNet/Cheetah/releases/tag/v0.58.0) view format 6. It does not implement Unity's PurrNet Lion protocol or connect to arbitrary PurrNet servers. For the original projects, see [PurrNet](https://purrnet.dev/).

[MIT licensed](LICENSE) · [Report a bug](https://github.com/krazyjakee/purrnet-rust-client/issues/new/choose)
