/* FibU Galaxy Model — C base implementation. */
#include "galaxy.h"

size_t fibu_pack_bits(const uint8_t *bits, size_t nbits, uint8_t *out) {
    size_t nbytes = (nbits + 7) / 8;
    size_t i;
    for (i = 0; i < nbytes; i++) out[i] = 0;
    for (i = 0; i < nbits; i++) {
        if (bits[i] == 1) out[i / 8] |= (uint8_t)(1u << (7 - (i % 8)));
    }
    return nbytes;
}

size_t fibu_unpack_bits(const uint8_t *bytes, size_t nbits, uint8_t *out_bits) {
    size_t i;
    for (i = 0; i < nbits; i++) {
        out_bits[i] = (bytes[i / 8] & (uint8_t)(1u << (7 - (i % 8)))) ? 1 : 0;
    }
    return nbits;
}

uint64_t fibu_fnv1a(const uint8_t *data, size_t len) {
    uint64_t hash = 0xcbf29ce484222325ULL;
    size_t i;
    for (i = 0; i < len; i++) {
        hash ^= (uint64_t)data[i];
        hash *= 0x100000001b3ULL;
    }
    return hash;
}

size_t fibu_compress(const uint8_t *in, size_t len, uint8_t *out, size_t out_cap) {
    size_t i = 0, o = 0;
    while (i < len) {
        size_t run = 1;
        while (i + run < len && in[i + run] == in[i] && run < 255) run++;
        if (run >= 3) {
            if (o + 3 > out_cap) return 0;
            out[o++] = 0xFF; out[o++] = in[i]; out[o++] = (uint8_t)run;
            i += run;
        } else {
            /* Gather a literal run until a real run of 3+ starts. */
            size_t start = i;
            size_t lit = 0;
            while (i < len && lit < 255) {
                size_t r = 1;
                while (i + r < len && in[i + r] == in[i] && r < 3) r++;
                if (r >= 3) break;
                i++; lit++;
            }
            if (o + 2 + lit > out_cap) return 0;
            out[o++] = 0x00; out[o++] = (uint8_t)lit;
            for (size_t k = 0; k < lit; k++) out[o++] = in[start + k];
        }
    }
    return o;
}

size_t fibu_decompress(const uint8_t *in, size_t len, uint8_t *out, size_t out_cap) {
    size_t i = 0, o = 0;
    while (i < len) {
        if (in[i] == 0x00) {
            size_t n = (i + 1 < len) ? in[i + 1] : 0;
            size_t k;
            if (o + n > out_cap) return 0;
            for (k = 0; k < n && i + 2 + k < len; k++) out[o++] = in[i + 2 + k];
            i += 2 + n;
        } else if (in[i] == 0xFF) {
            uint8_t b = (i + 1 < len) ? in[i + 1] : 0;
            size_t n = (i + 2 < len) ? in[i + 2] : 0;
            size_t k;
            if (o + n > out_cap) return 0;
            for (k = 0; k < n; k++) out[o++] = b;
            i += 3;
        } else {
            if (o + 1 > out_cap) return 0;
            out[o++] = in[i++];
        }
    }
    return o;
}

const char *fibu_life_name(fibu_life_t state) {
    switch (state) {
        case FIBU_EMBRYO:    return "Embryo";
        case FIBU_BIRTH:     return "Birth";
        case FIBU_EXPANDING: return "Expanding";
        case FIBU_MATURE:    return "Mature";
        case FIBU_COLLAPSING:return "Collapsing";
        case FIBU_THE_END:   return "TheEnd";
        default:             return "Unknown";
    }
}
