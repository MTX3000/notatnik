#!/usr/bin/env bash
# Buduje paczkę Arch / CachyOS (.pkg.tar.zst) do katalogu dist/.
set -euo pipefail

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$RAIZ"

WERSJA="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)"
ARCH="$(uname -m)"

if [[ ! -x target/release/notatnik || ! -x target/release/notatnik-gui ]]; then
    cargo build --release --bins
fi

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

cp target/release/notatnik target/release/notatnik-gui "$TMP/"
cp assets/notatnik.png "$TMP/"
if [[ -f LICENSE ]]; then
    cp LICENSE "$TMP/"
fi
sed 's|@BIN@|/usr/bin|g' packaging/linux/notatnik.desktop > "$TMP/notatnik.desktop"

cat > "$TMP/PKGBUILD" <<EOF
pkgname=notatnik
pkgver=${WERSJA}
pkgrel=1
pkgdesc="Minimalistyczny notatnik w Ruście (GUI iced + CLI)"
arch=('${ARCH}')
url="https://github.com/MTX3000/notatnik"
license=('custom')
depends=('gcc-libs' 'glibc' 'libxkbcommon')
optdepends=(
    'vulkan-icd-loader: akceleracja GPU przez Vulkan'
    'wayland: obsługa sesji Wayland'
    'libx11: obsługa sesji X11'
)
options=('!debug' '!strip')

package() {
    install -Dm755 "\$startdir/notatnik" "\$pkgdir/usr/bin/notatnik"
    install -Dm755 "\$startdir/notatnik-gui" "\$pkgdir/usr/bin/notatnik-gui"
    install -Dm644 "\$startdir/notatnik.png" "\$pkgdir/usr/share/icons/hicolor/512x512/apps/notatnik.png"
    install -Dm644 "\$startdir/notatnik.desktop" "\$pkgdir/usr/share/applications/notatnik.desktop"
    if [[ -f "\$startdir/LICENSE" ]]; then
        install -Dm644 "\$startdir/LICENSE" "\$pkgdir/usr/share/licenses/notatnik/LICENSE"
    fi
}
EOF

mkdir -p "$RAIZ/dist"
(cd "$TMP" && PKGDEST="$RAIZ/dist" makepkg -f)
echo "Gotowe: dist/notatnik-${WERSJA}-1-${ARCH}.pkg.tar.zst"
