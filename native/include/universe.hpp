#pragma once

// Universe coordinator - C++ layer over the C base.
// Mirrors src/universe.rs + src/bigbang.rs grant logic.

#include <cstddef>
#include <cstdint>
#include <string>

extern "C" {
#include "universe.h"
}

namespace fibu {

class Universe {
public:
    void calibrate(size_t data, size_t rules, size_t planets, size_t memory, uint64_t voidCycles, size_t errorKinds);
    double bigbang(double requestedPower); // returns granted power
    std::string status() const;

    double power = 0.0;
    fibu_unlock_t stage = FIBU_UNLOCK_LOCKED;
    uint64_t bigbangCount = 0;
    uint64_t calibrationCycles = 0;
};

} // namespace fibu
