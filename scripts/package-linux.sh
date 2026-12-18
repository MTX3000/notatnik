#!/usr/bin/env bash
# Buduje wersję release i pakuje ją do dist/notatnik-<wersja>-linux-<arch>.tar.gz
# (binaria + plik .desktop + ikona + skrypt instalacyjny).
set -euo pipefail

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$RAIZ"

WERSJA="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
ARCH="$(uname -m)"
NAZWA="notatnik-${WERSJA}-linux-${ARCH}"
KATALOG="dist/$NAZWA"

cargo build --release --bins

rm -rf "$KATALOG"
mkdir -p "$KATALOG"
cp target/release/notatnik target/release/notatnik-gui "$KATALOG/"
cp packaging/linux/notatnik.desktop packaging/linux/install.sh "$KATALOG/"
cp assets/notatnik.png README.md "$KATALOG/"
if [[ -f LICENSE ]]; then
    cp LICENSE "$KATALOG/"
fi

tar -C dist -czf "dist/$NAZWA.tar.gz" "$NAZWA"
echo "Gotowe: dist/$NAZWA.tar.gz"
