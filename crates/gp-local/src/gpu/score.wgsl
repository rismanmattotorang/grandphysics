@group(0) @binding(2) var<storage, read> q: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read> keys: array<vec2<u32>>;
@group(0) @binding(4) var<storage, read_write> weights: array<vec4<f32>>;

const NONE = -1e30;
var<workgroup> parts: array<vec4<f32>, 64>;
var<workgroup> total: vec4<f32>;

@compute @workgroup_size(64)
fn main(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) me: u32) {
    let head = group.x;
    let tile = group.y;
    let quarter = c.dim / 4u;
    let end = step.start + step.nb;
    let from_key = head / (c.heads / c.kv_heads) * c.context;
    let to = (tile * c.heads + head) * c.context;
    let row = vec4<u32>(0u, 1u, 2u, 3u) + tile * 4u;
    let at = (row * c.heads + head) * quarter;
    var most = vec4<f32>(NONE);
    for (var p = me; p < end; p += 64u) {
        var s = vec4<f32>();
        for (var i = 0u; i < quarter; i++) {
            let h = keys[(from_key + p) * quarter + i];
            let k = vec4<f32>(unpack2x16float(h.x), unpack2x16float(h.y));
            s += vec4<f32>(dot(q[at.x + i], k), dot(q[at.y + i], k), dot(q[at.z + i], k), dot(q[at.w + i], k));
        }
        // A token sees itself and what stands before it.
        s = select(vec4<f32>(NONE), s * c.scale, vec4<u32>(p) <= row + step.start);
        weights[to + p] = s;
        most = max(most, s);
    }
    parts[me] = most;
    workgroupBarrier();
    if me == 0u {
        for (var i = 0u; i < 64u; i++) { most = max(most, parts[i]); }
        total = most;
    }
    most = workgroupUniformLoad(&total);
    var sum = vec4<f32>();
    for (var p = me; p < end; p += 64u) {
        let e = select(vec4<f32>(), exp(weights[to + p] - most), weights[to + p] > vec4<f32>(NONE));
        weights[to + p] = e;
        sum += e;
    }
    parts[me] = sum;
    workgroupBarrier();
    if me == 0u {
        sum = vec4<f32>();
        for (var i = 0u; i < 64u; i++) { sum += parts[i]; }
        total = 1.0 / sum;
    }
    let share = workgroupUniformLoad(&total);
    for (var p = me; p < end; p += 64u) { weights[to + p] *= share; }
}
