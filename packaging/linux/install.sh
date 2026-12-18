#!/usr/bin/env bash
# Instaluje Notatnik w katalogu użytkownika (bez sudo), tak aby pojawił się
# w menu aplikacji. Działa zarówno z paczki .tar.gz, jak i z repozytorium
# (po `cargo build --release`).
#
#   ./install.sh              instalacja
#   ./install.sh --uninstall  usunięcie (dane notatek zostają nietknięte)
set -euo pipefail

KATALOG="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"
BIN="$PREFIX/bin"
APLIKACJE="$PREFIX/share/applications"
IKONY="$PREFIX/share/icons/hicolor/512x512/apps"

odswiez_cache() {
  command -v update-desktop-database >/dev/null && update-desktop-database "$APLIKACJE" 2>/dev/null || true
  command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" 2>/dev/null || true
}

if [[ "${1:-}" == "--uninstall" ]]; then
  rm -f "$BIN/notatnik" "$BIN/notatnik-gui" "$APLIKACJE/notatnik.desktop" "$IKONY/notatnik.png"
  odswiez_cache
  echo "Usunięto Notatnik. Twoje notatki pozostały w: ${XDG_DATA_HOME:-$HOME/.local/share}/notatnik"
  exit 0
fi

# Szukamy plików obok skryptu (paczka) albo w drzewie repozytorium.
if [[ -x "$KATALOG/notatnik-gui" ]]; then
  ZRODLO_BIN="$KATALOG"
  ZRODLO_IKONA="$KATALOG/notatnik.png"
else
  RAIZ="$(cd "$KATALOG/../.." && pwd)"
  ZRODLO_BIN="$RAIZ/target/release"
  ZRODLO_IKONA="$RAIZ/assets/notatnik.png"
fi

for plik in notatnik notatnik-gui; do
  [[ -x "$ZRODLO_BIN/$plik" ]] || { echo "Brak pliku $ZRODLO_BIN/$plik — uruchom najpierw: cargo build --release" >&2; exit 1; }
done

install -Dm755 "$ZRODLO_BIN/notatnik-gui" "$BIN/notatnik-gui"
install -Dm755 "$ZRODLO_BIN/notatnik" "$BIN/notatnik"
install -Dm644 "$ZRODLO_IKONA" "$IKONY/notatnik.png"

mkdir -p "$APLIKACJE"
sed "s|@BIN@|$BIN|g" "$KATALOG/notatnik.desktop" > "$APLIKACJE/notatnik.desktop"
chmod 644 "$APLIKACJE/notatnik.desktop"

odswiez_cache

echo "Zainstalowano w $PREFIX:"
echo "  GUI:      $BIN/notatnik-gui   (oraz wpis „Notatnik” w menu aplikacji)"
echo "  Terminal: $BIN/notatnik"
case ":$PATH:" in
  *":$BIN:"*) ;;
  *) echo "Uwaga: $BIN nie jest w PATH — dodaj go, aby używać polecenia „notatnik” w terminalu." ;;
esac
