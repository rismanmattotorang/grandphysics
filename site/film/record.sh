#!/usr/bin/env bash
# Records the two shots of the IDE for the film, without a screen: site/film/record.sh IDE PROJECT OUT
#   IDE      the program grandphysics, with the local model MiniCPM5 2B already downloaded
#   PROJECT  a clean clone of this repository with lean/ built and PhysLib in repos/
#   OUT      gets ide.mp4 (the proof and a careless integrator) and ask.mp4 (a question to the assistant)
# Needs Xvfb, openbox, xdotool, ffmpeg and a Lean toolchain in PATH. Nothing else should run, or the picture stutters.
set -euo pipefail
ide=$(realpath "$1"); project=$(realpath "$2"); out=$(realpath "$3")
export DISPLAY=:77 ZED_ALLOW_EMULATED_GPU=1 ZED_ALLOW_ROOT=true
data=$(mktemp -d); mkdir -p "$data/config"
cat > "$data/config/settings.json" <<'S'
{"session":{"trust_all_worktrees":true},"theme":"One Dark","ui_font_size":18,"buffer_font_size":17,
 "git":{"inline_blame":{"enabled":false}},"project_panel":{"starts_open":false}}
S
Xvfb :77 -screen 0 1920x912x24 > /dev/null 2>&1 & screen=$!
sleep 1; openbox > /dev/null 2>&1 &
app=""
trap 'kill $app $screen 2> /dev/null || true; rm -rf "$data"' EXIT

start() {
  rm -rf "$data/db"
  "$ide" --user-data-dir "$data" "$@" > "$data/log" 2>&1 & app=$!
  timeout 60 xdotool search --sync --onlyvisible --class GrandPhysics > /dev/null
  sleep 8; xdotool key F11; sleep 4
}
run() { xdotool key ctrl+shift+p; sleep 1.5; xdotool type --delay 25 "$1"; sleep 1.5; xdotool key Return; sleep 5; }
click() { xdotool mousemove "$1" "$2" click 1; sleep 1; }
glide() { for i in $(seq 40); do xdotool mousemove $(($1 + ($3 - $1) * i / 40)) $(($2 + ($4 - $2) * i / 40)); sleep 0.025; done; }
film() { ffmpeg -y -loglevel error -f x11grab -framerate 30 -video_size 1920x912 -i :77 -t "$2" -c:v libx264 -preset ultrafast -crf 12 "$1" & camera=$!; }

start "$project/lean" "$project/lean/GrandPhysics/Integrators.lean:41:38"
run "stage: open to the side"; run "goals"
click 860 565; xdotool mousemove 1240 600
film "$out/ide.mp4" 13.6
sleep 4.9; glide 1240 600 1020 869; xdotool click 1; sleep 1.5; glide 1020 869 1300 590
wait $camera; kill $app; sleep 1

start "$project"
run "stage: open"; run "agent: new thread"
click 912 112; click 1030 190; click 300 140; xdotool mousemove 560 620; sleep 1
film "$data/whole.mp4" 50
sleep 1; xdotool type --delay 45 "How long does a pendulum of 2 m take for one swing?"; sleep 0.6; xdotool key Return
wait $camera
# The wait for the answer, 15 seconds here, runs at eight times the speed. The film says so. Then the camera moves closer to the answer.
ffmpeg -y -loglevel error -i "$data/whole.mp4" -filter_complex "[0:v]fps=30,split=4[a][b][c][d];[a]trim=0.6:4.6,setpts=PTS-STARTPTS[x];[b]trim=4.6:19.4,setpts=(PTS-STARTPTS)/8[y];[c]trim=19.4:20.8,setpts=PTS-STARTPTS[z];[d]trim=20.8:28.8,setpts=PTS-STARTPTS,crop=1120:532:0:30,scale=1920:912[w];[x][y][z][w]concat=n=4:v=1,fps=30" -c:v libx264 -preset veryfast -crf 12 "$out/ask.mp4"
