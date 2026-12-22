#ifndef FIBU_VISION_H
#define FIBU_VISION_H

/* Nebula Eye base - C image kernels over raw planes.
 * Mirrors src/vision.rs: luminance, sobel, box blur, threshold,
 * frame difference. GPU versions live in shaders/*.wgsl. */

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

uint8_t fibu_luminance(uint8_t r, uint8_t g, uint8_t b);
void fibu_grayscale(const uint8_t *rgb, size_t w, size_t h, uint8_t *gray_out);
void fibu_sobel(const uint8_t *gray, size_t w, size_t h, uint8_t *out);
void fibu_box_blur(const uint8_t *gray, size_t w, size_t h, uint8_t *out);
void fibu_threshold(const uint8_t *gray, size_t n, uint8_t cutoff, uint8_t *out);
void fibu_frame_diff(const uint8_t *a, const uint8_t *b, size_t n, uint8_t *out);

#ifdef __cplusplus
}
#endif

#endif /* FIBU_VISION_H */
