#!/usr/bin/env bash
# Writes the edits made in ./zed back to ide/grandphysics.patch.
# Files that the overlay owns (icons, logo) are left out of the patch.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
skip=()
while IFS= read -r f; do skip+=(":(exclude)$f"); done < <(cd "$root/ide/overlay" && find . -type f | sed 's|^\./||')
git -C "$root/zed" diff HEAD -- . "${skip[@]}" > "$root/ide/grandphysics.patch"
git -C "$root/zed" diff HEAD --stat -- . "${skip[@]}" | tail -1
