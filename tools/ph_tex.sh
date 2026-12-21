#!/bin/bash
# Fetch Poly Haven (CC0) 1k texture sets into assets/textures/<id>/{diff,nor,arm}.jpg.
# Usage: tools/ph_tex.sh id [id ...]   (credit each new set in assets/textures/CREDITS.md)
set -e
cd "$(dirname "$0")/../assets/textures"
for id in "$@"; do
  [ -f "$id/arm.jpg" ] && { echo "have $id"; continue; }
  mkdir -p "$id"
  json=$(curl -sf "https://api.polyhaven.com/files/$id")
  for pair in "Diffuse:diff" "nor_gl:nor" "arm:arm"; do
    key=${pair%%:*}; out=${pair##*:}
    url=$(printf '%s' "$json" | python3 -c "import json,sys; print(json.load(sys.stdin)['$key']['1k']['jpg']['url'])")
    curl -sf -o "$id/$out.jpg" "$url"
  done
  echo "got $id"
done
