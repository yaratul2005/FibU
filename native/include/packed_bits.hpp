#ifndef FIBU_PACKED_BITS_HPP
#define FIBU_PACKED_BITS_HPP

#include "packed_bits.h"
#include <algorithm>
#include <vector>

namespace fibu {
class PackedSet {
    std::vector<fibu_bit_block> blocks_;
    size_t size_ = 0;
public:
    explicit PackedSet(std::vector<uint16_t> values) {
        std::sort(values.begin(), values.end());
        values.erase(std::unique(values.begin(), values.end()), values.end());
        size_ = values.size();
        for (uint16_t value : values) {
            const auto index = static_cast<uint16_t>(value / 64);
            if (blocks_.empty() || blocks_.back().index != index)
                blocks_.push_back({0, index});
            blocks_.back().bits |= UINT64_C(1) << (value % 64);
        }
    }
    size_t size() const { return size_; }
    size_t intersection(const PackedSet& other) const {
        return fibu_bit_intersection(blocks_.data(), blocks_.size(),
                                     other.blocks_.data(), other.blocks_.size());
    }
    double jaccard(const PackedSet& other) const {
        const size_t shared = intersection(other);
        const size_t total = size_ + other.size_ - shared;
        return total ? static_cast<double>(shared) / static_cast<double>(total) : 0.0;
    }
};
}
#endif
