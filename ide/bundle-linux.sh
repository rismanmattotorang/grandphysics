#!/usr/bin/env bash
# Packs a built IDE into dist/GrandPhysics-linux-<arch>.tar.gz, on Linux.
# Usage: ide/bundle-linux.sh path/to/grandphysics
# The archive holds one folder that runs in place. Its install.sh adds a menu entry for the current user.
set -euo pipefail
binary=$(realpath "$1")
cd "$(dirname "$0")/.."
app=dist/GrandPhysics
rm -rf "$app"
mkdir -p "$app/bin" "$app/share/applications"
install -m 755 "$binary" "$app/bin/grandphysics"
strip --strip-unneeded "$app/bin/grandphysics"
cp LICENSE NOTICE.md ide/LICENSE-GPL "$app/"

icons=ide/overlay/crates/zed/resources
install -Dm 644 "$icons/app-icon.png" "$app/share/icons/hicolor/512x512/apps/grandphysics.png"
install -Dm 644 "$icons/app-icon@2x.png" "$app/share/icons/hicolor/1024x1024/apps/grandphysics.png"

# The file name has to be the window's application id, or the desktop shows no icon.
id=id.gaussian.GrandPhysics
case $(cat zed/crates/zed/RELEASE_CHANNEL) in dev) id+=-Dev ;; nightly) id+=-Nightly ;; preview) id+=-Preview ;; esac
cat > "$app/share/applications/$id.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=GrandPhysics
GenericName=Physics IDE
Comment=Relearn physics from Lean definitions, in motion
Exec=grandphysics %F
Icon=grandphysics
Terminal=false
StartupNotify=true
StartupWMClass=$id
Categories=Education;Science;Physics;Development;IDE;
MimeType=text/plain;application/json;
DESKTOP

cat > "$app/install.sh" <<'INSTALL'
#!/bin/sh
# Installs GrandPhysics for the current user, or removes it with: ./install.sh --remove
set -eu
here=$(cd "$(dirname "$0")" && pwd)
data=${XDG_DATA_HOME:-$HOME/.local/share}
app=$data/grandphysics-app
bin=$HOME/.local/bin
if [ "${1:-}" = --remove ]; then
  rm -rf "$app" "$bin/grandphysics" "$data"/applications/id.gaussian.GrandPhysics*.desktop "$data"/icons/hicolor/*/apps/grandphysics.png
  echo "GrandPhysics is removed. Your settings stay in ~/.config and your files are untouched."
  exit
fi
mkdir -p "$app" "$bin" "$data/applications" "$data/icons"
cp -R "$here/." "$app/"
ln -sf "$app/bin/grandphysics" "$bin/grandphysics"
cp -R "$here/share/icons/." "$data/icons/"
for f in "$here"/share/applications/*.desktop; do
  sed "s|^Exec=grandphysics|Exec=\"$app/bin/grandphysics\"|" "$f" > "$data/applications/$(basename "$f")"
done
echo "Installed. Start it from the menu, or as $bin/grandphysics"
INSTALL
chmod +x "$app/install.sh"

archive=dist/GrandPhysics-linux-$(uname -m).tar.gz
tar -czf "$archive" -C dist GrandPhysics
ls -lh "$archive"
