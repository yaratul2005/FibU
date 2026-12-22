// FibU pure binary toolkit - C++ implementation over the C base.
#include "binary.hpp"

namespace fibu {

std::string BinaryKit::textToBinary(const std::string& text) {
    std::string out;
    out.resize(text.size() * 9);
    fibu_bytes_to_bitstring(reinterpret_cast<const uint8_t*>(text.data()), text.size(), out.data());
    out.resize(text.empty() ? 0 : text.size() * 9 - 1);
    return out;
}

std::string BinaryKit::binaryToText(const std::string& bitstring) {
    std::vector<uint8_t> bytes(bitstring.size());
    long n = fibu_bitstring_to_bytes(bitstring.c_str(), bytes.data(), bytes.size());
    if (n < 0) return "";
    return std::string(reinterpret_cast<const char*>(bytes.data()), static_cast<size_t>(n));
}

std::string BinaryKit::bytesToHex(const std::vector<uint8_t>& bytes) {
    std::string out;
    out.resize(bytes.size() * 2 + 1);
    fibu_bytes_to_hex(bytes.data(), bytes.size(), out.data());
    out.resize(bytes.size() * 2);
    return out;
}

std::vector<uint8_t> BinaryKit::hexToBytes(const std::string& hex) {
    std::vector<uint8_t> out(hex.size() / 2 + 1);
    long n = fibu_hex_to_bytes(hex.c_str(), out.data(), out.size());
    if (n < 0) return {};
    out.resize(static_cast<size_t>(n));
    return out;
}

} // namespace fibu
