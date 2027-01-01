// grandphysics: this file is new. Smiley Core had vector kernels for x86-64 only.
//! NEON kernels for 64-bit ARM: Apple silicon, and ARM machines with Linux or Windows.
//!
//! They rest on `SDOT`, which multiplies sixteen signed bytes by sixteen signed bytes and adds each four
//! neighbours into a 32-bit lane. All codes here fit a signed byte (63 is the largest unsigned one), so nothing
//! saturates and no offset trick is needed.
//!
//! # Correctness
//!
//! Each kernel adds up integers in another order than its scalar twin in `quant.rs`, and then does the same
//! floating-point steps in the same order. Integers do not round, so the results are equal to the last bit, and
//! the tests below ask for that. `exp4` and the attention kernels work in floating point and have a tolerance.
//!
//! An ARM machine without `SDOT` (older than 2017) keeps the scalar path for the weights.

#![cfg(target_arch = "aarch64")]

use crate::gguf::{f16, Format};
use crate::quant::{scale_min_k4, QuantAct};
use std::arch::aarch64::*;

/// Whether the kernels for quantised weights can run. The result is cached by the standard library.
#[inline]
pub fn have_dot() -> bool {
    std::arch::is_aarch64_feature_detected!("dotprod")
}

#[inline(always)]
unsafe fn scale(b: &[u8], at: usize) -> f32 {
    f16(u16::from_le_bytes([
        *b.get_unchecked(at),
        *b.get_unchecked(at + 1),
    ]))
}

/// `Σ codes·acts` over 32 pairs.
#[inline]
#[target_feature(enable = "neon,dotprod")]
unsafe fn dot32(c: [int8x16_t; 2], a: *const i8) -> i32 {
    let s = vdotq_s32(vdupq_n_s32(0), c[0], vld1q_s8(a));
    vaddvq_s32(vdotq_s32(s, c[1], vld1q_s8(a.add(16))))
}

#[target_feature(enable = "neon,dotprod")]
unsafe fn row_q8_0(w: &[u8], acts: &[QuantAct], out: &mut [f32]) {
    for (b, blk) in w.chunks_exact(34).enumerate() {
        let p = blk.as_ptr().add(2) as *const i8;
        let c = [vld1q_s8(p), vld1q_s8(p.add(16))];
        let d = scale(blk, 0);
        for (o, a) in out.iter_mut().zip(acts) {
            *o += d * a.d[b] * dot32(c, a.q.as_ptr().add(b * 32)) as f32;
        }
    }
}

#[target_feature(enable = "neon,dotprod")]
unsafe fn row_q5_0(w: &[u8], acts: &[QuantAct], out: &mut [f32]) {
    let low = vdupq_n_u8(0x0F);
    let bits = vcombine_u8(
        vcreate_u8(0x8040_2010_0804_0201),
        vcreate_u8(0x8040_2010_0804_0201),
    );
    let high = vdupq_n_u8(0x10);
    // Byte i of a half gets 0x10 where bit i of its sixteen high bits is set.
    let fifth = |two: [u8; 2]| {
        let v = vcombine_u8(vdup_n_u8(two[0]), vdup_n_u8(two[1]));
        vandq_u8(vtstq_u8(v, bits), high)
    };
    for (b, blk) in w.chunks_exact(22).enumerate() {
        let qs = vld1q_u8(blk.as_ptr().add(6));
        let c = [
            vreinterpretq_s8_u8(vorrq_u8(vandq_u8(qs, low), fifth([blk[2], blk[3]]))),
            vreinterpretq_s8_u8(vorrq_u8(vshrq_n_u8::<4>(qs), fifth([blk[4], blk[5]]))),
        ];
        let d = scale(blk, 0);
        for (o, a) in out.iter_mut().zip(acts) {
            // Codes are [0,31] with offset 16: one correction for the whole block.
            let s = dot32(c, a.q.as_ptr().add(b * 32)) - 16 * a.sums[b];
            *o += d * a.d[b] * s as f32;
        }
    }
}

