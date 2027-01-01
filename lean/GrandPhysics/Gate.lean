/-!
# P7. What a learner sees from an AI author has passed the check

`draft` is the model: an arbitrary function of the rejected drafts so far.
Nothing is assumed about its quality.
-/

namespace GrandPhysics.Gate

variable {Draft : Type}

/-- Asks for drafts until one passes or the rounds run out. -/
def author (draft : List Draft → Draft) (check : Draft → Bool) : Nat → List Draft → Option Draft
  | 0, _ => none
  | n + 1, rejected =>
    let d := draft rejected
    if check d then some d else author draft check n (d :: rejected)

/-- Whatever the model does, only a checked draft comes out. -/
theorem only_checked (draft : List Draft → Draft) (check : Draft → Bool) (n : Nat)
    (rejected : List Draft) (d : Draft) (h : author draft check n rejected = some d) :
    check d = true := by
  induction n generalizing rejected with
  | zero => simp [author] at h
  | succ n ih =>
    simp only [author] at h
    split at h
    · rename_i hc; cases h; exact hc
    · exact ih _ h

/-- With a sound kernel, every theorem that comes out is true. Trust in the
model is not needed, trust in the kernel is. -/
theorem sound {Holds : Draft → Prop} (draft : List Draft → Draft) (kernel : Draft → Bool)
    (kernel_sound : ∀ d, kernel d = true → Holds d) (n : Nat) (d : Draft)
    (h : author draft kernel n [] = some d) : Holds d :=
  kernel_sound d (only_checked draft kernel n [] d h)

/-- The screen in front of the kernel can reject more, never accept more. -/
theorem screen_is_safe (screen kernel : Draft → Bool) (d : Draft)
    (h : (screen d && kernel d) = true) : kernel d = true := by
  simp_all

end GrandPhysics.Gate
