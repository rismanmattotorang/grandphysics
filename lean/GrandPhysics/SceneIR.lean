/-!
# P2. The scene format loses nothing

The physics core and both renderers talk through JSON. Decoding an encoded
scene gives back the same scene, so what React draws is what Rust computed.
-/

namespace GrandPhysics.SceneIR

inductive Json where
  | num (n : Int)
  | str (s : String)
  | arr (xs : List Json)

inductive Ink where
  | primary | secondary | tertiary | warm | muted | faint | text

structure Point where
  x : Int
  y : Int

inductive Prim where
  | line (pts : List Point) (ink : Ink) (width : Int)
  | disc (c : Point) (r : Int) (ink : Ink)
  | arrow (a b : Point) (ink : Ink)
  | label (at_ : Point) (text : String) (ink : Ink)
  | field (lo hi : Point) (nx : Int) (v : List Int) (pos neg : Ink)

/-- Decodes a list, and fails when any entry fails. -/
def all {α β : Type} (f : α → Option β) : List α → Option (List β)
  | [] => some []
  | a :: as => (f a).bind fun b => (all f as).map (b :: ·)

theorem all_map {α β : Type} (e : β → α) (d : α → Option β) (h : ∀ b, d (e b) = some b)
    (bs : List β) : all d (bs.map e) = some bs := by
  induction bs with
  | nil => rfl
  | cons b bs ih => simp [all, h, ih]

def Ink.encode : Ink → Json
  | primary => .str "primary" | secondary => .str "secondary" | tertiary => .str "tertiary"
  | warm => .str "warm" | muted => .str "muted" | faint => .str "faint" | text => .str "text"

def Ink.decode : Json → Option Ink
  | .str "primary" => some primary | .str "secondary" => some secondary
  | .str "tertiary" => some tertiary | .str "warm" => some warm | .str "muted" => some muted
  | .str "faint" => some faint | .str "text" => some text
  | _ => none

theorem Ink.round_trip (i : Ink) : Ink.decode i.encode = some i := by cases i <;> rfl

def Point.encode (p : Point) : Json := .arr [.num p.x, .num p.y]

def Point.decode : Json → Option Point
  | .arr [.num x, .num y] => some ⟨x, y⟩
  | _ => none

def value : Json → Option Int
  | .num n => some n
  | _ => none

theorem Point.round_trip (p : Point) : Point.decode p.encode = some p := rfl

def Prim.encode : Prim → Json
  | line pts ink w => .arr [.str "line", .arr (pts.map Point.encode), ink.encode, .num w]
  | disc c r ink => .arr [.str "disc", c.encode, .num r, ink.encode]
  | arrow a b ink => .arr [.str "arrow", a.encode, b.encode, ink.encode]
  | label p t ink => .arr [.str "label", p.encode, .str t, ink.encode]
  | field lo hi nx v pos neg =>
    .arr [.str "field", lo.encode, hi.encode, .num nx, .arr (v.map .num), pos.encode, neg.encode]

def Prim.decode : Json → Option Prim
  | .arr [.str "line", .arr pts, ink, .num w] =>
    (all Point.decode pts).bind fun pts => (Ink.decode ink).map fun ink => line pts ink w
  | .arr [.str "disc", c, .num r, ink] =>
    (Point.decode c).bind fun c => (Ink.decode ink).map fun ink => disc c r ink
  | .arr [.str "arrow", a, b, ink] =>
    (Point.decode a).bind fun a => (Point.decode b).bind fun b => (Ink.decode ink).map fun ink => arrow a b ink
  | .arr [.str "label", p, .str t, ink] =>
    (Point.decode p).bind fun p => (Ink.decode ink).map fun ink => label p t ink
  | .arr [.str "field", lo, hi, .num nx, .arr v, pos, neg] =>
    (Point.decode lo).bind fun lo => (Point.decode hi).bind fun hi => (all value v).bind fun v =>
      (Ink.decode pos).bind fun pos => (Ink.decode neg).map fun neg => field lo hi nx v pos neg
  | _ => none

theorem Prim.round_trip (p : Prim) : Prim.decode p.encode = some p := by
  cases p <;>
    simp [Prim.encode, Prim.decode, Ink.round_trip, Point.round_trip, all_map _ _ Point.round_trip,
      all_map Json.num value (fun _ => rfl)]

abbrev Frame := List Prim

def Frame.encode (f : Frame) : Json := .arr (f.map Prim.encode)

def Frame.decode : Json → Option Frame
  | .arr xs => all Prim.decode xs
  | _ => none

theorem Frame.round_trip (f : Frame) : Frame.decode (Frame.encode f) = some f :=
  all_map _ _ Prim.round_trip f

/-- Two frames with the same encoding are the same frame. -/
theorem Frame.encode_injective (f g : Frame) (h : Frame.encode f = Frame.encode g) : f = g := by
  have := Frame.round_trip f
  rw [h, Frame.round_trip] at this
  exact (Option.some.inj this).symm

/-- Keeps a slider value inside its range. -/
def clamp (lo hi x : Int) : Int := max lo (min x hi)

/-- Any input becomes a legal parameter, and cleaning twice changes nothing. -/
theorem clamp_legal (lo hi x : Int) (h : lo ≤ hi) :
    lo ≤ clamp lo hi x ∧ clamp lo hi x ≤ hi ∧ clamp lo hi (clamp lo hi x) = clamp lo hi x := by
  unfold clamp; omega

end GrandPhysics.SceneIR
