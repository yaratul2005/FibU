// FibU Galaxy Model — C++ implementation over the C base.
#include "galaxy.hpp"

#include <algorithm>
#include <cstdio>

namespace fibu {

std::string lifeName(LifeState s) {
    return fibu_life_name(static_cast<fibu_life_t>(s));
}

void BlackHole::absorb(const std::string& text) {
    std::vector<uint8_t> buf(text.size() * 2 + 16);
    size_t n = fibu_compress(
        reinterpret_cast<const uint8_t*>(text.data()), text.size(),
        buf.data(), buf.size());
    buf.resize(n);
    absorbedChunks += 1;
    originalBytes += text.size();
    compressed.insert(compressed.end(), buf.begin(), buf.end());
}

std::string BlackHole::digest() const {
    char out[17];
    std::snprintf(out, sizeof(out), "%016llx",
        static_cast<unsigned long long>(fibu_fnv1a(compressed.data(), compressed.size())));
    return out;
}

static std::string firstWord(const std::string& text) {
    std::string w;
    for (char c : text) {
        if ((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9')) w += c;
        else if (!w.empty()) break;
    }
    return w.empty() ? "core" : w;
}

bool Galaxy::extend(const std::string& text) {
    if (state == LifeState::Mature || state == LifeState::Collapsing ||
        state == LifeState::TheEnd) {
        return false; // expansion stopped; after The End it never resumes
    }
    const std::string star = firstWord(text);
    auto it = std::find_if(systems.begin(), systems.end(),
        [&](const SolarSystem& s) { return s.star == star; });
    if (it == systems.end()) {
        systems.push_back(SolarSystem{star, {}});
        it = systems.end() - 1;
    }
    it->planets.push_back(Planet{text, 0.85});
    state = LifeState::Expanding;
    return true;
}

void Galaxy::stopExpansion() {
    if (state == LifeState::Embryo || state == LifeState::Birth ||
        state == LifeState::Expanding) {
        state = LifeState::Mature;
    }
}

std::string Galaxy::collapse() {
    for (auto& sys : systems)
        for (auto& p : sys.planets) blackHole.absorb(p.text);
    systems.clear();
    state = LifeState::Collapsing;
    return "black hole digest " + blackHole.digest();
}

std::string Galaxy::theEnd(const std::string& packPath) {
    if (state == LifeState::TheEnd) return "already at The End";
    if (!systems.empty()) collapse();
    FILE* f = std::fopen(packPath.c_str(), "wb");
    if (f) {
        std::fprintf(f, "FIBUEND1|%llu|%llu|%s|",
            static_cast<unsigned long long>(blackHole.absorbedChunks),
            static_cast<unsigned long long>(blackHole.originalBytes),
            blackHole.digest().c_str());
        if (!blackHole.compressed.empty())
            std::fwrite(blackHole.compressed.data(), 1, blackHole.compressed.size(), f);
        std::fclose(f);
    }
    state = LifeState::TheEnd;
    return "THE END — singularity " + blackHole.digest();
}

size_t Galaxy::planetCount() const {
    size_t n = 0;
    for (const auto& s : systems) n += s.planets.size();
    return n;
}

std::string Galaxy::visual() const {
    std::string out = "GALAXY [" + lifeName(state) + "]\n";
    for (const auto& s : systems) {
        out += " * " + s.star + (s.isDense() ? " (DENSE)\n" : "\n");
        for (const auto& p : s.planets)
            out += "   o d=" + std::to_string(p.distance) + " " + p.text + "\n";
    }
    out += " black hole: " + blackHole.digest() + "\n";
    return out;
}

} // namespace fibu
