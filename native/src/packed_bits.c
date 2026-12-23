#include "packed_bits.h"

/* Portable population count. Compilers can optimize this for the target. */
static unsigned int count_bits(uint64_t x) {
    x -= (x >> 1) & UINT64_C(0x5555555555555555);
    x = (x & UINT64_C(0x3333333333333333)) +
        ((x >> 2) & UINT64_C(0x3333333333333333));
    x = (x + (x >> 4)) & UINT64_C(0x0f0f0f0f0f0f0f0f);
    return (unsigned int)((x * UINT64_C(0x0101010101010101)) >> 56);
}

size_t fibu_bit_intersection(const fibu_bit_block *a, size_t a_len,
                             const fibu_bit_block *b, size_t b_len) {
    size_t i = 0, j = 0, count = 0;
    while (i < a_len && j < b_len) {
        if (a[i].index < b[j].index) {
            ++i;
        } else if (a[i].index > b[j].index) {
            ++j;
        } else {
            count += count_bits(a[i].bits & b[j].bits);
            ++i;
            ++j;
        }
    }
    return count;
}
