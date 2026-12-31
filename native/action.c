#include <stdlib.h>
#include "purr/embed.h"
#include "purr/embed_view.h"

// The linked game's schema is immutable for the lifetime of a host.
typedef struct {
    purr_view_schema *schema;
    purr_view_command_builder command;
} wave_builder;

void client_free_wave(void *cache) {
    wave_builder *builder = cache;
    if (!builder) return;
    purr_view_cmd_free(&builder->command);
    purr_view_schema_free(builder->schema);
    free(builder);
}

// Return NULL for a queued command, or a diagnostic to copy before the next call.
const char *client_wave_cached(purr_embed *host, void **cache, int32_t id) {
    wave_builder *builder = *cache;
    uint32_t size = 0;
    if (!builder) {
        const char *json = purr_embed_schema(host, &size);
        builder = calloc(1, sizeof *builder);
        if (!builder) return "cannot allocate Wave builder";
        builder->schema = json ? purr_view_schema_parse(json, size, NULL, 0) : NULL;
        if (!builder->schema) {
            free(builder);
            return "cannot read Wave schema";
        }
        *cache = builder;
    }

    purr_view_command_builder *command = &builder->command;
    const uint8_t *payload = NULL;
    if (!purr_view_cmd_begin_named(command, builder->schema, "Wave") ||
        !purr_view_cmd_set_i32(command, "id", id) ||
        !purr_view_cmd_finish(command, &payload, &size)) {
        return "expected Wave(int id) in the active schema";
    }
    if (!purr_embed_command(host, command->type->id, 0, 0, payload, size)) {
        return purr_embed_refused(host);
    }
    return NULL;
}

typedef struct {
    uint64_t hash;
    uint32_t type, size, player, generation, id;
} wave_map;
_Static_assert(sizeof(wave_map) == 32 && offsetof(wave_map, id) == 24, "WaveMap layout");

bool client_resolve_waves(const uint8_t *json, size_t size, wave_map *out) {
    if (purr_embed_abi() != PURR_EMBED_ABI) return false;
    purr_view_schema *schema = purr_view_schema_parse((const char *)json, size, NULL, 0);
    if (!schema) return false;
    const purr_view_type *event = purr_view_schema_find_event(schema, "Waved");
    const purr_view_field *player = event ? purr_view_type_find_field(event, "player", NULL) : NULL;
    const purr_view_field *generation = event ? purr_view_type_find_field(event, "generation", NULL) : NULL;
    const purr_view_field *id = event ? purr_view_type_find_field(event, "id", NULL) : NULL;
    const bool ok = schema->hash && player && player->shape->kind == PURR_SHAPE_PLAYER &&
                    player->size == 4 && generation && generation->shape->kind == PURR_SHAPE_INT &&
                    generation->size == 4 && id && id->shape->kind == PURR_SHAPE_INT && id->size == 4;
    if (ok) *out = (wave_map){schema->hash, event->id, event->size, player->offset,
                              generation->offset, id->offset};
    purr_view_schema_free(schema);
    return ok;
}

typedef struct {
    uint32_t player, generation, id;
    bool verified;
} action;
_Static_assert(sizeof(action) == 16 && offsetof(action, verified) == 12, "Action layout");

// Return the required slot count even if the caller's buffer is too small.
int32_t client_read_waves(const uint8_t *frame, uint32_t size, const wave_map *map,
                          action *out, size_t capacity) {
    purr_view_packet packet;
    if (!purr_view_packet_open(&packet, frame, size, NULL, 0)) return -1;
    if (packet.game_hash != map->hash) return -2;
    purr_view_event_iter events;
    purr_view_event_iter_begin(&events, &packet);
    purr_view_event event;
    int32_t count = 0;
    while (purr_view_event_iter_next(&events, &event)) {
        if (event.type_id != map->type) continue;
        const uint32_t phase = event.flags & ~PURR_VIEW_EVENT_AGAIN;
        action wave = {.verified = phase == PURR_VIEW_EVENT_VERIFIED};
        if ((!wave.verified && phase != PURR_VIEW_EVENT_PREDICTED) ||
            event.value_size < map->size ||
            !purr_view_read_u32(event.value, map->size, map->player, &wave.player) ||
            !purr_view_read_u32(event.value, map->size, map->generation, &wave.generation) ||
            !purr_view_read_u32(event.value, map->size, map->id, &wave.id) ||
            !wave.player || !wave.generation || wave.generation > INT32_MAX ||
            !wave.id || wave.id > INT32_MAX) return -1;
        if ((size_t)count < capacity) out[count] = wave;
        ++count;
    }
    return count;
}
