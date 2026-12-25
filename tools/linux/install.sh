#!/bin/sh
# Installs Escape from Redmarch for whoever runs it: no root needed.
#   ./install.sh            puts it in ~/.local/share/EscapeFromRedmarch, with an entry in the menu
#   ./install.sh <folder>   puts it there instead
#   ./install.sh --remove   takes the menu entry away, and says where the game is
# Run it again for a new build: saves stay. The game's own files are the same ones Windows gets, so
# they come from that zip. Everything downloaded is checked against the release's SHA256.txt.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
from=${REDMARCH_SOURCE:-https://github.com/rickdastardly/Escape-from-Redmarch/releases/latest/download}
share=${XDG_DATA_HOME:-$HOME/.local/share}
entry=$share/applications/escape-from-redmarch.desktop
to=$share/EscapeFromRedmarch
say() { printf '%s\n' "$*"; }
stop() { say "$*" >&2; exit 1; }

case ${1:-} in
  --remove) rm -f "$entry"; say "Off the menu. The game and your saves are in $to: delete that folder to be rid of them."; exit 0 ;;
  -*) stop "Usage: ./install.sh [folder | --remove]" ;;
  ?*) mkdir -p "$1"; to=$(cd "$1" && pwd) ;;
esac
[ "$(uname -m)" = x86_64 ] || stop "This is for 64-bit Intel and AMD computers."
for need in curl unzip sha256sum; do command -v $need > /dev/null || stop "It needs $need. Install that first, then run this again."; done

mkdir -p "$to"; tmp=$to/.download; mkdir -p "$tmp"
say "Fetching the game (2 GB) into $to"
curl -fsSL -o "$tmp/SHA256.txt" "$from/SHA256.txt"
sum() { grep " [* ]*$1\$" "$tmp/SHA256.txt" | cut -d' ' -f1; }
want=$(sum EscapeFromRedmarch-Windows.zip); [ -n "$want" ] || stop "The release has no checksum for the game. Try again later."
if ! printf '%s  %s\n' "$want" "$tmp/game.zip" | sha256sum -c --status 2> /dev/null; then
  # (Carries on from where a broken download stopped.)
  curl -fL --retry 5 -C - -o "$tmp/game.zip" "$from/EscapeFromRedmarch-Windows.zip" || true
  printf '%s  %s\n' "$want" "$tmp/game.zip" | sha256sum -c --status || { rm -f "$tmp/game.zip"; stop "The download didn't arrive whole. Run this again."; }
fi
say "Unpacking"
rm -rf "$tmp/new"; unzip -q "$tmp/game.zip" -d "$tmp/new"
new=$tmp/new/EscapeFromRedmarch; [ -d "$new/assets" ] || stop "That isn't the game: nothing has been changed."
for f in assets licenses CREDITS.md PATCH_NOTES.md; do rm -rf "${to:?}/$f"; mv "$new/$f" "$to/$f"; done
cp "$here/EscapeFromRedmarch" "$to/EscapeFromRedmarch.new"; chmod +x "$to/EscapeFromRedmarch.new"; mv "$to/EscapeFromRedmarch.new" "$to/EscapeFromRedmarch"
cp "$here/icon.png" "$to/icon.png"
rm -rf "$tmp"
mkdir -p "$(dirname "$entry")"
cat > "$entry" <<D
[Desktop Entry]
Type=Application
Name=Escape from Redmarch
Comment=Survive, build and hold your ground
Exec="$to/EscapeFromRedmarch"
Path=$to
Icon=$to/icon.png
Categories=Game;
D
say "Done. It's in your applications menu, or run: $to/EscapeFromRedmarch"
