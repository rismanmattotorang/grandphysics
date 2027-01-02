#!/usr/bin/env bash
# Joins the shots and the sound: site/film/join.sh OUT
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); cd "$1"
shots="open title predict sweep ide ask map agents scenes end"
for s in $shots; do echo "file '$PWD/$s-shot.mp4'"; done > shots.txt
length=$(for s in $shots; do ffprobe -v error -show_entries format=duration -of csv=p=0 "$s-shot.mp4"; done | paste -sd+ | bc)
python3 "$here/score.py" score.wav "$length"
ffmpeg -y -loglevel error -f concat -safe 0 -i shots.txt -i score.wav -c:v libx264 -crf 21 -preset slow -pix_fmt yuv420p -c:a aac -b:a 128k -movflags +faststart -shortest film.mp4
echo "$length seconds"
