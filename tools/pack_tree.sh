#!/bin/bash
# tools/pack_tree.sh <folder>: gathers the assets a build ships with, as <folder>/tree/assets.
# <folder>/assets holds the pictures packed for the graphics card (made by tools/tex_pipeline). They
# go over the source's own, and what the game never opens stays out: the JPEG sets that were packed,
# the scanned walls no material uses, and the shapes that are already inside the exe.
set -e
S=$(cd "$(dirname "$0")/.." && pwd); P=$(cd "${1:?which folder?}" && pwd); T=$P/tree/assets
[ -d "$P/assets" ] || { echo "no packed pictures in $P/assets"; exit 1; }
# A packed model older than the source's is a leftover: pack it again first.
old=$(cd "$P/assets"; find . -name '*.glb' | while read -r f; do [ "$S/assets/$f" -nt "$f" ] && echo "$f"; done; true)
[ -z "$old" ] || { echo "packed before their sources changed:"; echo "$old"; exit 1; }
rm -rf "$P/tree" && mkdir -p "$P/tree"
cp -rl "$S/assets" "$T" 2>/dev/null || { rm -rf "$T"; cp -r "$S/assets" "$T"; }
cp -r --remove-destination "$P/assets/." "$T/"
(cd "$P/assets"; find . -name '*diff.ktx2') | while read -r f; do b=$T/${f%diff.ktx2}; rm -f "${b}diff.jpg" "${b}nor.jpg" "${b}arm.jpg" "${b}alpha.jpg"; done
# Pictures that several guns share: the packed ones do.
(cd "$P/assets"; find . -path '*/tex/*.ktx2') | while read -r f; do rm -f "$T/${f%.ktx2}".{jpg,png}; done
# 4K walls: the ones named in surface.rs and terrain_mat.rs, and no others.
used=$( (grep -o 'set("[A-Za-z0-9_]*"' "$S/src/surface.rs" | cut -d'"' -f2; grep -o 'textures/pbr/[A-Za-z0-9_]*' "$S/src/terrain_mat.rs" | cut -d/ -f3) | sort -u)
for id in $used; do [ -f "$T/textures/pbr/$id/albedo.ktx2" ] || { echo "missing $id"; exit 1; }; done
for d in "$T"/textures/pbr/*/; do id=$(basename "$d"); echo "$used" | grep -qx "$id" || rm -r "$d"; done
rm -f "$T"/textures/pbr/{contact_sheet.jpg,manifest.json,README.md}
# The ones with no relief are for sheds: 2K is plenty. (Copied first: the source's own stay 4K.)
for id in $(grep -o 'set("[A-Za-z0-9_]*", [0-9.]*, 0\.0)' "$S/src/surface.rs" | cut -d'"' -f2); do python3 "$S/tools/ktx_half.py" "$T/textures/pbr/$id"/*.ktx2; done
# One bare concrete that a few blocks have, to make room for the new guns and finds: 2K over three metres.
python3 "$S/tools/ktx_half.py" "$T"/textures/pbr/concrete_layers/*.ktx2
# Boulders: 2K as well.
python3 "$S/tools/ktx_half.py" "$T"/models/rock_moss_set_0?/*.ktx2
# How rough and how shiny a thing is needs half the pixels its colour and its shape do. (Guns keep
# theirs: they're a hand's breadth from your eye.)
python3 "$S/tools/ktx_half.py" --to 1024 "$T"/textures/pbr/*/orm.ktx2 "$T"/vehicles/*/orm.ktx2 "$T"/models/*/arm.ktx2 | grep -c halved
find "$T/models" \( -name '*.bin' -o -name '*.gltf' \) -delete
rm -rf "$T/voices/.cache"; find "$T" -name .gitignore -delete
du -sm "$T" "$T"/* | sort -n
