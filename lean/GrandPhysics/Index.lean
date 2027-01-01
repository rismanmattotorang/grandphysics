/-!
# P8. Updating the index gives the same answer as building it again

The index keeps, for each file, the hash it was read at and what was found.
After an update only files whose hash changed are read.
-/

namespace GrandPhysics.Index

variable {Source Hash Decls : Type} [DecidableEq Hash]

/-- Reads one file, or reuses the earlier entry when its hash matches. -/
def refresh (hash : Source → Hash) (read : Source → Decls) (old : Option (Hash × Decls))
    (now : Source) : Hash × Decls :=
  match old with
  | some (h, d) => if h = hash now then (h, d) else (hash now, read now)
  | none => (hash now, read now)

/-- Reuse is exact as long as the two versions of a file do not collide. -/
theorem refresh_eq_fresh (hash : Source → Hash) (read : Source → Decls) (before now : Source)
    (no_collision : hash before = hash now → before = now) :
    refresh hash read (some (hash before, read before)) now = (hash now, read now) := by
  simp only [refresh]
  split
  · rename_i h; rw [no_collision h]
  · rfl

/-- The same for a whole tree of files. -/
theorem tree_eq_fresh {Path : Type} (hash : Source → Hash) (read : Source → Decls)
    (before now : Path → Source)
    (no_collision : ∀ p, hash (before p) = hash (now p) → before p = now p) :
    (fun p => refresh hash read (some (hash (before p), read (before p))) (now p)) =
      fun p => (hash (now p), read (now p)) :=
  funext fun p => refresh_eq_fresh hash read (before p) (now p) (no_collision p)

end GrandPhysics.Index
