// Produce two small offline frames using Cheetah's real writer and reader.
// Run through tools/check-fixtures.sh. No game, account or server required.
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "purr/embed_view.h"

_Static_assert(PURR_PACKET_VERSION == 6 && PURR_PACKET_ENTITY == 32, "Review the layout");

_Noreturn void purr_out_of_memory(void) { abort(); }

// Keep this test independent of the engine memory manager.
void *purr_realloc(void *p, size_t old_size, size_t size) {
    (void)old_size;
    void *result = realloc(p, size);
    if (!result && size) purr_out_of_memory();
    return result;
}

static void frame(const char *path, uint32_t tick, bool with_child) {
    purr_packet packet = {0};
    purr_packet_begin(&packet);
    uint32_t count = with_child ? 2 : 1;
    uint8_t *rows = purr_packet_entity_rows(&packet, count);
    const uint32_t none = PURR_PACKET_NONE;
    const uint32_t owned = PURR_VIEW_ENTITY_OWNED_BY_ME | PURR_VIEW_ENTITY_OWNED;
    // Match player and optional child. Each key consists of two 64-bit words.
    const uint32_t words[] = {
        1, 2, 3, 4, owned, none, none, 0,
        5, 6, 7, 8, 0,     none, 0,    0,
    };
    memcpy(rows, words, count * PURR_PACKET_ENTITY);
    purr_packet_end(&packet, 42, true, tick, tick - 2, 0.5f, count);

    char error[256] = {0};
    purr_view_packet view;
    if (!purr_view_packet_open(&view, packet.bytes, packet.size, error, sizeof error)) {
        fprintf(stderr, "%s\n", error);
        exit(1);
    }
    assert(view.tick == tick && view.entity_count == count);
    purr_view_entity last;
    assert(purr_view_packet_entity(&view, count - 1, &last));
    assert(last.parent == (with_child ? 0 : none));

    FILE *file = fopen(path, "wb");
    if (!file || fwrite(packet.bytes, 1, packet.size, file) != packet.size || fclose(file)) {
        perror(path);
        exit(1);
    }
    purr_packet_free(&packet);
}

int main(void) {
    frame("player-and-item.bin", 100, true);
    frame("player.bin", 101, false);
    return 0;
}
