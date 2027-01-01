#!/usr/bin/env bash
# Turns a pristine Zed checkout at ./zed into the GrandPhysics IDE.
# Usage: ide/apply.sh [path or URL of a Zed repository to clone from]
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
zed=$root/zed
commit=$(cat "$root/ide/zed.commit")
source=${1:-https://github.com/zed-industries/zed.git}

if [ ! -e "$zed/.git" ]; then
  git init -q "$zed"
  git -C "$zed" fetch -q --depth 1 "$source" "$commit"
  git -C "$zed" checkout -q --detach FETCH_HEAD
fi
if [ -n "$(git -C "$zed" status --porcelain --untracked-files=no)" ]; then
  echo "zed/ already has changes. To start over, move the folder away and run this again." >&2
  exit 1
fi
if [ "$(git -C "$zed" rev-parse HEAD)" != "$commit" ]; then
  echo "zed/ is not at the pinned commit $commit." >&2
  exit 1
fi

git -C "$zed" apply --index "$root/ide/grandphysics.patch"
cp -R "$root/ide/overlay/." "$zed/"
echo "Ready. Build with: cd zed && cargo run --release -p zed"
