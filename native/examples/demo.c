/* FibU Galaxy Model — C demo: binary base, codec, lifecycle names. */
#include <stdio.h>
#include <string.h>
#include "galaxy.h"

int main(void) {
    /* Binary base: the seed of the galaxy is bits — 0 and 1. */
    uint8_t bits[10] = {1, 0, 1, 1, 0, 0, 0, 1, 1, 1};
    uint8_t bytes[2] = {0, 0};
    uint8_t back[10] = {0};
    fibu_pack_bits(bits, 10, bytes);
    fibu_unpack_bits(bytes, 10, back);
    printf("bits 1011000111 -> bytes %02x %02x -> roundtrip %s\n",
           bytes[0], bytes[1], memcmp(bits, back, 10) == 0 ? "OK" : "FAIL");

    /* Black hole codec: "aaaa FibU FibU FibU" crosses the horizon. */
    const char *text = "aaaa FibU FibU FibU FibU";
    uint8_t comp[128];
    char restored[128];
    size_t clen = fibu_compress((const uint8_t *)text, strlen(text), comp, sizeof(comp));
    size_t rlen = fibu_decompress(comp, clen, (uint8_t *)restored, sizeof(restored) - 1);
    restored[rlen] = '\0';
    printf("black hole: %zu bytes -> %zu compressed, digest %016llx, restore %s\n",
           strlen(text), clen,
           (unsigned long long)fibu_fnv1a(comp, clen),
           strcmp(text, restored) == 0 ? "OK" : "FAIL");

    /* Life: expansion is on while alive, stops before death, ends packed. */
    fibu_life_t life[6] = {FIBU_EMBRYO, FIBU_BIRTH, FIBU_EXPANDING,
                           FIBU_MATURE, FIBU_COLLAPSING, FIBU_THE_END};
    int i;
    for (i = 0; i < 6; i++) printf("  life[%d] = %s\n", i, fibu_life_name(life[i]));
    printf("THE END is final: no state follows %s\n", fibu_life_name(FIBU_THE_END));
    return 0;
}
