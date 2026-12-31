# Native integration reference

The [Rust reader](../src/lib.rs) accepts a slice of bytes from a local Cheetah view. The library builds without linking C code. The [optional Walk client](../native/README.md) links the C runtime and hands each view to the reader.

## Track three versions separately

| Contract | Baseline | Why it matters |
| --- | --- | --- |
| Cheetah source | [v0.58.0](https://github.com/PurrNet/Cheetah/commit/c7f502eff09d92c3b96dc730e2e968fc33b24b5f) | Fixes the exact upstream writer and reader used by the tests. |
| Native interface (ABI) | 70 | Describes how functions and data cross the Rust/C boundary. The native wrapper checks `purr_embed_abi()` before using version-specific layouts. |
| View packet | 6, little-endian | Describes the bytes in one view. The reader rejects any other version. |

An ABI match alone says nothing about a particular game's component fields. Read the game's schema and rebuild cached field lookups when the build changes.

## What the Rust reader consumes

These byte offsets come from [embed_game.h](https://github.com/PurrNet/Cheetah/blob/v0.58.0/engine/include/purr/embed_game.h). The header occupies 48 bytes. All offsets below are in decimal.

| Offset in header | Type | Meaning |
| --- | --- | --- |
| 0 | 4 bytes | `TIDV` signature |
| 4 | u32 | View version |
| 16 | u32 | Frame length including the header |
| 20 | u32 | Bit 0 indicates an active match |
| 24, 28 | u32 each | Displayed tick and verified tick |
| 36 | u32 | Entity count |

Entity row `n` starts at `48 + 32 × n`. Offsets here are relative to that row.

| Offset in row | Type | Meaning |
| --- | --- | --- |
| 0, 8 | u64 each | Birth and lineage |
| 16 | u32 | Bit 0 indicates ownership by this player. Bit 2 selects the local world. |
| 24 | u32 | Parent row, or `u32::MAX` for a root |

For example, the first sample is 112 bytes long. Its two rows start at 48 and 80. The value at byte 104 is zero, so the item points to row zero, the player.

`EntityTable::parse` checks the declared frame length before reading rows. A parent outside the table fails the entire read. It does **not** check graph cycles, unique keys, game compatibility or any later sections. Never use a successful table read as proof that a whole frame is valid.

## How the live host works

The [native safety review](native-safety.md) describes the Rust boundary. The contracts for these steps live in [embed.h](https://github.com/PurrNet/Cheetah/blob/v0.58.0/platform/include/purr/embed.h) and the [native view guide](https://github.com/PurrNet/Cheetah/blob/v0.58.0/docs/embed-view.md).

1. Check the ABI. Prepare a matching game built with embed support and keep its library loaded. Keep the argument strings and pointer array alive until destruction.
2. Call `purr_embed_create` once per process. Keep the handle on the owning thread. Use a local start for the first test. Query `purr_embed_status_of` for session state.
3. Read `purr_embed_schema` for the active build. Handle a missing schema explicitly. Resolve component names and field types using this build's layout.
4. Pass elapsed seconds, input and viewport dimensions to `purr_embed_frame`. Start with the synchronous path. Read `purr_embed_view` and handle a null result before constructing a Rust slice.
5. Finish reading that slice before advancing or rebuilding the view. Copy the values needed by Bevy into owned components. Never put borrowed frame bytes in a long-lived resource.
6. Use the schema to build commands and check the result of `purr_embed_command`. On shutdown, destroy the handle once before releasing argument storage. Walk links the game statically.

Cheetah supplies a [C view reader and command builder](https://github.com/PurrNet/Cheetah/blob/v0.58.0/platform/include/purr/embed_view.h). Use its [implementation](https://github.com/PurrNet/Cheetah/blob/v0.58.0/platform/src/embed_view.c) as the comparison point for new Rust decoding work. Prefer the upstream helpers for complex variable-length values until parity is covered by tests.

## Reproduce the sample data

The two synthetic frames were written by Cheetah's `purr_packet_begin`, `purr_packet_entity_rows` and `purr_packet_end`. Our [small C program](../tools/fixtures.c) supplies the entity values and a standard allocator, then checks the output with `purr_view_packet_open`. These are controlled test cases, not recordings of a live session.

With Git and Clang on macOS or Linux, run the following from the client root. The optional clone goes beside the client repository.

```sh
git clone --depth 1 --branch v0.58.0 --filter=blob:none --sparse https://github.com/PurrNet/Cheetah.git ../Cheetah
git -C ../Cheetah sparse-checkout set engine/include engine/src platform/include platform/src
tools/check-fixtures.sh ../Cheetah
```

The script builds in a temporary directory and compares both files byte for byte. A mismatch leaves the checked-in files untouched. Review the upstream format and the generator before changing any expected values.

[Implementation plan →](implementation-plan.md)
