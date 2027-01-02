//! grandphysics: prompt kernels for processors with AVX-512 and VNNI.
//!
//! A long prompt is read through the *wide* kernels of `simd.rs`, which unpack a super-block once and run it
//! against every activation. What is left is integer work: for 64 weights the AVX2 path takes six instructions
//! (two each of `VPMADDUBSW`, `VPMADDWD` and `VPADDD`). Here it is two. `VPDPBUSD` sums four byte products in
//! each 32-bit lane, and `VPDPWSSD` multiplies the lane by its scale and adds it up.
//!
//! The results are the same to the last bit. A lane of `VPDPBUSD` covers the same four codes as a lane of the AVX2
//! pair, no sum saturates, and the float part of each super-block is the AVX2 code on the same integers.
//! `tests/simd.rs` compares the two.
//!
//! The scale fits this way: the largest lane is 4·63·127 = 32,004 for Q6_K, which is a 16-bit number. So each
//! lane is a pair (sum, sign), and the scale vector holds (scale, 0).

use crate::quant::QuantAct;
use std::arch::x86_64::*;

/// Activations that run side by side: eight sums, one code and one scale vector stay in the 32 registers.
const TILE: usize = 8;

/// Whether these kernels may run. `SMILEY_CORE_NO_AVX512=1` turns them off, to measure what they bring.
pub fn have_vnni() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        is_x86_feature_detected!("avx512f")
            && is_x86_feature_detected!("avx512bw")
            && is_x86_feature_detected!("avx512vnni")
            && std::env::var("SMILEY_CORE_NO_AVX512").map_or(true, |v| v != "1")
    })
}

/// Adds `Σ codes·act·scale` of one super-block for each activation to eight integer lanes, as the AVX2 kernels do.
///
/// `codes` and `scales` hold the super-block in four parts of 64 weights.
///
/// # Safety
/// [`have_vnni`] must be true, every `qk` must hold super-block `sb`, and `sums` must be as long as `acts`.
#[target_feature(enable = "avx512f,avx512bw,avx512vnni")]
pub(crate) unsafe fn sums(
    codes: &[__m512i; 4],
    scales: &[__m512i; 4],
    acts: &[QuantAct],
    sb: usize,
    sums: &mut [__m256i],
) {
    debug_assert!(sums.len() >= acts.len());
    let mut t = 0;
    while t + TILE <= acts.len() {
        tile::<TILE>(codes, scales, &acts[t..], sb, &mut sums[t..]);
        t += TILE;
    }
    if t + 4 <= acts.len() {
        tile::<4>(codes, scales, &acts[t..], sb, &mut sums[t..]);
        t += 4;
    }
    while t < acts.len() {
        tile::<1>(codes, scales, &acts[t..], sb, &mut sums[t..]);
        t += 1;
    }
}

#[inline]
#[target_feature(enable = "avx512f,avx512bw,avx512vnni")]
unsafe fn tile<const T: usize>(
    codes: &[__m512i; 4],
    scales: &[__m512i; 4],
    acts: &[QuantAct],
    sb: usize,
    sums: &mut [__m256i],
) {
    let zero = _mm512_setzero_si512();
    let mut acc = [zero; T];
    for j in 0..4 {
        for (t, acc) in acc.iter_mut().enumerate() {
            let q8 =
                _mm512_loadu_si512(acts[t].qk.as_ptr().add(sb * 256 + j * 64) as *const __m512i);
            *acc = _mm512_dpwssd_epi32(*acc, _mm512_dpbusd_epi32(zero, codes[j], q8), scales[j]);
        }
    }
    for (t, acc) in acc.iter().enumerate() {
        let (low, high) = (
            _mm512_castsi512_si256(*acc),
            _mm512_extracti64x4_epi64::<1>(*acc),
        );
        sums[t] = _mm256_add_epi32(low, high);
    }
}

/// Two vectors of 32 codes as one of 64.
///
/// # Safety
/// [`have_vnni`] must be true.
#[inline]
#[target_feature(enable = "avx512f")]
pub(crate) unsafe fn join(low: __m256i, high: __m256i) -> __m512i {
    _mm512_inserti64x4::<1>(_mm512_castsi256_si512(low), high)
}

/// Two vectors of 16-bit scales as pairs (scale, 0). Both halves of each 32-bit lane hold the same scale before.
///
/// # Safety
/// [`have_vnni`] must be true.
#[inline]
#[target_feature(enable = "avx512f")]
pub(crate) unsafe fn join_scales(low: __m256i, high: __m256i) -> __m512i {
    _mm512_and_si512(join(low, high), _mm512_set1_epi32(0xFFFF))
}
