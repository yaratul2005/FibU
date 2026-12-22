/* FibU pure binary base — C implementation. */
#include "binary.h"
#include <ctype.h>

void fibu_bytes_to_bitstring(const uint8_t *bytes, size_t len, char *out) {
    size_t i; int bit; char *w = out;
    for (i = 0; i < len; i++) {
        for (bit = 7; bit >= 0; bit--) *w++ = (bytes[i] & (uint8_t)(1u << bit)) ? '1' : '0';
        if (i + 1 < len) *w++ = ' ';
    }
    *w = '\0';
}

long fibu_bitstring_to_bytes(const char *bits, uint8_t *out, size_t out_cap) {
    size_t nbits = 0, nbytes, i;
    const char *p;
    for (p = bits; *p; p++) if (*p == '0' || *p == '1') nbits++;
    if (nbits == 0 || nbits % 8 != 0) return -1;
    nbytes = nbits / 8;
    if (nbytes > out_cap) return -1;
    for (i = 0; i < nbytes; i++) out[i] = 0;
    i = 0;
    for (p = bits; *p; p++) {
        if (*p == '0' || *p == '1') {
            if (*p == '1') out[i / 8] |= (uint8_t)(1u << (7 - (i % 8)));
            i++;
        }
    }
    return (long)nbytes;
}

void fibu_bytes_to_hex(const uint8_t *bytes, size_t len, char *out) {
    static const char *digits = "0123456789abcdef";
    size_t i;
    for (i = 0; i < len; i++) {
        out[i * 2] = digits[bytes[i] >> 4];
        out[i * 2 + 1] = digits[bytes[i] & 0x0F];
    }
    out[len * 2] = '\0';
}

static int hexval(int c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

long fibu_hex_to_bytes(const char *hex, uint8_t *out, size_t out_cap) {
    size_t len = 0, i;
    const char *p;
    for (p = hex; *p; p++) if (!isspace((unsigned char)*p)) len++;
    if (len == 0 || len % 2 != 0 || len / 2 > out_cap) return -1;
    i = 0;
    for (p = hex; *p; p++) {
        int hi, lo;
        if (isspace((unsigned char)*p)) continue;
        hi = hexval((unsigned char)*p);
        p++;
        while (*p && isspace((unsigned char)*p)) p++;
        if (!*p) return -1;
        lo = hexval((unsigned char)*p);
        if (hi < 0 || lo < 0) return -1;
        out[i++] = (uint8_t)((hi << 4) | lo);
    }
    return (long)i;
}
