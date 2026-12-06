#!/usr/bin/env bash
# Nova build helper. Usage: ./build.sh deps | linux | windows | appimage
set -euo pipefail
cd "$(dirname "$0")"
case "${1:-}" in
deps)
  if command -v dnf >/dev/null; then sudo dnf install -y gcc pkgconf-pkg-config webkit2gtk4.1-devel gtk3-devel libsoup3-devel xdotool-devel openssl-devel
  elif command -v pacman >/dev/null; then sudo pacman -S --needed --noconfirm base-devel webkit2gtk-4.1 gtk3 libsoup3 xdotool openssl
  else echo "Install: webkit2gtk-4.1, gtk3, libsoup3, xdotool dev packages"; fi
  rustup target add x86_64-pc-windows-gnu || true
  ;;
linux)
  cargo build --release
  echo "Binary: target/release/nova"
  ;;
windows)
  # Needs: mingw-w64 (Fedora: sudo dnf install mingw64-gcc | Arch: sudo pacman -S mingw-w64-gcc)
  cargo build --release --target x86_64-pc-windows-gnu
  echo "EXE: target/x86_64-pc-windows-gnu/release/nova.exe  (needs Microsoft WebView2 runtime, preinstalled on Win 10/11)"
  ;;
appimage)
  cargo build --release
  rm -rf AppDir && mkdir -p AppDir/usr/bin
  cp target/release/nova AppDir/usr/bin/nova
  cp ui/logo.png AppDir/nova.png
  cat > AppDir/nova.desktop <<EOF
[Desktop Entry]
Type=Application
Name=Nova
Exec=nova
Icon=nova
Categories=Network;WebBrowser;
EOF
  printf '#!/bin/sh\nexport GDK_BACKEND=x11\nexec "$(dirname "$0")/usr/bin/nova" "$@"\n' > AppDir/AppRun && chmod +x AppDir/AppRun
  # Bundling webkit2gtk is heavy; linuxdeploy's gtk plugin does it:
  # https://github.com/linuxdeploy/linuxdeploy  +  linuxdeploy-plugin-gtk
  if command -v linuxdeploy >/dev/null; then
    DEPLOY_GTK_VERSION=3 linuxdeploy --appdir AppDir --plugin gtk --output appimage
  else
    wget -nc https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
    wget -nc https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh
    chmod +x linuxdeploy-x86_64.AppImage linuxdeploy-plugin-gtk.sh
    DEPLOY_GTK_VERSION=3 ./linuxdeploy-x86_64.AppImage --appdir AppDir --plugin gtk --output appimage
  fi
  ;;
*) echo "usage: $0 deps|linux|windows|appimage"; exit 1;;
esac
