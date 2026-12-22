//! GPU framework — the Nebula Eye acceleration contract.
//!
//! Dependency rule (must): accelerated vision requires a real GPU
//! backend. The framework therefore defines the dependency explicitly:
//!   required crate : wgpu (WebGPU) — see docs/NEBULA_EYE.md
//!   required shaders: shaders/*.wgsl (real compute kernels, shipped)
//!   required trait : GpuBackend::dispatch(kernel, frame) -> plane
//!
//! This std-only bootstrap build does NOT vendor wgpu yet (it would
//! break the offline zero-crate guarantee), so the active backend is
//! the CPU reference implementation and `status()` says so plainly.
//! Setting FIBU_GPU=wgpu without the compiled backend is sustained as
//! an error and falls back to CPU — never silently pretends to be GPU.

use crate::vision::{self, Frame};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kernel { Grayscale, Sobel, BoxBlur, Threshold, FrameDiff }

impl Kernel {
    pub fn name(&self) -> &'static str {
        match self { Self::Grayscale => "grayscale", Self::Sobel => "sobel", Self::BoxBlur => "box_blur", Self::Threshold => "threshold", Self::FrameDiff => "frame_diff" }
    }
    pub fn shader(&self) -> &'static str {
        match self {
            Self::Grayscale => "shaders/grayscale.wgsl",
            Self::Sobel => "shaders/sobel.wgsl",
            Self::FrameDiff => "shaders/frame_diff.wgsl",
            _ => "(host-side kernel, no shader file yet)",
        }
    }
    pub const ALL: [Kernel; 5] = [Self::Grayscale, Self::Sobel, Self::BoxBlur, Self::Threshold, Self::FrameDiff];
}

pub trait GpuBackend {
    fn name(&self) -> &'static str;
    fn is_gpu(&self) -> bool;
    fn run_gray(&self, kernel: Kernel, f: &Frame) -> Vec<u8>;
}

/// Reference backend: the exact algorithms from vision.rs.
pub struct CpuBackend;

impl GpuBackend for CpuBackend {
    fn name(&self) -> &'static str { "cpu-reference" }
    fn is_gpu(&self) -> bool { false }
    fn run_gray(&self, kernel: Kernel, f: &Frame) -> Vec<u8> {
        let gray = vision::grayscale(f);
        match kernel {
            Kernel::Grayscale => gray,
            Kernel::Sobel => vision::sobel(&gray, f.width, f.height),
            Kernel::BoxBlur => vision::box_blur(&gray, f.width, f.height),
            Kernel::Threshold => vision::threshold(&gray, 128),
            Kernel::FrameDiff => gray, // needs two frames; see gpu::frame_diff
        }
    }
}

pub fn frame_diff(a: &Frame, b: &Frame) -> Vec<u8> {
    vision::frame_diff(&vision::grayscale(a), &vision::grayscale(b))
}

/// What the operator asked for vs what this build can honestly run.
pub fn requested_backend() -> String {
    std::env::var("FIBU_GPU").unwrap_or_else(|_| "cpu".to_string())
}

pub fn status() -> String {
    let requested = requested_backend();
    let kernels = Kernel::ALL.iter().map(|k| format!("{} [{}]", k.name(), k.shader())).collect::<Vec<_>>().join(", ");
    if requested.eq_ignore_ascii_case("wgpu") {
        format!("gpu framework: kernels ready ({kernels}); REQUIRED dependency wgpu is not vendored in this std-only build, so the active backend is cpu-reference (fallback sustained, FIBU_GPU=wgpu recorded). Vendor wgpu behind the gpu feature to activate shaders/*.wgsl.")
    } else {
        format!("gpu framework: kernels ready ({kernels}); active backend cpu-reference; set FIBU_GPU=wgpu after the wgpu dependency milestone to request acceleration.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_backend_runs_kernels() {
        let f = vision::synthetic_frame(1, 16, 8);
        let backend = CpuBackend;
        assert_eq!(backend.run_gray(Kernel::Grayscale, &f).len(), 128);
        assert!(!backend.is_gpu());
    }

    #[test]
    fn every_kernel_has_a_name_and_shader_slot() {
        for k in Kernel::ALL {
            assert!(!k.name().is_empty());
            assert!(!k.shader().is_empty());
        }
    }
}
