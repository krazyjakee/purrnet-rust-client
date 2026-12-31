# Follow the player in Bevy

Run `cargo run --locked --example bevy` from the repository root. Open [examples/bevy.rs](../examples/bevy.rs) beside the output. It uses Bevy's ECS by itself, so you can watch the world change in a terminal.

## One player, two IDs

Cheetah describes the player with a pair of numbers called `birth` and `lineage`. The Rust key also records whether the object belongs to the local world, because a local object can have the same numbers as an object in the match.

When the example first sees that key, it asks Bevy to spawn an entity. It saves the new Bevy ID in a map under the Cheetah key. Looking up the same key next frame gives the same Bevy ID, even if the player's row has moved.

| Step in `Mirror::apply` | Tick 100 | Tick 101 |
| --- | --- | --- |
| Read the visible keys | Player and item | Player |
| Look up each key | Create both entries | Reuse the player |
| Refresh ownership | The player is ours | Still ours |
| Remove unseen entries | Nothing to remove | Despawn the item |

The example calls the first object a player and the second an item because we chose those roles for the sample. A real game's components would tell the renderer which model to show. The reader exposes a parent row for the item, but the example doesn't build a Bevy transform hierarchy.

## Try a change

Replace the last two calls in `main` with these three, then run the same command again.

```rust
mirror.apply(&mut world, FIRST)?;
mirror.apply(&mut world, SECOND)?;
mirror.apply(&mut world, SECOND)
```

The extra line should be `Tick 101 | visible 1 | spawned 0 | removed 0 | owned here 1`. This is useful when a display refreshes faster than the game simulation.

## When adapting the example

- Give each session its own map. Clear its entities when leaving the session.
- Use the full key across frames. A parent row number is valid only inside the frame that supplied it.
- The example owns everything it spawns. If another system can despawn these entities, handle a stale Bevy ID before updating it.
- Check for duplicate keys before applying ownership changes. Only remove missing entities when you received a complete table. A failed read should leave the previous scene intact.

Run `cargo test --locked --example bevy` to check player identity. The test counts the entities tagged by the example because Bevy can also create internal entities.

[Native integration reference →](native-interface.md)
