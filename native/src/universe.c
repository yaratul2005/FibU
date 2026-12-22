/* Universe + BigBang base - C implementation. */
#include "universe.h"

long fibu_development_score(size_t data, size_t rules, size_t planets, size_t memory, uint64_t void_cycles, size_t error_kinds) {
    return (long)(data * 2 + rules * 3 + planets * 2 + memory) + (long)void_cycles * 2 - (long)error_kinds * 5;
}

fibu_unlock_t fibu_unlock_from_score(long score) {
    if (score >= 75) return FIBU_UNLOCK_UNIVERSE;
    if (score >= 50) return FIBU_UNLOCK_RESONANCE;
    if (score >= 30) return FIBU_UNLOCK_EXPANSION;
    if (score >= 15) return FIBU_UNLOCK_AWAKENING;
    if (score >= 5)  return FIBU_UNLOCK_SEED;
    return FIBU_UNLOCK_LOCKED;
}

double fibu_power_cap(fibu_unlock_t stage) {
    switch (stage) {
        case FIBU_UNLOCK_SEED:      return 0.25;
        case FIBU_UNLOCK_AWAKENING: return 0.45;
        case FIBU_UNLOCK_EXPANSION: return 0.65;
        case FIBU_UNLOCK_RESONANCE: return 0.85;
        case FIBU_UNLOCK_UNIVERSE: return 0.99;
        default:                    return 0.10;
    }
}

const char *fibu_unlock_name(fibu_unlock_t stage) {
    switch (stage) {
        case FIBU_UNLOCK_SEED:      return "Seed";
        case FIBU_UNLOCK_AWAKENING: return "Awakening";
        case FIBU_UNLOCK_EXPANSION: return "Expansion";
        case FIBU_UNLOCK_RESONANCE: return "Resonance";
        case FIBU_UNLOCK_UNIVERSE: return "Universe";
        default:                    return "Locked";
    }
}

double fibu_bigbang_grant(fibu_unlock_t stage, double requested) {
    double cap = fibu_power_cap(stage);
    if (requested > 0.99) requested = 0.99;
    if (requested < 0.0)  requested = 0.0;
    return requested < cap ? requested : cap;
}

uint64_t fibu_quantum_seed(const char *text) {
    uint64_t hash = 0xcbf29ce484222325ULL;
    const unsigned char *p = (const unsigned char *)text;
    while (*p) { hash ^= (uint64_t)*p++; hash *= 0x100000001b3ULL; }
    return hash;
}
