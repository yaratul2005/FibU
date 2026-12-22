// Nebula Eye GPU kernel: Sobel edge magnitude over a gray plane.
@group(0) @binding(0) var<storage, read> input: array<u32>;
@group(0) @binding(1) var<storage, read_write> output: array<u32>;
@group(0) @binding(2) var<uniform> size: vec2<u32>;
fn at(x: i32, y: i32) -> f32 {
    if (x < 0 || y < 0 || x >= i32(size.x) || y >= i32(size.y)) { return 0.0; }
    return f32(input[u32(y) * size.x + u32(x)] & 255u);
}
@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let x = i32(gid.x); let y = i32(gid.y);
    if (gid.x >= size.x || gid.y >= size.y) { return; }
    let gx = -at(x-1,y-1) - 2.0*at(x-1,y) - at(x-1,y+1) + at(x+1,y-1) + 2.0*at(x+1,y) + at(x+1,y+1);
    let gy = -at(x-1,y-1) - 2.0*at(x,y-1) - at(x+1,y-1) + at(x-1,y+1) + 2.0*at(x,y+1) + at(x+1,y+1);
    let mag = min(sqrt(gx*gx + gy*gy), 255.0);
    output[gid.y * size.x + gid.x] = u32(mag);
}
