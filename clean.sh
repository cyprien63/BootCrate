#!/usr/bin/env bash
# Reset BootCrate to a fresh-install state.
#
# By default this removes the application data only: profiles, settings,
# downloaded installers and generated wallpaper cache. The next launch starts
# with zero profiles and shows the first-run tutorial again.
#
#   ./clean.sh          ask for confirmation, then remove app data
#   ./clean.sh --yes    remove app data without asking
#   ./clean.sh --build  also remove build/packaging output (target/, dist/, …)
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

ASSUME_YES=0
CLEAN_BUILD=0
for arg in "$@"; do
    case "$arg" in
        -y|--yes) ASSUME_YES=1 ;;
        -b|--build|--all) CLEAN_BUILD=1 ;;
        -h|--help)
            sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "Option inconnue : $arg" >&2
            echo "Utilisation : ./clean.sh [--yes] [--build]" >&2
            exit 2
            ;;
    esac
done

# Resolve every location the app may use, depending on the OS / environment.
DATA_DIRS=()
add_dir() {
    local dir="$1"
    [ -n "$dir" ] || return 0
    for existing in "${DATA_DIRS[@]:-}"; do
        [ "$existing" = "$dir" ] && return 0
    done
    DATA_DIRS+=("$dir")
}

# Linux / BSD
add_dir "${XDG_CONFIG_HOME:-$HOME/.config}/BootCrate"
add_dir "${XDG_CACHE_HOME:-$HOME/.cache}/BootCrate"

# macOS (dirs crate conventions)
add_dir "$HOME/Library/Application Support/BootCrate"
add_dir "$HOME/Library/Caches/BootCrate"

# Windows when run from Git Bash / MSYS2 / WSL with those variables set
if [ -n "${APPDATA:-}" ]; then
    add_dir "$APPDATA/BootCrate"
fi
if [ -n "${LOCALAPPDATA:-}" ]; then
    add_dir "$LOCALAPPDATA/BootCrate"
fi

FOUND=()
for dir in "${DATA_DIRS[@]}"; do
    [ -e "$dir" ] && FOUND+=("$dir")
done

echo "BootCrate — réinitialisation complète"
echo
if [ "${#FOUND[@]}" -eq 0 ]; then
    echo "Aucune donnée BootCrate trouvée (déjà propre)."
else
    echo "Seront supprimés :"
    for dir in "${FOUND[@]}"; do
        echo "  • $dir"
    done
fi
if [ "$CLEAN_BUILD" -eq 1 ]; then
    echo "Sorties de compilation :"
    echo "  • target/  dist/  packaging/linux/AppDir/"
    echo "  • packaging/linux/*.AppImage  packaging/windows/Harvested.wxs"
fi
echo

if [ "${#FOUND[@]}" -eq 0 ] && [ "$CLEAN_BUILD" -eq 0 ]; then
    exit 0
fi

if [ "$ASSUME_YES" -eq 0 ]; then
    if [ ! -t 0 ]; then
        echo "Confirmation impossible hors terminal. Relancez avec --yes." >&2
        exit 1
    fi
    read -r -p "Tout supprimer ? Les profils seront perdus. [o/N] " answer
    case "$answer" in
        o|O|oui|Oui|y|Y|yes|Yes) ;;
        *) echo "Annulé."; exit 1 ;;
    esac
fi

for dir in "${FOUND[@]}"; do
    rm -rf -- "$dir"
    echo "✓ supprimé : $dir"
done

if [ "$CLEAN_BUILD" -eq 1 ]; then
    rm -rf -- target dist packaging/linux/AppDir
    rm -f -- packaging/linux/*.AppImage packaging/windows/Harvested.wxs
    echo "✓ sorties de compilation supprimées"
fi

echo
echo "Terminé. Au prochain lancement, BootCrate démarre sans profil et affiche le tutoriel."
