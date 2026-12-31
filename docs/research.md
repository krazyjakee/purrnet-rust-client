# Post-release research decisions

These proposals target [Cheetah v0.58.0][pin], native ABI 70 and view packet v6. The proof of concept and acceptance tests below are proposed work. See the [native integration reference](native-interface.md) for the packet and desktop host contracts.

## Hosted rooms

| Mode | How a Rust game opens and joins | Who runs the match |
| --- | --- | --- |
| Direct UDP | Open on an explicit port and connect to the host address and port. Use loopback or a reachable LAN address for development. Internet clients need a reachable UDP port. The direct path works without a relay or project. [Native requests][requests] · [Direct networking][direct] | The machine at that address |
| Player-hosted room | Select `--hosting player`, open a room and join by code. PurrLay carries traffic without requiring players to forward a port. A native host can also listen on UDP, so inspect the returned room code even when opening succeeds. [Host options][native-options] · [Player-hosted relay][relay] · [Request results][events] | The player who opens it |
| Consensus room | With default hosting, open without a port and join by code. Cheetah connects to PurrLay, choosing the specified region or the region that answers first. [Host options][native-options] · [Native room guide][embed-rooms] | No player hosts the match. The opener can leave and the other player can continue. [Hosting modes][web-options] |

Use the same simulation build and scenes on both clients. For development, player-hosted rooms can use the shared test relay. Native Consensus development can omit the project key and call `purr_embed_consensus_registers(e, true)` after creation to get anonymous, hour-long test rooms. For release, link a PurrNet project and supply its public key through `purr_embed_desc.project_key`. For Consensus, register the release simulation build with that project using the upstream build or registration command. Keep `PURR_CONSENSUS_PUBLISHER_TOKEN` in CI or on the publishing machine and out of the game and repository. Treat runtime seat tokens and room migration keys as private session state. Share room codes for invites. [Same-build requirements][same-build] · [Relay prerequisites][relay] · [Release guide][publish] · [Seat tokens][seat] · [Room migration][migration]

Keep the first supported scope to native direct connections and player-hosted room codes. Keep Consensus experimental until a registered release-style build passes the same tests. Both room modes fit the native session request flow. Map open, join and connect to `purr_embed_request`, drive frames during pending requests, correlate `PURR_EMBED_SESSION_ASKED` with its request ID and expose the status message and room code. The built-in transport handles network I/O. Defer custom routes through `purr_embed_consensus_room`, matchmaking and build registration from the client. [Requests][requests] · [Events][events] · [Custom routes and registration][routes]

The proof of concept is a small desktop runner with open, join and leave commands that prints session results and confirmed ticks. First run two instances over loopback. Then open one room and join by code from a second machine on another network. Require both clients to see two players, advance confirmed ticks and observe each other's input. Try a wrong code and require an actionable failure. For Consensus, also require the remaining player to keep advancing after the opener leaves, then repeat using the registered build with development registration disabled. Before scheduling implementation, verify live relay access, project publishing access, build eligibility via `purr_embed_consensus_refusal`, and the Rust session wrapper's ability to surface asynchronous results. These gates have not been exercised here. [Status fields][status] · [Events][events] · [Eligibility check][routes]

## Bevy in the browser

