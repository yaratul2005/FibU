//! Nebula Eye — FibU's visual subsystem.
//!
//! Image model: an in-memory RGB frame. Algorithms are pure, testable,
//! and backend-agnostic (the same kernels are described for GPU in
//! gpu.rs / shaders/*.wgsl):
//!   grayscale - luminance (BT.601)
//!   sobel     - edge magnitude
//!   box_blur  - 3x3 smoothing
//!   threshold - binary mask (blob input)
//!   frame_diff- live motion/change detection between two frames
//!   blobs     - connected bright regions in a mask (detection boxes)
//!
//! Formats: PPM (P6 binary / P3 text) and PGM (P5/P2) read/write — a
//! dependency-free way to move real images in and out today. Camera
//! capture sits behind the FrameSource trait; this build ships file
//! and synthetic sources and says so (no fake camera).

use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>, // 3 bytes per pixel, row-major
}

impl Frame {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, rgb: vec![0; width * height * 3] }
    }
    pub fn set(&mut self, x: usize, y: usize, r: u8, g: u8, b: u8) {
        let i = (y * self.width + x) * 3;
        self.rgb[i] = r; self.rgb[i + 1] = g; self.rgb[i + 2] = b;
    }
    pub fn gray_at(&self, x: usize, y: usize) -> u8 {
        let i = (y * self.width + x) * 3;
        luminance(self.rgb[i], self.rgb[i + 1], self.rgb[i + 2])
    }
}

pub fn luminance(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000) as u8
}

/// Grayscale plane (one byte per pixel).
pub fn grayscale(f: &Frame) -> Vec<u8> {
    (0..f.height).flat_map(|y| (0..f.width).map(move |x| f.gray_at(x, y))).collect()
}

/// Sobel edge magnitude over a grayscale plane.
pub fn sobel(gray: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    let at = |x: isize, y: isize| -> i32 {
        if x < 0 || y < 0 || x as usize >= w || y as usize >= h { 0 } else { gray[y as usize * w + x as usize] as i32 }
    };
    for y in 0..h as isize {
        for x in 0..w as isize {
            let gx = -at(x - 1, y - 1) - 2 * at(x - 1, y) - at(x - 1, y + 1)
                + at(x + 1, y - 1) + 2 * at(x + 1, y) + at(x + 1, y + 1);
            let gy = -at(x - 1, y - 1) - 2 * at(x, y - 1) - at(x + 1, y - 1)
                + at(x - 1, y + 1) + 2 * at(x, y + 1) + at(x + 1, y + 1);
            let mag = ((gx * gx + gy * gy) as f64).sqrt().min(255.0) as u8;
            out[y as usize * w + x as usize] = mag;
        }
    }
    out
}

/// 3x3 box blur over a grayscale plane.
pub fn box_blur(gray: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut n) = (0u32, 0u32);
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                        sum += gray[ny as usize * w + nx as usize] as u32;
                        n += 1;
                    }
                }
            }
            out[y * w + x] = (sum / n.max(1)) as u8;
        }
    }
    out
}

/// Binary mask: 255 where gray >= cutoff else 0.
pub fn threshold(gray: &[u8], cutoff: u8) -> Vec<u8> {
    gray.iter().map(|g| if *g >= cutoff { 255 } else { 0 }).collect()
}

/// Live-detection core: per-pixel absolute change between two frames.
pub fn frame_diff(a: &[u8], b: &[u8]) -> Vec<u8> {
    a.iter().zip(b.iter()).map(|(x, y)| x.abs_diff(*y)).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct MotionReport { pub changed_pixels: usize, pub mean_change: f64, pub motion: bool }

pub fn motion_report(diff: &[u8], pixel_cutoff: u8, motion_ratio: f64) -> MotionReport {
    let changed = diff.iter().filter(|d| **d >= pixel_cutoff).count();
    let mean = if diff.is_empty() { 0.0 } else { diff.iter().map(|d| *d as f64).sum::<f64>() / diff.len() as f64 };
    let ratio = if diff.is_empty() { 0.0 } else { changed as f64 / diff.len() as f64 };
    MotionReport { changed_pixels: changed, mean_change: mean, motion: ratio >= motion_ratio }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Blob { pub min_x: usize, pub min_y: usize, pub max_x: usize, pub max_y: usize, pub area: usize }

/// Connected bright regions (4-neighbour flood fill) in a binary mask.
pub fn blobs(mask: &[u8], w: usize, h: usize, min_area: usize) -> Vec<Blob> {
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let start = y * w + x;
            if seen[start] || mask[start] == 0 { continue; }
            let (mut stack, mut area) = (vec![(x, y)], 0usize);
            let (mut min_x, mut min_y, mut max_x, mut max_y) = (x, y, x, y);
            seen[start] = true;
            while let Some((cx, cy)) = stack.pop() {
                area += 1;
                min_x = min_x.min(cx); max_x = max_x.max(cx);
                min_y = min_y.min(cy); max_y = max_y.max(cy);
                for (nx, ny) in [(cx.wrapping_sub(1), cy), (cx + 1, cy), (cx, cy.wrapping_sub(1)), (cx, cy + 1)] {
                    if nx < w && ny < h {
                        let i = ny * w + nx;
                        if !seen[i] && mask[i] != 0 { seen[i] = true; stack.push((nx, ny)); }
                    }
                }
            }
            if area >= min_area { out.push(Blob { min_x, min_y, max_x, max_y, area }); }
        }
    }
    out
}

