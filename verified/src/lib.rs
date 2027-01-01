//! The Rust-first path: Rust, Charon, Aeneas, Lean functions, specifications.
//!
//! Aeneas accepts safe Rust without floating point, so these functions are the
//! integer skeleton of the simulator. `f64` code is covered by the law checks.

/// Keeps a slider position inside its range.
pub fn clamp(lo: i64, hi: i64, x: i64) -> i64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

/// One step of the unit oscillator by symplectic Euler with step size one.
/// On integers the step is exact, and six steps return to the start.
pub fn step(q: i64, p: i64) -> (i64, i64) {
    let p = p - q;
    let q = q + p;
    (q, p)
}

/// Advances `n` steps.
pub fn advance(q: i64, p: i64, n: u32) -> (i64, i64) {
    let mut s = (q, p);
    let mut i = 0;
    while i < n {
        s = step(s.0, s.1);
        i += 1;
    }
    s
}

/// The quantity the step conserves.
pub fn shadow(q: i64, p: i64) -> i64 {
    q * q + p * p - q * p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_steps_close_the_orbit_and_keep_the_shadow_energy() {
        for (q, p) in [(3, 5), (-7, 2), (0, 11)] {
            assert_eq!(advance(q, p, 6), (q, p));
            for n in 0..20 {
                let (a, b) = advance(q, p, n);
                assert_eq!(shadow(a, b), shadow(q, p));
            }
        }
    }

    #[test]
    fn clamp_stays_in_range() {
        for x in -5..15 {
            assert_eq!(clamp(0, 10, x), x.max(0).min(10));
        }
    }
}