| Concern | Desktop host | Browser host |
| --- | --- | --- |
| Loading | `purr_embed_create` takes a linked game and optional asset pack or loads a desktop game library. | `Simulation.load` asynchronously boots a compiled web game from the page's main script. JavaScript instantiates the Cheetah WebAssembly module and supplies its imports. [Native descriptor][native-options] · [Web loader][web-load] · [Wasm instantiation][instantiate] |
| Input and timing | Rust supplies elapsed seconds, devices and logical viewport size to `purr_embed_frame`. The desktop host can optionally use `frame_begin` and `frame_ready`. | Drive `sim.frame()` once per render frame. The page gathers devices and viewport dimensions. Game input can be supplied through `sim.setInput` with the game's declared input class. [Native frames][native-frame] · [Page frames][web-frame] · [Typed web input][web-input] |
| Frame access | `purr_embed_view` returns a borrowed pointer and size. | The generated `purr_page_view` forwards to the same writer-facing view API, and `purr_page_view_size` returns its length. The page host returns a typed array backed by Cheetah memory. Copy a fresh view synchronously into Rust memory before another frame, view rebuild or memory growth. [Native view lifetime][native-view] · [Generated exports][web-exports] · [Page view][web-view] · [Memory access][web-memory] |
| Lifecycle | Create and destroy on the native host's owning thread, with explicit start, open and join requests. | One active simulation per page. Use `Session.start/open/join/leave` for the match and `sim.close()` to stop the simulation and unload page resources. Clear Bevy's mirror when starting a new session. [Native lifecycle][native-frame] · [Web loading][web-load] · [Web sessions][web-session] · [Web cleanup][web-close] |
| Transport | Native UDP for direct connections and Cheetah's built-in room transports for code-based joins. | The page provides browser WebRTC and WebSocket room transports. Desktop direct UDP requires a different browser-accessible transport contract. [Direct networking][direct] · [Web room imports][web-transport] · [Relay fallback][web-fallback] |

Reuse the pure Rust packet reader and Bevy ECS systems that map `EntityKey` to an entity and copy owned values into components. Browser loading, frame driving, input and transport require a page adapter. Keep the desktop FFI out of that adapter. Start single-threaded. Cheetah's shared-memory workers require a secure, cross-origin isolated context and `SharedArrayBuffer`. Serve HTTPS or localhost with `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp` for that mode. With no shared memory the runtime falls back to one thread, where compiled workers cannot start outside a match. Keep the first experiment's assets same-origin and check cross-origin asset and relay access on the deployment origin before enabling hosted play. [Web loader][web-load] · [Thread requirements][web-threads]

Pursue a small offline browser experiment after the desktop path is stable. Serve one pinned Cheetah web game and a separate Bevy Wasm module. Start a local match, forward one input and copy the live v6 view after each page-driven frame. Run the existing entity mirror and render two entities with a minimal Bevy Wasm app. The offline example uses Bevy ECS only, so the page needs a rendering integration. Require the displayed tick to advance, input to move the expected entity, and stable Bevy IDs across frames. Close and reload the simulation to verify teardown. Proceed toward browser support only after establishing a maintained raw-packet hook, a working Bevy Wasm build, usable frame-copy costs and a reliable animation loop across visibility changes. Evaluate browser/version coverage and room transport separately. At this pin, `Simulation` reads raw views internally and the low-level hook may change with upstream updates. [Internal packet path][web-sync] · [Frame scheduling][web-schedule]

## Component mappings beyond positions

Start with read-only adapters for `float3` positions, scalar `i32` health and UTF-8 display names. Resolve the component type and fields against the active schema. For example, read `Vitals.health` as a little-endian 32-bit integer into `Health(i32)`. Resolve `Identity.displayName` as a text field with a packet-local 32-bit handle into `STRINGS`, where handle zero is empty. Validate the returned bytes as UTF-8 and copy into `DisplayName(String)`. Resolve each component row through its frame entity row to the stable key before writing to Bevy. Remove a mirrored component when it disappears from a frame where that type was requested and supplied as part of the view contract. [Wire layout][packet] · [Schema fields and shapes][shapes] · [Component rows and text][value-access] · [Web view selection][view-want]

| Approach | Validation, ownership and schema changes |
| --- | --- |
| Explicit typed adapters | Resolve names to IDs and verify shape, field size, offset, section stride, row and handle bounds. Read within the frame lifetime and store owned Bevy values. Drop cached IDs and offsets when the game build or schema changes, then resolve them again and reject incompatible fields. Use this approach for the first types. |
| Generated bindings | Generate typed accessors from a known schema and check the active layout against the generated layout before reading. Keep packet bounds checks and the same copy boundary. Regenerate for schema changes. Defer code generation until the runtime checks and the compatibility policy are proven. |
| Upstream C helpers | Use the schema parser, typed readers and component accessors as the desktop reference. The packet and returned string spans borrow the frame, and the parsed schema has its own lifecycle. Rebuild schema lookups and reset diffs on a build change. The string helper validates the handle and bounds and returns bytes. Rust still checks UTF-8. [C reader guide][reader-guide] · [String implementation][strings] · [Build changes and diffs][diff] |

