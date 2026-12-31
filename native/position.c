#include <stdio.h>
#include "purr/embed.h"
#include "purr/embed_view.h"

// Keep the schema and all its pointers on the C side.
typedef struct {
    uint64_t game_hash;
    uint32_t type_id, stride, offset;
} position_map;
_Static_assert(sizeof(position_map) == 24 && offsetof(position_map, offset) == 16, "PositionMap layout");

bool client_resolve_position(const uint8_t *json, size_t size, position_map *out,
                             char *error, size_t capacity) {
    if (purr_embed_abi() != PURR_EMBED_ABI) {
        snprintf(error, capacity, "incompatible Cheetah embed ABI");
        return false;
    }
    purr_view_schema *schema = purr_view_schema_parse((const char *)json, size, error, capacity);
    if (!schema) return false;

    const purr_view_type *player =
        purr_view_schema_find_type_kind(schema, "Player", PURR_VIEW_TYPE_COMPONENT);
    const purr_view_field *field = player ? purr_view_type_find_field(player, "position", NULL) : NULL;
    const char *why = NULL;
    if (!schema->hash) {
        why = "missing game hash in schema";
    } else if (!player || !player->per_entity) {
        why = "missing Player component";
    } else if (!field) {
        why = "missing Player.position";
    } else if (field->kind != PURR_VIEW_FIELD_FLOAT || field->dim != 2 || field->size != 8 ||
               field->shape->kind != PURR_SHAPE_FLOAT || field->shape->dim != 2) {
        why = "expected float2 for Player.position";
    } else {
        *out = (position_map){schema->hash, player->id, player->size, field->offset};
    }
    purr_view_schema_free(schema);
    if (why) snprintf(error, capacity, "%s", why);
    return !why;
}

// Reference reader for the small parity tests. Check the identity, too, so a
// reordered table cannot silently attach a correct value to the wrong entity.
bool client_position_matches(const uint8_t *frame, uint32_t size, const position_map *map,
                             uint32_t count, uint32_t index, uint64_t birth, uint64_t lineage,
                             bool local, bool owned, float x, float y) {
    purr_view_packet packet;
    purr_view_section section;
    purr_view_entity entity;
    uint32_t row;
    const uint8_t *value;
    purr_float2 position;
    return purr_view_packet_open(&packet, frame, size, NULL, 0) &&
           purr_view_packet_component(&packet, map->type_id, &section) &&
           section.count == count &&
           purr_view_section_row(&section, index, &row, &value) &&
           purr_view_packet_entity(&packet, row, &entity) &&
           entity.birth == birth && entity.lineage == lineage &&
           !!(entity.flags & PURR_VIEW_ENTITY_LOCAL) == local &&
           !!(entity.flags & PURR_VIEW_ENTITY_OWNED_BY_ME) == owned &&
           purr_view_read_float2(value, section.stride, map->offset, &position) &&
           position.x == x && position.y == y;
}
