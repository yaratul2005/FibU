/* Nebula Eye base - C implementation. */
#include "vision.h"
#include <stdlib.h>

uint8_t fibu_luminance(uint8_t r, uint8_t g, uint8_t b) {
    return (uint8_t)(((uint32_t)r * 299 + (uint32_t)g * 587 + (uint32_t)b * 114) / 1000);
}

void fibu_grayscale(const uint8_t *rgb, size_t w, size_t h, uint8_t *gray_out) {
    size_t i, n = w * h;
    for (i = 0; i < n; i++) gray_out[i] = fibu_luminance(rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]);
}

static int32_t at(const uint8_t *g, size_t w, size_t h, long x, long y) {
    if (x < 0 || y < 0 || (size_t)x >= w || (size_t)y >= h) return 0;
    return g[(size_t)y * w + (size_t)x];
}

void fibu_sobel(const uint8_t *gray, size_t w, size_t h, uint8_t *out) {
    size_t x, y;
    for (y = 0; y < h; y++) {
        for (x = 0; x < w; x++) {
            long gx = -at(gray, w, h, (long)x - 1, (long)y - 1) - 2 * at(gray, w, h, (long)x - 1, (long)y) - at(gray, w, h, (long)x - 1, (long)y + 1)
                    + at(gray, w, h, (long)x + 1, (long)y - 1) + 2 * at(gray, w, h, (long)x + 1, (long)y) + at(gray, w, h, (long)x + 1, (long)y + 1);
            long gy = -at(gray, w, h, (long)x - 1, (long)y - 1) - 2 * at(gray, w, h, (long)x, (long)y - 1) - at(gray, w, h, (long)x + 1, (long)y - 1)
                    + at(gray, w, h, (long)x - 1, (long)y + 1) + 2 * at(gray, w, h, (long)x, (long)y + 1) + at(gray, w, h, (long)x + 1, (long)y + 1);
            long mag2 = gx * gx + gy * gy;
            long mag = 0;
            while ((mag + 1) * (mag + 1) <= mag2 && mag < 255) mag++;
            out[y * w + x] = (uint8_t)mag;
        }
    }
}

void fibu_box_blur(const uint8_t *gray, size_t w, size_t h, uint8_t *out) {
    size_t x, y; long dx, dy;
    for (y = 0; y < h; y++) {
        for (x = 0; x < w; x++) {
            uint32_t sum = 0, n = 0;
            for (dy = -1; dy <= 1; dy++) for (dx = -1; dx <= 1; dx++) {
                long nx = (long)x + dx, ny = (long)y + dy;
                if (nx >= 0 && ny >= 0 && (size_t)nx < w && (size_t)ny < h) { sum += gray[(size_t)ny * w + (size_t)nx]; n++; }
            }
            out[y * w + x] = (uint8_t)(sum / (n ? n : 1));
        }
    }
}

void fibu_threshold(const uint8_t *gray, size_t n, uint8_t cutoff, uint8_t *out) {
    size_t i;
    for (i = 0; i < n; i++) out[i] = gray[i] >= cutoff ? 255 : 0;
}

void fibu_frame_diff(const uint8_t *a, const uint8_t *b, size_t n, uint8_t *out) {
    size_t i;
    for (i = 0; i < n; i++) out[i] = a[i] > b[i] ? (uint8_t)(a[i] - b[i]) : (uint8_t)(b[i] - a[i]);
}
