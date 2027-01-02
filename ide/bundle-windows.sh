#!/usr/bin/env bash
# Packs a built IDE into dist/GrandPhysics-windows-x86_64.zip, in Git Bash on Windows.
# Usage: ide/bundle-windows.sh path/to/grandphysics.exe
# The zip file holds one folder that runs in place. It is not signed, so Windows asks before the first start.
set -euo pipefail
binary=$(realpath "$1")
cd "$(dirname "$0")/.."
app=dist/GrandPhysics
rm -rf "$app"
mkdir -p "$app"
cp "$binary" "$app/grandphysics.exe"
# Zed's build puts Microsoft's console host beside the binary. The terminal needs it.
cp "$(dirname "$binary")/conpty.dll" "$app/"
for arch in x64 arm64; do
  [ ! -d "$(dirname "$binary")/$arch" ] || cp -R "$(dirname "$binary")/$arch" "$app/"
done
cp LICENSE NOTICE.md ide/LICENSE-GPL "$app/"
archive=GrandPhysics-windows-x86_64.zip
rm -f "dist/$archive"
(cd dist && 7z a -bso0 "$archive" GrandPhysics)
ls -lh "dist/$archive"
