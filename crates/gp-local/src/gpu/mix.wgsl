@group(0) @binding(2) var<storage, read> values: array<vec2<u32>>;
@group(0) @binding(3) var<storage, read> weights: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> out: array<vec4<f32>>;

@compute @workgroup_size(QUARTER)
fn main(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) me: u32) {
    let head = group.x;
    let tile = group.y;
    let quarter = c.dim / 4u;
    let end = step.start + step.nb;
    let from_value = head / (c.heads / c.kv_heads) * c.context;
    let from_weight = (tile * c.heads + head) * c.context;
    var o: mat4x4<f32>;
    for (var p = 0u; p < end; p++) {
        let h = values[(from_value + p) * quarter + me];
        let v = vec4<f32>(unpack2x16float(h.x), unpack2x16float(h.y));
        let a = weights[from_weight + p];
        o[0] += a.x * v;
        o[1] += a.y * v;
        o[2] += a.z * v;
        o[3] += a.w * v;
    }
    let at = ((tile * 4u) * c.heads + head) * quarter + me;
    let row = c.heads * quarter;
    out[at] = o[0];
    out[at + row] = o[1];
    out[at + 2u * row] = o[2];
    out[at + 3u * row] = o[3];
}