#[target_feature(enable = "neon,dotprod")]
unsafe fn row_k<const Q5: bool>(w: &[u8], acts: &[QuantAct], out: &mut [f32]) {
    let low = vdupq_n_u8(0x0F);
    for (sb, blk) in w.chunks_exact(if Q5 { 176 } else { 144 }).enumerate() {
        let (d, dmin) = (scale(blk, 0), scale(blk, 2));
        let (mut sc, mut mins) = ([0i32; 8], [0i16; 8]);
        for j in 0..8 {
            let (s, m) = scale_min_k4(j, &blk[4..16]);
            sc[j] = s as i32;
            mins[j] = m as i16;
        }
        let mins = vld1q_s16(mins.as_ptr());
        // The row is unpacked once for all activations: sub-block 2j is the low half of 32 bytes, 2j+1 the high.
        let mut codes = [[vdupq_n_s8(0); 2]; 8];
        for j in 0..4 {
            let p = blk.as_ptr().add(if Q5 { 48 } else { 16 } + j * 32);
            let (x, y) = (vld1q_u8(p), vld1q_u8(p.add(16)));
            codes[2 * j] = [
                vreinterpretq_s8_u8(vandq_u8(x, low)),
                vreinterpretq_s8_u8(vandq_u8(y, low)),
            ];
            codes[2 * j + 1] = [
                vreinterpretq_s8_u8(vshrq_n_u8::<4>(x)),
                vreinterpretq_s8_u8(vshrq_n_u8::<4>(y)),
            ];
        }
        if Q5 {
            // The fifth bit of sub-block j is bit j of the 32 bytes behind the scales.
            let qh = [
                vld1q_u8(blk.as_ptr().add(16)),
                vld1q_u8(blk.as_ptr().add(32)),
            ];
            for (j, code) in codes.iter_mut().enumerate() {
                for (c, h) in code.iter_mut().zip(qh) {
                    let fifth = vandq_u8(vtstq_u8(h, vdupq_n_u8(1 << j)), vdupq_n_u8(0x10));
                    *c = vorrq_s8(*c, vreinterpretq_s8_u8(fifth));
                }
            }
        }
        for (o, a) in out.iter_mut().zip(acts) {
            let p = a.qk.as_ptr().add(sb * 256);
            let mut sum = vdupq_n_s32(0);
            for j in 0..8 {
                let s = vdotq_s32(vdupq_n_s32(0), codes[j][0], vld1q_s8(p.add(j * 32)));
                let s = vdotq_s32(s, codes[j][1], vld1q_s8(p.add(j * 32 + 16)));
                sum = vmlaq_n_s32(sum, s, sc[j]);
            }
            let bs = a.bsums.as_ptr().add(sb * 16);
            // Two runs of sixteen belong to each min.
            let runs = vpaddq_s16(vld1q_s16(bs), vld1q_s16(bs.add(8)));
            let m = vmull_s16(vget_low_s16(mins), vget_low_s16(runs));
            let summ = vaddvq_s32(vmlal_high_s16(m, mins, runs));
            *o += a.dk[sb] * (d * vaddvq_s32(sum) as f32 - dmin * summ as f32);
        }
    }
}

#[target_feature(enable = "neon,dotprod")]
unsafe fn row_q6_k(w: &[u8], acts: &[QuantAct], out: &mut [f32]) {
    let low = vdupq_n_u8(0x0F);
    let two = vdupq_n_u8(0x30);
    for (sb, blk) in w.chunks_exact(210).enumerate() {
        let d = scale(blk, 208);
        let sc = vld1q_s8(blk.as_ptr().add(192) as *const i8);
        let (sc_lo, sc_hi) = (vmovl_s8(vget_low_s8(sc)), vmovl_high_s8(sc));
        let mut sc32 = [0i32; 16];
        for (i, s) in sc32.iter_mut().enumerate() {
            *s = blk[192 + i] as i8 as i32;
        }
        let mut codes = [vdupq_n_s8(0); 16];
        for c in 0..2 {
            for half in 0..2 {
                let ql = blk.as_ptr().add(c * 64 + half * 16);
                let (x, y) = (vld1q_u8(ql), vld1q_u8(ql.add(32)));
                let h = vld1q_u8(blk.as_ptr().add(128 + c * 32 + half * 16));
                let join = |lo: uint8x16_t, hi: uint8x16_t| {
                    vreinterpretq_s8_u8(vorrq_u8(lo, vandq_u8(hi, two)))
                };
                let at = c * 8 + half;
                codes[at] = join(vandq_u8(x, low), vshlq_n_u8::<4>(h));
                codes[at + 2] = join(vandq_u8(y, low), vshlq_n_u8::<2>(h));
                codes[at + 4] = join(vshrq_n_u8::<4>(x), h);
                codes[at + 6] = join(vshrq_n_u8::<4>(y), vshrq_n_u8::<2>(h));
            }
        }
        for (o, a) in out.iter_mut().zip(acts) {
            let p = a.qk.as_ptr().add(sb * 256);
            let mut sum = vdupq_n_s32(0);
            for (i, &c) in codes.iter().enumerate() {
                sum = vmlaq_n_s32(
                    sum,
                    vdotq_s32(vdupq_n_s32(0), c, vld1q_s8(p.add(i * 16))),
                    sc32[i],
                );
            }
            // Codes carry an offset of 32, which the run sums take out again.
            let bs = a.bsums.as_ptr().add(sb * 16);
            let (b0, b1) = (vld1q_s16(bs), vld1q_s16(bs.add(8)));
            let mut off = vmull_s16(vget_low_s16(sc_lo), vget_low_s16(b0));
            off = vmlal_high_s16(off, sc_lo, b0);
            off = vmlal_s16(off, vget_low_s16(sc_hi), vget_low_s16(b1));
            off = vmlal_high_s16(off, sc_hi, b1);
            *o += d * a.dk[sb] * (vaddvq_s32(sum) - 32 * vaddvq_s32(off)) as f32;
        }
    }
}

