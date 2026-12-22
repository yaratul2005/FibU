#pragma once

// Nebula Eye - C++ wrapper over the C kernels. GPU dispatch joins
// behind gpu::Kernel when the wgpu dependency milestone lands.

#include <cstdint>
#include <vector>

extern "C" {
#include "vision.h"
}

namespace fibu {

class NebulaEye {
public:
    static std::vector<uint8_t> grayscale(const uint8_t* rgb, size_t w, size_t h);
    static std::vector<uint8_t> sobel(const std::vector<uint8_t>& gray, size_t w, size_t h);
    static std::vector<uint8_t> boxBlur(const std::vector<uint8_t>& gray, size_t w, size_t h);
    static std::vector<uint8_t> threshold(const std::vector<uint8_t>& gray, uint8_t cutoff);
    static std::vector<uint8_t> frameDiff(const std::vector<uint8_t>& a, const std::vector<uint8_t>& b);
};

} // namespace fibu
