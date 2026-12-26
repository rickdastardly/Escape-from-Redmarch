#!/bin/bash
# tools/mac/pack.sh <the game> <folder with assets, notes and licences> <out folder>: puts the game
# together as a Mac app, and that on a disk image to drag it off. Runs on a Mac.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); game=$1; from=$2; out=$3
build=$(grep -o 'demo build [0-9.]*' "$here/../../PATCH_NOTES.md" | head -1 | grep -o '[0-9.]*$')
app="$out/Escape from Redmarch.app"
rm -rf "$app"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$out/icon.iconset"
cp "$game" "$app/Contents/MacOS/EscapeFromRedmarch"
for f in assets licenses CREDITS.md PATCH_NOTES.md; do cp -RL "$from/$f" "$app/Contents/Resources/"; done
for s in 16 32 128 256 512; do
  sips -z $s $s "$here/icon.png" --out "$out/icon.iconset/icon_${s}x$s.png" > /dev/null
  sips -z $((s*2)) $((s*2)) "$here/icon.png" --out "$out/icon.iconset/icon_${s}x$s@2x.png" > /dev/null
done
iconutil -c icns "$out/icon.iconset" -o "$app/Contents/Resources/icon.icns"
cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Escape from Redmarch</string>
  <key>CFBundleDisplayName</key><string>Escape from Redmarch</string>
  <key>CFBundleIdentifier</key><string>uk.co.gurista.redmarch</string>
  <key>CFBundleExecutable</key><string>EscapeFromRedmarch</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>$build</string>
  <key>CFBundleShortVersionString</key><string>$build</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.adventure-games</string>
  <key>LSSupportsGameMode</key><true/>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
plutil -lint "$app/Contents/Info.plist"
# (Signed by nobody in particular: Apple silicon won't run it with no signature at all.)
xattr -cr "$app"; codesign --force --sign - "$app"; codesign --verify --strict "$app"
if [ "${4:-}" != "app" ]; then
  tiffutil -cathidpicheck "$here/disk.png" "$here/disk@2x.png" -out "$out/disk.tiff"
  APP="$app" BACK="$out/disk.tiff" ICON="$app/Contents/Resources/icon.icns" dmgbuild -s "$here/disk.py" "Escape from Redmarch" "$out/EscapeFromRedmarch-Mac.dmg"
  hdiutil verify "$out/EscapeFromRedmarch-Mac.dmg"
  # (And everything has to have got onto it.)
  mkdir -p "$out/look"; hdiutil attach -quiet -nobrowse -readonly -mountpoint "$out/look" "$out/EscapeFromRedmarch-Mac.dmg"
  same=yes; diff -rq "$app" "$out/look/$(basename "$app")" || same=no
  hdiutil detach -quiet "$out/look" || hdiutil detach -force "$out/look"
  [ $same = yes ] || { echo "the disk image isn't the whole game"; exit 1; }
fi