/// One weight row against `acts.len()` activations, writing `out[b]` for each.
///
/// # Safety
/// The caller must have checked `have_dot()`. `w` must be exactly `row_bytes(fmt, a.n)` long for every activation
/// `a`, and `out.len() >= acts.len()`.
pub unsafe fn dot_batch(fmt: Format, w: &[u8], acts: &[QuantAct], out: &mut [f32]) {
    let out = &mut out[..acts.len()];
    out.fill(0.0);
    match fmt {
        Format::Q8_0 => row_q8_0(w, acts, out),
        Format::Q5_0 => row_q5_0(w, acts, out),
        Format::Q4_K => row_k::<false>(w, acts, out),
        Format::Q5_K => row_k::<true>(w, acts, out),
        Format::Q6_K => row_q6_k(w, acts, out),
        // Norm vectors, not a path of `matmul`.
        Format::F32 | Format::F16 => {
            for (o, a) in out.iter_mut().zip(acts) {
                *o = crate::quant::dot_scalar(fmt, w, a);
            }
        }
    }
}

/// Largest `|x|`.
///
/// # Safety
/// NEON must be available, as it is on every 64-bit ARM system that Rust's standard library supports.
#[target_feature(enable = "neon")]
pub unsafe fn absmax(x: &[f32]) -> f32 {
    let mut m = vdupq_n_f32(0.0);
    let mut c = x.chunks_exact(4);
    for v in &mut c {
        m = vmaxq_f32(m, vabsq_f32(vld1q_f32(v.as_ptr())));
    }
    c.remainder()
        .iter()
        .fold(vmaxvq_f32(m), |r, v| r.max(v.abs()))
}

/// `out[i] = clamp(round(x[i] · inv), ±127)` for 32 values. `FCVTAS` rounds half away from zero, as `f32::round` does.
///
/// # Safety
/// `x` must point at 32 readable floats and `out` at 32 writable bytes.
#[target_feature(enable = "neon")]
pub unsafe fn quantize32(x: *const f32, inv: f32, out: *mut i8) {
    let (hi, lo) = (vdupq_n_f32(127.0), vdupq_n_f32(-127.0));
    let one = |k: usize| {
        vcvtaq_s32_f32(vmaxq_f32(
            vminq_f32(vmulq_n_f32(vld1q_f32(x.add(4 * k)), inv), hi),
            lo,
        ))
    };
    for h in 0..2 {
        let a = vcombine_s16(vmovn_s32(one(4 * h)), vmovn_s32(one(4 * h + 1)));
        let b = vcombine_s16(vmovn_s32(one(4 * h + 2)), vmovn_s32(one(4 * h + 3)));
        vst1q_s8(out.add(16 * h), vcombine_s8(vmovn_s16(a), vmovn_s16(b)));
    }
}

