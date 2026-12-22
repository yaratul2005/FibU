// Universe coordinator - C++ implementation over the C base.
#include "universe.hpp"

#include <cstdio>

namespace fibu {

void Universe::calibrate(size_t data, size_t rules, size_t planets, size_t memory, uint64_t voidCycles, size_t errorKinds) {
    long score = fibu_development_score(data, rules, planets, memory, voidCycles, errorKinds);
    stage = fibu_unlock_from_score(score);
    calibrationCycles += 1;
}

double Universe::bigbang(double requestedPower) {
    power = fibu_bigbang_grant(stage, requestedPower);
    bigbangCount += 1;
    return power;
}

std::string Universe::status() const {
    char buf[160];
    std::snprintf(buf, sizeof(buf), "universe: power %.0f%%, stage %s (cap %.0f%%), %llu bigbang(s)",
        power * 100.0, fibu_unlock_name(stage), fibu_power_cap(stage) * 100.0,
        static_cast<unsigned long long>(bigbangCount));
    return buf;
}

} // namespace fibu
