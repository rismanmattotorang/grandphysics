// Takes one row of numbers, normalises or gates it, and quantises it to 8 bits with one scale for 256 values.

// mode 0: as it is. 1: root-mean-square norm with weights `w`. 2: silu(x) times `w`. 3: the norm, written back to `x`.
struct Row { n: u32, mode: u32, eps: f32, a: u32 }

@group(0) @binding(1) var<uniform> r: Row;
@group(0) @binding(2) var<storage, ACCESS> x: array<f32>;
@group(0) @binding(3) var<storage, read> w: array<f32>;
OUTPUTS

var<workgroup> parts: array<f32, 64>;
var<workgroup> total: f32;

@compute @workgroup_size(64)
fn main(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) me: u32) {
    let row = group.x;
    let base = row * r.n;
    if r.mode == 1u || r.mode == 3u {
        var s = 0.0;
        for (var i = me; i < r.n; i += 64u) { s += x[base + i] * x[base + i]; }
        parts[me] = s;
    }
    workgroupBarrier();
    if me == 0u {
        var s = 0.0;
        for (var i = 0u; i < 64u; i++) { s += parts[i]; }
        total = s;
    }
    let norm = inverseSqrt(workgroupUniformLoad(&total) / f32(r.n) + r.eps);
    FINISH
}
