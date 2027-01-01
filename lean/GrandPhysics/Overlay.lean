/-!
# P3. When an overlay on Zed survives an upstream update

A source tree maps paths to contents. An edit says, for some paths, what the
new content is. GrandPhysics is an edit on top of a pinned Zed tree.
-/

namespace GrandPhysics.Overlay

variable {Path Content : Type}

abbrev Tree (Path Content : Type) := Path → Option Content

/-- `some (some c)` writes a file, `some none` deletes it, `none` leaves it. -/
abbrev Edit (Path Content : Type) := Path → Option (Option Content)

def touches (e : Edit Path Content) (x : Path) : Prop := e x ≠ none

def apply (e : Edit Path Content) (t : Tree Path Content) : Tree Path Content :=
  fun x => (e x).getD (t x)

/-- Two edits that touch no common path can be applied in either order. -/
theorem commute (u o : Edit Path Content) (t : Tree Path Content)
    (h : ∀ x, ¬(touches u x ∧ touches o x)) : apply o (apply u t) = apply u (apply o t) := by
  funext x
  have hx := h x
  simp only [touches, apply] at *
  cases hu : u x <;> cases ho : o x <;> simp_all

/-- If the order matters, it matters at a path both sides touch. The files to
review after an upstream update are therefore the intersection, nothing else. -/
theorem conflict_is_shared (u o : Edit Path Content) (t : Tree Path Content) (x : Path)
    (h : apply o (apply u t) x ≠ apply u (apply o t) x) : touches u x ∧ touches o x := by
  simp only [touches, apply] at *
  cases hu : u x <;> cases ho : o x <;> simp_all

/-- Files the overlay does not touch are exactly the upstream files. -/
theorem untouched (o : Edit Path Content) (t : Tree Path Content) (x : Path)
    (h : ¬touches o x) : apply o t x = t x := by
  simp only [touches, apply] at *
  simp_all

end GrandPhysics.Overlay
