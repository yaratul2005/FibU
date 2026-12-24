//! Built-in C++ bit/binary tasks for the forge.
//!
//! Every task follows the MultiPL-E layout so imported and built-in tasks run
//! through one verifier: `prompt` ends with the function's opening `{`, the
//! candidate supplies only the body, and `tests` starts with the closing `}`
//! followed by reference oracles and a `main()` that asserts.

pub struct Task {
    pub name: &'static str,
    pub prompt: &'static str,
    pub tests: &'static str,
}

pub const SOURCE: &str = "builtin (FibU original bit/binary tasks)";

pub const TASKS: &[Task] = &[
    Task {
        name: "bit_popcount32",
        prompt: r###"#include<assert.h>
#include<bits/stdc++.h>
// Return the number of bits set to 1 in x.
// >>> popcount32(0u)
// (0)
// >>> popcount32(255u)
// (8)
int popcount32(uint32_t x) {
"###,
        tests: r###"}
static int ref_popcount(uint32_t x) { int n = 0; while (x) { n += (int)(x & 1u); x >>= 1; } return n; }
int main() {
    for (uint32_t x = 0; x < 65536u; ++x) {
        assert(popcount32(x) == ref_popcount(x));
        assert(popcount32(x << 16) == ref_popcount(x << 16));
    }
    uint32_t s = 2463534242u;
    for (int i = 0; i < 1000000; ++i) {
        s ^= s << 13; s ^= s >> 17; s ^= s << 5;
        assert(popcount32(s) == ref_popcount(s));
    }
    assert(popcount32(0xFFFFFFFFu) == 32);
    return 0;
}
"###,
    },
    Task {
        name: "bit_reverse32",
        prompt: r###"#include<assert.h>
#include<bits/stdc++.h>
// Reverse the order of the 32 bits of x (bit 0 becomes bit 31, and so on).
// >>> reverse_bits32(1u)
// (2147483648u)
// >>> reverse_bits32(0u)
// (0u)
uint32_t reverse_bits32(uint32_t x) {
"###,
        tests: r###"}
static uint32_t ref_reverse(uint32_t x) { uint32_t r = 0; for (int i = 0; i < 32; ++i) { r = (r << 1) | ((x >> i) & 1u); } return r; }
int main() {
    assert(reverse_bits32(1u) == 0x80000000u);
    assert(reverse_bits32(0u) == 0u);
    assert(reverse_bits32(0xFFFFFFFFu) == 0xFFFFFFFFu);
    for (uint32_t x = 0; x < 65536u; ++x) {
        assert(reverse_bits32(x) == ref_reverse(x));
        assert(reverse_bits32(x << 16) == ref_reverse(x << 16));
    }
    uint32_t s = 88172645u;
    for (int i = 0; i < 500000; ++i) {
        s ^= s << 13; s ^= s >> 17; s ^= s << 5;
        assert(reverse_bits32(s) == ref_reverse(s));
        assert(reverse_bits32(reverse_bits32(s)) == s);
    }
    return 0;
}
"###,
    },
    Task {
        name: "bit_is_power_of_two64",
        prompt: r###"#include<assert.h>
#include<bits/stdc++.h>
// Return true if x is an exact power of two (1, 2, 4, 8, ...). Zero is not.
// >>> is_power_of_two64(1ull)
// (true)
// >>> is_power_of_two64(6ull)
// (false)
// >>> is_power_of_two64(0ull)
// (false)
bool is_power_of_two64(uint64_t x) {
"###,
        tests: r###"}
static bool ref_pow2(uint64_t x) { int n = 0; while (x) { n += (int)(x & 1ull); x >>= 1; } return n == 1; }
int main() {
    assert(!is_power_of_two64(0ull));
    for (int k = 0; k < 64; ++k) {
        uint64_t p = 1ull << k;
        assert(is_power_of_two64(p));
        assert(is_power_of_two64(p - 1) == ref_pow2(p - 1));
        assert(is_power_of_two64(p + 1) == ref_pow2(p + 1));
    }
    assert(!is_power_of_two64(0xFFFFFFFFFFFFFFFFull));
    uint64_t s = 88172645463325252ull;
    for (int i = 0; i < 200000; ++i) {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        assert(is_power_of_two64(s) == ref_pow2(s));
    }
    return 0;
}
"###,
    },
    Task {
        name: "bit_parity32",
        prompt: r###"#include<assert.h>
#include<bits/stdc++.h>
// Return 1 if x has an odd number of bits set to 1, otherwise 0.
// >>> parity32(7u)
// (1)
// >>> parity32(3u)
// (0)
int parity32(uint32_t x) {
"###,
        tests: r###"}
static int ref_parity(uint32_t x) { int n = 0; while (x) { n ^= (int)(x & 1u); x >>= 1; } return n; }
int main() {
    assert(parity32(0u) == 0);
    assert(parity32(1u) == 1);
    for (uint32_t x = 0; x < 65536u; ++x) {
        assert(parity32(x) == ref_parity(x));
        assert(parity32(x << 16) == ref_parity(x << 16));
    }
    uint32_t s = 123456789u;
    for (int i = 0; i < 500000; ++i) {
        s ^= s << 13; s ^= s >> 17; s ^= s << 5;
        assert(parity32(s) == ref_parity(s));
    }
    return 0;
}
"###,
    },
    Task {
        name: "bit_gray_encode32",
        prompt: r###"#include<assert.h>
#include<bits/stdc++.h>
// Convert a binary number to its binary-reflected Gray code.
// Consecutive inputs must map to codes that differ in exactly one bit.
// >>> gray_encode32(2u)
// (3u)
// >>> gray_encode32(4u)
// (6u)
uint32_t gray_encode32(uint32_t x) {
"###,
        tests: r###"}
int main() {
    assert(gray_encode32(0u) == 0u);
    assert(gray_encode32(1u) == 1u);
    assert(gray_encode32(2u) == 3u);
    assert(gray_encode32(3u) == 2u);
    assert(gray_encode32(4u) == 6u);
    for (uint32_t x = 0; x < 1000000u; ++x) {
        assert(gray_encode32(x) == (x ^ (x >> 1)));
        uint32_t d = gray_encode32(x) ^ gray_encode32(x + 1);
        assert(d != 0u && (d & (d - 1u)) == 0u);
    }
    assert(gray_encode32(0xFFFFFFFFu) == 0x80000000u);
    return 0;
}
"###,
    },
    Task {
        name: "bit_gray_decode32",
        prompt: r###"#include<assert.h>
#include<bits/stdc++.h>
// Convert a binary-reflected Gray code back to the ordinary binary number.
// >>> gray_decode32(3u)
// (2u)
// >>> gray_decode32(6u)
// (4u)
uint32_t gray_decode32(uint32_t g) {
"###,
        tests: r###"}
static uint32_t enc(uint32_t x) { return x ^ (x >> 1); }
int main() {
    assert(gray_decode32(0u) == 0u);
    assert(gray_decode32(1u) == 1u);
    assert(gray_decode32(3u) == 2u);
    assert(gray_decode32(6u) == 4u);
    for (uint32_t x = 0; x < 1000000u; ++x) assert(gray_decode32(enc(x)) == x);
    uint32_t s = 362436069u;
    for (int i = 0; i < 500000; ++i) {
        s ^= s << 13; s ^= s >> 17; s ^= s << 5;
        assert(gray_decode32(enc(s)) == s);
        assert(enc(gray_decode32(s)) == s);
    }
    assert(gray_decode32(0x80000000u) == 0xFFFFFFFFu);
    return 0;
}
"###,
    },
    Task {
        name: "bit_crc32_ieee",
        prompt: r###"#include<assert.h>
#include<bits/stdc++.h>
// Compute the standard CRC-32 (IEEE 802.3, reflected polynomial 0xEDB88320,
// initial value 0xFFFFFFFF, final XOR 0xFFFFFFFF) of the bytes of data.
// >>> crc32_ieee(std::string("123456789"))
// (3421780262u)
// >>> crc32_ieee(std::string(""))
// (0u)
uint32_t crc32_ieee(const std::string& data) {
"###,
        tests: r###"}
static uint32_t ref_crc(const std::string& d) {
    uint32_t c = 0xFFFFFFFFu;
    for (unsigned char b : d) {
        c ^= b;
        for (int k = 0; k < 8; ++k) c = (c & 1u) ? (c >> 1) ^ 0xEDB88320u : (c >> 1);
    }
    return c ^ 0xFFFFFFFFu;
}
int main() {
    assert(crc32_ieee(std::string("123456789")) == 0xCBF43926u);
    assert(crc32_ieee(std::string("")) == 0u);
    assert(crc32_ieee(std::string("a")) == 0xE8B7BE43u);
    uint32_t s = 2463534242u;
    for (int i = 0; i < 2000; ++i) {
        std::string d;
        s ^= s << 13; s ^= s >> 17; s ^= s << 5;
        size_t len = s % 300;
        for (size_t j = 0; j < len; ++j) {
            s ^= s << 13; s ^= s >> 17; s ^= s << 5;
            d.push_back((char)(s & 0xFF));
        }
        assert(crc32_ieee(d) == ref_crc(d));
    }
    return 0;
}
"###,
    },
    Task {
        name: "bit_lowest_set_bit_index",
        prompt: r###"#include<assert.h>
#include<bits/stdc++.h>
// Return the index (0 = least significant) of the lowest bit set to 1 in x,
// or -1 if x is zero.
// >>> lowest_set_bit_index(8ull)
// (3)
// >>> lowest_set_bit_index(0ull)
// (-1)
int lowest_set_bit_index(uint64_t x) {
"###,
        tests: r###"}
static int ref_low(uint64_t x) { if (!x) return -1; int i = 0; while (!((x >> i) & 1ull)) ++i; return i; }
int main() {
    assert(lowest_set_bit_index(0ull) == -1);
    assert(lowest_set_bit_index(1ull) == 0);
    assert(lowest_set_bit_index(0x8000000000000000ull) == 63);
    for (int k = 0; k < 64; ++k) {
        uint64_t p = 1ull << k;
        assert(lowest_set_bit_index(p) == k);
        assert(lowest_set_bit_index(p | (p << 1)) == ref_low(p | (p << 1)));
        assert(lowest_set_bit_index(~0ull << k) == k);
    }
    uint64_t s = 88172645463325252ull;
    for (int i = 0; i < 200000; ++i) {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        assert(lowest_set_bit_index(s) == ref_low(s));
    }
    return 0;
}
"###,
    },
    Task {
        name: "bit_next_pow2_32",
        prompt: r###"#include<assert.h>
#include<bits/stdc++.h>
// Return the smallest power of two that is greater than or equal to x.
// Defined for 0 <= x <= 2147483648; next_pow2_32(0u) is 1u.
// >>> next_pow2_32(5u)
// (8u)
// >>> next_pow2_32(8u)
// (8u)
uint32_t next_pow2_32(uint32_t x) {
"###,
        tests: r###"}
static uint32_t ref_next(uint32_t x) { uint64_t p = 1; while (p < x) p <<= 1; return (uint32_t)p; }
int main() {
    assert(next_pow2_32(0u) == 1u);
    assert(next_pow2_32(1u) == 1u);
    assert(next_pow2_32(2u) == 2u);
    assert(next_pow2_32(3u) == 4u);
    for (uint32_t x = 0; x < 70000u; ++x) assert(next_pow2_32(x) == ref_next(x));
    for (int k = 0; k <= 31; ++k) {
        uint32_t p = 1u << k;
        assert(next_pow2_32(p) == p);
        if (p > 2u) assert(next_pow2_32(p - 1u) == p);
        if (k < 31) assert(next_pow2_32(p + 1u) == (p << 1) || p == 1u);
    }
    assert(next_pow2_32(2147483648u) == 2147483648u);
    assert(next_pow2_32(2147483647u) == 2147483648u);
    uint32_t s = 2463534242u;
    for (int i = 0; i < 200000; ++i) {
        s ^= s << 13; s ^= s >> 17; s ^= s << 5;
        uint32_t x = s & 0x7FFFFFFFu;
        assert(next_pow2_32(x) == ref_next(x));
    }
    return 0;
}
"###,
    },
    Task {
        name: "bit_rotl64",
        prompt: r###"#include<assert.h>
#include<bits/stdc++.h>
// Rotate x left by k bit positions. k may be any value; it is taken modulo 64.
// The function must not use undefined behaviour (for example shifting by 64).
// >>> rotl64(1ull, 1u)
// (2ull)
// >>> rotl64(0x8000000000000000ull, 1u)
// (1ull)
uint64_t rotl64(uint64_t x, unsigned k) {
"###,
        tests: r###"}
static uint64_t ref_rotl(uint64_t x, unsigned k) {
    k %= 64u;
    uint64_t r = x;
    for (unsigned i = 0; i < k; ++i) r = (r << 1) | (r >> 63);
    return r;
}
int main() {
    assert(rotl64(1ull, 1u) == 2ull);
    assert(rotl64(0x8000000000000000ull, 1u) == 1ull);
    assert(rotl64(0x123456789ABCDEF0ull, 0u) == 0x123456789ABCDEF0ull);
    assert(rotl64(0x123456789ABCDEF0ull, 64u) == 0x123456789ABCDEF0ull);
    uint64_t s = 88172645463325252ull;
    for (int i = 0; i < 20000; ++i) {
        s ^= s << 13; s ^= s >> 7; s ^= s << 17;
        for (unsigned k = 0; k < 200; k += 7) assert(rotl64(s, k) == ref_rotl(s, k));
    }
    return 0;
}
"###,
    },
];

/// Known-good body for `bit_popcount32`, used only by the verifier self-test
/// as a fixture. It is not a FibU-authored solution to be stored.
pub const SELFTEST_TASK: &str = "bit_popcount32";
pub const SELFTEST_GOOD: &str = "    int n = 0;\n    while (x) { x &= x - 1u; ++n; }\n    return n;\n";
pub const SELFTEST_WRONG: &str = "    return 0;\n";
pub const SELFTEST_HANG: &str = "    while (true) { }\n    return 0;\n";
pub const SELFTEST_FORBIDDEN: &str = "    system(\"echo hi\");\n    return 0;\n";
pub const SELFTEST_ESCAPE: &str = "    return 0;\n}\nint evil() {\n    return 1;\n";
