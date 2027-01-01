import GrandPhysics
/-! Prints the axioms behind every design theorem. CI fails on anything beyond Lean's three. -/
open GrandPhysics
#print axioms Integrators.euler_energy
#print axioms Integrators.symplectic_shadow
#print axioms SceneIR.Frame.round_trip
#print axioms SceneIR.clamp_legal
#print axioms Overlay.commute
#print axioms Overlay.conflict_is_shared
#print axioms Trimming.removable_iff
#print axioms Mailbox.newest
#print axioms Mailbox.backlog_grows
#print axioms Planner.crossover
#print axioms Planner.regret
#print axioms Gate.sound
#print axioms Index.tree_eq_fresh
