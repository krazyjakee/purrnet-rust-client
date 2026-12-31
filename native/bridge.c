// The compiler checks the ABI's structs in the upstream headers. Rust only
// receives opaque handles, byte buffers and fixed-width scalar values.
#include "game.h"
#include "purr/run.h"
#include "purr/embed.h"

_Static_assert(PURR_EMBED_ABI == 70, "expected Cheetah v0.58.0 headers");
_Static_assert(PURR_GAME_PLAYERS == 2, "update Walk's MAX_PLAYERS for this game");
_Static_assert(sizeof(int) == 4 && sizeof(float) == 4, "unsupported desktop ABI");

purr_embed *walk_create(int argc, char **argv) {
    return purr_embed_create(&(purr_embed_desc){
        .game = &purr_host_game_api, .argc = argc, .argv = argv, .game_name = "walk"
    });
}

const uint8_t *walk_frame(purr_embed *host, float seconds, float width, float height, uint8_t keys, uint32_t *size) {
    purr_embed_input input = {0};
    // Physical keyboard order from purr/devices.h. One input per local player.
    const char *names = "wasd";
    for (unsigned i = 0; i < 4; ++i) {
        unsigned key = names[i] - 'a';
        if (keys & (1u << i)) input.keys[key / 8] |= 1u << (key % 8);
    }
    purr_embed_frame(host, seconds, &input, width, height);
    return purr_embed_view(host, size);
}

uint32_t walk_status(const purr_embed *host, uint32_t *reason, uint32_t *generation, uint32_t *open) {
    purr_embed_status status = {0};
    purr_embed_status_of(host, &status);
    *reason = status.reason;
    *generation = status.match;
    *open = status.open;
    return status.state;
}
