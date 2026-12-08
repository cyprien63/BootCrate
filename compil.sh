#!/usr/bin/env bash
# Build the Linux release binary, the .deb package and (when possible) the
# AppImage. Everything lands in dist/.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

if ! command -v cargo >/dev/null 2>&1; then
    echo "Cargo introuvable. Installez Rust depuis https://rustup.rs/." >&2
    exit 1
fi

echo "▶ cargo build --release"
cargo build --release

echo "▶ packaging Linux (deb + AppImage)"
bash packaging/linux/package.sh

echo
echo "Artefacts dans dist/ :"
ls -lh dist 2>/dev/null || true
