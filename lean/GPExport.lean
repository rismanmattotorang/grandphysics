import Lean

/-!
# The elaborated index

Writes the declarations of compiled modules as `grandphysics.index/1` JSON, the
shape that `gp-lean` reads from source text. This tier is exact: types are
elaborated, `sorry` is found in the proof term, and every entry lists the
project declarations it uses.

Run it inside a built Lake project:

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
type. They carry its source range, and nobody wrote them. -/
def isGenerated (env : Environment) (n : Name) (r : DeclarationRanges) : MetaM Bool := do
  if env.isProjectionFn n || isAuxRecursor env n || isNoConfusion env n then return true
  let mut p := n.getPrefix
  while !p.isAnonymous do
    if env.contains p then
      if let some q ← findDeclarationRanges? p then
        if q.range.pos == r.range.pos then return true
    p := p.getPrefix
  return false

def entry (root : Name) (n : Name) (c : ConstantInfo) : MetaM (Option Json) := do
  let env ← getEnv
  let some kind := kindOf env n c | return none
  let some range ← findDeclarationRanges? n | return none
  let shown := (privateToUserName? n).getD n
  if shown.isInternalDetail || (← isGenerated env n range) then return none
  let type ← ppExpr c.type
  let used := c.type.getUsedConstantsAsSet ++
    ((c.value? (allowOpaque := true)).map (·.getUsedConstantsAsSet)).getD {}
  let local' := used.toList.filter fun m => m != n &&
    (match env.getModuleIdxFor? m with
      | some i => root.isPrefixOf env.header.moduleNames[i.toNat]!
      | none => false) && !((privateToUserName? m).getD m).isInternalDetail
  let mut fields := [
    ("name", toJson shown.toString), ("kind", toJson kind),
    ("signature", toJson type.pretty), ("line", toJson range.range.pos.line),
    ("uses", toJson (local'.map toString))]
  if let some doc ← findDocString? env n then
    fields := fields ++ [("doc", toJson doc.trimAscii.toString)]
  if used.contains ``sorryAx then fields := fields ++ [("sorry", toJson true)]
  if isPrivateName n then fields := fields ++ [("private", toJson true)]
  return some (Json.mkObj fields)

unsafe def main (args : List String) : IO UInt32 := do
  let [rootArg] := args | IO.eprintln "usage: GPExport.lean <root module>"; return 1
  let root := rootArg.toName
  initSearchPath (← findSysroot)
  enableInitializersExecution
  let env ← importModules #[{ module := root }] {} (loadExts := true)
  let run : MetaM Json := do
    let mut modules := []
    for (m, data) in env.header.moduleNames.zip env.header.moduleData do
      unless root.isPrefixOf m do continue
      let mut decls := #[]
      for n in data.constNames do
        let some c := env.find? n | continue
        if let some e ← entry root n c then decls := decls.push e
      let path := m.toString.replace "." "/" ++ ".lean"
      modules := (m.toString, Json.mkObj
        [("hash", ""), ("path", toJson path), ("decls", Json.arr decls)]) :: modules
    return Json.mkObj [("schema", "grandphysics.index/1"), ("repo", toJson rootArg),
      ("commit", ""), ("modules", Json.mkObj modules)]
  let (json, _, _) ← run.toIO { fileName := "<export>", fileMap := default } { env }
  IO.println json.compress
  return 0
