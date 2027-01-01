import Lean

/-!
# The elaborated index

Writes the declarations of compiled modules as `grandphysics.index/1` JSON, the
shape that `gp-lean` reads from source text. This tier is exact: types are
elaborated, and every entry lists the project declarations it uses. `sorry` is
true when the proof term contains one, or rests on a project declaration that
does.

Run it inside a built Lake project, with the root modules to export:

    lake env lean --run GPExport.lean GrandPhysics > index.json
-/

open Lean Meta

/-- The kind as `gp-lean` spells it. Lean stores lemmas as theorems. -/
def kindOf (env : Environment) (n : Name) (c : ConstantInfo) : Option String :=
  if isClass env n then some "class"
  else if isStructure env n then some "structure"
  else match c with
    | .thmInfo _ => some (if isInstanceCore env n then "instance" else "theorem")
    | .inductInfo _ => some "inductive"
    | .axiomInfo _ => some "axiom"
    | .opaqueInfo _ => some "opaque"
    | .defnInfo d =>
      some (if isInstanceCore env n then "instance"
        else if d.hints.isAbbrev then "abbrev" else "def")
    | _ => none

/-- Lean adds recursors, `noConfusion` and projections beside an inductive
type. They carry its source range, and nobody wrote them. A range names no file,
so equal positions count only within one module. -/
def isGenerated (env : Environment) (n : Name) (r : DeclarationRanges) : MetaM Bool := do
  if env.isProjectionFn n || isAuxRecursor env n || isNoConfusion env n then return true
  let mut p := n.getPrefix
  while !p.isAnonymous do
    if env.contains p && env.getModuleIdxFor? p == env.getModuleIdxFor? n then
      if let some q ← findDeclarationRanges? p then
        if q.range.pos == r.range.pos then return true
    p := p.getPrefix
  return false

/-- Everything the type, the value and the constructors of `c` mention. -/
def usedBy (c : ConstantInfo) : NameSet :=
  let used := c.type.getUsedConstantsAsSet ++
    ((c.value? (allowOpaque := true)).map (·.getUsedConstantsAsSet)).getD {}
  match c with
    | .inductInfo i => i.ctors.foldl (·.insert ·) used
    | _ => used

def inProject (env : Environment) (roots : List Name) (n : Name) : Bool :=
  match env.getModuleIdxFor? n with
    | some i => roots.any (·.isPrefixOf env.header.moduleNames[i.toNat]!)
    | none => false

/-- Does `n` rest on `sorry`, directly or through the project? Each constant is
visited once. Lean moves parts of a proof to auxiliary lemmas, so looking at
one proof term is not enough. Dependencies outside the project are not followed. -/
partial def restsOnSorry (env : Environment) (roots : List Name) (seen : IO.Ref (Std.HashMap Name Bool))
    (n : Name) : IO Bool := do
  if n == ``sorryAx then return true
  unless inProject env roots n do return false
  if let some known := (← seen.get)[n]? then return known
  let some c := env.find? n | return false
  -- Only an inductive type and its constructors refer to each other.
  seen.modify (·.insert n false)
  let mut found := false
  for m in (usedBy c).toList do
    if ← restsOnSorry env roots seen m then
      found := true
      break
  seen.modify (·.insert n found)
  return found

def entry (roots : List Name) (seen : IO.Ref (Std.HashMap Name Bool)) (n : Name) (c : ConstantInfo) :
    MetaM (Option Json) := do
  let env ← getEnv
  let some kind := kindOf env n c | return none
  let some range ← findDeclarationRanges? n | return none
  let shown := (privateToUserName? n).getD n
  if shown.isInternalDetail || (← isGenerated env n range) then return none
  let type ← ppExpr c.type
  let local' := (usedBy c).toList.filter fun m => m != n && inProject env roots m &&
    !((privateToUserName? m).getD m).isInternalDetail
  let mut fields := [
    ("name", toJson shown.toString), ("kind", toJson kind),
    ("signature", toJson type.pretty), ("line", toJson range.range.pos.line),
    ("uses", toJson (local'.map toString))]
  if let some doc ← findDocString? env n then
    fields := fields ++ [("doc", toJson doc.trimAscii.toString)]
  if ← restsOnSorry env roots seen n then fields := fields ++ [("sorry", toJson true)]
  if isPrivateName n then fields := fields ++ [("private", toJson true)]
  return some (Json.mkObj fields)

unsafe def main (args : List String) : IO UInt32 := do
  if args.isEmpty then IO.eprintln "usage: GPExport.lean <root module>..."; return 1
  let roots := args.map (·.toName)
  initSearchPath (← findSysroot)
  enableInitializersExecution
  let env ← importModules (roots.map ({ module := · })).toArray {} (loadExts := true)
  let run : MetaM Json := do
    let seen ← IO.mkRef {}
    let mut modules := []
    for (m, data) in env.header.moduleNames.zip env.header.moduleData do
      unless roots.any (·.isPrefixOf m) do continue
      let mut decls := #[]
      for n in data.constNames do
        let some c := env.find? n | continue
        if let some e ← entry roots seen n c then decls := decls.push e
      let path := m.toString.replace "." "/" ++ ".lean"
      modules := (m.toString, Json.mkObj
        [("hash", ""), ("path", toJson path), ("decls", Json.arr decls)]) :: modules
    return Json.mkObj [("schema", "grandphysics.index/1"), ("repo", toJson args.head!),
      ("commit", ""), ("modules", Json.mkObj modules)]
  let (json, _, _) ← run.toIO { fileName := "<export>", fileMap := default } { env }
  IO.println json.compress
  return 0
