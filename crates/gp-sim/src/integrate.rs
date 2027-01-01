//! Time integrators.
//!
//! `lean/GrandPhysics/Integrators.lean` proves why `leapfrog` is the default:
//! for the harmonic oscillator, explicit Euler multiplies the energy by
//! `1 + h²` each step, while symplectic Euler conserves a nearby quadratic
//! form exactly.

/// A uniformly sampled trajectory.
#[derive(Clone, Debug)]
pub struct Track<const N: usize> {
    pub dt: f64,
    pub states: Vec<[f64; N]>,
}

impl<const N: usize> Track<N> {
    /// Linear interpolation, clamped to the sampled interval.
    pub fn at(&self, t: f64) -> [f64; N] {
        let last = self.states.len() - 1;
        let u = (t / self.dt).clamp(0.0, last as f64);
        let i = (u as usize).min(last.saturating_sub(1));
        let f = u - i as f64;
        let (a, b) = (&self.states[i], &self.states[(i + 1).min(last)]);
        std::array::from_fn(|k| a[k] + f * (b[k] - a[k]))
    }

    /// Up to `n` evenly spaced `(t, state)` samples.
    pub fn sampled(&self, n: usize) -> impl Iterator<Item = (f64, &[f64; N])> {
        let step = self.states.len().div_ceil(n.max(1)).max(1);
        self.states.iter().enumerate().step_by(step).map(|(i, s)| (i as f64 * self.dt, s))
    }

    pub fn until(&self, t: f64) -> &[[f64; N]] {
        let n = ((t / self.dt).max(0.0) as usize + 1).min(self.states.len());
        &self.states[..n]
    }

    /// Largest relative departure of `f` from its initial value.
    pub fn drift(&self, f: impl Fn(&[f64; N]) -> f64) -> f64 {
        let first = f(&self.states[0]);
        let scale = first.abs().max(1e-12);
        self.states.iter().map(|s| (f(s) - first).abs() / scale).fold(0.0, f64::max)
    }
}

fn run<const N: usize>(x0: [f64; N], dt: f64, duration: f64, mut step: impl FnMut(&[f64; N]) -> [f64; N]) -> Track<N> {
    let n = (duration / dt).ceil() as usize;
    let mut states = Vec::with_capacity(n + 1);
    states.push(x0);
    for i in 0..n {
        states.push(step(&states[i]));
    }
    Track { dt, states }
}

/// Velocity Verlet for `q̈ = a(q)`: second order, symplectic, time-reversible.
pub fn leapfrog(q0: f64, v0: f64, dt: f64, duration: f64, a: impl Fn(f64) -> f64) -> Track<2> {
    run([q0, v0], dt, duration, |&[q, v]| {
        let half = v + 0.5 * dt * a(q);
        let q = q + dt * half;
        [q, half + 0.5 * dt * a(q)]
    })
}

/// Explicit Euler. Kept as a teaching contrast: its energy error grows without bound.
pub fn euler(q0: f64, v0: f64, dt: f64, duration: f64, a: impl Fn(f64) -> f64) -> Track<2> {
    run([q0, v0], dt, duration, |&[q, v]| [q + dt * v, v + dt * a(q)])
}

/// Classical fourth-order Runge–Kutta for general, possibly dissipative systems.
pub fn rk4<const N: usize>(x0: [f64; N], dt: f64, duration: f64, f: impl Fn(f64, &[f64; N]) -> [f64; N]) -> Track<N> {
    let shift = |x: &[f64; N], k: &[f64; N], h: f64| -> [f64; N] { std::array::from_fn(|i| x[i] + h * k[i]) };
    let mut i = 0.0;
    run(x0, dt, duration, |x| {
        let t = i * dt;
        i += 1.0;
        let k1 = f(t, x);
        let k2 = f(t + dt / 2.0, &shift(x, &k1, dt / 2.0));
        let k3 = f(t + dt / 2.0, &shift(x, &k2, dt / 2.0));
        let k4 = f(t + dt, &shift(x, &k3, dt));
        std::array::from_fn(|i| x[i] + dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn energy(s: &[f64; 2]) -> f64 {
        0.5 * (s[0] * s[0] + s[1] * s[1])
    }

    #[test]
    fn euler_energy_grows_by_exactly_one_plus_h_squared() {
        let h = 0.01;
        let t = euler(1.0, 0.0, h, 1.0, |q| -q);
        for w in t.states.windows(2) {
            assert!((energy(&w[1]) / energy(&w[0]) - (1.0 + h * h)).abs() < 1e-13);
        }
    }

    #[test]
    fn leapfrog_energy_error_is_bounded_and_second_order() {
        let drift = |h| leapfrog(1.0, 0.0, h, 200.0, |q| -q).drift(energy);
        let (coarse, fine) = (drift(0.02), drift(0.01));
        assert!(coarse < 2e-4);
        assert!((coarse / fine - 4.0).abs() < 0.05, "ratio {}", coarse / fine);
    }

    #[test]
    fn rk4_converges_at_fourth_order() {
        let err = |h| {
            let s = rk4([1.0, 0.0], h, 2.0, |_, s| [s[1], -s[0]]).at(2.0);
            (s[0] - 2f64.cos()).abs()
        };
        let ratio = err(0.02) / err(0.01);
        assert!((14.0..18.0).contains(&ratio), "ratio {ratio}");
    }

    #[test]
    fn interpolation_is_clamped() {
        let t = Track { dt: 1.0, states: vec![[0.0], [2.0]] };
        assert_eq!([t.at(-1.0)[0], t.at(0.5)[0], t.at(9.0)[0]], [0.0, 1.0, 2.0]);
    }
}
