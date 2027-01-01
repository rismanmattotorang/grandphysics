#!/usr/bin/env bash
# Packs a built IDE into dist/GrandPhysics.app and a zip file, on a Mac.
# Usage: ide/bundle-macos.sh path/to/grandphysics
# The signature is ad hoc. macOS asks for confirmation at the first start,
# because a Developer ID certificate is needed to avoid that.
set -euo pipefail
binary=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=dist/GrandPhysics.app/Contents
rm -rf dist/GrandPhysics.app
mkdir -p "$app/MacOS" "$app/Resources"
cp "$binary" "$app/MacOS/grandphysics"
strip -x "$app/MacOS/grandphysics"

icons=$(mktemp -d)/icon.iconset; mkdir -p "$icons"
for size in 16 32 128 256 512; do
  sips -z $size $size ide/overlay/crates/zed/resources/app-icon@2x.png --out "$icons/icon_${size}x${size}.png" > /dev/null
  sips -z $((size * 2)) $((size * 2)) ide/overlay/crates/zed/resources/app-icon@2x.png --out "$icons/icon_${size}x${size}@2x.png" > /dev/null
done
iconutil -c icns "$icons" -o "$app/Resources/GrandPhysics.icns"
cp LICENSE NOTICE.md ide/LICENSE-GPL "$app/Resources/"

cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>GrandPhysics</string>
  <key>CFBundleDisplayName</key><string>GrandPhysics</string>
  <key>CFBundleIdentifier</key><string>id.gaussian.GrandPhysics</string>
  <key>CFBundleExecutable</key><string>grandphysics</string>
  <key>CFBundleIconFile</key><string>GrandPhysics</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>10.15.7</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.education</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Info.plist"
codesign --force --deep --sign - dist/GrandPhysics.app
codesign --verify --deep --strict dist/GrandPhysics.app
ditto -c -k --keepParent dist/GrandPhysics.app "dist/GrandPhysics-macos-$(uname -m).zip"
ls -lh dist/*.zip