/// Four `exp`s at once: the NEON form of `ggml_v_expf`, with the constants of `vmath::exp8`.
#[inline]
#[target_feature(enable = "neon")]
pub(crate) unsafe fn exp4(x: float32x4_t) -> float32x4_t {
    let c = |bits: u32| vdupq_n_f32(f32::from_bits(bits));
    let r = c(0x4b40_0000); // 0x1.8p23
    let z = vfmaq_f32(r, x, c(0x3fb8_aa3b)); // log2(e)
    let n = vsubq_f32(z, r);
    let b = vfmsq_f32(vfmsq_f32(x, n, c(0x3f31_7200)), n, c(0x35bf_be8e));
    let e = vshlq_n_u32::<23>(vreinterpretq_u32_f32(z));
    let k = vreinterpretq_f32_u32(vaddq_u32(e, vreinterpretq_u32_f32(vdupq_n_f32(1.0))));
    let far = vcagtq_f32(n, vdupq_n_f32(126.0));
    let u = vmulq_f32(b, b);
    let j = vfmaq_f32(
        vmulq_f32(c(0x3f7f_fff6), b),
        vfmaq_f32(
            vfmaq_f32(c(0x3eff_fedb), c(0x3e2a_af33), b),
            vfmaq_f32(c(0x3d2b_9f17), c(0x3c07_2010), b),
            u,
        ),
        u,
    );
    if vmaxvq_u32(far) == 0 {
        return vfmaq_f32(k, j, k);
    }
    // Near the ends of the range the scale is split in two, so that neither factor overflows.
    let g = vandq_u32(vclezq_f32(n), vdupq_n_u32(0x8200_0000));
    let s1 = vreinterpretq_f32_u32(vaddq_u32(g, vdupq_n_u32(0x7f00_0000)));
    let s2 = vreinterpretq_f32_u32(vsubq_u32(e, g));
    let end = vcagtq_f32(n, vdupq_n_f32(192.0));
    vbslq_f32(
        end,
        vmulq_f32(s1, s1),
        vbslq_f32(far, vmulq_f32(vfmaq_f32(s2, s2, j), s1), vfmaq_f32(k, k, j)),
    )
}

/// `x[i] = exp((x[i] − shift) · scale)` in place, and the sum of the new values.
///
/// # Safety
/// NEON must be available.
#[target_feature(enable = "neon")]
pub unsafe fn exp_scaled_sum(x: &mut [f32], shift: f32, scale: f32) -> f64 {
    let s = vdupq_n_f32(shift);
    let mut sum = 0.0f64;
    let mut c = x.chunks_exact_mut(4);
    for v in &mut c {
        let e = exp4(vmulq_n_f32(vsubq_f32(vld1q_f32(v.as_ptr()), s), scale));
        vst1q_f32(v.as_mut_ptr(), e);
        sum += vaddvq_f32(e) as f64;
    }
    for v in c.into_remainder() {
        *v = ((*v - shift) * scale).exp();
        sum += *v as f64;
    }
    sum
}

/// Largest element (`−∞` for an empty slice).
///
/// # Safety
/// NEON must be available.
#[target_feature(enable = "neon")]
pub unsafe fn max(x: &[f32]) -> f32 {
    let mut m = vdupq_n_f32(f32::NEG_INFINITY);
    let c = x.chunks_exact(4);
    let rest = c.remainder();
    for v in c {
        m = vmaxnmq_f32(m, vld1q_f32(v.as_ptr()));
    }
    rest.iter().copied().fold(vmaxnmvq_f32(m), f32::max)
}

/// `gate[i] = silu(gate[i]) · up[i]`.
///
/// # Safety
/// NEON must be available, and the slices must be equally long.
#[target_feature(enable = "neon")]
pub unsafe fn swiglu(gate: &mut [f32], up: &[f32]) {
    let one = vdupq_n_f32(1.0);
    let n = gate.len() / 4 * 4;
    for i in (0..n).step_by(4) {
        let x = vld1q_f32(gate.as_ptr().add(i));
        let silu = vdivq_f32(x, vaddq_f32(one, exp4(vnegq_f32(x))));
        vst1q_f32(
            gate.as_mut_ptr().add(i),
            vmulq_f32(silu, vld1q_f32(up.as_ptr().add(i))),
        );
    }
    for (g, u) in gate[n..].iter_mut().zip(&up[n..]) {
        *g = (*g / (1.0 + (-*g).exp())) * u;
    }
}

