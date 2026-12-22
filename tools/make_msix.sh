#!/usr/bin/env bash
# Builds the Microsoft Store package (MSIX) from the unpacked Windows demo folder.
#
#   MSIX_NAME=... MSIX_PUBLISHER="CN=..." MSIX_PUBLISHER_DISPLAY_NAME=... MSIX_VERSION=1.0.16.0 \
#     tools/make_msix.sh /tmp/dist/EscapeFromRedmarch out/EscapeFromRedmarch.msix
#
# The three identity values come from Partner Center > the app > Product identity, and must
# match it exactly. The Store re-signs the package, so it isn't signed here. The last part of
# the version must be 0 for the Store. Needs makemsix (github.com/microsoft/msix-packaging,
# `./makelinux.sh --pack --skip-samples --skip-tests`, then .vs/bin/makemsix); set MAKEMSIX,
# or it uses the copy in tools/msix.
set -euo pipefail
src=${1:?game folder}; out=${2:?output .msix}
here=$(cd "$(dirname "$0")/.." && pwd)
makemsix=${MAKEMSIX:-/tmp/msixsrc/msix-packaging/.vs/bin/makemsix}
if [ ! -x "$makemsix" ]; then
    # A Linux build is kept in tools/msix; the project file store drops exec bits, so run a copy.
    bin=$(mktemp -d); cp "$here/tools/msix/makemsix" "$here/tools/msix/libmsix.so" "$bin/"; chmod +x "$bin/makemsix"
    export LD_LIBRARY_PATH="$bin${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"; makemsix="$bin/makemsix"
fi
stage=$(mktemp -d)
cp -r "$src"/. "$stage"/
rm -rf "$stage/logs" "$stage/saves" "$stage/screenshots"
cp -r "$here/packaging/msix/Images" "$stage/Images"
sed -e "s|@NAME@|${MSIX_NAME:?}|" -e "s|@PUBLISHER@|${MSIX_PUBLISHER:?}|" \
    -e "s|@PUBLISHER_DISPLAY_NAME@|${MSIX_PUBLISHER_DISPLAY_NAME:?}|" -e "s|@VERSION@|${MSIX_VERSION:-1.0.16.0}|" \
    "$here/packaging/msix/AppxManifest.xml.in" > "$stage/AppxManifest.xml"
rm -f "$out"
"$makemsix" pack -d "$stage" -p "$out"
rm -rf "$stage"
ls -la "$out"