Before stabilizing an API, use the pinned C writer to make a local synthetic schema and frames with known positions, health and names. Record C reader output for each stable key using `purr_view_read_float3`, `purr_view_read_i32` and `purr_view_read_field_string`. Compare Rust values and exact string bytes with that output. Cover zero and negative health, empty and non-ASCII names, reordered or omitted component rows, and names whose handles change between frames. Include a revised schema with shifted offsets and one with an incompatible type, plus truncated sections, invalid row indices and invalid string handles or spans. Compare acceptance for the fields both readers consume and test invalid UTF-8 as an explicit Rust rejection after the C helper returns the raw bytes. Verify Bevy values remain valid after the source frame is replaced. Defer lists, maps, nested layouts and component writes until they have equivalent coverage. [Writer APIs][writer] · [C value APIs][reader-guide] · [String implementation][strings]

[pin]: https://github.com/PurrNet/Cheetah/commit/c7f502eff09d92c3b96dc730e2e968fc33b24b5f
[requests]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/include/purr/embed.h#L552-L566
[direct]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/docs/pages/network.md#L1005-L1031
[native-options]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/include/purr/embed.h#L24-L64
[relay]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/docs/pages/network.md#L918-L953
[events]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/include/purr/embed.h#L568-L605
[embed-rooms]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/docs/embed-view.md#L56-L64
[web-options]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/web/packages/cheetah/src/simulation.ts#L127-L146
[same-build]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/docs/pages/network.md#L1102-L1108
[publish]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/docs/embed-view.md#L90-L107
[seat]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/docs/pages/consensus.md#L221-L228
[migration]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/web/purr_web.h#L74-L86
[routes]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/include/purr/embed.h#L1031-L1053
[status]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/include/purr/embed.h#L140-L151
[web-load]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/web/packages/cheetah/src/simulation.ts#L1051-L1077
[instantiate]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/web/purr.js#L2807-L2851
[native-frame]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/include/purr/embed.h#L188-L216
[web-frame]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/web/packages/cheetah/src/simulation.ts#L1092-L1112
[web-input]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/web/packages/cheetah/src/simulation.ts#L1144-L1179
[native-view]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/include/purr/embed.h#L228-L237
[web-exports]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/compiler/cli/build.c#L6945-L6948
[web-view]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/web/purr.js#L474-L489
[web-memory]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/web/purr.js#L278-L293
[web-session]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/web/packages/cheetah/src/simulation.ts#L2550-L2592
[web-close]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/web/packages/cheetah/src/simulation.ts#L1984-L1997
[web-transport]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/web/purr_web.h#L74-L111
[web-fallback]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/web/purr.js#L1651-L1676
[web-threads]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/web/purr.js#L2142-L2170
[web-sync]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/web/packages/cheetah/src/simulation.ts#L1308-L1346
[web-schedule]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/web/purr.js#L730-L797
[packet]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/engine/include/purr/embed_game.h#L18-L101
[shapes]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/include/purr/embed_view.h#L55-L105
[value-access]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/include/purr/embed_view.h#L313-L347
[view-want]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/web/purr.js#L491-L505
[reader-guide]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/docs/embed-view.md#L109-L119
[strings]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/platform/src/embed_view.c#L1836-L1868
[diff]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/docs/embed-view.md#L170-L180
[writer]: https://github.com/PurrNet/Cheetah/blob/c7f502eff09d92c3b96dc730e2e968fc33b24b5f/engine/include/purr/embed_game.h#L202-L233
