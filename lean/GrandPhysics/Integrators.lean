/-!
# P1. Which integrator keeps an animated oscillator honest

The unit oscillator `q' = p`, `p' = -q` is advanced in steps of size `h`. The
statements hold in every commutative ring, hence for the real numbers.
-/

namespace GrandPhysics.Integrators

open Lean.Grind

variable {R : Type} [CommRing R]

/-- Twice the energy of the unit oscillator. -/
def energy (s : R × R) : R := s.1 * s.1 + s.2 * s.2

/-- Explicit Euler: both updates use the old state. -/
def euler (h : R) (s : R × R) : R × R := (s.1 + h * s.2, s.2 - h * s.1)

/-- Symplectic Euler: the position update uses the new momentum. -/
def symplectic (h : R) (s : R × R) : R × R :=
  let p := s.2 - h * s.1
  (s.1 + h * p, p)

/-- The quantity symplectic Euler conserves, a perturbation of the energy. -/
def shadow (h : R) (s : R × R) : R := energy s - h * s.1 * s.2

def iterate {α : Type} (f : α → α) : Nat → α → α
  | 0, a => a
  | n + 1, a => f (iterate f n a)

theorem euler_step (h : R) (s : R × R) : energy (euler h s) = (1 + h * h) * energy s := by
  simp only [energy, euler]; grind

/-- Explicit Euler multiplies the energy by `1 + h²` at every step, for every
step size. No choice of `h ≠ 0` makes it bounded. -/
theorem euler_energy (h : R) (s : R × R) (n : Nat) :
    energy (iterate (euler h) n s) = (1 + h * h) ^ n * energy s := by
  induction n with
  | zero => simp only [iterate]; grind
  | succ n ih => simp only [iterate, euler_step, ih]; grind

theorem symplectic_step (h : R) (s : R × R) : shadow h (symplectic h s) = shadow h s := by
  simp only [shadow, energy, symplectic]; grind

/-- Symplectic Euler conserves the shadow energy exactly, for any number of
steps. The true energy therefore stays within `h·q·p` of a constant. -/
theorem symplectic_shadow (h : R) (s : R × R) (n : Nat) :
    shadow h (iterate (symplectic h) n s) = shadow h s := by
  induction n with
  | zero => rfl
  | succ n ih => simp only [iterate, symplectic_step, ih]

end GrandPhysics.Integrators
