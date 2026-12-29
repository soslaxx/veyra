#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
app="$PWD/target/linux-appimage/Veyra.AppDir"
mkdir -p "$app"
tar xzf dist/Veyra-linux-x86_64-debug.tar.gz -C "$app"
cp assets/veyra.png "$app/veyra.png"
sed 's|^Exec=.*|Exec=veyra|' packaging/linux/veyra.desktop > "$app/veyra.desktop"
ln -sf usr/bin/veyra "$app/AppRun"
ARCH=x86_64 appimagetool "$app" dist/Veyra-x86_64.AppImage
