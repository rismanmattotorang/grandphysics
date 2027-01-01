struct Law {
    n: u32,
    g: f32,
    eps2: f32,
    pad: f32,
}

@group(0) @binding(0) var<uniform> law: Law;
@group(0) @binding(1) var<storage, read> pos: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> acc: array<vec4<f32>>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= law.n) {
        return;
    }
    let p = pos[id.x].xyz;
    var a = vec3<f32>(0.0);
    for (var j = 0u; j < law.n; j++) {
        let q = pos[j];
        let d = q.xyz - p;
        let r2 = dot(d, d) + law.eps2;
        if (r2 > 0.0) {
            a += d * (law.g * q.w / (r2 * sqrt(r2)));
        }
    }
    acc[id.x] = vec4<f32>(a, 0.0);
}
