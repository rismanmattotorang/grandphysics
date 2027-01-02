#!/usr/bin/env bash
# Starts a packed IDE on an X display without a graphics card, opens the Stage from the command palette and takes a picture.
# Usage: xvfb-run -a -s "-screen 0 1440x900x24" ide/open-stage-linux.sh path/to/grandphysics picture.png
set -euo pipefail
export ZED_ALLOW_EMULATED_GPU=1
data=$(mktemp -d)
mkdir -p "$data/config"
echo '{"session":{"trust_all_worktrees":true}}' > "$data/config/settings.json"
openbox > /dev/null 2>&1 &
"$1" --user-data-dir "$data" examples/spring-pendulum.gpscene.json > "$data/log" 2>&1 &
app=$!
trap 'cat "$data/log" "$data"/logs/GrandPhysics.log' EXIT
window=$(timeout 60 xdotool search --sync --onlyvisible --class GrandPhysics | head -1)
# A window that has drawn its text has many shades. An empty one has the few of its frame.
drawn() { import -window "$window" "$data/seen.png" && [ "$(identify -format %k "$data/seen.png")" -gt 100 ]; }
for _ in $(seq 30); do drawn && break; sleep 2; done
drawn || { echo "The window stayed empty."; import -window root "$2"; exit 1; }
sleep 5
xdotool windowactivate --sync "$window" key ctrl+shift+p
sleep 2
xdotool type --delay 30 "stage: open to the side"
sleep 2
xdotool key Return
sleep 8
import -window root "$2"
kill $app   # fails when the application has stopped by itself
