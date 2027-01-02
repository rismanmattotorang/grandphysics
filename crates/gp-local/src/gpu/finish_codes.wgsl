    let blocks = r.n / 256u;
    let tile = row / 4u;
    let lane = row % 4u;
    for (var b = me; b < blocks; b += 64u) {
        var v: array<f32, 256>;
        var most = 0.0;
        for (var i = 0u; i < 256u; i++) {
            let at = b * 256u + i;
            var f = x[base + at];
            if r.mode == 1u { f *= norm * w[at]; }
            if r.mode == 2u { f = f / (1.0 + exp(-f)) * w[base + at]; }
            v[i] = f;
            most = max(most, abs(f));
        }
        let block = tile * blocks + b;
        dk[block * 4u + lane] = most / 127.0;
        let inv = select(0.0, 127.0 / most, most > 0.0);
        for (var s = 0u; s < 8u; s++) {
            var sum = 0;
            for (var k = 0u; k < 8u; k++) {
                let at = s * 32u + k * 4u;
                let c = vec4<i32>(round(vec4<f32>(v[at], v[at + 1u], v[at + 2u], v[at + 3u]) * inv));
                sum += c.x + c.y + c.z + c.w;
                q[(block * 64u + s * 8u + k) * 4u + lane] = pack4xI8(c);
            }
            sums[(block * 8u + s) * 4u + lane] = sum;
        }
    }
