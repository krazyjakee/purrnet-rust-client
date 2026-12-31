# Changelog

## Unreleased · 0.1.0-dev

- Read Cheetah v6 entity tables in safe Rust and mirror them into Bevy ECS. Tests now cover a child and parent swapping rows while both Bevy IDs remain stable.
- Build the Walk game from source against Cheetah v0.58.0. Run the reference C host and a separate Rust native host with scoped views and schema-based positions.
- Play in two Bevy windows on one Intel Mac over loopback UDP. Move with WASD, wave with Space and retry a failed or disconnected session with R.
- Compare verified positions and command feedback in automated two-process tests, including delay, loss and player-number reuse after reconnect.

The reader and native sample remain unpublished. See the [compatibility and release checklist](https://github.com/krazyjakee/purrnet-rust-client/blob/main/docs/release.md).
