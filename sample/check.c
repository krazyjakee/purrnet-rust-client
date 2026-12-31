#include <math.h>
#include <stdio.h>

#include "game.h"
#include "purr/embed.h"
#include "purr/embed_view.h"
#include "purr/run.h"

_Static_assert(PURR_EMBED_ABI == 70, "build with Cheetah v0.58.0 headers");

static int check_controls(void)
{
    if (!purr_game_api.sanitize_input) return 1;
    const float invalid[] = {NAN, INFINITY, -INFINITY, 2, -3, 0.5f};
    for (size_t i = 0; i < sizeof invalid / sizeof *invalid; ++i) {
        Controls input = {.direction = {invalid[i], 1}};
        purr_game_api.sanitize_input(&input);
        if (input.direction.x != 0 || input.direction.y != 1) return 1;
        input.direction = (purr_float2){-1, invalid[i]};
        purr_game_api.sanitize_input(&input);
        if (input.direction.x != -1 || input.direction.y != 0) return 1;
    }
    return 0;
}

static int check_player(purr_embed *host, const purr_view_schema *schema)
{
    const purr_view_type *player =
        purr_view_schema_find_type_kind(schema, "Player", PURR_VIEW_TYPE_COMPONENT);
    const purr_view_field *position =
        player ? purr_view_type_find_field(player, "position", NULL) : NULL;
    if (!position || position->kind != PURR_VIEW_FIELD_FLOAT || position->dim != 2 ||
        position->size != sizeof(purr_float2)) {
        fputs("expected Player.position of type float2\n", stderr);
        return 1;
    }

    // D is the fourth key in purr/devices.h. Hold it across several ticks.
    purr_embed_input input = {.keys = {1u << 3}};
    for (int i = 0; i < 6; ++i) {
        purr_embed_frame(host, 1.0f / 60.0f, &input, 800, 600);
    }
    purr_embed_status status;
    purr_embed_status_of(host, &status);
    if (status.state != PURR_SESSION_CONNECTED || !status.player) {
        fprintf(stderr, "local start failed (state %u, reason %u)\n", status.state, status.reason);
        return 1;
    }

    uint32_t size = 0;
    const uint8_t *bytes = purr_embed_view(host, &size);
    purr_view_packet packet;
    char error[256] = {0};
    if (!bytes || !purr_view_packet_open(&packet, bytes, size, error, sizeof error)) {
        fprintf(stderr, "cannot read view: %s\n", bytes ? error : "no packet");
        return 1;
    }

    purr_view_section players;
    uint32_t row;
    const uint8_t *value;
    purr_view_entity entity;
    purr_float2 point;
    if (!packet.in_match || !packet.tick || packet.game_hash != schema->hash ||
        !purr_view_packet_component(&packet, player->id, &players) ||
        players.count != 1 || players.stride != player->size ||
        !purr_view_section_row(&players, 0, &row, &value) ||
        !purr_view_packet_entity(&packet, row, &entity) ||
        !(entity.flags & PURR_VIEW_ENTITY_OWNED_BY_ME) ||
        !purr_view_read_float2(value, players.stride, position->offset, &point)) {
        fputs("expected one owned Player in an active view of this build\n", stderr);
        return 1;
    }
    if (!(point.x > 0) || point.y != 0) {
        fprintf(stderr, "expected D to move right from the origin, got (%g, %g)\n", point.x, point.y);
        return 1;
    }
    printf("ABI %u, connected, schema OK, tick %u, owned Player.position = (%.3f, %.3f)\n",
           PURR_EMBED_ABI, packet.tick, point.x, point.y);
    return 0;
}

int main(void)
{
    const uint32_t abi = purr_embed_abi();
    if (abi != PURR_EMBED_ABI) {
        fprintf(stderr, "expected embed ABI 70, got %u\n", abi);
        return 1;
    }

    if (check_controls()) {
        fputs("expected Walk to sanitize movement axes. Rebuild the sample.\n", stderr);
        return 1;
    }
    char *args[] = {"check", "--start", NULL};
    purr_embed_desc desc = {.game = &purr_host_game_api, .argc = 2, .argv = args};
    purr_embed *host = purr_embed_create(&desc);
    if (!host) {
        fprintf(stderr, "could not create host: %s\n", purr_embed_problems(NULL));
        return 1;
    }

    uint32_t size = 0;
    const char *json = purr_embed_schema(host, &size);
    char error[256] = {0};
    purr_view_schema *schema =
        json && size ? purr_view_schema_parse(json, size, error, sizeof error) : NULL;
    int result = 1;
    if (schema) {
        result = check_player(host, schema);
        purr_view_schema_free(schema);
    } else {
        fprintf(stderr, "cannot read schema: %s\n", json && size ? error : "missing embed support");
    }
    purr_embed_destroy(host);
    return result;
}
