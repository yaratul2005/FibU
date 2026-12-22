#ifndef FIBU_GALAXY_H
#define FIBU_GALAXY_H

/* FibU Galaxy Model — C base code.
 * Foundation layer: bits (0/1), byte packing, the black-hole codec,
 * and the lifecycle states. Everything above this layer is built
 * from bytes; every byte is built from bits. See docs/GALAXY_MODEL.md. */

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* --- Binary base (0, 1) --- */
/* Pack nbits bits (each 0 or 1) into out bytes, MSB first.
 * Returns the number of bytes written: (nbits + 7) / 8. */
size_t fibu_pack_bits(const uint8_t *bits, size_t nbits, uint8_t *out);

/* Unpack bytes into out_bits (each 0 or 1), nbits bits long.
 * Returns nbits. */
size_t fibu_unpack_bits(const uint8_t *bytes, size_t nbits, uint8_t *out_bits);

/* --- Singularity fingerprint (FNV-1a, 64-bit) --- */
uint64_t fibu_fnv1a(const uint8_t *data, size_t len);

/* --- Black hole codec ---
 * Literal block: [0x00, len, bytes...]   Run block: [0xFF, byte, count]
 * Runs shorter than 3 are stored as literals. Same format as the Rust
 * codec in src/galaxy.rs, so packs are interchangeable.
 * Returns bytes written, or 0 if out_cap is too small. */
size_t fibu_compress(const uint8_t *in, size_t len, uint8_t *out, size_t out_cap);
size_t fibu_decompress(const uint8_t *in, size_t len, uint8_t *out, size_t out_cap);

/* --- Life ---
 * Embryo (bits only) -> Birth -> Expanding (Infinity while alive)
 * -> Mature (expansion stopped before death) -> Collapsing
 * (black hole absorbs all) -> TheEnd (final massive pack). */
typedef enum {
    FIBU_EMBRYO = 0,
    FIBU_BIRTH,
    FIBU_EXPANDING,
    FIBU_MATURE,
    FIBU_COLLAPSING,
    FIBU_THE_END
} fibu_life_t;

const char *fibu_life_name(fibu_life_t state);

#ifdef __cplusplus
}
#endif

#endif /* FIBU_GALAXY_H */
