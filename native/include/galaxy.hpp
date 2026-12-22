#pragma once

// FibU Galaxy Model — C++ layer over the C binary base.
// Mirrors src/galaxy.rs: dense solar systems, black-hole compression,
// and the lifecycle from Embryo to The End. See docs/GALAXY_MODEL.md.

#include <cstdint>
#include <string>
#include <vector>

extern "C" {
#include "galaxy.h"
}

namespace fibu {

enum class LifeState { Embryo, Birth, Expanding, Mature, Collapsing, TheEnd };

std::string lifeName(LifeState s);

// One data chunk orbiting a star. distance = 1 - relevance.
struct Planet {
    std::string text;
    double distance = 0.85;
};

// One dense cluster: a star (core topic) plus its planets.
struct SolarSystem {
    std::string star;
    std::vector<Planet> planets;
    bool isDense() const { return planets.size() >= 8; } // DENSE_THRESHOLD
};

// Compression sink. Beyond the event horizon only compressed bytes
// and the singularity fingerprint remain visible.
class BlackHole {
public:
    void absorb(const std::string& text);
    std::string digest() const; // 16 hex chars, FNV-1a over compressed bytes
    uint64_t absorbedChunks = 0;
    uint64_t originalBytes = 0;
    std::vector<uint8_t> compressed;
};

class Galaxy {
public:
    // Infinity while alive: false once Mature, Collapsing, or TheEnd.
    bool extend(const std::string& text);
    void stopExpansion();              // Mature: stops before death
    std::string collapse();            // black hole absorbs all systems
    std::string theEnd(const std::string& packPath); // final massive pack
    std::string visual() const;

    LifeState state = LifeState::Embryo;
    std::vector<SolarSystem> systems;
    BlackHole blackHole;
    size_t planetCount() const;
};

} // namespace fibu
