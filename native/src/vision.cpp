// Nebula Eye - C++ implementation over the C kernels.
#include "vision.hpp"

namespace fibu {

std::vector<uint8_t> NebulaEye::grayscale(const uint8_t* rgb, size_t w, size_t h) {
    std::vector<uint8_t> out(w * h);
    fibu_grayscale(rgb, w, h, out.data());
    return out;
}

std::vector<uint8_t> NebulaEye::sobel(const std::vector<uint8_t>& gray, size_t w, size_t h) {
    std::vector<uint8_t> out(gray.size());
    fibu_sobel(gray.data(), w, h, out.data());
    return out;
}

std::vector<uint8_t> NebulaEye::boxBlur(const std::vector<uint8_t>& gray, size_t w, size_t h) {
    std::vector<uint8_t> out(gray.size());
    fibu_box_blur(gray.data(), w, h, out.data());
    return out;
}

std::vector<uint8_t> NebulaEye::threshold(const std::vector<uint8_t>& gray, uint8_t cutoff) {
    std::vector<uint8_t> out(gray.size());
    fibu_threshold(gray.data(), gray.size(), cutoff, out.data());
    return out;
}

std::vector<uint8_t> NebulaEye::frameDiff(const std::vector<uint8_t>& a, const std::vector<uint8_t>& b) {
    std::vector<uint8_t> out(a.size());
    fibu_frame_diff(a.data(), b.data(), a.size(), out.data());
    return out;
}

} // namespace fibu
