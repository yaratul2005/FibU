// FibU DNA / RNA — C++ implementation over the C base.
#include "dna.hpp"

#include <cstdio>

namespace fibu {

Dna Dna::of(const std::string& text) {
    Dna d;
    d.genes.resize(256);
    size_t n = fibu_dna_genes(text.c_str(), d.genes.data(), d.genes.size());
    d.genes.resize(n);
    d.fingerprint = fibu_dna_fingerprint(text.c_str());
    return d;
}

std::string Dna::fingerprintHex() const {
    char buf[17];
    std::snprintf(buf, sizeof(buf), "%016llx", static_cast<unsigned long long>(fingerprint));
    return buf;
}

std::vector<uint16_t> Dna::rna() const {
    std::vector<uint16_t> out(genes.size());
    if (!genes.empty()) fibu_rna_transcribe(genes.data(), genes.size(), out.data());
    return out;
}

double Dna::match(const Dna& other) const {
    return fibu_rna_match(genes.data(), genes.size(), other.genes.data(), other.genes.size());
}

double bestSystemMatch(const Dna& dna, const std::vector<std::string>& planetTexts) {
    double best = 0.0;
    for (const auto& p : planetTexts) {
        double m = dna.match(Dna::of(p));
        if (m > best) best = m;
    }
    return best;
}

} // namespace fibu
