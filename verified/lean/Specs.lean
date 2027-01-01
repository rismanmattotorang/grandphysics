import GpVerified

/-!
# Specifications of the translated Rust

`GpVerified.lean` is what Aeneas produced from `verified/src/lib.rs`. This file
states what that code must do, and proves it. Each theorem says two things: the
Rust function returns (it neither overflows nor panics), and its result has the
stated property.

`advance` is the reason to bother. The theorem holds for every number of steps
up to `u32::MAX`, which no test can cover.
-/

open Aeneas Aeneas.Std Result ControlFlow

namespace gp_verified

/-- The conserved quantity, over the integers, where nothing overflows. -/
def energy (q p : Int) : Int := q * q + p * p - q * p

/-- `clamp` always returns, and returns a value inside the range. -/
theorem clamp_spec (lo hi x : I64) (h : lo.val ≤ hi.val) :
    clamp lo hi x ⦃ r => lo.val ≤ r.val ∧ r.val ≤ hi.val ∧
      (lo.val ≤ x.val → x.val ≤ hi.val → r = x) ⦄ := by
  unfold clamp
  split
  · simp only [WP.spec_ok]; scalar_tac
  · split
    · simp only [WP.spec_ok]; scalar_tac
    · simp only [WP.spec_ok]; scalar_tac

/-- A state far enough from the ends of `i64` for one step to be safe. -/
def Small (q p : Int) : Prop := energy q p ≤ 2 ^ 60

/-- Low energy bounds the position. -/
theorem Small.position {q p : Int} (h : Small q p) : -2 ^ 31 ≤ q ∧ q ≤ 2 ^ 31 := by
  unfold Small energy at h
  constructor <;> nlinarith [sq_nonneg (2 * p - q), sq_nonneg (q + 2 ^ 31), sq_nonneg (q - 2 ^ 31)]

/-- Low energy bounds the momentum. -/
theorem Small.momentum {q p : Int} (h : Small q p) : -2 ^ 31 ≤ p ∧ p ≤ 2 ^ 31 := by
  have : Small p q := by unfold Small energy at *; linarith
  exact this.position

/-- One step returns the exact integer step and conserves the energy. -/
theorem step_spec (q p : I64) (h : Small q p) :
    step q p ⦃ r => (r.1 : Int) = p ∧ (r.2 : Int) = p - q ∧
      energy r.1 r.2 = energy q p ⦄ := by
  have hq := h.position
  have hp := h.momentum
  unfold step
  step as ⟨p1, hp1⟩
  step as ⟨q1, hq1⟩
  refine ⟨by omega, hp1, ?_⟩
  have e : (q1 : Int) = p := by omega
  rw [e, hp1]; unfold energy; ring

/-- Every number of steps conserves the energy, and none of them overflows. -/
theorem advance_spec (q p : I64) (n : U32) (h : Small q p) :
    advance q p n ⦃ r => energy r.1 r.2 = energy q p ⦄ := by
  unfold advance advance_loop
  apply loop.spec_decr_nat
    (measure := fun s : (I64 × I64) × U32 => n.val - s.2.val)
    (inv := fun s => s.2.val ≤ n.val ∧ energy s.1.1 s.1.2 = energy q p)
  · rintro ⟨⟨a, b⟩, i⟩ ⟨hi, he⟩
    have hs : Small a b := by unfold Small at *; rw [he]; exact h
    simp only [advance_loop.body]
    split
    · have := step_spec a b hs
      step as ⟨s', h1, h2, h3⟩
      step as ⟨j, hj⟩
      refine ⟨by scalar_tac, by rw [h3]; exact he, by scalar_tac⟩
    · simpa using he
  · exact ⟨by simp, rfl⟩

/-- The integer map itself, for the closed orbit below. -/
def next (s : Int × Int) : Int × Int := (s.2, s.2 - s.1)

/-- Six steps return to the start, so the discrete orbit is closed. -/
theorem six_steps (s : Int × Int) :
    next (next (next (next (next (next s))))) = s := by
  obtain ⟨q, p⟩ := s
  simp only [next, Prod.mk.injEq]
  constructor <;> ring

/-- `shadow` computes the energy, and does not overflow for small states. -/
theorem shadow_spec (q p : I64) (h : Small q p) :
    shadow q p ⦃ r => (r : Int) = energy q p ⦄ := by
  have hq := h.position
  have hp := h.momentum
  have b1 : 0 ≤ (q : Int) * q ∧ (q : Int) * q ≤ 2 ^ 62 := by constructor <;> nlinarith
  have b2 : 0 ≤ (p : Int) * p ∧ (p : Int) * p ≤ 2 ^ 62 := by constructor <;> nlinarith
  have b3 : -2 ^ 62 ≤ (q : Int) * p ∧ (q : Int) * p ≤ 2 ^ 62 := by constructor <;> nlinarith
  have b4 : (q : Int) * q + p * p ≤ 2 ^ 62 + 2 ^ 60 := by
    unfold Small energy at h; linarith
  unfold shadow
  step as ⟨i, hi⟩
  step as ⟨i1, hi1⟩
  step as ⟨i2, hi2⟩
  step as ⟨i3, hi3⟩
  have b5 : 0 ≤ (i2 : Int) - i3 ∧ (i2 : Int) - i3 ≤ 2 ^ 60 := by
    unfold Small energy at h
    rw [hi2, hi, hi1, hi3]
    constructor <;> nlinarith [sq_nonneg ((q : Int) - p)]
  step as ⟨r, hr⟩
  unfold energy; rw [hr, hi2, hi, hi1, hi3]

end gp_verified
