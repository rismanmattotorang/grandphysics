/-!
# P4. Which crates may be removed from Zed

`dep a b` says that crate `a` needs crate `b`. A set of crates builds when it
contains everything its members need.
-/

namespace GrandPhysics.Trimming

variable {Crate : Type}

/-- Everything reachable from the application crate. -/
inductive Needed (dep : Crate → Crate → Prop) (app : Crate) : Crate → Prop
  | app : Needed dep app app
  | step {a b} : Needed dep app a → dep a b → Needed dep app b

def Builds (dep : Crate → Crate → Prop) (kept : Crate → Prop) : Prop :=
  ∀ a b, kept a → dep a b → kept b

theorem needed_builds (dep : Crate → Crate → Prop) (app : Crate) : Builds dep (Needed dep app) :=
  fun _ _ ha hab => .step ha hab

/-- The needed set is the smallest set that contains the application and builds. -/
theorem needed_least (dep : Crate → Crate → Prop) (app : Crate) (kept : Crate → Prop)
    (happ : kept app) (hb : Builds dep kept) : ∀ c, Needed dep app c → kept c := by
  intro c hc
  induction hc with
  | app => exact happ
  | step _ hab ih => exact hb _ _ ih hab

/-- A crate can go exactly when the application does not reach it. -/
theorem removable_iff (dep : Crate → Crate → Prop) (app c : Crate) :
    (∃ kept : Crate → Prop, kept app ∧ Builds dep kept ∧ ¬kept c) ↔ ¬Needed dep app c :=
  ⟨fun ⟨kept, happ, hb, hc⟩ h => hc (needed_least dep app kept happ hb c h),
   fun h => ⟨Needed dep app, .app, needed_builds dep app, h⟩⟩

/-- Cutting edges never makes the needed set larger. -/
theorem cutting_shrinks (dep cut : Crate → Crate → Prop) (app c : Crate)
    (h : Needed (fun a b => dep a b ∧ ¬cut a b) app c) : Needed dep app c := by
  induction h with
  | app => exact .app
  | step _ hab ih => exact .step ih hab.1

end GrandPhysics.Trimming
