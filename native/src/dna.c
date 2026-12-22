/* FibU DNA / RNA base — C implementation. */
#include "dna.h"
#include <ctype.h>
#include <string.h>

uint16_t fibu_gene(const char *word) {
    uint32_t hash = 0x811c9dc5u;
    const unsigned char *p = (const unsigned char *)word;
    while (*p) {
        hash ^= (uint32_t)tolower(*p++);
        hash *= 0x01000193u;
    }
    return (uint16_t)((hash >> 16) ^ (hash & 0xffffu));
}

static int word_char(int c) { return isalnum((unsigned char)c) != 0; }

size_t fibu_dna_genes(const char *text, uint16_t *out, size_t out_cap) {
    size_t n = 0;
    const char *p = text;
    while (*p) {
        while (*p && !word_char(*p)) p++;
        const char *start = p;
        while (*p && word_char(*p)) p++;
        size_t len = (size_t)(p - start);
        if (len > 2 && n < out_cap) {
            char buf[128];
            size_t copy = len < sizeof(buf) - 1 ? len : sizeof(buf) - 1;
            memcpy(buf, start, copy);
            buf[copy] = '\0';
            out[n++] = fibu_gene(buf);
        }
    }
    return n;
}

uint64_t fibu_dna_fingerprint(const char *text) {
    uint64_t hash = 0xcbf29ce484222325ULL;
    const char *p = text;
    int wrote_word = 0;
    while (*p) {
        while (*p && !word_char(*p)) p++;
        const char *start = p;
        while (*p && word_char(*p)) p++;
        size_t len = (size_t)(p - start);
        if (len > 2) {
            size_t i;
            if (wrote_word) { hash ^= (uint64_t)' '; hash *= 0x100000001b3ULL; }
            for (i = 0; i < len; i++) {
                hash ^= (uint64_t)tolower((unsigned char)start[i]);
                hash *= 0x100000001b3ULL;
            }
            wrote_word = 1;
        }
    }
    return hash;
}

void fibu_rna_transcribe(const uint16_t *dna, size_t n, uint16_t *rna_out) {
    size_t i;
    for (i = 0; i < n; i++) rna_out[i] = (uint16_t)(dna[i] ^ 0x5A5A);
}

static int contains_u16(const uint16_t *set, size_t n, uint16_t v) {
    size_t i;
    for (i = 0; i < n; i++) if (set[i] == v) return 1;
    return 0;
}

double fibu_rna_match(const uint16_t *a, size_t na, const uint16_t *b, size_t nb) {
    size_t i, inter = 0, uni = 0;
    if (na == 0 || nb == 0) return 0.0;
    for (i = 0; i < na; i++) {
        if (!contains_u16(a, i, a[i])) {
            uni++;
            if (contains_u16(b, nb, a[i])) inter++;
        }
    }
    for (i = 0; i < nb; i++) {
        if (!contains_u16(b, i, b[i]) && !contains_u16(a, na, b[i])) uni++;
    }
    return uni == 0 ? 0.0 : (double)inter / (double)uni;
}
