// One weight matrix times eight activations at a time, in integers, as the processor does it (`smiley-core/src/quant.rs`).
//
// A block holds 256 weights: the codes, then eight words of scales, then `d` and `dmin`. `CODES` is 32 words for codes
// of 4 bits and 64 words for codes of 8 bits. The activations of four tokens stand side by side in each vec4.

struct Mat { blocks: u32, rows: u32, add: u32, a: u32 }

@group(0) @binding(1) var<uniform> mat: Mat;
@group(0) @binding(2) var<storage, read> w: array<u32>;
@group(0) @binding(3) var<storage, read> q: array<vec4<u32>>;
@group(0) @binding(4) var<storage, read> dk: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read> sums: array<vec4<i32>>;
@group(0) @binding(6) var<storage, read_write> y: array<f32>;

fn dots(c: u32, x: vec4<u32>) -> vec4<i32> {
    // Each call reads `k` again. With one value for all four, wgpu 31 writes a Metal program that names a variable twice.
    var k = c;
    return vec4<i32>(dot4I8Packed(k, x.x), dot4I8Packed(k, x.y), dot4I8Packed(k, x.z), dot4I8Packed(k, x.w));
}

fn part(word: u32, at: u32) -> i32 {
    return extractBits(bitcast<i32>(word), at, 8u);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let row = id.x;
    if row >= mat.rows { return; }
    let n = mat.blocks;
    let tile = id.y * 2u;
    var y0 = vec4<f32>();
    var y1 = vec4<f32>();
    for (var b = 0u; b < n; b++) {
        let p = (row * n + b) * (CODES + 10u);
        let t0 = tile * n + b;
        let t1 = t0 + n;
        var s0 = vec4<i32>();
        var s1 = vec4<i32>();
        var m0 = vec4<i32>();
        var m1 = vec4<i32>();
        for (var j = 0u; j < HALVES; j++) {
            var a0 = vec4<i32>();
            var a1 = vec4<i32>();
            var b0 = vec4<i32>();
            var b1 = vec4<i32>();
            for (var i = 0u; i < RUN; i++) {
                CODE
                let x = j * RUN * 2u + i;
                a0 += dots(low, q[t0 * 64u + x]);
                a1 += dots(low, q[t1 * 64u + x]);
                b0 += dots(high, q[t0 * 64u + x + RUN]);
                b1 += dots(high, q[t1 * 64u + x + RUN]);
            }
            SCALE
        }
        for (var j = 0u; j < 8u; j++) {
            let low = part(w[p + CODES + j], 16u);
            m0 += low * sums[t0 * 8u + j];
            m1 += low * sums[t1 * 8u + j];
        }
        let d = bitcast<f32>(w[p + CODES + 8u]);
        let dmin = bitcast<f32>(w[p + CODES + 9u]);
        y0 += dk[t0] * (d * vec4<f32>(s0) - dmin * vec4<f32>(m0));
        y1 += dk[t1] * (d * vec4<f32>(s1) - dmin * vec4<f32>(m1));
    }
    for (var c = 0u; c < 4u; c++) {
        put((tile * 4u + c) * mat.rows + row, y0[c]);
        put((tile * 4u + 4u + c) * mat.rows + row, y1[c]);
    }
}

fn put(at: u32, v: f32) {
    if mat.add == 1u { y[at] += v; } else { y[at] = v; }
}
