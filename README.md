<div align="center">

<img src="assets/notatnik.png" alt="Notatnik icon" width="96" />

# Notatnik

**Minimalist desktop & CLI notepad written in Rust ([iced](https://iced.rs)).**

[![CI](https://github.com/MTX3000/notatnik/actions/workflows/ci.yml/badge.svg)](https://github.com/MTX3000/notatnik/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/MTX3000/notatnik)](https://github.com/MTX3000/notatnik/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[Download latest release](https://github.com/MTX3000/notatnik/releases/latest) · [English](#english) · [Polski](#polski)

<!-- Add an application screenshot here, e.g.: ![Notatnik GUI](assets/screenshot.png) -->

</div>

---

## English

**Notatnik** is a fast, lightweight note-taking app written in Rust, combining a modern GPU-accelerated GUI (`notatnik-gui`, powered by [iced](https://iced.rs)) with a full-featured terminal CLI (`notatnik`).

### Features (`v0.3.0`)

- **Bilingual interface (EN / PL)** — switch between Polish and English in Settings or via `notatnik --lang <pl|en>`
- **Multiple storage formats + converter** — save notes as **JSON** (`.json`), **Markdown** with YAML frontmatter (`.md`), or **Plain Text** (`.txt`), and batch-convert existing notes from Settings or CLI
- **Live Markdown split preview & LaTeX math** — switch between *Edit | Split | Preview* (`Ctrl+P`), with natural line breaks and selectable `$...$` / `$$...$$` math rendering in Settings (**Unicode** lightweight or **Graphical LaTeX SVG**)
- **Pinning & sorting** — pin important notes to the top; sort by *Recently edited* or *Alphabetical (A–Z)*
- **Auto-save** — optional automatic saving while editing
- **Search & tags** — instant search across titles, contents, and tags (`#work, #home`), plus one-click tag filtering
- **Custom notes folder** — choose any directory in Settings or set `NOTATNIK_DIR` for portable mode (e.g. USB drive)
- **Themes & typography** — built-in `iced` themes plus a **Custom** theme with live HEX color pickers (background, text, accent) and adjustable editor font size (`12–28 px`)
- **Workspace polish** — collapsible sidebar, word/character counter, last-saved timestamp, unsaved-changes guard, delete confirmation, and safe file renaming when changing a note's title
- **Keyboard shortcuts** — `Ctrl+S` save · `Ctrl+N` new note · `Ctrl+F` search · `Ctrl+B` toggle list · `Ctrl+P` switch view mode · `Ctrl+,` settings · `Esc` close dialog (`Cmd` on macOS)
- **Extended CLI** — interactive menu and scriptable commands (`list`, `read`, `add`, `delete`, `convert`, `path`, `--lang`)

### Data Paths

| OS | Notes (default) | Settings |
|---|---|---|
| **Linux** | `~/.local/share/notatnik/notatki/` | `~/.config/notatnik/ustawienia.json` |
| **Windows** | `%APPDATA%\notatnik\notatki\` | `%APPDATA%\notatnik\ustawienia.json` |
| **macOS** | `~/Library/Application Support/notatnik/notatki/` | `~/Library/Application Support/notatnik/ustawienia.json` |

Notes folder resolution order:
1. `<NOTATNIK_DIR>/notatki/` when the `NOTATNIK_DIR` environment variable is set (settings are also stored in `$NOTATNIK_DIR/ustawienia.json` — ideal for portable setups).
2. Custom folder configured in **Settings → Notes folder**.
3. OS default path listed above.

On first launch, valid notes from the legacy `./notatki` folder are automatically copied to the active location. Run `notatnik path` or open **Settings** to check active paths.

### CLI Usage

```bash
notatnik-gui                                   # launch the desktop GUI
notatnik                                       # start interactive terminal menu
notatnik list [--tag work]                     # list notes (optionally filter by tag)
notatnik read "Weekly plan"                    # print a note
notatnik add "Groceries" "Milk, bread" --tags home,shopping
notatnik delete "Groceries"                    # delete a note
notatnik convert md                            # convert notes to json or md
notatnik path                                  # show active data and config paths
notatnik --lang en                             # set interface language (pl | en)
notatnik --version                             # print version
notatnik --help                                # show help
```

### Installation

Download the latest packages from **[GitHub Releases](https://github.com/MTX3000/notatnik/releases/latest)**:

**Arch Linux / CachyOS (`.pkg.tar.zst`):**

```bash
sudo pacman -U notatnik-*-x86_64.pkg.tar.zst
```

**Other Linux distributions (`.tar.gz` — no `sudo` required, installs to `~/.local` with app menu entry):**

```bash
tar xf notatnik-*-linux-*.tar.gz && cd notatnik-*-linux-*
./install.sh               # uninstall: ./install.sh --uninstall
```

**Windows (`.zip`):**

Extract the `.zip` archive and run `notatnik-gui.exe` (or `notatnik.exe` in a terminal).

> **GPU / Graphics note:** The GUI uses `wgpu` (Vulkan / OpenGL / DirectX). On Linux, Vulkan or OpenGL drivers are required; on older hardware or VMs you can force the software renderer:
> `ICED_BACKEND=tiny-skia notatnik-gui`

### Building from Source

Requires **Rust 1.99+** (edition 2024).

```bash
cargo run                      # run GUI
cargo run --bin notatnik       # run CLI
cargo test                     # run test suite
cargo build --release --bins   # binaries in target/release/
```

Release packaging scripts:

```bash
./scripts/package-linux.sh     # -> dist/notatnik-<version>-linux-<arch>.tar.gz
./scripts/package-arch.sh      # -> dist/notatnik-<version>-1-<arch>.pkg.tar.zst
.\scripts\package-windows.ps1  # -> dist\notatnik-<version>-windows-x86_64.zip (PowerShell)
```

---

## Polski

**Notatnik** to lekka, szybka aplikacja do robienia notatek napisana w Ruście — łączy nowoczesne GUI oparte na [iced](https://iced.rs) (`notatnik-gui`) z rozbudowanym narzędziem terminalowym CLI (`notatnik`).

### Funkcje (`v0.3.0`)

- **Dwujęzyczny interfejs (PL / EN)** — przełączanie języka polskiego i angielskiego w Ustawieniach lub przez `notatnik --lang <pl|en>`
- **Obsługa formatów JSON / Markdown / TXT + konwerter** — zapis notatek jako **JSON** (`.json`), **Markdown** z frontmatterem YAML (`.md`) lub czysty **tekst** (`.txt`) oraz masowa konwersja istniejących notatek
- **Podgląd Markdown na żywo i wzory LaTeX** — przełączanie trybów *Edycja | Podzielony | Podgląd* (`Ctrl+P`), naturalne łamanie linii oraz renderowanie wzorów `$...$` / `$$...$$` z wyborem w Ustawieniach (**Unicode (lekki)** lub **Graficzny LaTeX (SVG)**)
- **Przypinanie i sortowanie** — przypinanie ważnych notatek na górę listy; sortowanie *Ostatnio edytowane* lub *Alfabetycznie (A–Z)*
- **Auto-zapis** — opcjonalne automatyczne zapisywanie zmian podczas pisania
- **Wyszukiwanie i tagi** — szybkie wyszukiwanie po tytule, treści i tagach (`#praca, #dom`) oraz filtrowanie jednym kliknięciem w tag
- **Własny folder notatek** — wybór dowolnego katalogu w Ustawieniach lub tryb przenośny przez zmienną środowiskową `NOTATNIK_DIR`
- **Motywy i własna paleta** — wbudowane motywy `iced` + motyw **Własny (Custom)** z edytorem kolorów HEX (tło, tekst, akcent) oraz regulacją rozmiaru czcionki (`12–28 px`)
- **Wygoda pracy** — chowana lista boczna, licznik słów i znaków, data ostatniego zapisu, ostrzeżenie o niezapisanych zmianach, potwierdzenie usuwania i automatyczna zmiana nazwy pliku przy zmianie tytułu
- **Skróty klawiszowe** — `Ctrl+S` zapis · `Ctrl+N` nowa notatka · `Ctrl+F` szukaj · `Ctrl+B` lista · `Ctrl+P` tryb podglądu · `Ctrl+,` ustawienia · `Esc` zamknięcie okna dialogowego (`Cmd` na macOS)
- **Rozbudowane CLI** — interaktywne menu i bezpośrednie podkomendy (`list`, `read`, `add`, `delete`, `convert`, `path`, `--lang`)

### Gdzie zapisywane są dane

| System | Notatki (domyślnie) | Ustawienia |
|---|---|---|
| **Linux** | `~/.local/share/notatnik/notatki/` | `~/.config/notatnik/ustawienia.json` |
| **Windows** | `%APPDATA%\notatnik\notatki\` | `%APPDATA%\notatnik\ustawienia.json` |
| **macOS** | `~/Library/Application Support/notatnik/notatki/` | `~/Library/Application Support/notatnik/ustawienia.json` |

Kolejność wyboru folderu notatek:
1. `<NOTATNIK_DIR>/notatki/`, jeśli ustawiono zmienną środowiskową `NOTATNIK_DIR` (wtedy również ustawienia trafiają do `$NOTATNIK_DIR/ustawienia.json` — idealne np. na pendrive).
2. Własna ścieżka wybrana w **Ustawienia → Folder notatek**.
3. Domyślna ścieżka systemowa z tabeli powyżej.

Przy pierwszym uruchomieniu poprawne notatki ze starszego folderu `./notatki` są kopiowane do nowej lokalizacji. Aktualne ścieżki sprawdzisz poleceniem `notatnik path` oraz w oknie **Ustawienia**.

### Użycie CLI

```bash
notatnik-gui                                   # aplikacja okienkowa
notatnik                                       # interaktywne menu w terminalu
notatnik list [--tag praca]                    # lista notatek (opcjonalnie z filtrem tagu)
notatnik read "Plan tygodnia"                  # wyświetlenie notatki
notatnik add "Zakupy" "Mleko, chleb" --tags dom,zakupy
notatnik delete "Zakupy"                       # usunięcie notatki
notatnik convert md                            # konwersja notatek (json | md)
notatnik path                                  # aktualne ścieżki danych i konfiguracji
notatnik --lang pl                             # zmiana języka interfejsu (pl | en)
notatnik --version                             # wersja programu
notatnik --help                                # pomoc
```

### Instalacja z paczki

Pobierz gotowe paczki ze strony **[GitHub Releases](https://github.com/MTX3000/notatnik/releases/latest)**:

**Arch Linux / CachyOS (`.pkg.tar.zst`):**

```bash
sudo pacman -U notatnik-*-x86_64.pkg.tar.zst
```

**Pozostałe dystrybucje Linux (`.tar.gz` — bez `sudo`, instaluje w `~/.local` i dodaje wpis w menu aplikacji):**

```bash
tar xf notatnik-*-linux-*.tar.gz && cd notatnik-*-linux-*
./install.sh               # odinstalowanie: ./install.sh --uninstall
```

**Windows (`.zip`):**

Rozpakuj archiwum `.zip` i uruchom `notatnik-gui.exe` (lub `notatnik.exe` w terminalu).

> **Uwaga o grafice:** Aplikacja używa GPU (`wgpu`: Vulkan / OpenGL / DirectX). Na Linuksie potrzebne są sterowniki z obsługą Vulkan lub OpenGL; na starszych maszynach możesz wymusić renderer programowy:
> `ICED_BACKEND=tiny-skia notatnik-gui`

### Budowanie ze źródeł

Wymagany **Rust 1.99+** (edycja 2024).

```bash
cargo run                      # uruchomienie GUI
cargo run --bin notatnik       # uruchomienie CLI
cargo test                     # uruchomienie testów
cargo build --release --bins   # pliki wynikowe w target/release/
```

Skrypty paczkujące:

```bash
./scripts/package-linux.sh     # -> dist/notatnik-<wersja>-linux-<arch>.tar.gz
./scripts/package-arch.sh      # -> dist/notatnik-<wersja>-1-<arch>.pkg.tar.zst
.\scripts\package-windows.ps1  # -> dist\notatnik-<wersja>-windows-x86_64.zip (PowerShell)
```

Wypchnięcie tagu `vX.Y.Z` uruchamia workflow GitHub Actions (`.github/workflows/release.yml`), który buduje paczki dla Linuksa oraz Windows i publikuje je wraz z `SHA256SUMS.txt` w GitHub Releases.

---

Licencja / License: [MIT](LICENSE) © 2026 MTX3000