/// Synthetic live source: a bright block moving across a dark field.
/// Stands in for a camera until a capture backend lands.
pub fn synthetic_frame(step: usize, w: usize, h: usize) -> Frame {
    let mut f = Frame::new(w, h);
    let bx = (step * 2) % w.saturating_sub(4).max(1);
    for y in 2..h.saturating_sub(2) {
        for x in bx..(bx + 4).min(w) { f.set(x, y, 240, 240, 240); }
    }
    f
}

// ---------- PPM / PGM IO ----------

fn next_token(bytes: &[u8], pos: &mut usize) -> Option<String> {
    while *pos < bytes.len() {
        let c = bytes[*pos];
        if c == b'#' { while *pos < bytes.len() && bytes[*pos] != b'\n' { *pos += 1; } }
        else if c.is_ascii_whitespace() { *pos += 1; }
        else { break; }
    }
    let start = *pos;
    while *pos < bytes.len() && !bytes[*pos].is_ascii_whitespace() { *pos += 1; }
    if start == *pos { None } else { Some(String::from_utf8_lossy(&bytes[start..*pos]).to_string()) }
}

pub fn read_ppm(path: &Path) -> Result<Frame, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let mut pos = 0usize;
    let magic = next_token(&bytes, &mut pos).ok_or("empty image file")?;
    let w: usize = next_token(&bytes, &mut pos).and_then(|s| s.parse().ok()).ok_or("bad width")?;
    let h: usize = next_token(&bytes, &mut pos).and_then(|s| s.parse().ok()).ok_or("bad height")?;
    let _max: u32 = next_token(&bytes, &mut pos).and_then(|s| s.parse().ok()).ok_or("bad max value")?;
    let mut frame = Frame::new(w, h);
    match magic.as_str() {
        "P6" => {
            pos += 1; // single whitespace after header
            if bytes.len() < pos + w * h * 3 { return Err("truncated P6 data".into()); }
            frame.rgb.copy_from_slice(&bytes[pos..pos + w * h * 3]);
        }
        "P3" => {
            for i in 0..w * h * 3 {
                frame.rgb[i] = next_token(&bytes, &mut pos).and_then(|s| s.parse().ok()).ok_or("bad P3 sample")?;
            }
        }
        "P5" => {
            pos += 1;
            if bytes.len() < pos + w * h { return Err("truncated P5 data".into()); }
            for y in 0..h { for x in 0..w { let g = bytes[pos + y * w + x]; frame.set(x, y, g, g, g); } }
        }
        "P2" => {
            for y in 0..h { for x in 0..w {
                let g: u8 = next_token(&bytes, &mut pos).and_then(|s| s.parse().ok()).ok_or("bad P2 sample")?;
                frame.set(x, y, g, g, g);
            } }
        }
        other => return Err(format!("unsupported image magic {other} (use PPM P6/P3 or PGM P5/P2)")),
    }
    Ok(frame)
}

pub fn write_pgm(path: &Path, gray: &[u8], w: usize, h: usize) -> Result<(), String> {
    let mut out = format!("P5\n{w} {h}\n255\n").into_bytes();
    out.extend_from_slice(gray);
    fs::write(path, out).map_err(|e| e.to_string())
}

pub fn write_ppm(path: &Path, f: &Frame) -> Result<(), String> {
    let mut out = format!("P6\n{} {}\n255\n", f.width, f.height).into_bytes();
    out.extend_from_slice(&f.rgb);
    fs::write(path, out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grayscale_and_sobel_find_edges() {
        let mut f = Frame::new(6, 4);
        for y in 0..4 { for x in 3..6 { f.set(x, y, 255, 255, 255); } }
        let g = grayscale(&f);
        assert_eq!(g[0], 0);
        assert_eq!(g[3], 255);
        let e = sobel(&g, 6, 4);
        assert!(e[2] > 100, "edge at the boundary, got {}", e[2]);
    }

    #[test]
    fn motion_and_blobs_detect_the_block() {
        let a = grayscale(&synthetic_frame(0, 24, 12));
        let b = grayscale(&synthetic_frame(3, 24, 12));
        let report = motion_report(&frame_diff(&a, &b), 30, 0.01);
        assert!(report.motion);
        let mask = threshold(&b, 200);
        let found = blobs(&mask, 24, 12, 8);
        assert_eq!(found.len(), 1);
        assert!(found[0].area >= 8);
    }

    #[test]
    fn ppm_roundtrips() {
        let p = std::env::temp_dir().join(format!("fibu-eye-test-{}.ppm", std::process::id()));
        let mut f = Frame::new(3, 2);
        f.set(1, 1, 10, 20, 30);
        write_ppm(&p, &f).unwrap();
        let back = read_ppm(&p).unwrap();
        assert_eq!(back.rgb, f.rgb);
    }
}
