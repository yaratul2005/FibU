#ifndef FIBU_BINARY_H
#define FIBU_BINARY_H

/* FibU pure binary base — C layer. Everything reduces to bits:
 * text <-> bits, bytes <-> hex, MSB-first packing. Mirrors
 * src/binary.rs and the packing in galaxy.h. */

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Bytes -> bit string ("01000110 01101001"), buffer must hold len*9. */
void fibu_bytes_to_bitstring(const uint8_t *bytes, size_t len, char *out);

/* Bit string (spaces ignored) -> bytes. Returns bytes written, or -1. */
long fibu_bitstring_to_bytes(const char *bits, uint8_t *out, size_t out_cap);

/* Bytes -> lowercase hex, buffer must hold len*2 + 1. */
void fibu_bytes_to_hex(const uint8_t *bytes, size_t len, char *out);

/* Hex -> bytes. Returns bytes written, or -1 on bad input. */
long fibu_hex_to_bytes(const char *hex, uint8_t *out, size_t out_cap);

#ifdef __cplusplus
}
#endif

#endif /* FIBU_BINARY_H */
