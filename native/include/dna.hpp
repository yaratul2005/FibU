#pragma once

// FibU DNA / RNA — C++ layer over the C base. Mirrors src/dna.rs:
// enrichment genes, fingerprints, RNA matching, anti-duplication,
// and solar-system assignment scores. See docs/DNA_RNA_MODEL.md.

#include <cstdint>
#include <string>
#include <vector>

extern "C" {
#include "dna.h"
}

namespace fibu {

class Dna {
public:
    static Dna of(const std::string& text);
    std::string fingerprintHex() const;
    std::vector<uint16_t> rna() const;          // transcribed strand
    double match(const Dna& other) const;       // RNA match 0..1
    bool exactDuplicateOf(const Dna& other) const { return fingerprint == other.fingerprint; }
    bool nearDuplicateOf(const Dna& other) const { return match(other) >= FIBU_NEAR_DUPLICATE_THRESHOLD; }

    std::vector<uint16_t> genes;
    uint64_t fingerprint = 0;
};

// Solar-system rule S1: best RNA match of a text against a system's planets.
double bestSystemMatch(const Dna& dna, const std::vector<std::string>& planetTexts);

} // namespace fibu
