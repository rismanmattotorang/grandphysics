/-!
# P6. When an accelerator is worth its overhead

A device costs a fixed setup plus a price per unit of work. For all-pairs
forces on `n` bodies the work is `n²`.
-/

namespace GrandPhysics.Planner

structure Device where
  setup : Nat
  price : Nat

def Device.cost (d : Device) (work : Nat) : Nat := d.setup + d.price * work

/-- With a lower price, the accelerator wins exactly from the work at which the
saving repays the extra setup. -/
theorem crossover (cpu gpu : Device) (work : Nat) (hp : gpu.price ≤ cpu.price)
    (hs : cpu.setup ≤ gpu.setup) :
    gpu.cost work ≤ cpu.cost work ↔
      gpu.setup - cpu.setup ≤ (cpu.price - gpu.price) * work := by
  have : gpu.price * work ≤ cpu.price * work := Nat.mul_le_mul_right work hp
  simp only [Device.cost, Nat.sub_mul]; omega

/-- Once the accelerator wins it keeps winning for more work. -/
theorem stays_ahead (cpu gpu : Device) (w w' : Nat) (hp : gpu.price ≤ cpu.price) (hw : w ≤ w')
    (h : gpu.cost w ≤ cpu.cost w) : gpu.cost w' ≤ cpu.cost w' := by
  obtain ⟨k, rfl⟩ := Nat.le.dest hw
  have : gpu.price * k ≤ cpu.price * k := Nat.mul_le_mul_right k hp
  simp only [Device.cost, Nat.mul_add] at *; omega

/-- Choosing by measured costs that are off by at most `ε` loses at most `2ε`
against the best device. -/
theorem regret {D : Type} (true_ measured : D → Int) (ε : Int) (chosen best : D)
    (hε : ∀ d, measured d - ε ≤ true_ d ∧ true_ d ≤ measured d + ε)
    (hc : measured chosen ≤ measured best) : true_ chosen ≤ true_ best + 2 * ε := by
  have := hε chosen; have := hε best; omega

end GrandPhysics.Planner
