# Notatnik

Minimalistyczny notatnik napisany w Ruście: nowoczesne GUI ([iced](https://iced.rs)) oraz pełnoprawne CLI.
Notatki to zwykłe pliki JSON, z tagami, datą zapisu, wyszukiwarką i filtrowaniem po tagach.

## Funkcje

- Edytor wielolinijkowy, tytuł, tagi (`#praca, #dom`), data ostatniego zapisu, licznik słów
- Wyszukiwanie po tytule, treści i tagach; filtrowanie po kliknięciu w tag
- Chowana lista notatek, ostrzeżenie o niezapisanych zmianach, potwierdzenie usuwania
- Motywy wbudowane + własny motyw (kolory HEX), rozmiar czcionki — zapisywane automatycznie
- Skróty: `Ctrl+S` zapis · `Ctrl+N` nowa notatka · `Esc` zamknięcie okna dialogowego
- Zmiana tytułu istniejącej notatki zmienia jej nazwę (stary plik jest usuwany)

## Gdzie zapisywane są dane

| System  | Notatki                              | Ustawienia                              |
|---------|--------------------------------------|-----------------------------------------|
| Linux   | `~/.local/share/notatnik/notatki/`   | `~/.config/notatnik/ustawienia.json`    |
| Windows | `%APPDATA%\notatnik\notatki\`        | `%APPDATA%\notatnik\ustawienia.json`    |
| macOS   | `~/Library/Application Support/notatnik/notatki/` | `~/Library/Application Support/notatnik/ustawienia.json` |

Własny folder (np. tryb przenośny na pendrive) wskazuje zmienna środowiskowa `NOTATNIK_DIR`
— wtedy zarówno notatki, jak i ustawienia trafiają do tego folderu.
Przy pierwszym uruchomieniu poprawne notatki ze starego folderu `./notatki` są kopiowane do nowej lokalizacji.
Aktualne ścieżki pokaże polecenie `notatnik path` oraz okno Ustawienia.

## Używanie

```bash
notatnik-gui                                 # aplikacja okienkowa
notatnik                                     # interaktywne menu w terminalu
notatnik list [--tag praca]                  # lista notatek (opcjonalnie z filtrem)
notatnik read "Plan tygodnia"                # wyświetlenie notatki
notatnik add "Zakupy" "Mleko, chleb" --tags dom,zakupy
notatnik delete "Zakupy"
notatnik path                                # gdzie zapisywane są dane
notatnik --help
```

## Instalacja z paczki

**Linux (Arch / CachyOS):**

```bash
sudo pacman -U dist/notatnik-*-x86_64.pkg.tar.zst
```

**Linux (pozostałe dystrybucje — bez sudo, instaluje w `~/.local`, dodaje wpis do menu aplikacji):**

```bash
tar xf notatnik-*-linux-*.tar.gz && cd notatnik-*-linux-*
./install.sh               # odinstalowanie: ./install.sh --uninstall
```

**Windows:** rozpakuj plik `.zip` i uruchom `notatnik-gui.exe` (opcjonalnie utwórz jego skrót na pulpicie / w Menu Start).

> Aplikacja używa GPU (wgpu: Vulkan/OpenGL/DirectX). Na Linuksie potrzebne są sterowniki z obsługą Vulkan lub OpenGL;
> na starszych maszynach można wymusić renderer programowy: `ICED_BACKEND=tiny-skia notatnik-gui`.

## Budowanie ze źródeł

Wymagany Rust 1.88+ (edycja 2024).

```bash
cargo run                      # GUI (domyślny program)
cargo run --bin notatnik       # CLI
cargo test
cargo build --release --bins   # pliki w target/release/
```

### Paczki wydaniowe

```bash
./scripts/package-linux.sh              # → dist/notatnik-<wersja>-linux-<arch>.tar.gz
./scripts/package-arch.sh               # → dist/notatnik-<wersja>-1-<arch>.pkg.tar.zst (Arch / CachyOS)
.\scripts\package-windows.ps1           # → dist\notatnik-<wersja>-windows-x86_64.zip  (PowerShell, na Windowsie)
```

Po wypchnięciu tagu `vX.Y.Z` workflow GitHub Actions (`.github/workflows/release.yml`)
zbuduje obie paczki i dołączy je do wydania na GitHubie:

```bash
git tag v0.1.0 && git push --tags
```

Ikona `.exe` w Windows jest osadzana automatycznie przez `build.rs` (`assets/notatnik.ico`).
Ikony generuje `python3 scripts/generuj_ikony.py` (wymaga `pip install pillow`).
Jeśli chcesz klasyczny instalator Windows (`.msi` / `Setup.exe`), możesz użyć np. `cargo-wix` albo Inno Setup na bazie zawartości paczki `.zip`.
