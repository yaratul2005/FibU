#pragma once

// FibU pure binary toolkit - C++ wrapper (BinaryKit) over the C base.
// Mirrors src/binary.rs: text <-> bits, bytes <-> hex, all reversible.

#include <cstdint>
#include <string>
#include <vector>

extern "C" {
#include "binary.h"
}

namespace fibu {

struct BinaryKit {
    static std::string textToBinary(const std::string& text);
    static std::string binaryToText(const std::string& bitstring); // "" on error
    static std::string bytesToHex(const std::vector<uint8_t>& bytes);
    static std::vector<uint8_t> hexToBytes(const std::string& hex); // empty on error
};

} // namespace fibu
