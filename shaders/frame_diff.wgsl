// Nebula Eye GPU kernel: frame difference for live motion detection.
@group(0) @binding(0) var<storage, read> frame_a: array<u32>;
@group(0) @binding(1) var<storage, read> frame_b: array<u32>;
@group(0) @binding(2) var<storage, read_write> output: array<u32>;
@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.y * 4096u + gid.x;
    let a = i32(frame_a[i] & 255u);
    let b = i32(frame_b[i] & 255u);
    output[i] = u32(abs(a - b));
}
