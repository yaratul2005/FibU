#ifndef FIBU_PACKED_BITS_H
#define FIBU_PACKED_BITS_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* A nonempty block of a set of 16-bit values. Blocks are sorted by index,
   with one block per index (value / 64), and bits mark value % 64. */
typedef struct fibu_bit_block {
    uint64_t bits;
    uint16_t index;
} fibu_bit_block;

/* Inputs must be sorted, unique block arrays. NULL is allowed for length 0. */
size_t fibu_bit_intersection(const fibu_bit_block *a, size_t a_len,
                             const fibu_bit_block *b, size_t b_len);

#ifdef __cplusplus
}
#endif
#endif
