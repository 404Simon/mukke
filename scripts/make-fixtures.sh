#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
fixtures="$root/crates/mukke-server/fixtures"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

rm -rf "$fixtures"
first="$fixtures/The Testers/First Light (2024)"
second="$fixtures/The Testers/Second Wind (2025)"
mkdir -p "$first" "$second"

tone() {
  local frequency=$1
  shift
  ffmpeg -hide_banner -loglevel error -y -f lavfi -i "sine=frequency=$frequency:duration=2" "$@"
}

tone 440 -c:a libmp3lame -b:a 64k \
  -metadata title="Morning" -metadata artist="The Testers" -metadata album_artist="The Testers" \
  -metadata album="First Light" -metadata date="2024" -metadata track="1" -metadata disc="1" \
  -metadata genre="Test" "$first/01 - Morning.mp3"

tone 550 -c:a flac -compression_level 8 \
  -metadata title="Noon" -metadata artist="The Testers" -metadata album_artist="The Testers" \
  -metadata album="First Light" -metadata date="2024" -metadata track="2" -metadata disc="1" \
  -metadata genre="Test" "$first/02 - Noon.flac"

tone 660 -c:a libopus -b:a 32k -f opus \
  -metadata title="Evening" -metadata artist="The Testers" -metadata album_artist="The Testers" \
  -metadata album="First Light" -metadata date="2024" -metadata track="3" -metadata disc="1" \
  -metadata genre="Test" "$first/03 - Evening.opus"

tone 330 -c:a aac -b:a 64k \
  -metadata title="Dawn" -metadata artist="The Testers" -metadata album_artist="The Testers" \
  -metadata album="Second Wind" -metadata date="2025" -metadata track="1" -metadata disc="1" \
  -metadata genre="Test" "$second/1-01 - Dawn.m4a"

tone 370 -c:a aac -b:a 64k \
  -metadata title="Dusk" -metadata artist="The Testers" -metadata album_artist="The Testers" \
  -metadata album="Second Wind" -metadata date="2025" -metadata track="1" -metadata disc="2" \
  -metadata genre="Test" "$second/2-01 - Dusk.m4a"

ffmpeg -hide_banner -loglevel error -y -f lavfi -i "color=c=0x334155:s=128x128" -frames:v 1 "$work/cover.png"

tone 410 -c:a libmp3lame -b:a 64k -metadata title="Night" -metadata artist="The Testers" \
  -metadata album_artist="The Testers" -metadata album="Second Wind" -metadata date="2025" \
  -metadata track="3" -metadata disc="1" -metadata genre="Test" "$work/night.mp3"

ffmpeg -hide_banner -loglevel error -y -i "$work/night.mp3" -i "$work/cover.png" \
  -map 0:a -map 1:v -c:a copy -c:v mjpeg -disposition:v attached_pic \
  -id3v2_version 3 -metadata:s:v title="Cover" -metadata:s:v comment="Cover (front)" \
  "$second/03 - Night.mp3"

cat > "$second/03 - Night.lrc" <<'LRC'
[00:00.00]Night falls
[00:01.00]Over the testers
LRC

find "$fixtures" -type f -printf '%P\n' | sort
printf 'total bytes: %s\n' "$(find "$fixtures" -type f -printf '%s\n' | awk '{sum += $1} END {print sum}')"