/// `s[j] = scale · q·k_j` for the first `vis` keys. `hd` must be a multiple of 8.
///
/// # Safety
/// `q` must hold `hd` floats, `kf` `vis · hd` and `s` `vis`.
#[target_feature(enable = "neon")]
pub unsafe fn scores(q: &[f32], kf: &[f32], vis: usize, hd: usize, scale: f32, s: &mut [f32]) {
    let (qp, kp) = (q.as_ptr(), kf.as_ptr());
    let mut j = 0;
    // Four keys a pass, two accumulators each, and one transposed reduction for all four.
    while j + 4 <= vis {
        let mut a = [[vdupq_n_f32(0.0); 2]; 4];
        for i in (0..hd).step_by(8) {
            let (q0, q1) = (vld1q_f32(qp.add(i)), vld1q_f32(qp.add(i + 4)));
            for (u, acc) in a.iter_mut().enumerate() {
                let k = kp.add((j + u) * hd + i);
                acc[0] = vfmaq_f32(acc[0], q0, vld1q_f32(k));
                acc[1] = vfmaq_f32(acc[1], q1, vld1q_f32(k.add(4)));
            }
        }
        let t = [
            vaddq_f32(a[0][0], a[0][1]),
            vaddq_f32(a[1][0], a[1][1]),
            vaddq_f32(a[2][0], a[2][1]),
            vaddq_f32(a[3][0], a[3][1]),
        ];
        let all = vpaddq_f32(vpaddq_f32(t[0], t[1]), vpaddq_f32(t[2], t[3]));
        vst1q_f32(s.as_mut_ptr().add(j), vmulq_n_f32(all, scale));
        j += 4;
    }
    while j < vis {
        let mut acc = vdupq_n_f32(0.0);
        for i in (0..hd).step_by(4) {
            acc = vfmaq_f32(acc, vld1q_f32(qp.add(i)), vld1q_f32(kp.add(j * hd + i)));
        }
        s[j] = vaddvq_f32(acc) * scale;
        j += 1;
    }
}

/// `o = α·o + Σ_j p_j · v_j`. `hd` must be a multiple of 8.
///
/// # Safety
/// `o` must hold `hd` floats and `vf` `p.len() · hd`.
#[target_feature(enable = "neon")]
pub unsafe fn mix(o: &mut [f32], alpha: f32, p: &[f32], vf: &[f32], hd: usize) {
    let mut d0 = 0;
    while d0 < hd {
        let lanes = (hd - d0).min(64) / 4;
        let mut acc = [vdupq_n_f32(0.0); 16];
        for (l, a) in acc.iter_mut().enumerate().take(lanes) {
            *a = vmulq_n_f32(vld1q_f32(o.as_ptr().add(d0 + l * 4)), alpha);
        }
        for (j, &w) in p.iter().enumerate() {
            let row = vf.as_ptr().add(j * hd + d0);
            for (l, a) in acc.iter_mut().enumerate().take(lanes) {
                *a = vfmaq_n_f32(*a, vld1q_f32(row.add(l * 4)), w);
            }
        }
        for (l, a) in acc.iter().enumerate().take(lanes) {
            vst1q_f32(o.as_mut_ptr().add(d0 + l * 4), *a);
        }
        d0 += lanes * 4;
    }
}

/// Half precision to single, as many as `out` holds. The conversion is exact.
///
/// # Safety
/// `b` must hold `2 · out.len()` bytes, and `out.len()` must be a multiple of 4.
#[target_feature(enable = "neon")]
pub unsafe fn decode_f16(b: &[u8], out: &mut [f32]) {
    debug_assert!(b.len() >= out.len() * 2 && out.len().is_multiple_of(4));
    for (i, o) in out.chunks_exact_mut(4).enumerate() {
        let h = vld1_u8(b.as_ptr().add(i * 8));
        let v: float32x4_t;
        // The intrinsic for this instruction of the base instruction set is not stable yet.
        std::arch::asm!("fcvtl {v:v}.4s, {h:v}.4h", h = in(vreg) h, v = lateout(vreg) v, options(pure, nomem, nostack));
        vst1q_f32(o.as_mut_ptr(), v);
    }
}

/// Single precision to half, rounding to the nearest and halves to even.
///
/// # Safety
/// `out` must hold `2 · x.len()` bytes, and `x.len()` must be a multiple of 4.
#[target_feature(enable = "neon")]
pub unsafe fn encode_f16(x: &[f32], out: &mut [u8]) {
    debug_assert!(out.len() >= x.len() * 2 && x.len().is_multiple_of(4));
    for (i, v) in x.chunks_exact(4).enumerate() {
        let v = vld1q_f32(v.as_ptr());
        let h: uint8x8_t;
        std::arch::asm!("fcvtn {h:v}.4h, {v:v}.4s", v = in(vreg) v, h = lateout(vreg) h, options(pure, nomem, nostack));
        vst1_u8(out.as_mut_ptr().add(i * 8), h);
    }
}

