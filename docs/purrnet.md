# PurrNet for Bevy developers

Imagine a player picking up a lantern. Which machine decides who owns it? Who draws the light? In this project, the Cheetah simulation decides what happens to the lantern. Bevy uses that decision to show the lantern in the player's hand.

## Which PurrNet?

[PurrNet Lion](https://github.com/PurrNet/PurrNet) synchronizes Unity objects. If your game uses Unity's NetworkIdentity, SyncVars or remote procedure calls, this project cannot join it directly.

[Cheetah](https://github.com/PurrNet/Cheetah/tree/v0.58.0) runs game rules in a separate simulation that an engine can embed. It exposes a native interface for handing input to the game and reading a frame back. That's the path we're using for Rust. A live client will need the corresponding compiled Cheetah game and its assets. An address and port alone are insufficient.

## What happens when I press a key?

The [Walk demo](../native/README.md) uses movement and waves to demonstrate this flow. The offline example starts at step 4 with a saved frame.

1. **Collect input.** Bevy reads the controls. Holding a direction is continuous input. A request to equip the lantern is a one-off command defined by the game.
2. **Advance the game.** The embedded Cheetah runtime uses elapsed time to run the required simulation steps, called ticks. A display frame can span several ticks or none.
3. **Handle delay.** Prediction lets the player see a likely result right away. When a confirmed result differs, Cheetah can rewind and replay the affected ticks. This is rollback.
4. **Read a view.** The runtime gives the app a local snapshot for display. Its entity table tells Bevy which objects exist. Extra sections can hold data such as a position or a health value.
5. **Update the scene.** Reuse the Bevy entity for each object still in view. Remove objects that disappear from the view. Disappearing alone doesn't explain whether an item was collected, destroyed or hidden.

For a sound that should play only once, decide whether to wait for a verified event. Playing every predicted and verified copy could make one pickup sound like two. Keep authoritative inventory changes in the simulation.

## Vocabulary at a glance

| Term | What it means here |
| --- | --- |
| Entity | One object, such as a player or lantern. Each engine assigns its own identifier. |
| Component | One piece of data attached to an entity, such as its position. |
| ECS | Entity component system. Systems operate on entities by the components they have. |
| Schema | The game's description of its types, fields and byte offsets. It can change between builds. |
| View packet | Bytes the embedded runtime hands the local app for a frame. A network capture cannot be used in its place. |
| Verified tick | The simulation step through which the result has been confirmed. |

## Hosting choices

The first multiplayer test will use two processes on the same computer with a direct connection. This keeps room discovery and service credentials out of the test. Player-hosted sessions, dedicated servers and Consensus rooms have different setup requirements. Treat each as a separate compatibility target.

## Read the upstream guides

Start with [views](https://github.com/PurrNet/Cheetah/blob/v0.58.0/docs/pages/views.md), then compare [input](https://github.com/PurrNet/Cheetah/blob/v0.58.0/docs/pages/input.md), [commands](https://github.com/PurrNet/Cheetah/blob/v0.58.0/docs/pages/commands.md) and [events](https://github.com/PurrNet/Cheetah/blob/v0.58.0/docs/pages/events.md). For hosting, see [where a match is played](https://github.com/PurrNet/Cheetah/blob/v0.58.0/docs/pages/network.md). Their engine-specific examples illustrate the concepts. The Rust API is still taking shape.

[Next, follow the player in Bevy →](bevy.md)
