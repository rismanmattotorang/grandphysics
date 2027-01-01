/-!
# P5. Dragging a slider must not build a backlog

Every slider event asks for a new simulation. A queue serves all of them in
order. A latest-wins mailbox keeps only the newest.
-/

namespace GrandPhysics.Mailbox

variable {α : Type}

/-- Delivering a request replaces whatever was waiting. -/
def deliver (_ : Option α) (new : α) : Option α := some new

def pending (events : List α) : Option α := events.foldl deliver none

/-- However many events arrive, at most one request waits. -/
theorem bounded (events : List α) : (pending events).toList.length ≤ 1 := by
  cases pending events <;> simp

/-- The request that waits is the newest one, so the picture converges to the
slider position. -/
theorem newest (events : List α) (last : α) : pending (events ++ [last]) = some last := by
  simp [pending, deliver]

/-- A queue that gets one request per tick and needs `c` ticks for each has
served `k` of them after `c * k` ticks. -/
def backlog (c k : Nat) : Nat := c * k - k

/-- The backlog of the queue grows in proportion to the time spent dragging. -/
theorem backlog_grows (c k : Nat) (hc : 2 ≤ c) : k ≤ backlog c k := by
  have : 2 * k ≤ c * k := Nat.mul_le_mul_right k hc
  unfold backlog; omega

end GrandPhysics.Mailbox
