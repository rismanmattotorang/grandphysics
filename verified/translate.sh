#!/usr/bin/env bash
# Rust -> Charon -> Aeneas -> Lean, then the kernel checks verified/lean/Specs.lean.
# Needs Linux or an Apple silicon Mac, with curl, git, rustup and elan (or lake on PATH).
set -euo pipefail
cd "$(dirname "$0")"

# The release tag and the commit it was built from. Move both together.
tag=nightly-2027.01.01-f06cd91
case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) asset=aeneas-linux-x86_64.tar.gz ;;
  Darwin-arm64) asset=aeneas-macos-aarch64.tar.gz ;;
  Linux-aarch64) asset=aeneas-linux-aarch64.tar.gz ;;
  *) echo "Aeneas has no release for this platform (Intel Macs included). The CI job 'verified' runs it on Linux." >&2; exit 1 ;;
esac

if [ ! -x .aeneas/aeneas ]; then
  mkdir -p .aeneas
  curl -fL "https://github.com/AeneasVerif/aeneas/releases/download/$tag/$asset" | tar -xz -C .aeneas
  # Aeneas' own tests are not needed, and three of them fail outside its repository.
  sed -i.bak '/import Aeneas\.Command\.Decompose\.Tests/d' .aeneas/backends/lean/Aeneas/Command.lean
fi

case "${1:-all}" in
  all|rust)
    # Charon reads rust-toolchain beside its binary and needs rustc's own crates.
    channel=$(sed -n 's/^channel *= *"\(.*\)"/\1/p' .aeneas/rust-toolchain)
    rustup toolchain install "$channel" --profile minimal -c rustc-dev -c llvm-tools -c rust-src
    RUSTUP_TOOLCHAIN=$channel .aeneas/charon cargo --preset=aeneas --dest-file target/gp_verified.llbc
    .aeneas/aeneas -backend lean target/gp_verified.llbc -dest lean
    ;;
esac
case "${1:-all}" in
  all|lean) (cd lean && lake build) ;;
esac