/// `out[i] = c[i] · s` for signed bytes.
///
/// # Safety
/// `c` must hold `out.len()` bytes, and `out.len()` must be a multiple of 8.
#[target_feature(enable = "neon")]
pub unsafe fn decode_i8(c: &[u8], s: f32, out: &mut [f32]) {
    debug_assert!(c.len() >= out.len() && out.len().is_multiple_of(8));
    for (i, o) in out.chunks_exact_mut(8).enumerate() {
        let w = vmovl_s8(vld1_s8(c.as_ptr().add(i * 8) as *const i8));
        vst1q_f32(
            o.as_mut_ptr(),
            vmulq_n_f32(vcvtq_f32_s32(vmovl_s16(vget_low_s16(w))), s),
        );
        vst1q_f32(
            o.as_mut_ptr().add(4),
            vmulq_n_f32(vcvtq_f32_s32(vmovl_high_s16(w)), s),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quant::{dot_scalar, row_bytes};

    fn random(seed: u64) -> impl FnMut() -> u64 {
        let mut s = seed | 1;
        move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        }
    }

    fn acts(n: usize, count: usize) -> Vec<QuantAct> {
        let mut r = random(7);
        (0..count)
            .map(|_| {
                let x: Vec<f32> = (0..n)
                    .map(|_| ((r() >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * 6.0)
                    .collect();
                let mut a = QuantAct::with_capacity(n);
                a.fill(&x);
                a
            })
            .collect()
    }

    #[test]
    fn every_weight_kernel_equals_its_scalar_twin_to_the_last_bit() {
        assert!(
            have_dot(),
            "this machine has no SDOT, so nothing was tested"
        );
        let n = 1024;
        let acts = acts(n, 37);
        let mut r = random(99);
        for fmt in [
            Format::Q8_0,
            Format::Q5_0,
            Format::Q4_K,
            Format::Q5_K,
            Format::Q6_K,
        ] {
            for _ in 0..40 {
                let mut w: Vec<u8> = (0..row_bytes(fmt, n)).map(|_| (r() >> 24) as u8).collect();
                // Random bits make infinite scales. Keep the exponents of real ones.
                for b in w.chunks_exact_mut(fmt.block_bytes()) {
                    let at: &[usize] = match fmt {
                        Format::Q4_K | Format::Q5_K => &[0, 2],
                        Format::Q6_K => &[208],
                        _ => &[0],
                    };
                    at.iter().for_each(|&i| b[i + 1] = (b[i + 1] & 0x0F) | 0x30);
                }
                let mut out = vec![f32::NAN; acts.len()];
                unsafe { dot_batch(fmt, &w, &acts, &mut out) };
                for (o, a) in out.iter().zip(&acts) {
                    assert_eq!(o.to_bits(), dot_scalar(fmt, &w, a).to_bits(), "{fmt:?}");
                }
            }
        }
    }

    #[test]
    fn half_precision_matches_the_reference_for_every_value() {
        let all: Vec<u8> = (0..=u16::MAX).flat_map(u16::to_le_bytes).collect();
        let mut out = vec![0.0f32; 1 << 16];
        unsafe { decode_f16(&all, &mut out) };
        for (h, v) in (0..=u16::MAX).zip(&out) {
            let want = f16(h);
            assert!(
                v.to_bits() == want.to_bits() || (v.is_nan() && want.is_nan()),
                "{h:#06x}"
            );
        }
        let mut back = vec![0u8; 1 << 17];
        unsafe { encode_f16(&out, &mut back) };
        for (i, (a, b)) in all.chunks(2).zip(back.chunks(2)).enumerate() {
            assert!(a == b || out[i].is_nan(), "{i:#06x}");
        }
    }

    #[test]
    fn exp_is_as_close_as_ggml_promises() {
        let xs: Vec<f32> = (-4200..3600).map(|i| i as f32 * 0.025).collect();
        for c in xs.chunks_exact(4) {
            let mut got = [0.0f32; 4];
            unsafe { vst1q_f32(got.as_mut_ptr(), exp4(vld1q_f32(c.as_ptr()))) };
            for (x, g) in c.iter().zip(got) {
                let want = x.exp();
                let close = g == want
                    || (g - want).abs() <= want * 3e-7
                    || want < 1e-37 && (g - want).abs() < 1e-43;
                assert!(close, "exp({x}) gave {g}, not {want}");
            }
        }
    }
}
