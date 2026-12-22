#ifndef FIBU_UNIVERSE_H
#define FIBU_UNIVERSE_H

/* Universe + BigBang base - C layer. Mirrors src/universe.rs,
 * src/calibration.rs and src/bigbang.rs: unlock stages, the 99%
 * power cap reserved for the Universe stage, quantum seed hashing. */

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum {
    FIBU_UNLOCK_LOCKED = 0,
    FIBU_UNLOCK_SEED,
    FIBU_UNLOCK_AWAKENING,
    FIBU_UNLOCK_EXPANSION,
    FIBU_UNLOCK_RESONANCE,
    FIBU_UNLOCK_UNIVERSE
} fibu_unlock_t;

/* Development score: knowledge in, sustained errors out. */
long fibu_development_score(size_t data, size_t rules, size_t planets, size_t memory, uint64_t void_cycles, size_t error_kinds);

fibu_unlock_t fibu_unlock_from_score(long score);
double fibu_power_cap(fibu_unlock_t stage);
const char *fibu_unlock_name(fibu_unlock_t stage);

/* Grant rule: min(requested, stage cap). Full 0.99 needs UNIVERSE. */
double fibu_bigbang_grant(fibu_unlock_t stage, double requested);

/* Quantum seed (FNV-1a) from knowledge text. */
uint64_t fibu_quantum_seed(const char *text);

#ifdef __cplusplus
}
#endif

#endif /* FIBU_UNIVERSE_H */
