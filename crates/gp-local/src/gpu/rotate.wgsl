@group(0) @binding(2) var<storage, read> angles: array<vec2<f32>>;
@group(0) @binding(3) var<storage, read_write> q: array<vec2<f32>>;
@group(0) @binding(4) var<storage, read> k: array<vec2<f32>>;
@group(0) @binding(5) var<storage, read> v: array<vec2<f32>>;
@group(0) @binding(6) var<storage, read_write> keys: array<u32>;
@group(0) @binding(7) var<storage, read_write> values: array<u32>;

fn turn(x: vec2<f32>, pos: u32, i: u32) -> vec2<f32> {
    if i >= c.turned { return x; }
    let a = angles[pos * c.turned + i];
    return vec2<f32>(x.x * a.x - x.y * a.y, x.x * a.y + x.y * a.x);
}

@compute @workgroup_size(64)
fn main(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) me: u32) {
    let row = group.x;
    let pos = step.start + row;
    let half = c.dim / 2u;
    for (var i = me; i < c.heads * half; i += 64u) {
        let at = row * c.heads * half + i;
        q[at] = turn(q[at], pos, i % half);
    }
    for (var i = me; i < c.kv_heads * half; i += 64u) {
        let at = row * c.kv_heads * half + i;
        let to = ((i / half) * c.context + pos) * half + i % half;
        keys[to] = pack2x16float(turn(k[at], pos, i % half));
        values[to] = pack2x16float(v[at]);
    }
}
