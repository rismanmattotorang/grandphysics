#!/usr/bin/env bash
# Exports a small project in which `sorry` hides behind other lemmas, and compares the result.
# The project lives in a temporary folder, because lean/ must stay free of `sorry`.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
dir=$(mktemp -d); trap 'rm -rf "$dir"' EXIT
cp "$here/lean/lean-toolchain" "$dir"
printf 'name = "Sample"\ndefaultTargets = ["Sample"]\n[[lean_lib]]\nname = "Sample"\n' > "$dir/lakefile.toml"
mkdir "$dir/Sample"
# `Base` and `Base.extra` start at the same line and column of two files, which must not merge them.
printf '\nstructure Base where\n  size : Nat\n' > "$dir/Sample/Base.lean"
cat > "$dir/Sample/Extra.lean" <<'L'
import Sample.Base
def Base.extra (b : Base) : Nat := b.size
L
cat > "$dir/Sample.lean" <<'L'
import Sample.Extra
theorem gap : 1 + 1 = 2 := by sorry
theorem overGap : 2 = 1 + 1 := gap.symm
def inProofOfDef (n : Nat) : Fin (n + 2) := ⟨0, by have := overGap; omega⟩
theorem sound : 3 = 3 := rfl
inductive Chain | start | next (c : Chain)
L
cd "$dir"
lake build > build.log 2>&1 || { cat build.log; exit 1; }
lake env lean --run "$here/lean/GPExport.lean" Sample > index.json
got=$(python3 -c '
import json
ds = [d for m in json.load(open("index.json"))["modules"].values() for d in m["decls"]]
print(" ".join(sorted(d["name"] + ("!" if d.get("sorry") else "") for d in ds)))')
want='Base Base.extra Chain gap! inProofOfDef! overGap! sound'
[ "$got" = "$want" ] || { echo "expected: $want"; echo "got:      $got"; exit 1; }
echo "ok: $got"
