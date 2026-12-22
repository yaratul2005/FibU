// Nebula Eye GPU kernel: luminance (BT.601). One thread per pixel.
@group(0) @binding(0) var<storage, read> input: array<u32>;   // packed RGBA8
@group(0) @binding(1) var<storage, read_write> output: array<u32>; // gray in low byte
@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.y * 4096u + gid.x; // caller clamps by frame size uniform in host code
    let px = input[i];
    let r = f32(px & 255u);
    let g = f32((px >> 8u) & 255u);
    let b = f32((px >> 16u) & 255u);
    let y = u32(r * 0.299 + g * 0.587 + b * 0.114);
    output[i] = y;
}
