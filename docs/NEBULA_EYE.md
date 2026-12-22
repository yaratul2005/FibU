# Nebula Eye - Vision, GPU, Speech, and Sound Frameworks

FibU's sensory layer. Everything here is a **base framework**: real algorithms and file formats working today, with honest trait boundaries where hardware or neural models join later.

## Nebula Eye (image processing)

Frames are RGB planes (`vision::Frame`). Implemented algorithms (identical in Rust and C, with GPU WGSL versions for the hot kernels):

| Algorithm | Function | Use |
|---|---|---|
| Luminance | `grayscale` (BT.601) | RGB -> gray plane |
| Sobel | `sobel` | Edge magnitude maps |
| Box blur | `box_blur` (3x3) | Denoise / smoothing |
| Threshold | `threshold` | Binary masks for blob input |
| Frame diff | `frame_diff` + `motion_report` | Live change/motion detection |
| Blobs | `blobs` (connected components) | Detection boxes + areas |

Formats: PPM P6/P3 and PGM P5/P2 read/write - dependency-free image IO today.

```bash
fibu eye process frame.ppm edges.pgm sobel
fibu eye detect before.ppm after.ppm
```

**Live detection:** `fibu eye live [frames]` runs the detection loop (frame diff -> motion verdict -> blob count) against the synthetic moving-block source. A camera joins by implementing the FrameSource contract against this same loop; until then the source is named synthetic, never faked as a camera.

## GPU framework (dependency: MUST be real)

Acceleration is not optional decoration - the framework defines its dependency as a hard contract:

- **Required crate:** `wgpu` (WebGPU, cross-platform GPU compute) behind a future `gpu` cargo feature.
- **Required shaders:** `shaders/grayscale.wgsl`, `shaders/sobel.wgsl`, `shaders/frame_diff.wgsl` - real compute kernels shipped in-repo, ready to dispatch.
- **Required trait:** `GpuBackend::run_gray(kernel, frame)` (`src/gpu.rs`). Kernels: grayscale, sobel, box_blur, threshold, frame_diff.

Until wgpu is vendored, the active backend is `cpu-reference` and `fibu gpu status` says so. Requesting `FIBU_GPU=wgpu` early is sustained as an error with CPU fallback - the system never silently pretends CPU work was GPU work. This protects the offline zero-crate build; vendoring wgpu is a deliberate, tested milestone.

## Speech and sound

- **Hear:** `fibu hear <file.wav>` - WAV (PCM16) parsing, RMS, peak, and energy-VAD voiced segments (`src/audio.rs`).
- **Talk:** `fibu talk <text> [--out file.wav]` - text -> speech plan (word chunks, ~durations) -> tone-coded WAV (one pitch-class tone per word). The full datapath works; the renderer is labelled tone-coded, not a voice model.
- **Boundaries:** microphone input and neural STT/TTS join at the `hear`/`talk` trait edges in `src/speech.rs` when a model milestone is adopted.

## Native base

C kernels (`native/src/vision.c`), the C++ `NebulaEye` class, and the WGSL shaders all implement the same math, so results agree across Rust, C, C++, and GPU.
