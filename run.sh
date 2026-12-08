#!/usr/bin/env bash
# Launch BootCrate without a manual build step.
#
# - If a release binary already exists, it is launched directly.
# - Otherwise Cargo builds it first (incremental).
# - Use `./run.sh --rebuild` to force a fresh release build.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

BIN="target/release/bootcrate"
REBUILD=0
ARGS=()
for arg in "$@"; do
    if [ "$arg" = "--rebuild" ]; then
        REBUILD=1
    else
        ARGS+=("$arg")
    fi
done

if [ "$REBUILD" -eq 0 ] && [ -x "$BIN" ]; then
    exec "$BIN" "${ARGS[@]}"
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo "Cargo introuvable. Installez Rust depuis https://rustup.rs/ ou utilisez un binaire déjà compilé." >&2
    exit 1
fi

exec cargo run --release -- "${ARGS[@]}"
