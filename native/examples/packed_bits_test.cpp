#include "packed_bits.hpp"
#include <cassert>
#include <cmath>

int main() {
    fibu::PackedSet a({0, 63, 64, 64, 65535});
    fibu::PackedSet b({63, 64});
    fibu::PackedSet empty({});
    assert(a.size() == 4);
    assert(a.intersection(b) == 2);
    assert(std::abs(a.jaccard(b) - 0.5) < 1e-12);
    assert(a.jaccard(empty) == 0.0);
    assert(empty.jaccard(empty) == 0.0);
    assert(a.jaccard(a) == 1.0);
}
