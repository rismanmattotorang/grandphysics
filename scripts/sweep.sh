#!/usr/bin/env bash
# The end-to-end sweep. Every phase has to pass it before it is pushed.
#   scripts/sweep.sh          everything that runs without the IDE checkout
#   scripts/sweep.sh ide      also the IDE's own tests (needs ./ide/apply.sh first)
# Each step writes a log to target/sweep/, and the summary names what failed.
set -uo pipefail
cd "$(dirname "$0")/.."
logs=target/sweep; mkdir -p "$logs"; failed=()

step() {
  local name=$1; shift
  local start=$SECONDS
  if "$@" > "$logs/$name.log" 2>&1; then
    printf '  ok    %-10s %4ds\n' "$name" $((SECONDS - start))
  else
    printf '  FAIL  %-10s %4ds  see %s\n' "$name" $((SECONDS - start)) "$logs/$name.log"
    failed+=("$name")
  fi
}
need() { command -v "$1" > /dev/null || { printf '  skip  %-10s needs %s\n' "$2" "$1"; return 1; }; }

audit() {
  lake build && lake env lean Audit.lean | tee /dev/stderr | grep -oE "\[[^]]*\]" | tr -d '[] ' | tr ',' '\n' |
    { ! grep -vxE "propext|Classical.choice|Quot.sound"; }
}
web() { npm run core && npm run data && npm run build && npm test && npm run site; }

step format  cargo fmt --check
step lint    cargo clippy --all-targets -- -D warnings
step test    cargo test
step laws    cargo run --release -q -p gp-cli -- check examples/*.gpscene.json
step graph   cargo run --release -q -p gp-cli -- know check
step search  cargo run --release -q -p gp-know --example eval -- all --floor=0.65
need lake lean && (cd lean && audit) > "$logs/lean.log" 2>&1 && echo "  ok    lean" || failed+=(lean)
need lake exporter && step exporter scripts/exporter-test.sh
need npm web && { pushd web > /dev/null; logs=../$logs step web web; popd > /dev/null; }
if [ "${1:-}" = ide ]; then pushd zed > /dev/null; logs=../$logs step ide cargo test -p gp_stage; popd > /dev/null; fi

if [ ${#failed[@]} -eq 0 ]; then echo "Green."; else echo "Failed: ${failed[*]}"; exit 1; fi
