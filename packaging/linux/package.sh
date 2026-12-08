#!/usr/bin/env bash
# Build Linux distributables: a .deb package and, when the tooling is available,
# a portable AppImage. Outputs are written to dist/.
set -euo pipefail

ROOT="$(cd "$(dirname "$(readlink -f "$0")")/../.." && pwd)"
cd "$ROOT"

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
VERSION="${VERSION:-0.1.0}"
MACHINE="$(uname -m)"
case "$MACHINE" in
    x86_64|amd64) DEB_ARCH="amd64"; APPIMAGE_ARCH="x86_64" ;;
    aarch64|arm64) DEB_ARCH="arm64"; APPIMAGE_ARCH="aarch64" ;;
    *) DEB_ARCH="$MACHINE"; APPIMAGE_ARCH="$MACHINE" ;;
esac

BIN="$ROOT/target/release/bootcrate"
DIST="$ROOT/dist"
mkdir -p "$DIST"

if [ ! -x "$BIN" ]; then
    echo "Binaire release absent: $BIN" >&2
    echo "Lancez d'abord: cargo build --release" >&2
    exit 1
fi

# ---------------------------------------------------------------------------
# .deb
# ---------------------------------------------------------------------------
echo "▶ Construction du paquet .deb (${DEB_ARCH})"
DEBROOT="$(mktemp -d)"
trap 'rm -rf "$DEBROOT"' EXIT

mkdir -p "$DEBROOT/DEBIAN" \
         "$DEBROOT/usr/bin" \
         "$DEBROOT/usr/share/applications" \
         "$DEBROOT/usr/share/icons/hicolor/256x256/apps" \
         "$DEBROOT/usr/share/doc/bootcrate"

install -m 0755 "$BIN" "$DEBROOT/usr/bin/bootcrate"
install -m 0644 "$ROOT/packaging/linux/bootcrate.desktop" \
    "$DEBROOT/usr/share/applications/bootcrate.desktop"
install -m 0644 "$ROOT/assets/bootcrate-256.png" \
    "$DEBROOT/usr/share/icons/hicolor/256x256/apps/bootcrate.png"
install -m 0644 "$ROOT/LICENSE" "$DEBROOT/usr/share/doc/bootcrate/copyright"

INSTALLED_SIZE="$(du -sk "$DEBROOT/usr" | cut -f1)"
cat > "$DEBROOT/DEBIAN/control" <<EOF
Package: bootcrate
Version: $VERSION
Section: utils
Priority: optional
Architecture: $DEB_ARCH
Installed-Size: $INSTALLED_SIZE
Maintainer: BootCrate contributors <noreply@localhost>
Depends: libc6, libgcc-s1, libx11-6, libxcb1, libxkbcommon0, libgl1, libwayland-client0
Recommends: xdg-utils
Homepage: https://github.com/cyprien63/BootCrate
Description: Native provisioning and offline restore tool
 BootCrate captures a Windows or Linux machine configuration
 (packages, installers, dotfiles, wallpapers, themes) and replays it
 on a fresh machine. It can bundle every installer for fully offline
 restores and optionally encrypt archives with a password.
EOF

DEB_PATH="$DIST/bootcrate_${VERSION}_${DEB_ARCH}.deb"
dpkg-deb --build --root-owner-group "$DEBROOT" "$DEB_PATH" >/dev/null
echo "  ✓ $DEB_PATH"

# ---------------------------------------------------------------------------
# AppImage
# ---------------------------------------------------------------------------
echo "▶ Construction de l'AppImage (${APPIMAGE_ARCH})"
APPDIR="$ROOT/packaging/linux/AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/256x256/apps"

install -m 0755 "$BIN" "$APPDIR/usr/bin/bootcrate"
install -m 0644 "$ROOT/packaging/linux/bootcrate.desktop" \
    "$APPDIR/usr/share/applications/bootcrate.desktop"
install -m 0644 "$ROOT/assets/bootcrate-256.png" \
    "$APPDIR/usr/share/icons/hicolor/256x256/apps/bootcrate.png"
install -m 0644 "$ROOT/packaging/linux/bootcrate.desktop" "$APPDIR/bootcrate.desktop"
install -m 0644 "$ROOT/assets/bootcrate-256.png" "$APPDIR/bootcrate.png"
install -m 0755 "$ROOT/packaging/linux/AppRun" "$APPDIR/AppRun"

TOOL="$ROOT/packaging/linux/appimagetool"
if [ ! -x "$TOOL" ]; then
    echo "  téléchargement de appimagetool…"
    if curl -fL --retry 2 --connect-timeout 20 \
        -o "$TOOL" \
        "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${APPIMAGE_ARCH}.AppImage"; then
        chmod +x "$TOOL"
    else
        rm -f "$TOOL"
    fi
fi

if [ -x "$TOOL" ]; then
    APPIMAGE_PATH="$DIST/BootCrate-${VERSION}-${APPIMAGE_ARCH}.AppImage"
    if ARCH="$APPIMAGE_ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" "$APPDIR" "$APPIMAGE_PATH" >/dev/null 2>&1; then
        chmod +x "$APPIMAGE_PATH"
        echo "  ✓ $APPIMAGE_PATH"
    else
        echo "  ⚠ appimagetool a échoué; le .deb reste disponible." >&2
    fi
else
    echo "  ⚠ appimagetool indisponible (pas de réseau ?); le .deb reste disponible." >&2
fi

# Portable tarball is handy for machines without dpkg.
TAR_PATH="$DIST/BootCrate-${VERSION}-linux-${MACHINE}.tar.gz"
tar -czf "$TAR_PATH" -C "$ROOT/target/release" bootcrate
echo "  ✓ $TAR_PATH"
